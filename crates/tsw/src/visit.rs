use crate::ir::{
    ArmTest, Back, Bit, Expr, Func, Held, Kind, Lam, LamBody, On, Part, Piece, Place, Shape, Src,
    Stmt, StmtKind, Wait,
};

pub(crate) trait Visit<'a>: Sized {
    fn stmt(&mut self, s: &'a Stmt) {
        walk_stmt(self, s);
    }

    fn expr(&mut self, x: &'a Expr) {
        walk_expr(self, x);
    }

    fn stmts(&mut self, ss: &'a [Stmt]) {
        for s in ss {
            self.stmt(s);
        }
    }

    fn exprs(&mut self, xs: impl IntoIterator<Item = &'a Expr>) {
        for x in xs {
            self.expr(x);
        }
    }

    fn lam(&mut self, l: &'a Lam) {
        match &l.body {
            LamBody::Value(x) => self.expr(x),
            LamBody::Block(ss) => self.stmts(ss),
        }
    }
}

struct See<F>(F);

impl<'a, F: FnMut(&'a Expr)> Visit<'a> for See<F> {
    fn expr(&mut self, x: &'a Expr) {
        self.0(x);
        walk_expr(self, x);
    }
}

struct Pass<F>(F);

impl<'a, F: FnMut(&'a Stmt)> Visit<'a> for Pass<F> {
    fn stmt(&mut self, s: &'a Stmt) {
        self.0(s);
        walk_stmt(self, s);
    }
}

pub(crate) fn each_stmt<'a>(f: &'a Func, see: impl FnMut(&'a Stmt)) {
    walk_func(&mut Pass(see), f);
}

pub(crate) fn each_expr<'a>(f: &'a Func, see: impl FnMut(&'a Expr)) {
    walk_func(&mut See(see), f);
}

pub(crate) fn each_part<'a>(x: &'a Expr, see: impl FnMut(&'a Expr)) {
    See(see).expr(x);
}

pub(crate) fn walk_func<'a>(v: &mut impl Visit<'a>, f: &'a Func) {
    if let Shape::Value { caps, .. } = &f.shape {
        for c in caps {
            if let Src::Value(x) = &c.src {
                v.expr(x);
            }
        }
    }
    for l in &f.lams {
        v.lam(l);
    }
    v.stmts(&f.body);
}

pub(crate) fn walk_stmt<'a>(v: &mut impl Visit<'a>, s: &'a Stmt) {
    match &s.kind {
        StmtKind::Let(_, x) | StmtKind::Expr(x) | StmtKind::Throw(x) | StmtKind::Close(_, x) => {
            v.expr(x)
        }
        StmtKind::Wait(_, w) => walk_wait(v, w),
        StmtKind::Set(p, x) | StmtKind::Bump(p, _, x) => {
            walk_place(v, p);
            v.expr(x);
        }
        StmtKind::If(x, a, b) => {
            v.expr(x);
            v.stmts(a);
            v.stmts(b);
        }
        StmtKind::Loop(l) => {
            if let Some(x) = &l.test {
                v.expr(x);
            }
            v.stmts(&l.step);
            v.stmts(&l.body);
        }
        StmtKind::Each(f) => {
            v.expr(&f.list);
            v.stmts(&f.body);
        }
        StmtKind::Switch(sw) => {
            if let On::Lit(x) = &sw.on {
                v.expr(x);
            }
            for a in &sw.arms {
                v.stmts(&a.before);
                if let ArmTest::When(x) = &a.test {
                    v.expr(x);
                }
                v.stmts(&a.body);
            }
            if let Some(ss) = &sw.rest {
                v.stmts(ss);
            }
        }
        StmtKind::Break | StmtKind::Continue | StmtKind::Leave(_) | StmtKind::Return(None) => {}
        StmtKind::Return(Some(x)) => v.expr(x),
        StmtKind::Block(ss) | StmtKind::Part(_, ss) => v.stmts(ss),
        StmtKind::Catch(c) => {
            v.stmts(&c.body);
            v.stmts(&c.handler);
        }
        StmtKind::Finally(f) => {
            v.stmts(&f.body);
            v.stmts(&f.last);
        }
    }
}

