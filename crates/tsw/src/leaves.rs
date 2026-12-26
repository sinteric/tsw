use std::collections::{HashMap, HashSet};

use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BinaryOperator, CallExpression, Expression, FormalParameters, Function,
    IdentifierReference, MethodDefinitionKind, TSType, TSTypeName, VariableDeclarationKind,
    VariableDeclarator,
};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

use crate::check::is_array_method;
use crate::library::PREFIX;
use crate::syntax::unparen;

#[derive(Clone, Default)]
pub(crate) struct Sharing {
    pub(crate) shared: HashSet<u32>,
    pub(crate) shared_refs: HashSet<u32>,
    pub(crate) cells: HashSet<u32>,
    pub(crate) why: HashMap<u32, Span>,
    pub(crate) last: HashMap<u32, u32>,
    pub(crate) recursive: HashSet<u32>,
    pub(crate) needs: HashMap<u32, Vec<u32>>,
}

#[derive(Clone, Copy)]
enum Use {
    Stay,
    Leave(Span),
    Into(SymbolId, Span),
}

struct Walk<'a, 's> {
    sem: &'a Semantic<'s>,
    fns: HashMap<NodeId, (String, Vec<Option<SymbolId>>)>,
}

fn inside(outer: Span, s: Span) -> bool {
    outer.start <= s.start && s.end <= outer.end
}

