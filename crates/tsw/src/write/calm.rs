use crate::ir::{Back, Each, EachOp, Expr, Kind, Lib, Piece, Place, Stmt, StmtKind};
use crate::visit::{Visit, walk_expr, walk_stmt};

#[derive(Default)]
struct Look {
    changes: bool,
}

impl<'a> Visit<'a> for Look {
    fn stmt(&mut self, s: &'a Stmt) {
        self.changes |= matches!(
            &s.kind,
            StmtKind::Wait(..)
                | StmtKind::Set(Place::Index(..), _)
                | StmtKind::Bump(Place::Index(..), ..)
        );
        if !self.changes {
            walk_stmt(self, s);
        }
    }

    fn expr(&mut self, x: &'a Expr) {
        self.changes |= match &x.kind {
            Kind::Call(..)
            | Kind::Begin(..)
            | Kind::Host(..)
            | Kind::CallValue(..)
            | Kind::Inline(..)
            | Kind::Walk(..)
            | Kind::Lib(
                Lib::Push
                | Lib::Reverse
                | Lib::Drop
                | Lib::Put
                | Lib::Resize
                | Lib::Copy
                | Lib::Resume
                | Lib::Wake
                | Lib::Forget,
                _,
            ) => true,
            Kind::Each(e) => e.op == EachOp::Sort || !matches!(e.back, Back::Inline(_)),
            _ => false,
        };
        if !self.changes {
            walk_expr(self, x);
        }
    }
}

pub(crate) fn may_change_lists(x: &Expr) -> bool {
    let mut look = Look::default();
    look.expr(x);
    look.changes
}

pub(crate) fn back_may_change_lists(each: &Each) -> bool {
    let Back::Inline(lam) = &each.back else {
        return true;
    };
    let mut look = Look::default();
    look.lam(lam);
    look.changes
}

pub(crate) fn last_change(pieces: &[Piece]) -> usize {
    let changes = |p: &Piece| match p {
        Piece::One(x) | Piece::Spread(x) => may_change_lists(x),
    };
    pieces.iter().rposition(changes).unwrap_or(0)
}
