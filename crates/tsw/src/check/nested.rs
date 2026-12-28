use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use oxc_ast::ast::{
    BindingIdentifier, Expression, Function, Statement, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, LocalId, Place, Shape, Stmt, StmtKind};
use crate::syntax::unparen;
use crate::types::{FnSig, Ty};
use crate::typetab::Types;

use super::infer::Code;
use super::stmt::NewVar;
use super::{C, Check, Fail, Name, fail};

#[derive(Clone, Copy)]
enum Made<'s> {
    Function(&'s Function<'s>),
    Arrow(&'s VariableDeclarator<'s>),
}

#[derive(Clone, Copy)]
struct Member<'s> {
    id: &'s BindingIdentifier<'s>,
    code: Code<'s>,
    made: Made<'s>,
    own: usize,
}

struct Ready {
    local: LocalId,
    ty: Ty,
    typed: Option<usize>,
}

#[derive(Default)]
pub(crate) struct Order<'s> {
    at: HashMap<usize, Vec<Vec<Member<'s>>>>,
}

struct Placing<'s, 'a> {
    ends: Vec<(u32, u32)>,
    needs: &'a HashMap<u32, Vec<u32>>,
    uses: &'a HashMap<u32, Vec<u32>>,
    hoisted: HashMap<usize, u32>,
    ready: HashMap<u32, usize>,
    order: Order<'s>,
}

impl<'s> Placing<'s, '_> {
    fn statement(&self, at: u32) -> Option<usize> {
        let i = self.ends.partition_point(|(_, to)| *to <= at);
        (i < self.ends.len() && self.ends[i].0 <= at).then_some(i)
    }

    fn first_use(&self, group: &[Member<'s>]) -> usize {
        let mut seen: HashSet<u32> = group.iter().map(|m| m.id.span.start).collect();
        let mut todo: Vec<u32> = seen.iter().copied().collect();
        let mut first = None;
        while let Some(name) = todo.pop() {
            for at in self.uses.get(&name).into_iter().flatten() {
                let Some(i) = self.statement(*at) else {
                    continue;
                };
                match self.hoisted.get(&i) {
                    Some(user) if seen.insert(*user) => todo.push(*user),
                    Some(_) => {}
                    None => first = Some(first.map_or(i, |f: usize| f.min(i))),
                }
            }
        }
        let own = group.iter().map(|m| m.own).min();
        first.or(own).unwrap_or(0)
    }

    fn after_needs(&self, group: &[Member<'s>]) -> usize {
        let names = group.iter().map(|m| m.id.span.start);
        let needs = names.flat_map(|n| self.needs.get(&n).into_iter().flatten());
        let outside = needs.filter(|n| group.iter().all(|m| m.id.span.start != **n));
        let ready = outside.map(|n| match self.ready.get(n) {
            Some(at) => *at,
            None => self.statement(*n).map_or(0, |i| i + 1),
        });
        ready.max().unwrap_or(0)
    }

    fn place(&mut self, group: Vec<Member<'s>>) {
        let needs = self.after_needs(&group);
        let arrows = group.iter().filter(|m| m.is_arrow());
        let at = match arrows.map(|m| m.own + 1).max() {
            Some(own) => own.max(needs),
            None => self.first_use(&group).max(needs),
        };
        self.ready
            .extend(group.iter().map(|m| (m.id.span.start, at)));
        let stays = matches!(&group[..], [m] if m.is_arrow() && needs <= m.own);
        if !stays {
            self.order.at.entry(at).or_default().push(group);
        }
    }
}

impl<'s> Member<'s> {
    fn is_arrow(&self) -> bool {
        matches!(self.made, Made::Arrow(_))
    }

    fn all(ss: &'s [Statement<'s>]) -> Vec<Member<'s>> {
        let mut out = vec![];
        for (own, s) in ss.iter().enumerate() {
            match s {
                Statement::FunctionDeclaration(f) => out.extend(f.id.as_ref().map(|id| Member {
                    id,
                    code: Code::Fn(f),
                    made: Made::Function(f),
                    own,
                })),
                Statement::VariableDeclaration(v) if v.kind == VariableDeclarationKind::Const => {
                    out.extend(v.declarations.iter().filter_map(|d| Member::arrow(d, own)));
                }
                _ => {}
            }
        }
        out
    }

    fn arrow(d: &'s VariableDeclarator<'s>, own: usize) -> Option<Member<'s>> {
        let Expression::ArrowFunctionExpression(f) = unparen(d.init.as_ref()?) else {
            return None;
        };
        Some(Member {
            id: d.id.get_binding_identifier()?,
            code: Code::Arrow(f, None),
            made: Made::Arrow(d),
            own,
        })
    }
}