pub(crate) fn share(sem: &Semantic<'_>) -> Sharing {
    let mut w = Walk {
        sem,
        fns: HashMap::new(),
    };
    w.collect_fns();
    let leaves = w.param_leaves();
    let mut f = Found::default();
    let mut out = Sharing {
        last: last_sets(sem),
        ..Sharing::default()
    };
    for n in sem.nodes().iter() {
        match n.kind() {
            AstKind::ArrowFunctionExpression(a) => {
                let (at, from) = w.climb(n.id(), a.span);
                match judge(w.use_at(at, from), &leaves) {
                    Judged::Stays => f.todo.push(a.span),
                    Judged::Leaves(s) => {
                        out.why.insert(a.span.start, s);
                    }
                    Judged::Neither => {}
                }
            }
            AstKind::VariableDeclarator(d) => {
                if let Some(init) = &d.init
                    && let Expression::ArrowFunctionExpression(a) = unparen(init)
                    && let Some(b) = d.id.get_binding_identifier()
                    && let Some(s) = b.symbol_id.get()
                {
                    let once = a.r#async || w.recursive(s, a.span);
                    if once && !a.r#async {
                        out.recursive.insert(a.span.start);
                    }
                    if !w.fns.contains_key(&n.id()) {
                        f.local_fns.insert(s, (a.span, once));
                    }
                }
            }
            AstKind::Function(g) => {
                if let Some(s) = w.nested(n.id(), g) {
                    let once = w.recursive(s, g.span);
                    if once {
                        out.recursive.insert(g.span.start);
                    }
                    out.needs.insert(g.span.start, w.needs(s, g.span));
                    f.local_fns.insert(s, (g.span, once || g.r#async));
                }
            }
            AstKind::IdentifierReference(id) => {
                if let Some(s) = sem.scoping().get_reference(id.reference_id()).symbol_id() {
                    f.refs.push((id.span, s));
                }
            }
            _ => {}
        }
    }
    w.local_fn_refs(&mut f, &leaves, &mut out);
    w.spread(f, &mut out);
    out
}

fn last_sets(sem: &Semantic<'_>) -> HashMap<u32, u32> {
    let scoping = sem.scoping();
    let mut last = HashMap::new();
    for s in scoping.symbol_ids() {
        let start = scoping.symbol_span(s).start;
        let sets = scoping.get_resolved_references(s).filter(|r| r.is_write());
        if let Some(at) = sets.map(|r| set_until(sem, r.node_id(), start)).max() {
            last.insert(start, at);
        }
    }
    last
}

fn set_until(sem: &Semantic<'_>, set: NodeId, declared: u32) -> u32 {
    let nodes = sem.nodes();
    let mut until = nodes.get_node(set).kind().span().start;
    let above = nodes.ancestor_kinds(set);
    for k in above.take_while(|k| k.span().start > declared) {
        match k {
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => return u32::MAX,
            k if k.is_statement() => until = k.span().end,
            _ => {}
        }
    }
    until
}

#[derive(Default)]
struct Found {
    local_fns: HashMap<SymbolId, (Span, bool)>,
    refs: Vec<(Span, SymbolId)>,
    todo: Vec<Span>,
}

enum Judged {
    Stays,
    Leaves(Span),
    Neither,
}

fn judge(u: Use, leaves: &HashMap<SymbolId, Span>) -> Judged {
    match u {
        Use::Stay => Judged::Neither,
        Use::Leave(s) => Judged::Leaves(s),
        Use::Into(q, _) => match leaves.get(&q) {
            Some(s) => Judged::Leaves(*s),
            None => Judged::Stays,
        },
    }
}

impl<'s> Walk<'_, 's> {
    fn nested(&self, id: NodeId, f: &Function<'_>) -> Option<SymbolId> {
        let nodes = self.sem.nodes();
        let top = matches!(
            nodes.parent_kind(id),
            AstKind::Program(_) | AstKind::ExportDeclaration(_) | AstKind::MethodDefinition(_)
        );
        let named = f.id.as_ref().filter(|_| !top && f.is_declaration())?;
        named.symbol_id.get()
    }

    fn recursive(&self, s: SymbolId, code: Span) -> bool {
        let scoping = self.sem.scoping();
        scoping
            .get_resolved_references(s)
            .any(|r| inside(code, self.sem.nodes().get_node(r.node_id()).kind().span()))
    }

    fn needs(&self, f: SymbolId, code: Span) -> Vec<u32> {
        let scoping = self.sem.scoping();
        let scope = scoping.symbol_scope_id(f);
        let beside = scoping.iter_bindings_in(scope).filter(|s| *s != f);
        beside
            .filter(|s| self.recursive(*s, code))
            .map(|s| scoping.symbol_span(s).start)
            .collect()
    }

    fn collect_fns(&mut self) {
        for n in self.sem.nodes().iter() {
            let found = match n.kind() {
                AstKind::Function(f) if f.body.is_some() => {
                    self.fn_key(n.id()).map(|key| (key, &*f.params))
                }
                AstKind::VariableDeclarator(d) => self.top_arrow(n.id(), d),
                _ => None,
            };
            let Some((key, ps)) = found else {
                continue;
            };
            let ps = ps.items.iter().map(|p| {
                p.pattern
                    .get_binding_identifier()
                    .and_then(|b| b.symbol_id.get())
            });
            self.fns.insert(n.id(), (key, ps.collect()));
        }
    }

    fn top_arrow<'a>(
        &self,
        id: NodeId,
        d: &'a VariableDeclarator<'a>,
    ) -> Option<(String, &'a FormalParameters<'a>)> {
        let nodes = self.sem.nodes();
        let above = nodes.parent_kind(nodes.parent_id(id));
        if !matches!(above, AstKind::Program(_) | AstKind::ExportDeclaration(_)) {
            return None;
        }
        let Some(Expression::ArrowFunctionExpression(f)) = d.init.as_ref().map(unparen) else {
            return None;
        };
        Some((d.id.get_binding_identifier()?.name.to_string(), &f.params))
    }

    fn param_leaves(&self) -> HashMap<SymbolId, Span> {
        let mut uses: HashMap<SymbolId, Vec<Use>> = HashMap::new();
        for (_, ps) in self.fns.values() {
            for p in ps.iter().flatten() {
                let mut seen = vec![];
                uses.insert(*p, self.uses_of(*p, &mut seen));
            }
        }
        let mut leaves: HashMap<SymbolId, Span> = HashMap::new();
        loop {
            let mut changed = false;
            for (p, us) in &uses {
                if leaves.contains_key(p) {
                    continue;
                }
                let at = us.iter().find_map(|u| match *u {
                    Use::Stay => None,
                    Use::Leave(s) => Some(s),
                    Use::Into(q, s) => leaves.contains_key(&q).then_some(s),
                });
                if let Some(s) = at {
                    leaves.insert(*p, s);
                    changed = true;
                }
            }
            if !changed {
                return leaves;
            }
        }
    }

    fn local_fn_refs(&self, f: &mut Found, leaves: &HashMap<SymbolId, Span>, out: &mut Sharing) {
        let sem = self.sem;
        for (s, (arrow, made_once)) in &f.local_fns {
            let mut into = false;
            let mut left = None;
            for r in sem.scoping().get_resolved_references(*s) {
                if !r.is_read() {
                    continue;
                }
                let span = sem.nodes().get_node(r.node_id()).kind().span();
                let (at, from) = self.climb(r.node_id(), span);
                match judge(self.use_at(at, from), leaves) {
                    Judged::Stays => {
                        out.shared_refs.insert(span.start);
                        into = true;
                    }
                    Judged::Leaves(s) => {
                        out.why.insert(span.start, s);
                        left.get_or_insert(s);
                    }
                    Judged::Neither => {}
                }
            }
            match (made_once, left) {
                (true, Some(s)) => {
                    out.why.insert(arrow.start, s);
                }
                (true, None) => f.todo.push(*arrow),
                (false, _) if into => f.todo.push(*arrow),
                (false, _) => {}
            }
        }
    }

    fn spread(&self, mut f: Found, out: &mut Sharing) {
        let scoping = self.sem.scoping();
        while let Some(a) = f.todo.pop() {
            if !out.shared.insert(a.start) {
                continue;
            }
            for (span, s) in &f.refs {
                if !inside(a, *span) || inside(a, scoping.symbol_span(*s)) {
                    continue;
                }
                if let Some((inner, _)) = f.local_fns.get(s) {
                    f.todo.push(*inner);
                    continue;
                }
                let flags = scoping.symbol_flags(*s);
                if flags.is_block_scoped() && !flags.is_const_variable() && flags.is_variable() {
                    out.cells.insert(scoping.symbol_span(*s).start);
                }
            }
        }
    }

    fn fn_key(&self, id: NodeId) -> Option<String> {
        let nodes = self.sem.nodes();
        let AstKind::Function(f) = nodes.kind(id) else {
            return None;
        };
        match nodes.parent_kind(id) {
            AstKind::MethodDefinition(m) => {
                let class = self.class_name(nodes.parent_id(id))?;
                let name = match m.kind {
                    MethodDefinitionKind::Constructor => "constructor".to_owned(),
                    _ => m.key.static_name()?.as_str()?.to_owned(),
                };
                if m.r#static {
                    return Some(format!("{class}::{name}"));
                }
                Some(format!("{class}.{name}"))
            }
            _ => f.id.as_ref().map(|b| b.name.to_string()),
        }
    }

    fn class_name(&self, from: NodeId) -> Option<String> {
        for k in self.sem.nodes().ancestor_kinds(from) {
            if let AstKind::Class(c) = k {
                return c.id.as_ref().map(|b| b.name.to_string());
            }
        }
        None
    }

    fn climb(&self, mut id: NodeId, mut span: Span) -> (NodeId, Span) {
        let nodes = self.sem.nodes();
        loop {
            let p = nodes.parent_node(id);
            match p.kind() {
                AstKind::ParenthesizedExpression(e) => span = e.span,
                AstKind::TSNonNullExpression(e) => span = e.span,
                _ => return (id, span),
            }
            id = p.id();
        }
    }

    fn uses_of(&self, s: SymbolId, seen: &mut Vec<SymbolId>) -> Vec<Use> {
        if seen.contains(&s) {
            return vec![];
        }
        seen.push(s);
        let mut out = vec![];
        for r in self.sem.scoping().get_resolved_references(s) {
            if !r.is_read() {
                continue;
            }
            let span = self.sem.nodes().get_node(r.node_id()).kind().span();
            let (at, from) = self.climb(r.node_id(), span);
            if let AstKind::VariableDeclarator(d) = self.sem.nodes().parent_kind(at)
                && d.init.as_ref().is_some_and(|i| i.span() == from)
                && matches!(
                    self.sem.nodes().parent_kind(self.sem.nodes().parent_id(at)),
                    AstKind::VariableDeclaration(v) if v.kind == VariableDeclarationKind::Const
                )
                && let Some(b) = d.id.get_binding_identifier()
                && let Some(alias) = b.symbol_id.get()
            {
                out.extend(self.uses_of(alias, seen));
                continue;
            }
            out.push(self.use_at(at, from));
        }
        out
    }

    fn use_at(&self, at: NodeId, from: Span) -> Use {
        match self.sem.nodes().parent_kind(at) {
            AstKind::CallExpression(c) => {
                if c.callee.span() == from {
                    return Use::Stay;
                }
                match arg_at(&c.arguments, from) {
                    Some(i) => self.call_use(at, c, i, from),
                    None => Use::Leave(from),
                }
            }
            AstKind::NewExpression(n) => match (arg_at(&n.arguments, from), unparen(&n.callee)) {
                (Some(i), Expression::Identifier(id)) => {
                    self.param_use(&format!("{}.constructor", id.name), i, n.span)
                }
                (Some(_), _) => Use::Leave(n.span),
                (None, _) => Use::Leave(from),
            },
            AstKind::BinaryExpression(b)
                if matches!(
                    b.operator,
                    BinaryOperator::StrictEquality
                        | BinaryOperator::StrictInequality
                        | BinaryOperator::Equality
                        | BinaryOperator::Inequality
                ) =>
            {
                Use::Stay
            }
            _ => Use::Leave(from),
        }
    }

    fn call_use(&self, at: NodeId, c: &CallExpression<'_>, i: usize, from: Span) -> Use {
        let call = c.span;
        match unparen(&c.callee) {
            Expression::StaticMemberExpression(m) if is_array_method(m.property.name.as_str()) => {
                if i == 0 {
                    Use::Stay
                } else {
                    Use::Leave(from)
                }
            }
            Expression::StaticMemberExpression(m) if is_named(&m.object, "Array") => {
                let of = match c.arguments.first().and_then(Argument::as_expression) {
                    Some(e) if matches!(unparen(e), Expression::ObjectExpression(_)) => "from",
                    _ => "map",
                };
                self.param_use(&format!("{PREFIX}Array${}${of}", m.property.name), i, call)
            }
            Expression::StaticMemberExpression(m)
                if is_named(&m.object, "Map") || is_named(&m.object, "Object") =>
            {
                self.param_use(&format!("{PREFIX}Map${}", m.property.name), i, call)
            }
            Expression::StaticMemberExpression(m) if self.unknown_class(at, &m.object) => {
                self.library_use(m.property.name.as_str(), i, call)
            }
            Expression::StaticMemberExpression(m) => {
                let class = match unparen(&m.object) {
                    Expression::ThisExpression(_) => self.class_name(at),
                    Expression::Identifier(id) => self.class_of(id),
                    _ => None,
                };
                match class {
                    Some(class) => self.param_use(&format!("{class}.{}", m.property.name), i, call),
                    None => Use::Leave(call),
                }
            }
            Expression::Identifier(id) => {
                let found = self
                    .sem
                    .scoping()
                    .get_reference(id.reference_id())
                    .symbol_id()
                    .map(|s| self.sem.scoping().symbol_declaration(s))
                    .and_then(|decl| self.fns.get(&decl))
                    .and_then(|(_, ps)| ps.get(i).copied().flatten());
                match found {
                    Some(p) => Use::Into(p, call),
                    None => Use::Leave(call),
                }
            }
            _ => Use::Leave(call),
        }
    }

    fn unknown_class(&self, at: NodeId, on: &Expression<'_>) -> bool {
        let class = match unparen(on) {
            Expression::ThisExpression(_) => self.class_name(at),
            Expression::Identifier(id) => self.class_of(id),
            _ => None,
        };
        class.is_none()
    }

    fn library_use(&self, method: &str, i: usize, call: Span) -> Use {
        let named = |k: &str| k.rsplit(['.', ':', '$']).next() == Some(method);
        let mut found = self.fns.values().filter(|(k, _)| named(k));
        match (found.next(), found.next()) {
            (Some((k, ps)), None) if k.starts_with(PREFIX) => match ps.get(i + 1) {
                Some(Some(p)) => Use::Into(*p, call),
                _ => Use::Leave(call),
            },
            _ => Use::Leave(call),
        }
    }

    fn class_of(&self, id: &IdentifierReference<'_>) -> Option<String> {
        let sym = self
            .sem
            .scoping()
            .get_reference(id.reference_id())
            .symbol_id()?;
        let decl = self.sem.scoping().symbol_declaration(sym);
        let named = |t: &TSType<'_>| match t {
            TSType::TSTypeReference(r) if r.type_arguments.is_none() => match &r.type_name {
                TSTypeName::IdentifierReference(n) => Some(n.name.to_string()),
                _ => None,
            },
            _ => None,
        };
        match self.sem.nodes().kind(decl) {
            AstKind::VariableDeclarator(d) => {
                if let Some(ta) = &d.type_annotation {
                    return named(&ta.type_annotation);
                }
                match d.init.as_ref().map(unparen) {
                    Some(Expression::NewExpression(n)) => match unparen(&n.callee) {
                        Expression::Identifier(c) => Some(c.name.to_string()),
                        _ => None,
                    },
                    _ => None,
                }
            }
            AstKind::FormalParameter(p) => p
                .type_annotation
                .as_ref()
                .and_then(|ta| named(&ta.type_annotation)),
            _ => None,
        }
    }

    fn param_use(&self, key: &str, i: usize, call: Span) -> Use {
        let found = self
            .fns
            .values()
            .find(|(k, _)| k == key)
            .and_then(|(_, ps)| ps.get(i).copied().flatten());
        match found {
            Some(p) => Use::Into(p, call),
            None => Use::Leave(call),
        }
    }
}

fn is_named(e: &Expression<'_>, name: &str) -> bool {
    matches!(unparen(e), Expression::Identifier(id) if id.name == name)
}

fn arg_at(args: &[Argument<'_>], from: Span) -> Option<usize> {
    args.iter().position(|a| a.span() == from)
}
