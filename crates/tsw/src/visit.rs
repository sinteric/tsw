use crate::ir::{
    ArmTest, Back, Bit, Expr, Func, Held, Kind, Lam, LamBody, On, Part, Piece, Place, Shape, Src,
    Stmt, StmtKind, Wait,
};

pub(crate) fn each_expr<'a>(f: &'a Func, see: &mut impl FnMut(&'a Expr)) {
    if let Shape::Value { caps, .. } = &f.shape {
        for c in caps {
            if let Src::Value(x) = &c.src {
                expr(x, see);
            }
        }
    }
    for l in &f.lams {
        lam(l, see);
    }
    stmts(&f.body, see);
}

fn lam<'a>(l: &'a Lam, see: &mut impl FnMut(&'a Expr)) {
    match &l.body {
        LamBody::Value(x) => expr(x, see),
        LamBody::Block(ss) => stmts(ss, see),
    }
}

fn stmts<'a>(ss: &'a [Stmt], see: &mut impl FnMut(&'a Expr)) {
    for s in ss {
        stmt(s, see);
    }
}

fn stmt<'a>(s: &'a Stmt, see: &mut impl FnMut(&'a Expr)) {
    match &s.kind {
        StmtKind::Let(_, x) | StmtKind::Expr(x) => expr(x, see),
        StmtKind::Wait(_, w) => match w {
            Wait::Call(_, xs) | Wait::Host(_, xs) => exprs(xs, see),
            Wait::Value(x, xs) => {
                expr(x, see);
                exprs(xs, see);
            }
        },
        StmtKind::Set(p, x) | StmtKind::Bump(p, _, x) => {
            place(p, see);
            expr(x, see);
        }
        StmtKind::If(x, a, b) => {
            expr(x, see);
            stmts(a, see);
            stmts(b, see);
        }
        StmtKind::Loop(l) => {
            if let Some(x) = &l.test {
                expr(x, see);
            }
            stmts(&l.step, see);
            stmts(&l.body, see);
        }
        StmtKind::Each(f) => {
            expr(&f.list, see);
            stmts(&f.body, see);
        }
        StmtKind::Switch(sw) => {
            if let On::Lit(x) = &sw.on {
                expr(x, see);
            }
            for a in &sw.arms {
                if let ArmTest::When(x) = &a.test {
                    expr(x, see);
                }
                stmts(&a.body, see);
            }
            if let Some(ss) = &sw.rest {
                stmts(ss, see);
            }
        }
        StmtKind::Break | StmtKind::Continue | StmtKind::Return(None) => {}
        StmtKind::Return(Some(x)) => expr(x, see),
        StmtKind::Block(ss) => stmts(ss, see),
    }
}

fn place<'a>(p: &'a Place, see: &mut impl FnMut(&'a Expr)) {
    match p {
        Place::Local(_) => {}
        Place::Field(on, _) => expr(on, see),
        Place::Index(on, at) => {
            expr(on, see);
            expr(at, see);
        }
    }
}

fn exprs<'a>(xs: impl IntoIterator<Item = &'a Expr>, see: &mut impl FnMut(&'a Expr)) {
    for x in xs {
        expr(x, see);
    }
}

pub(crate) fn each_part<'a>(x: &'a Expr, see: &mut impl FnMut(&'a Expr)) {
    expr(x, see);
}

fn expr<'a>(x: &'a Expr, see: &mut impl FnMut(&'a Expr)) {
    see(x);
    match &x.kind {
        Kind::Int(_)
        | Kind::Float(_)
        | Kind::Bool(_)
        | Kind::Str(_)
        | Kind::Dec(_)
        | Kind::Null
        | Kind::Lit(_)
        | Kind::Local(_)
        | Kind::Closure(_) => {}
        Kind::Fit(a)
        | Kind::Narrow(a, _)
        | Kind::Field(a, _)
        | Kind::Not(a)
        | Kind::Neg(a)
        | Kind::Flip(a)
        | Kind::IsNull(a, _)
        | Kind::NotNull(a)
        | Kind::Truthy(a)
        | Kind::ToNum(a) => expr(a, see),
        Kind::Index(a, b) | Kind::Compare(_, a, b) => {
            expr(a, see);
            expr(b, see);
        }
        Kind::Chain(a, steps) => {
            expr(a, see);
            exprs(steps.iter().map(|s| &s.right), see);
        }
        Kind::Join(xs)
        | Kind::All(xs)
        | Kind::Any(xs)
        | Kind::Call(_, xs)
        | Kind::Host(_, xs)
        | Kind::Inline(_, xs)
        | Kind::Lib(_, xs) => exprs(xs, see),
        Kind::Pick(xs) => exprs(xs.iter(), see),
        Kind::OrElse(xs) => exprs(xs.iter(), see),
        Kind::CallValue(a, xs) => {
            expr(a, see);
            exprs(xs, see);
        }
        Kind::Short(s) => {
            for Held { value, kept, .. } in &s.parts {
                expr(value, see);
                expr(kept, see);
            }
            expr(&s.last, see);
        }
        Kind::Safe(s) => {
            expr(&s.on, see);
            expr(&s.rest, see);
        }
        Kind::Object(parts) => {
            for p in parts {
                match p {
                    Part::Field(_, x) | Part::All(x) | Part::Some(x, _) => expr(x, see),
                }
            }
        }
        Kind::Array(pieces) => {
            for p in pieces {
                match p {
                    Piece::One(x) | Piece::Spread(x) => expr(x, see),
                }
            }
        }
        Kind::Template(bits) => {
            for b in bits {
                if let Bit::Value(x) = b {
                    expr(x, see);
                }
            }
        }
        Kind::Each(e) => {
            expr(&e.list, see);
            match &e.back {
                Back::Inline(l) => lam(l, see),
                Back::Named(_) => {}
                Back::Value(x) => expr(x, see),
            }
            if let Some(x) = &e.start {
                expr(x, see);
            }
        }
    }
}
