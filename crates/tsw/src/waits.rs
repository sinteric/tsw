use std::collections::HashSet;

use oxc_span::Span;

use crate::ir::{
    ArmTest, Bit, Expr, Func, Held, Kind, Local, LocalId, Loop, On, Part, Piece, Place, Safe,
    Short, Step, Stmt, StmtKind, Switch, Together, Wait,
};
use crate::types::Ty;
use crate::visit::{Visit, each_stmt, walk_expr};

#[derive(Default)]
struct Look {
    found: bool,
}

impl<'a> Visit<'a> for Look {
    fn expr(&mut self, x: &'a Expr) {
        self.found |= matches!(x.kind, Kind::Await(_));
        if !self.found {
            walk_expr(self, x);
        }
    }
}

pub(crate) fn waits(x: &Expr) -> bool {
    let mut look = Look::default();
    look.expr(x);
    look.found
}

pub(crate) fn as_statements(funcs: &mut [Option<Func>]) {
    for f in funcs.iter_mut().flatten().filter(|f| f.asy) {
        let mut set = HashSet::new();
        each_stmt(f, |s| {
            if let StmtKind::Set(Place::Local(id), _) | StmtKind::Bump(Place::Local(id), ..) =
                &s.kind
            {
                set.insert(*id);
            }
        });
        let cells = f.locals.iter().enumerate().filter(|(_, l)| l.cell);
        set.extend(cells.map(|(id, _)| id));
        let mut lift = Lift {
            locals: &mut f.locals,
            set,
        };
        f.body = lift.stmts(std::mem::take(&mut f.body));
    }
}

struct Lift<'f> {
    locals: &'f mut Vec<Local>,
    set: HashSet<LocalId>,
}

type Early = Vec<Stmt>;

