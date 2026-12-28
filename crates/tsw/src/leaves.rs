use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, AssignmentTarget, BinaryOperator, CallExpression, Expression, FormalParameter,
    FormalParameters, Function, IdentifierReference, MethodDefinitionKind, ObjectProperty,
    PropertyKey, SimpleAssignmentTarget, TSType, TSTypeName, VariableDeclarationKind,
    VariableDeclarator,
};
use oxc_semantic::{NodeId, Reference, ScopeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

use crate::check::is_array_method;
use crate::circles::{Circles, circles};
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
    pub(crate) left: HashSet<u32>,
    pub(crate) to_host: HashSet<u32>,
    pub(crate) cells: HashSet<u32>,
    pub(crate) renewed: HashSet<u32>,
    pub(crate) why: HashMap<u32, Span>,
    pub(crate) last: HashMap<u32, u32>,
    pub(crate) sets: Vec<Set>,
    pub(crate) recursive: HashSet<u32>,
    pub(crate) needs: HashMap<u32, Vec<u32>>,
    pub(crate) uses: HashMap<u32, Vec<u32>>,
    pub(crate) circles: Circles,
    pub(crate) generics: Vec<Span>,
    pub(crate) reaches_out: HashSet<u32>,
    pub(crate) match_loops: MatchLoops,
    pub(crate) chained: HashSet<u32>,
    pub(crate) values: HashSet<u32>,
}

enum Use {
    Stay,
    Leave(Span),
    Host(Span),
    Into(Vec<SymbolId>, Span),
    Inside(Vec<SymbolId>, Span),
}

#[derive(Default)]
struct Params {
    leave: HashMap<SymbolId, Span>,
    to_host: HashMap<SymbolId, Span>,
}

impl Params {
    fn judge(&self, u: &Use) -> Judged {
        let (into, call) = match u {
            Use::Stay => return Judged::Neither,
            Use::Leave(s) => return Judged::Leaves(*s),
            Use::Host(s) => return Judged::ToHost(*s),
            Use::Into(into, call) | Use::Inside(into, call) => (into, call),
        };
        let mut given = into.iter().map(|p| self.to_host.get(p));
        if let Some(Some(s)) = given.next()
            && given.all(|s| s.is_some())
        {
            return Judged::ToHost(*s);
        }
        let left = |p| self.leave.get(p).or_else(|| self.to_host.get(p));
        let left = into.iter().find_map(left);
        match (left, u) {
            (Some(s), _) => Judged::Leaves(*s),
            (None, Use::Inside(..)) => Judged::Leaves(*call),
            (None, _) => Judged::Stays,
        }
    }

    fn learn(&mut self, p: SymbolId, u: &Use) -> bool {
        let (all, s) = match self.judge(u) {
            Judged::Stays | Judged::Neither => return false,
            Judged::Leaves(s) => (&mut self.leave, s),
            Judged::ToHost(s) => (&mut self.to_host, s),
        };
        let Entry::Vacant(at) = all.entry(p) else {
            return false;
        };
        at.insert(match u {
            Use::Into(_, call) | Use::Inside(_, call) => *call,
            _ => s,
        });
        true
    }
}

#[derive(Default)]
struct Goes {
    left: Option<Span>,
    given: Option<Span>,
}