fn walk_wait<'a>(v: &mut impl Visit<'a>, w: &'a Wait) {
    match w {
        Wait::Call(_, xs) | Wait::Host(_, xs) => v.exprs(xs),
        Wait::Value(x, xs) => {
            v.expr(x);
            v.exprs(xs);
        }
        Wait::Yield(x) | Wait::Group(x) => v.expr(x),
        Wait::All(all) => {
            v.stmts(&all.begin);
            v.exprs([&all.group, &all.ended, &all.gives]);
        }
    }
}

fn walk_place<'a>(v: &mut impl Visit<'a>, p: &'a Place) {
    match p {
        Place::Local(_) => {}
        Place::Field(on, _) => v.expr(on),
        Place::Index(on, at) | Place::Keyed(on, at, _) => {
            v.expr(on);
            v.expr(at);
        }
    }
}

fn walk_back<'a>(v: &mut impl Visit<'a>, back: &'a Back) {
    match back {
        Back::Inline(l) => v.lam(l),
        Back::Named(_) => {}
        Back::Value(x) => v.expr(x),
    }
}

fn walk_parts<'a>(v: &mut impl Visit<'a>, parts: &'a [Part]) {
    for p in parts {
        match p {
            Part::Field(_, x) | Part::All(x) | Part::Some(x, _) | Part::Rest(x, _) => v.expr(x),
        }
    }
}

fn walk_after<'a>(v: &mut impl Visit<'a>, first: &'a [Stmt], x: &'a Expr) {
    v.stmts(first);
    v.expr(x);
}

pub(crate) fn walk_expr<'a>(v: &mut impl Visit<'a>, x: &'a Expr) {
    match &x.kind {
        Kind::Int(_)
        | Kind::Float(_)
        | Kind::Bool(_)
        | Kind::Str(_)
        | Kind::Dec(_)
        | Kind::Null
        | Kind::Lit(_)
        | Kind::Regex(_)
        | Kind::Local(_)
        | Kind::Closure(_)
        | Kind::Generator(..) => {}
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
        | Kind::ErrorText(a) => v.expr(a),
        Kind::Await(w) => walk_wait(v, w),
        Kind::After(ss, x) => walk_after(v, ss, x),
        Kind::Listed(l) => walk_after(v, &l.first, &l.read),
        Kind::Index(a, b) | Kind::Compare(_, a, b) => {
            v.expr(a);
            v.expr(b);
        }
        Kind::Chain(a, steps) => {
            v.expr(a);
            v.exprs(steps.iter().map(|s| &s.right));
        }
        Kind::Join(xs)
        | Kind::All(xs)
        | Kind::Any(xs)
        | Kind::Call(_, xs)
        | Kind::Begin(_, xs)
        | Kind::Host(_, xs)
        | Kind::Inline(_, xs)
        | Kind::Lib(_, xs) => v.exprs(xs),
        Kind::Pick(xs) => v.exprs(xs.iter()),
        Kind::OrElse(xs) => v.exprs(xs.iter()),
        Kind::CallValue(a, xs) => {
            v.expr(a);
            v.exprs(xs);
        }
        Kind::Short(s) => {
            for Held { value, kept, .. } in &s.parts {
                v.expr(value);
                v.expr(kept);
            }
            v.expr(&s.last);
        }
        Kind::Safe(s) => {
            v.expr(&s.on);
            v.expr(&s.rest);
        }
        Kind::Keyed(k) => {
            v.expr(&k.on);
            v.expr(&k.key);
            v.exprs(k.arms.iter().map(|(_, x)| x));
        }
        Kind::Object(parts) => walk_parts(v, parts),
        Kind::Array(pieces) => {
            for p in pieces {
                match p {
                    Piece::One(x) | Piece::Spread(x) => v.expr(x),
                }
            }
        }
        Kind::Template(bits) => {
            for b in bits {
                if let Bit::Value(x) = b {
                    v.expr(x);
                }
            }
        }
        Kind::Each(e) => {
            v.expr(&e.list);
            walk_back(v, &e.back);
            if let Some(x) = &e.start {
                v.expr(x);
            }
        }
        Kind::Walk(w) => {
            v.expr(&w.walk);
            v.expr(&w.step);
            v.exprs(&w.given);
            walk_back(v, &w.back);
        }
    }
}