impl Lift<'_> {
    fn stmts(&mut self, ss: Vec<Stmt>) -> Vec<Stmt> {
        let mut out = Vec::with_capacity(ss.len());
        for s in ss {
            self.stmt(s, &mut out);
        }
        out
    }

    fn stmt(&mut self, s: Stmt, out: &mut Vec<Stmt>) {
        let span = s.span;
        let mut early = vec![];
        let declares = matches!(s.kind, StmtKind::Let(..));
        let kind = self.kind(s.kind, &mut early);
        if early.is_empty() || declares {
            out.append(&mut early);
            out.extend(kind.map(|kind| Stmt { kind, span }));
            return;
        }
        early.extend(kind.map(|kind| Stmt { kind, span }));
        out.push(Stmt {
            kind: StmtKind::Block(early),
            span,
        });
    }

    fn kind(&mut self, kind: StmtKind, early: &mut Early) -> Option<StmtKind> {
        Some(match kind {
            StmtKind::Let(id, x) => match x.kind {
                Kind::Await(w) if !matches!(*w, Wait::All(_)) => {
                    StmtKind::Wait(Some(id), self.wait(*w, early))
                }
                _ => StmtKind::Let(id, self.lift(x, early)),
            },
            StmtKind::Expr(x) if waits(&x) => {
                let x = self.lift(x, early);
                if is_plain(&x) {
                    return None;
                }
                StmtKind::Expr(x)
            }
            StmtKind::Set(mut place, mut x) => {
                self.place(&mut place, &mut x, early);
                StmtKind::Set(place, x)
            }
            StmtKind::Bump(mut place, op, mut x) => {
                self.place(&mut place, &mut x, early);
                StmtKind::Bump(place, op, x)
            }
            StmtKind::If(test, then, or) => {
                let test = self.lift(test, early);
                StmtKind::If(test, self.stmts(then), self.stmts(or))
            }
            StmtKind::Loop(l) => StmtKind::Loop(Box::new(self.turns(*l))),
            StmtKind::Each(mut f) => {
                f.list = self.lift(f.list, early);
                f.body = self.stmts(f.body);
                StmtKind::Each(f)
            }
            StmtKind::Switch(sw) => StmtKind::Switch(Box::new(self.switch(*sw, early))),
            StmtKind::Return(Some(x)) => StmtKind::Return(Some(self.lift(x, early))),
            StmtKind::Throw(x) => StmtKind::Throw(self.lift(x, early)),
            StmtKind::Block(ss) => StmtKind::Block(self.stmts(ss)),
            StmtKind::Part(id, ss) => StmtKind::Part(id, self.stmts(ss)),
            StmtKind::Catch(mut c) => {
                c.body = self.stmts(c.body);
                c.handler = self.stmts(c.handler);
                StmtKind::Catch(c)
            }
            StmtKind::Finally(mut f) => {
                f.body = self.stmts(f.body);
                f.last = self.stmts(f.last);
                StmtKind::Finally(f)
            }
            other => other,
        })
    }

    fn place(&mut self, place: &mut Place, x: &mut Expr, early: &mut Early) {
        let parts = match place {
            Place::Local(_) => vec![x],
            Place::Field(on, _) => vec![on, x],
            Place::Index(on, at) | Place::Keyed(on, at, _) => vec![on, at, x],
        };
        self.in_order(parts, early);
    }

    fn turns(&mut self, l: Loop) -> Loop {
        let mut body = self.stmts(l.body);
        let mut step = self.stmts(l.step);
        let mut early = vec![];
        let mut test = l.test.map(|x| self.lift(x, &mut early));
        if l.after {
            step.append(&mut early);
        } else if let Some(x) = test.take_if(|_| !early.is_empty()) {
            let span = x.span;
            let stop = Stmt {
                kind: StmtKind::Break,
                span,
            };
            early.push(Stmt {
                kind: StmtKind::If(x, vec![], vec![stop]),
                span,
            });
            let first = Stmt {
                kind: StmtKind::Block(early),
                span,
            };
            body.insert(0, first);
        }
        Loop {
            test,
            step,
            body,
            ..l
        }
    }

    fn switch(&mut self, sw: Switch, early: &mut Early) -> Switch {
        let on = match sw.on {
            On::Lit(x) => On::Lit(self.lift(x, early)),
            On::Tests => On::Tests,
        };
        let mut arms = sw.arms;
        for a in &mut arms {
            if let ArmTest::When(x) = &mut a.test {
                *x = self.lift(taken(x), &mut a.before);
            }
            a.body = self.stmts(std::mem::take(&mut a.body));
        }
        let rest = sw.rest.map(|ss| self.stmts(ss));
        Switch { on, arms, rest }
    }

    fn wait(&mut self, mut w: Wait, early: &mut Early) -> Wait {
        let parts = match &mut w {
            Wait::Call(_, args) | Wait::Host(_, args) => args.iter_mut().collect(),
            Wait::Value(f, args) => std::iter::once(f).chain(args).collect(),
            Wait::Yield(x) | Wait::Group(x) => vec![x],
            Wait::All(_) => unreachable!("calls that run together are begun first"),
        };
        self.in_order(parts, early);
        w
    }

    fn together(&mut self, all: Together, span: Span, early: &mut Early) -> Expr {
        early.extend(self.stmts(all.begin));
        for kind in [
            StmtKind::Wait(None, Wait::Group(all.group)),
            StmtKind::Expr(all.ended),
        ] {
            early.push(Stmt { kind, span });
        }
        all.gives
    }

    fn in_order(&mut self, parts: Vec<&mut Expr>, early: &mut Early) {
        let Some(last) = parts.iter().rposition(|x| waits(x)) else {
            return;
        };
        for (k, x) in parts.into_iter().enumerate().take(last + 1) {
            let now = self.lift(taken(x), early);
            *x = if k < last { self.held(now, early) } else { now };
        }
    }

    fn local(&mut self, ty: Ty) -> LocalId {
        self.locals.push(Local { ty, cell: false });
        self.locals.len() - 1
    }

    fn stays(&self, x: &Expr) -> bool {
        match &x.kind {
            Kind::Local(id) => !self.set.contains(id),
            Kind::Int(_)
            | Kind::Float(_)
            | Kind::Bool(_)
            | Kind::Str(_)
            | Kind::Dec(_)
            | Kind::Lit(_)
            | Kind::Null => true,
            _ => false,
        }
    }

    fn held(&mut self, mut x: Expr, early: &mut Early) -> Expr {
        if let Kind::Listed(l) = &mut x.kind {
            early.append(&mut l.first);
            return x;
        }
        if self.stays(&x) {
            return x;
        }
        let (ty, span) = (x.ty.clone(), x.span);
        if ty.vals().is_empty() {
            let gone = ty == Ty::Never;
            early.push(Stmt {
                kind: StmtKind::Expr(x),
                span,
            });
            let none = Expr::new(Kind::Null, Ty::Void, span);
            return match gone {
                true => Expr::new(Kind::Narrow(Box::new(none), false), ty, span),
                false => Expr { ty, ..none },
            };
        }
        let id = self.start(ty.clone(), x, early);
        Expr::new(Kind::Local(id), ty, span)
    }

    fn start(&mut self, ty: Ty, x: Expr, early: &mut Early) -> LocalId {
        let span = x.span;
        let id = self.local(ty);
        early.push(Stmt {
            kind: StmtKind::Let(id, x),
            span,
        });
        id
    }

    fn empty(&mut self, ty: &Ty, span: Span, early: &mut Early) -> LocalId {
        self.start(ty.clone(), Expr::new(Kind::Null, ty.clone(), span), early)
    }

    fn lift(&mut self, x: Expr, early: &mut Early) -> Expr {
        if !waits(&x) {
            return x;
        }
        let (ty, span) = (x.ty, x.span);
        let made = |kind| Expr::new(kind, ty.clone(), span);
        let kind = match x.kind {
            Kind::Await(w) => {
                let w = match *w {
                    Wait::All(all) => return self.together(*all, span, early),
                    w => w,
                };
                let wait = self.wait(w, early);
                let id = (ty != Ty::Void).then(|| self.local(ty.clone()));
                early.push(Stmt {
                    kind: StmtKind::Wait(id, wait),
                    span,
                });
                id.map_or(Kind::Null, Kind::Local)
            }
            Kind::After(ss, x) => {
                for s in ss {
                    self.stmt(s, early);
                }
                return self.lift(*x, early);
            }
            Kind::Listed(mut l) => {
                for s in std::mem::take(&mut l.first) {
                    self.stmt(s, early);
                }
                Kind::Listed(l)
            }
            Kind::Chain(first, steps) => self.chain(*first, steps, &ty, early),
            Kind::All(parts) => self.tests(parts, true, span, early),
            Kind::Any(parts) => self.tests(parts, false, span, early),
            Kind::Pick(arms) => return self.pick(*arms, made(Kind::Null), early),
            Kind::OrElse(sides) => return self.or_else(*sides, made(Kind::Null), early),
            Kind::Safe(s) => return self.safe(*s, made(Kind::Null), early),
            Kind::Short(s) => return self.short(*s, made(Kind::Null), early),
            Kind::Object(parts) => {
                Kind::Object(self.pieces(parts, early, |p| made(Kind::Object(p))))
            }
            Kind::Array(parts) => Kind::Array(self.pieces(parts, early, |p| made(Kind::Array(p)))),
            mut kind => {
                let parts = parts_of(&mut kind);
                self.in_order(parts, early);
                kind
            }
        };
        Expr::new(kind, ty, span)
    }

    fn chain(&mut self, first: Expr, steps: Vec<Step>, ty: &Ty, early: &mut Early) -> Kind {
        let mut done = self.lift(first, early);
        let mut next: Vec<Step> = vec![];
        for mut s in steps {
            if waits(&s.right) {
                done = self.held(calculated(done, std::mem::take(&mut next), ty), early);
                s.right = self.lift(s.right, early);
            }
            next.push(s);
        }
        calculated(done, next, ty).kind
    }

    fn tests(&mut self, parts: Vec<Expr>, all: bool, span: Span, early: &mut Early) -> Kind {
        let whole = |mut parts: Vec<Expr>| match (parts.len(), all) {
            (1, _) => parts.remove(0),
            (_, true) => Expr::new(Kind::All(parts), Ty::Bool, span),
            (_, false) => Expr::new(Kind::Any(parts), Ty::Bool, span),
        };
        let mut id = None;
        let mut next: Vec<Expr> = vec![];
        for x in parts {
            if !waits(&x) {
                next.push(x);
                continue;
            }
            if next.is_empty() {
                next.push(self.lift(x, early));
                continue;
            }
            let so_far = whole(std::mem::take(&mut next));
            let id = match id {
                Some(id) => {
                    let kind = StmtKind::Set(Place::Local(id), so_far);
                    early.push(Stmt { kind, span });
                    id
                }
                None => *id.insert(self.start(Ty::Bool, so_far, early)),
            };
            let now = || Expr::new(Kind::Local(id), Ty::Bool, span);
            let more = self.into(id, x);
            early.push(Stmt {
                kind: match all {
                    true => StmtKind::If(now(), more, vec![]),
                    false => StmtKind::If(now(), vec![], more),
                },
                span,
            });
            next.push(now());
        }
        whole(next).kind
    }

    fn into(&mut self, id: LocalId, x: Expr) -> Vec<Stmt> {
        let mut out = vec![];
        let x = self.lift(x, &mut out);
        let span = x.span;
        if !x.ty.vals().is_empty() {
            let kind = StmtKind::Set(Place::Local(id), x);
            out.push(Stmt { kind, span });
        } else if !is_plain(&x) {
            out.push(Stmt {
                kind: StmtKind::Expr(x),
                span,
            });
        }
        out
    }

    fn pick(&mut self, [test, yes, no]: [Expr; 3], none: Expr, early: &mut Early) -> Expr {
        let test = self.lift(test, early);
        if !waits(&yes) && !waits(&no) {
            let kind = Kind::Pick(Box::new([test, yes, no]));
            return Expr { kind, ..none };
        }
        let id = self.empty(&none.ty, none.span, early);
        let kind = StmtKind::If(test, self.into(id, yes), self.into(id, no));
        early.push(Stmt {
            kind,
            span: none.span,
        });
        got(id, none)
    }

    fn or_else(&mut self, [left, right]: [Expr; 2], none: Expr, early: &mut Early) -> Expr {
        let left = self.lift(left, early);
        if !waits(&right) {
            let kind = Kind::OrElse(Box::new([left, right]));
            return Expr { kind, ..none };
        }
        let (ty, span) = (left.ty.clone(), none.span);
        let at = self.start(ty.clone(), left, early);
        let id = self.start(none.ty.clone(), there(at, &ty, &none.ty, span), early);
        let test = is_null(at, ty, true, span);
        let kind = StmtKind::If(test, self.into(id, right), vec![]);
        early.push(Stmt { kind, span });
        got(id, none)
    }

    fn safe(&mut self, s: Safe, none: Expr, early: &mut Early) -> Expr {
        let on = self.lift(s.on, early);
        if !waits(&s.rest) {
            let kind = Kind::Safe(Box::new(Safe { on, ..s }));
            return Expr { kind, ..none };
        }
        let (ty, span) = (on.ty.clone(), none.span);
        let at = self.start(ty.clone(), on, early);
        let id = self.empty(&none.ty, span, early);
        let own = self.locals[s.at].ty.clone();
        let mut then = vec![Stmt {
            kind: StmtKind::Let(s.at, there(at, &ty, &own, span)),
            span,
        }];
        then.extend(self.into(id, s.rest));
        early.push(Stmt {
            kind: StmtKind::If(is_null(at, ty, false, span), then, vec![]),
            span,
        });
        got(id, none)
    }

    fn short(&mut self, s: Short, none: Expr, early: &mut Early) -> Expr {
        let span = none.span;
        let stmt = |kind| Stmt { kind, span };
        let bool = |kind| Expr::new(kind, Ty::Bool, span);
        let id = self.empty(&none.ty, span, early);
        let on = self.start(Ty::Bool, bool(Kind::Bool(true)), early);
        for Held { value, at, kept } in s.parts {
            let ty = value.ty.clone();
            let mut then = vec![];
            let value = self.lift(value, &mut then);
            then.push(stmt(StmtKind::Let(at, value)));
            let now = Expr::new(Kind::Local(at), ty, span);
            let mut test = bool(Kind::Truthy(Box::new(now)));
            if s.and {
                test = bool(Kind::Not(Box::new(test)));
            }
            let mut keep = self.into(id, kept);
            keep.push(stmt(StmtKind::Set(
                Place::Local(on),
                bool(Kind::Bool(false)),
            )));
            then.push(stmt(StmtKind::If(test, keep, vec![])));
            early.push(stmt(StmtKind::If(bool(Kind::Local(on)), then, vec![])));
        }
        let last = self.into(id, s.last);
        early.push(stmt(StmtKind::If(bool(Kind::Local(on)), last, vec![])));
        got(id, none)
    }

    fn hold_all<P: Inside>(&mut self, parts: &mut [P], early: &mut Early) {
        for p in parts {
            let x = p.value();
            *x = self.held(taken(x), early);
        }
    }

    fn pieces<P: Inside>(
        &mut self,
        parts: Vec<P>,
        early: &mut Early,
        whole: impl Fn(Vec<P>) -> Expr,
    ) -> Vec<P> {
        let mut next: Vec<P> = vec![];
        let mut spread = false;
        let mut held = 0;
        for mut p in parts {
            if waits(p.value()) {
                if spread {
                    let so_far = whole(std::mem::take(&mut next));
                    next.push(P::all(self.held(so_far, early)));
                } else {
                    self.hold_all(&mut next[held..], early);
                    held = next.len();
                }
                let x = p.value();
                *x = self.lift(taken(x), early);
            }
            spread |= p.copies();
            next.push(p);
        }
        next
    }
}