impl<'s> Check<'s> {
    pub(crate) fn local_order(&mut self, ss: &'s [Statement<'s>]) -> Order<'s> {
        let sharing = self.sharing;
        let mut members = Member::all(ss);
        if members.is_empty() {
            return Order::default();
        }
        let hoisted = members.iter().filter(|m| !m.is_arrow());
        let mut placing = Placing {
            hoisted: hoisted.map(|m| (m.own, m.id.span.start)).collect(),
            ends: ss.iter().map(|s| (s.span().start, s.span().end)).collect(),
            needs: &sharing.needs,
            uses: &sharing.uses,
            ready: HashMap::new(),
            order: Order::default(),
        };
        let turn = |m: &Member<'s>| sharing.circles.turn.get(&m.id.span.start).copied();
        members.sort_by_key(turn);
        for group in members.chunk_by(|a, b| turn(a) == turn(b)) {
            placing.place(group.to_vec());
        }
        let moved = placing.order.at.values().flatten().flatten();
        let moved = moved.filter(|m| m.is_arrow());
        self.moved.extend(moved.map(|m| m.id.span.start));
        placing.order
    }

    pub(crate) fn define_locals(&mut self, order: &mut Order<'s>, at: usize, out: &mut Vec<Stmt>) {
        for group in order.at.remove(&at).into_iter().flatten() {
            if group.iter().any(Member::is_arrow) && self.never_runs() {
                continue;
            }
            let r = match &group[..] {
                [m] => match m.made {
                    Made::Function(f) => self.define_hoisted(m.id, f, out),
                    Made::Arrow(d) => self.one_var(d, m.id, false, out),
                },
                group => self.define_circle(group, out),
            };
            self.told(r);
            for m in &group {
                self.no_name(m.id);
            }
        }
    }

    fn define_hoisted(
        &mut self,
        id: &'s BindingIdentifier<'s>,
        f: &'s Function<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        has_body(f)?;
        self.as_hoisted(|s| s.define_local(id, Code::Fn(f), None, out))
    }

    fn as_hoisted<T>(&mut self, make: impl FnOnce(&mut Self) -> T) -> T {
        let anywhere = self.flow_if_reached().only_values();
        let flow = std::mem::replace(&mut self.f().flow, anywhere);
        let made = make(self);
        self.f().flow = flow;
        made
    }

    fn define_circle(&mut self, group: &[Member<'s>], out: &mut Vec<Stmt>) -> C<()> {
        for m in group {
            self.f().names.insert(m.symbol(), Name::Bad);
        }
        let mut ready = vec![];
        for m in group {
            let sig = self.circle_type(m);
            ready.extend(self.told(sig));
        }
        if ready.len() < group.len() {
            return Err(Fail::Told);
        }
        let mut places = vec![];
        for (m, (ty, typed)) in group.iter().zip(ready) {
            let new = NewVar::constant();
            let none = Expr::new(Kind::Null, ty.clone(), m.id.span);
            let local = self.let_value(none, &ty, m.id, &new, m.id.span, out);
            self.f().locals[local].cell = true;
            self.pending(m, true);
            places.push(Ready { local, ty, typed });
        }
        for (m, to) in group.iter().zip(&places) {
            match m.made {
                Made::Function(_) => self.as_hoisted(|s| s.note_member(m, to)),
                Made::Arrow(_) => self.note_member(m, to),
            }
        }
        let from = self.done.len();
        for (m, to) in group.iter().zip(&places) {
            let made = match m.made {
                Made::Function(_) => self.as_hoisted(|s| s.circle_value(m, to)),
                Made::Arrow(_) => self.circle_value(m, to),
            };
            if let Some(x) = self.told(made) {
                out.push(Stmt {
                    kind: StmtKind::Set(Place::Local(to.local), x),
                    span: m.id.span,
                });
            }
        }
        for m in group {
            self.pending(m, false);
        }
        self.all_change(group, from);
        Ok(())
    }

    fn note_member(&mut self, m: &Member<'s>, to: &Ready) {
        let Ty::Fn(k) = to.ty else {
            unreachable!("a function has a function type")
        };
        let sig = FnSig::clone(&self.t.fns[k]);
        let ret = Some(sig.ret.clone());
        let lift = self.named_lift(m.code, Some(m.id), sig, ret);
        self.note_held(m.symbol(), lift);
    }

    fn pending(&mut self, m: &Member<'s>, now: bool) {
        if let Some(Name::Var(v)) = self.f().names.get_mut(&m.symbol()) {
            v.pending = now;
        }
    }

    fn all_change(&mut self, group: &[Member<'s>], from: usize) {
        let codes: HashSet<Span> = group.iter().map(|m| m.code.span()).collect();
        let made = self.done[from..].iter_mut().flatten();
        let mut marks: Vec<&mut bool> = made
            .filter(|f| codes.contains(&f.span))
            .filter_map(|f| match &mut f.shape {
                Shape::Value { changes, .. } => Some(changes),
                _ => None,
            })
            .collect();
        if marks.iter().any(|m| **m) {
            for m in &mut marks {
                **m = true;
            }
        }
    }

    fn circle_value(&mut self, m: &Member<'s>, to: &Ready) -> C<Expr> {
        let x = match to.typed {
            Some(k) => self.value_of(m.code, k, Some(m.id))?,
            None => self.untyped_value(m.code, Some(m.id))?,
        };
        Ok(self.convert(x, &to.ty))
    }

    fn circle_type(&mut self, m: &Member<'s>) -> C<(Ty, Option<usize>)> {
        if m.code.generics().is_some() {
            return fail(
                m.id.span,
                "no-recursive-local",
                format!(
                    "`{}` is generic, and it and other functions beside it call each other: make them top-level functions",
                    m.id.name
                ),
            );
        }
        let typed = match m.made {
            Made::Function(f) => {
                has_body(f)?;
                None
            }
            Made::Arrow(d) => self.written_place(d)?,
        };
        if let Some(k) = typed {
            self.async_fits(m.code, k)?;
            let want = Rc::clone(&self.t.fns[k]);
            self.arrow_form(m.code, Some(&want))?;
            let want = self.any_count_of(m.code, &want)?;
            self.arrow_fits(m.code, &want, Types::read_as)?;
            return Ok((Ty::Fn(k), typed));
        }
        m.code.plain()?;
        if m.code.ret().is_none() && !m.code.gives_nothing() {
            return Self::needs_result(&m.id.name, m.id.span);
        }
        let sig = self.untyped_sig(m.code, Some(m.id))?;
        Ok((Ty::Fn(self.t.fn_index(sig)), None))
    }
}

impl<'s> Member<'s> {
    fn symbol(&self) -> oxc_semantic::SymbolId {
        self.id.symbol_id.get().expect("a binding has a symbol")
    }
}

fn has_body(f: &Function<'_>) -> C<()> {
    match f.body {
        Some(_) => Ok(()),
        None => fail(f.span, "valid-syntax", "a function needs a body"),
    }
}