impl Goes {
    fn learn(&mut self, j: &Judged) {
        match j {
            Judged::Leaves(s) => _ = self.left.get_or_insert(*s),
            Judged::ToHost(s) => _ = self.given.get_or_insert(*s),
            Judged::Stays | Judged::Neither => {}
        }
    }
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
    of_host: HashSet<String>,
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
        of_host: HashSet::new(),
        unseen: HashSet::new(),
    };
    w.collect_fns();
    let params = w.params_given();
    let mut f = Found::default();
    let needs = w.needs_beside();
    let mut out = Sharing {
        last: last_sets(sem),
        sets: all_sets(sem),
        match_loops: match_loops(sem),
        circles: circles(&needs),
        needs,
        ..Sharing::default()
    };
    for n in sem.nodes().iter() {
        match n.kind() {
            AstKind::ArrowFunctionExpression(a) => {
                let (at, from) = w.climb(n.id(), a.span);
                if w.names_const(at, from).is_some() {
                    continue;
                }
                match params.judge(&w.use_at(at, from)) {
                    _ if w.called_at_once(at, from) => f.todo.push(Todo::stays(a.span)),
                    Judged::Stays => f.todo.push(Todo::stays(a.span)),
                    Judged::Leaves(s) => {
                        out.why.insert(a.span.start, s);
                        f.todo.push(Todo::leaves(a.span));
                    }
                    Judged::ToHost(s) => {
                        out.why.insert(a.span.start, s);
                        out.to_host.insert(a.span.start);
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
                    let again = w.recursive(s, a.span) || out.circles.holds(b.span.start);
                    let own = d.type_annotation.is_some() && fills_its_own(&a.params);
                    let once = a.r#async || again || own;
                    if again {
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
                    let start = sem.scoping().symbol_span(s).start;
                    let once = w.recursive(s, g.span) || out.circles.holds(start);
                    if once {
                        out.recursive.insert(g.span.start);
                    }
                    f.hoisted.insert(g.span.start);
                    out.uses.insert(start, w.uses(s));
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
    w.local_fn_refs(&mut f, &params, &mut out);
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

#[derive(Clone, Copy)]
struct Todo {
    code: Span,
    stays: bool,
}

impl Todo {
    fn stays(code: Span) -> Todo {
        Todo { code, stays: true }
    }

    fn leaves(code: Span) -> Todo {
        Todo { code, stays: false }
    }
}

#[derive(Default)]
struct Found {
    local_fns: HashMap<SymbolId, (Span, bool)>,
    hoisted: HashSet<u32>,
    refs: Vec<(Span, SymbolId)>,
    todo: Vec<Todo>,
    this: Vec<Span>,
    generics: Vec<(Span, SymbolId, bool)>,
}

enum Judged {
    Stays,
    Leaves(Span),
    ToHost(Span),
    Neither,
}

pub(crate) fn fills_its_own(params: &FormalParameters<'_>) -> bool {
    let mut items = params.items.iter();
    items.any(|p| p.optional || p.initializer.is_some())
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

    fn local_code(&self, id: NodeId) -> Option<(SymbolId, Span)> {
        match self.sem.nodes().kind(id) {
            AstKind::Function(g) => Some((self.nested(id, g)?, g.span)),
            AstKind::VariableDeclarator(d) if !self.fns.contains_key(&id) => {
                let Expression::ArrowFunctionExpression(a) = unparen(d.init.as_ref()?) else {
                    return None;
                };
                Some((d.id.get_binding_identifier()?.symbol_id.get()?, a.span))
            }
            _ => None,
        }
    }

    fn needs_beside(&self) -> HashMap<u32, Vec<u32>> {
        let scoping = self.sem.scoping();
        let mut beside: BTreeMap<ScopeId, Vec<(Span, u32)>> = BTreeMap::new();
        let mut needs: HashMap<u32, Vec<u32>> = HashMap::new();
        for n in self.sem.nodes().iter() {
            if let Some((s, code)) = self.local_code(n.id()) {
                let name = scoping.symbol_span(s).start;
                let of_scope = beside.entry(scoping.symbol_scope_id(s)).or_default();
                of_scope.push((code, name));
                needs.insert(name, vec![]);
            }
        }
        for (scope, codes) in &beside {
            for s in scoping.iter_bindings_in(*scope) {
                let declared = scoping.symbol_span(s).start;
                let users = self.uses(s).into_iter().filter_map(|at| {
                    let i = codes.partition_point(|(code, _)| code.end <= at);
                    codes.get(i).filter(|(code, _)| code.start <= at)
                });
                for (_, f) in users.filter(|(_, f)| *f != declared) {
                    needs.entry(*f).or_default().push(declared);
                }
            }
        }
        for all in needs.values_mut() {
            all.sort_unstable();
            all.dedup();
        }
        needs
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
            AstKind::MethodDefinition(m) if m.value.body.is_none() => {
                self.of_host.extend(key_name(&m.key));
                return;
            }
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

    fn params_given(&self) -> Params {
        let mut uses: Vec<(SymbolId, Vec<Use>)> = vec![];
        for f in self.fns.values() {
            for p in f.params.iter().flatten() {
                uses.push((*p, self.uses_of(*p)));
            }
        }
        let mut params = Params::default();
        loop {
            let mut changed = false;
            for (p, us) in &uses {
                for u in us {
                    changed |= params.learn(*p, u);
                }
            }
            if !changed {
                return params;
            }
        }
    }

    fn many_values(&self, f: SymbolId) -> bool {
        let scoping = self.sem.scoping();
        let nodes = self.sem.nodes();
        let mut values = scoping
            .get_resolved_references(f)
            .filter(|r| r.is_read())
            .map(Reference::node_id)
            .filter(|id| {
                let (at, from) = self.climb(*id, nodes.kind(*id).span());
                !self.called_at_once(at, from)
            });
        let Some(first) = values.next() else {
            return false;
        };
        let declared = scoping.symbol_span(f);
        let runs_again = |k: AstKind<'_>| {
            k.is_iteration_statement()
                || matches!(
                    k,
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                )
        };
        let mut around = nodes
            .ancestor_kinds(first)
            .take_while(|k| !inside(k.span(), declared));
        values.next().is_some() || around.any(runs_again)
    }

    fn local_fn_refs(&self, f: &mut Found, params: &Params, out: &mut Sharing) {
        let sem = self.sem;
        for (s, (code, made_once)) in &f.local_fns {
            if !made_once && self.many_values(*s) {
                out.values.insert(code.start);
            }
            let mut into = false;
            let mut goes = Goes::default();
            let (mut around, mut more) = (vec![], vec![]);
            for r in sem.scoping().get_resolved_references(*s) {
                if !r.is_read() {
                    continue;
                }
                let span = sem.nodes().get_node(r.node_id()).kind().span();
                let (at, from) = self.climb(r.node_id(), span);
                let judged = params.judge(&self.use_at(at, from));
                goes.learn(&judged);
                match judged {
                    Judged::Stays => {
                        out.shared.insert(span.start);
                        into = true;
                    }
                    Judged::Leaves(s) => _ = out.why.insert(span.start, s),
                    Judged::ToHost(s) => {
                        out.why.insert(span.start, s);
                        out.to_host.insert(span.start);
                    }
                    Judged::Neither => {}
                }
                if *made_once {
                    self.uses_around(r.node_id(), *s, &mut around, &mut more);
                }
            }
            let mut seen = HashSet::from([*s]);
            around.retain(|n| seen.insert(*n));
            self.follow(around, seen, &mut more);
            for u in &more {
                goes.learn(&params.judge(u));
            }
            let Goes { left, given } = goes;
            if let (true, Some(s)) = (made_once, given.or(left)) {
                out.why.insert(code.start, s);
            }
            if let (true, Some(_)) = (made_once, given) {
                out.to_host.insert(code.start);
                continue;
            }
            if left.is_some() {
                f.todo.push(Todo::leaves(*code));
            }
            if into || (*made_once && left.is_none()) {
                f.todo.push(Todo::stays(*code));
            }
        }
    }

    fn spread(&self, mut f: Found, out: &mut Sharing) {
        let scoping = self.sem.scoping();
        while let Some(Todo { code: a, stays }) = f.todo.pop() {
            let seen = match stays {
                true => &mut out.shared,
                false => &mut out.left,
            };
            if !seen.insert(a.start) {
                continue;
            }
            for (span, s) in &f.refs {
                if !inside(a, *span) || inside(a, scoping.symbol_span(*s)) {
                    continue;
                }
                if let Some((code, _)) = f.local_fns.get(s) {
                    f.todo.push(Todo { code: *code, stays });
                    continue;
                }
                let flags = scoping.symbol_flags(*s);
                let declared = scoping.symbol_span(*s).start;
                let last = out.last.get(&declared);
                let changes = match f.hoisted.contains(&a.start) {
                    true if !flags.is_function_scoped_declaration() => !flags.is_const_variable(),
                    true => last.is_some(),
                    false => last.is_some_and(|last| *last >= a.start),
                };
                if flags.is_variable() && changes {
                    out.cells.insert(declared);
                    out.renewed.extend((!stays).then_some(declared));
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

    fn uses_of(&self, s: SymbolId) -> Vec<Use> {
        let mut out = vec![];
        self.follow(vec![s], HashSet::from([s]), &mut out);
        out
    }

    fn follow(&self, mut todo: Vec<SymbolId>, mut seen: HashSet<SymbolId>, out: &mut Vec<Use>) {
        while let Some(s) = todo.pop() {
            let mut next = vec![];
            for r in self.sem.scoping().get_resolved_references(s) {
                if !r.is_read() {
                    continue;
                }
                let span = self.sem.nodes().get_node(r.node_id()).kind().span();
                let (at, from) = self.climb(r.node_id(), span);
                match self.names_const(at, from) {
                    Some(alias) => next.push(alias),
                    None => out.push(self.use_at(at, from)),
                }
                self.uses_around(r.node_id(), s, &mut next, out);
            }
            todo.extend(next.into_iter().filter(|n| seen.insert(*n)));
        }
    }

    fn names_const(&self, at: NodeId, from: Span) -> Option<SymbolId> {
        let nodes = self.sem.nodes();
        let AstKind::VariableDeclarator(d) = nodes.parent_kind(at) else {
            return None;
        };
        let AstKind::VariableDeclaration(v) = nodes.parent_kind(nodes.parent_id(at)) else {
            return None;
        };
        let whole = d.init.as_ref().is_some_and(|i| i.span() == from);
        let name = d.id.get_binding_identifier();
        let name = name.filter(|_| whole && v.kind == VariableDeclarationKind::Const)?;
        name.symbol_id.get()
    }

    fn uses_around(&self, r: NodeId, s: SymbolId, named: &mut Vec<SymbolId>, out: &mut Vec<Use>) {
        let nodes = self.sem.nodes();
        let declared = self.sem.scoping().symbol_span(s);
        for id in nodes.ancestor_ids(r) {
            let kind = nodes.kind(id);
            if inside(kind.span(), declared) {
                break;
            }
            match kind {
                AstKind::ArrowFunctionExpression(a) => {
                    let (at, from) = self.climb(id, a.span);
                    match self.names_const(at, from) {
                        Some(name) => named.push(name),
                        None => out.push(self.use_at(at, from)),
                    }
                }
                AstKind::Function(f) => {
                    named.extend(f.id.as_ref().and_then(|b| b.symbol_id.get()));
                }
                _ => {}
            }
        }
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
            _ => self.use_inside(at, from).unwrap_or(Use::Leave(from)),
        }
    }

    fn use_inside(&self, at: NodeId, from: Span) -> Option<Use> {
        let nodes = self.sem.nodes();
        let parent = nodes.parent_node(at);
        let whole = match parent.kind() {
            AstKind::ObjectProperty(p) if p.value.span() == from => nodes.parent_node(parent.id()),
            AstKind::ConditionalExpression(c) if c.test.span() != from => parent,
            AstKind::ArrayExpression(_) | AstKind::LogicalExpression(_) => parent,
            _ => return None,
        };
        let (at, from) = self.climb(whole.id(), whole.kind().span());
        match self.use_at(at, from) {
            Use::Stay | Use::Leave(_) => None,
            Use::Host(s) => Some(Use::Host(s)),
            Use::Into(all, s) | Use::Inside(all, s) => Some(Use::Inside(all, s)),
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
            Expression::StaticMemberExpression(m) if self.in_namespace(&m.object) => {
                Use::Host(call)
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
                let Some(decl) = self.declaration(id) else {
                    return Use::Leave(call);
                };
                if let AstKind::Function(f) = self.sem.nodes().kind(decl)
                    && f.body.is_none()
                {
                    return Use::Host(call);
                }
                let f = self.fns.get(&decl);
                match f.and_then(|f| f.at(i).copied().flatten()) {
                    Some(p) => Use::Into(vec![p], call),
                    None => Use::Leave(call),
                }
            }
            _ => Use::Leave(call),
        }
    }

    fn declaration(&self, id: &IdentifierReference<'_>) -> Option<NodeId> {
        let scoping = self.sem.scoping();
        let symbol = scoping.get_reference(id.reference_id()).symbol_id()?;
        Some(scoping.symbol_declaration(symbol))
    }

    fn in_namespace(&self, e: &Expression<'_>) -> bool {
        let Expression::Identifier(id) = unparen(e) else {
            return false;
        };
        let declared = self.declaration(id).map(|d| self.sem.nodes().kind(d));
        matches!(declared, Some(AstKind::TSNamespaceDeclaration(_)))
    }

    fn method_use(&self, method: &str, i: usize, call: Span) -> Use {
        let (seen, of_host) = (self.methods.get(method), self.of_host.contains(method));
        let Some(all) = seen.filter(|_| !of_host) else {
            let only = seen.is_none() && of_host && !self.unseen.contains(method);
            return if only {
                Use::Host(call)
            } else {
                Use::Leave(call)
            };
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
        let decl = self.declaration(id)?;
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