trait Inside {
    fn value(&mut self) -> &mut Expr;
    fn copies(&self) -> bool;
    fn all(x: Expr) -> Self;
}

impl Inside for Part {
    fn value(&mut self) -> &mut Expr {
        match self {
            Part::Field(_, x) | Part::All(x) | Part::Some(x, _) | Part::Rest(x, _) => x,
        }
    }

    fn copies(&self) -> bool {
        !matches!(self, Part::Field(..))
    }

    fn all(x: Expr) -> Part {
        Part::All(x)
    }
}

impl Inside for Piece {
    fn value(&mut self) -> &mut Expr {
        match self {
            Piece::One(x) | Piece::Spread(x) => x,
        }
    }

    fn copies(&self) -> bool {
        matches!(self, Piece::Spread(_))
    }

    fn all(x: Expr) -> Piece {
        Piece::Spread(x)
    }
}

fn taken(x: &mut Expr) -> Expr {
    let none = Expr::new(Kind::Null, Ty::Void, x.span);
    std::mem::replace(x, none)
}

fn is_plain(x: &Expr) -> bool {
    matches!(x.kind, Kind::Local(_) | Kind::Null)
}

fn got(id: LocalId, none: Expr) -> Expr {
    if none.ty.vals().is_empty() {
        return none;
    }
    Expr {
        kind: Kind::Local(id),
        ..none
    }
}

