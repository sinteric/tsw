use std::collections::{HashMap, HashSet};

use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, AssignmentTarget, BinaryOperator, CallExpression, Expression, FormalParameter,
    FormalParameters, Function, IdentifierReference, MethodDefinitionKind, ObjectProperty,
    PropertyKey, SimpleAssignmentTarget, TSType, TSTypeName, VariableDeclarationKind,
    VariableDeclarator,
};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

use crate::check::is_array_method;
use crate::library::{ALL, PREFIX};
use crate::match_loops::{MatchLoops, match_loops};
use crate::syntax::unparen;

#[derive(Clone, Copy)]
pub(crate) struct Set {
    pub(crate) at: u32,
    pub(crate) declared: Option<u32>,
}

#[derive(Clone, Default)]
pub(crate) struct Sharing {
    pub(crate) shared: HashSet<u32>,
    pub(crate) shared_refs: HashSet<u32>,
    pub(crate) cells: HashSet<u32>,
    pub(crate) why: HashMap<u32, Span>,
    pub(crate) last: HashMap<u32, u32>,
    pub(crate) sets: Vec<Set>,
    pub(crate) recursive: HashSet<u32>,
    pub(crate) needs: HashMap<u32, Vec<u32>>,
    pub(crate) uses: HashMap<u32, Vec<u32>>,
    pub(crate) generics: Vec<Span>,
    pub(crate) reaches_out: HashSet<u32>,
    pub(crate) match_loops: MatchLoops,
    pub(crate) chained: HashSet<u32>,
}

enum Use {
    Stay,
    Leave(Span),
    Into(Vec<SymbolId>, Span),
}

struct Taken {
    params: Vec<Option<SymbolId>>,
    rest: bool,
}

impl Taken {
    fn of(ps: &FormalParameters<'_>) -> Taken {
        let one = |p: &FormalParameter<'_>| {
            let name = p.pattern.get_binding_identifier();
            name.and_then(|b| b.symbol_id.get())
        };
        Taken {
            params: ps.items.iter().map(one).collect(),
            rest: ps.rest.is_some(),
        }
    }

    fn at(&self, i: usize) -> Option<&Option<SymbolId>> {
        self.params.get(i)
    }
}

struct Walk<'a, 's> {
    sem: &'a Semantic<'s>,
    fns: HashMap<NodeId, Taken>,
    by_key: HashMap<String, NodeId>,
    methods: HashMap<String, Vec<(NodeId, usize)>>,
    unseen: HashSet<String>,
}

fn inside(outer: Span, s: Span) -> bool {
    outer.start <= s.start && s.end <= outer.end
}

pub(crate) fn share(sem: &Semantic<'_>) -> Sharing {
    let mut w = Walk {
        sem,
        fns: HashMap::new(),
        by_key: HashMap::new(),
        methods: HashMap::new(),
        unseen: HashSet::new(),
    };
    w.collect_fns();
    let leaves = w.param_leaves();
    let mut f = Found::default();
    let mut out = Sharing {
        last: last_sets(sem),
        sets: all_sets(sem),
        match_loops: match_loops(sem),
        ..Sharing::default()
    };
    for n in sem.nodes().iter() {
        match n.kind() {
            AstKind::ArrowFunctionExpression(a) => {
                let (at, from) = w.climb(n.id(), a.span);
                match judge(w.use_at(at, from), &leaves) {
                    _ if w.called_at_once(at, from) => f.todo.push(a.span),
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
                        let generic = a.type_parameters.iter();
                        f.generics.extend(generic.map(|_| (a.span, s, true)));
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
                    out.uses.insert(g.span.start, w.uses(s));
                    let made_once = once || g.r#async || g.generator;
                    f.local_fns.insert(s, (g.span, made_once));
                    let generic = g.type_parameters.iter();
                    f.generics.extend(generic.map(|_| (g.span, s, false)));
                }
            }
            AstKind::AssignmentExpression(a) => {
                if let Expression::AssignmentExpression(next) = &a.right {
                    out.chained.insert(next.span.start);
                }
            }
            AstKind::ThisExpression(t) => f.this.push(t.span),
            AstKind::IdentifierReference(id) => {
                if let Some(s) = sem.scoping().get_reference(id.reference_id()).symbol_id() {
                    f.refs.push((id.span, s));
                }
            }
            _ => {}
        }
    }
    for (code, s, arrow) in &f.generics {
        out.generics.push(*code);
        if w.reaches_out(&f, (*code, *s, *arrow)) {
            out.reaches_out.insert(code.start);
        }
    }
    w.local_fn_refs(&mut f, &leaves, &mut out);
    w.spread(f, &mut out);
    out
}