fn calculated(first: Expr, steps: Vec<Step>, ty: &Ty) -> Expr {
    if steps.is_empty() {
        return first;
    }
    let span = first.span;
    Expr::new(Kind::Chain(Box::new(first), steps), ty.clone(), span)
}

fn is_null(at: LocalId, ty: Ty, equal: bool, span: Span) -> Expr {
    let now = Expr::new(Kind::Local(at), ty, span);
    Expr::new(Kind::IsNull(Box::new(now), equal), Ty::Bool, span)
}

fn there(at: LocalId, ty: &Ty, to: &Ty, span: Span) -> Expr {
    let now = Expr::new(Kind::Local(at), ty.clone(), span);
    let none = Expr::new(Kind::Null, to.clone(), span);
    Expr::new(Kind::OrElse(Box::new([now, none])), to.clone(), span)
}

fn parts_of(kind: &mut Kind) -> Vec<&mut Expr> {
    match kind {
        Kind::Fit(a)
        | Kind::Narrow(a, _)
        | Kind::Cast(a, _)
        | Kind::Field(a, _)
        | Kind::Not(a)
        | Kind::Neg(a)
        | Kind::Flip(a)
        | Kind::IsNull(a, _)
        | Kind::NotNull(a)
        | Kind::Sure(a)
        | Kind::Truthy(a)
        | Kind::ToNum(a)
        | Kind::IsA(a, _)
        | Kind::Is(a, _)
        | Kind::TypeOf(a)
        | Kind::ErrorText(a) => vec![a],
        Kind::Index(a, b) | Kind::Compare(_, a, b) => vec![a, b],
        Kind::Join(xs)
        | Kind::Call(_, xs)
        | Kind::Begin(_, xs)
        | Kind::Host(_, xs)
        | Kind::Inline(_, xs)
        | Kind::Lib(_, xs) => xs.iter_mut().collect(),
        Kind::CallValue(f, xs) => std::iter::once(&mut **f).chain(xs).collect(),
        Kind::Keyed(k) => vec![&mut k.on, &mut k.key],
        Kind::Template(bits) => {
            let values = bits.iter_mut().filter_map(|b| match b {
                Bit::Value(x) => Some(x),
                Bit::Text(_) => None,
            });
            values.collect()
        }
        Kind::Each(e) => {
            let back = e.back.value();
            std::iter::once(&mut e.list)
                .chain(back)
                .chain(&mut e.start)
                .collect()
        }
        Kind::Walk(w) => std::iter::once(&mut w.walk).chain(w.back.value()).collect(),
        _ => unreachable!("only an expression with parts holds an await"),
    }
}