fn all_sets(sem: &Semantic<'_>) -> Vec<Set> {
    let scoping = sem.scoping();
    let mut all = vec![];
    for s in scoping.symbol_ids() {
        let declared = Some(scoping.symbol_span(s).start);
        let sets = scoping.get_resolved_references(s).filter(|r| r.is_write());
        all.extend(sets.map(|r| Set {
            at: sem.nodes().get_node(r.node_id()).kind().span().start,
            declared,
        }));
    }
    let of_field = |target: &SimpleAssignmentTarget<'_>| {
        let inner = target
            .get_expression()
            .map(Expression::get_inner_expression);
        target.as_member_expression().is_some()
            || inner.is_some_and(Expression::is_member_expression)
    };
    all.extend(sem.nodes().iter().filter_map(|n| {
        let at = match n.kind() {
            AstKind::AssignmentExpression(a)
                if a.left.as_simple_assignment_target().is_some_and(of_field) =>
            {
                a.span.start
            }
            AstKind::UpdateExpression(u) if of_field(&u.argument) => u.span.start,
            _ => return None,
        };
        Some(Set { at, declared: None })
    }));
    all.sort_unstable_by_key(|s| s.at);
    all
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
    this: Vec<Span>,
    generics: Vec<(Span, SymbolId, bool)>,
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
        Use::Into(all, _) => match all.iter().find_map(|q| leaves.get(q)) {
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

    fn reaches_out(&self, f: &Found, (code, own, arrow): (Span, SymbolId, bool)) -> bool {
        let scoping = self.sem.scoping();
        let outside = |s: SymbolId| {
            s != own
                && scoping.symbol_scope_id(s) != scoping.root_scope_id()
                && scoping.symbol_flags(s).is_value()
                && !inside(code, scoping.symbol_span(s))
        };
        let uses = |(at, s): &(Span, SymbolId)| inside(code, *at) && outside(*s);
        f.refs.iter().any(uses) || arrow && f.this.iter().any(|at| inside(code, *at))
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

    fn uses(&self, f: SymbolId) -> Vec<u32> {
        let refs = self.sem.scoping().get_resolved_references(f);
        refs.map(|r| self.sem.nodes().get_node(r.node_id()).kind().span().start)
            .collect()
    }

    fn collect_fns(&mut self) {
        let sem = self.sem;
        for n in sem.nodes().iter() {
            self.no_code_seen(n.kind());
            let found = match n.kind() {
                AstKind::Function(f) if f.body.is_some() => {
                    self.fn_key(n.id()).map(|key| (key, &*f.params))
                }
                AstKind::VariableDeclarator(d) => self.top_arrow(n.id(), d),
                AstKind::ObjectProperty(p) => object_method(p),
                _ => None,
            };
            let Some((key, ps)) = found else {
                continue;
            };
            let library = key.starts_with(PREFIX);
            let method = if library { '$' } else { '.' };
            if let Some((_, name)) = key.rsplit_once(method) {
                let all = self.methods.entry(name.to_owned()).or_default();
                all.push((n.id(), usize::from(library)));
            }
            self.by_key.entry(key).or_insert(n.id());
            self.fns.insert(n.id(), Taken::of(ps));
        }
    }

    fn no_code_seen(&mut self, k: AstKind<'_>) {
        let name = match k {
            AstKind::Function(f) if f.body.is_none() => f.id.as_ref().map(|b| b.name.to_string()),
            AstKind::MethodDefinition(m) if m.value.body.is_none() => key_name(&m.key),
            AstKind::TSPropertySignature(p) => key_name(&p.key),
            AstKind::PropertyDefinition(p) => key_name(&p.key),
            AstKind::ObjectProperty(p) if object_method(p).is_none() => key_name(&p.key),
            AstKind::AssignmentExpression(a) => match &a.left {
                AssignmentTarget::StaticMemberExpression(m) => Some(m.property.name.to_string()),
                _ => None,
            },
            _ => None,
        };
        self.unseen.extend(name);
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
        for f in self.fns.values() {
            for p in f.params.iter().flatten() {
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
                let at = us.iter().find_map(|u| match u {
                    Use::Stay => None,
                    Use::Leave(s) => Some(*s),
                    Use::Into(all, s) => {
                        let left = all.iter().any(|q| leaves.contains_key(q));
                        left.then_some(*s)
                    }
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
                let declared = scoping.symbol_span(*s).start;
                let given = flags.is_function_scoped_declaration();
                let changes = match given {
                    true => out.last.contains_key(&declared),
                    false => !flags.is_const_variable(),
                };
                if flags.is_variable() && changes {
                    out.cells.insert(declared);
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
                AstKind::TSAsExpression(e) => span = e.span,
                AstKind::TSSatisfiesExpression(e) => span = e.span,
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
                if self.called_at_once(at, from) {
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

    fn called_at_once(&self, at: NodeId, from: Span) -> bool {
        match self.sem.nodes().parent_kind(at) {
            AstKind::CallExpression(c) => c.callee.span() == from,
            _ => false,
        }
    }

    fn begins_all(&self, at: NodeId) -> bool {
        let nodes = self.sem.nodes();
        let each = nodes.parent_id(at);
        let (outer, from) = self.climb(each, nodes.get_node(each).kind().span());
        let AstKind::CallExpression(c) = nodes.parent_kind(outer) else {
            return false;
        };
        let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
            return false;
        };
        m.property.name == "all"
            && is_named(&m.object, "Promise")
            && arg_at(&c.arguments, from) == Some(0)
    }

    fn call_use(&self, at: NodeId, c: &CallExpression<'_>, i: usize, from: Span) -> Use {
        let call = c.span;
        match unparen(&c.callee) {
            Expression::StaticMemberExpression(m) if is_array_method(m.property.name.as_str()) => {
                if i == 0 && self.begins_all(at) {
                    self.param_use(ALL, 1, call)
                } else if i == 0 {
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
            Expression::StaticMemberExpression(m) => {
                let class = match unparen(&m.object) {
                    Expression::ThisExpression(_) => self.class_name(at),
                    Expression::Identifier(id) => self.class_of(id),
                    _ => None,
                };
                let method = m.property.name.as_str();
                let key = class.map(|c| format!("{c}.{method}"));
                match key.filter(|k| self.by_key.contains_key(k)) {
                    Some(key) => self.param_use(&key, i, call),
                    None => self.method_use(method, i, call),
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
                    .and_then(|f| f.at(i).copied().flatten());
                match found {
                    Some(p) => Use::Into(vec![p], call),
                    None => Use::Leave(call),
                }
            }
            _ => Use::Leave(call),
        }
    }

    fn method_use(&self, method: &str, i: usize, call: Span) -> Use {
        let Some(all) = self.methods.get(method) else {
            return Use::Leave(call);
        };
        let mut into = vec![];
        for (f, on) in all {
            let f = &self.fns[f];
            match f.at(i + on) {
                Some(Some(p)) => into.push(*p),
                None if !f.rest => {}
                _ => return Use::Leave(call),
            }
        }
        if self.unseen.contains(method) {
            return Use::Leave(call);
        }
        Use::Into(into, call)
    }

    fn class_of(&self, id: &IdentifierReference<'_>) -> Option<String> {
        let sym = self
            .sem
            .scoping()
            .get_reference(id.reference_id())
            .symbol_id()?;
        let decl = self.sem.scoping().symbol_declaration(sym);
        let named = |t: &TSType<'_>| match t {
            TSType::TSTypeReference(r) => match &r.type_name {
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
        let f = self.by_key.get(key).map(|f| &self.fns[f]);
        match f.and_then(|f| f.at(i).copied().flatten()) {
            Some(p) => Use::Into(vec![p], call),
            None => Use::Leave(call),
        }
    }
}

fn key_name(k: &PropertyKey<'_>) -> Option<String> {
    Some(k.static_name()?.as_str()?.to_owned())
}

fn object_method<'a>(p: &'a ObjectProperty<'a>) -> Option<(String, &'a FormalParameters<'a>)> {
    let Expression::ArrowFunctionExpression(f) = unparen(&p.value) else {
        return None;
    };
    Some((format!("{{}}.{}", key_name(&p.key)?), &f.params))
}

fn is_named(e: &Expression<'_>, name: &str) -> bool {
    matches!(unparen(e), Expression::Identifier(id) if id.name == name)
}

fn arg_at(args: &[Argument<'_>], from: Span) -> Option<usize> {
    args.iter().position(|a| a.span() == from)
}
