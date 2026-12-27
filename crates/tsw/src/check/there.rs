use oxc_span::Span;

use crate::ir::{Expr, Kind, Place, Stmt, StmtKind};
use crate::types::Ty;

use super::echoes::MAY_BE_NULL;
use super::flow::Fact;
use super::members::nothing;
use super::regex::MATCH;
use super::{C, Check, fail_fix};

impl Check<'_> {
    fn read_as_there(&self, span: Span) -> bool {
        let text = self.text(span);
        if self.assumed_there.contains(&span) {
            return true;
        }
        let inside = text.strip_prefix('(').and_then(|t| t.strip_suffix(')'));
        inside.is_some_and(|inside| {
            let start = span.start + 1 + (inside.len() - inside.trim_start().len()) as u32;
            self.read_as_there(Span::new(start, start + inside.trim().len() as u32))
        })
    }

    pub(crate) fn say_there(&self, span: Span) -> Option<(Span, String)> {
        let end = Span::empty(span.end);
        self.read_as_there(span).then(|| (end, "!".to_owned()))
    }

    pub(crate) fn always_there(&self, span: Span) -> String {
        let text = self.text(span);
        let element =
            text.ends_with(']') && !text.starts_with('[') && !text.contains(char::is_whitespace);
        if !element && !self.read_as_there(span) {
            return String::new();
        }
        format!(", or `{text}!` when it is always there, which stops the program if it is not")
    }

    pub(crate) fn fail_marked<T>(
        &self,
        (span, rule): (Span, &'static str),
        msg: &str,
        read: Span,
    ) -> C<T> {
        let msg = format!("{msg}{}", self.always_there(read));
        fail_fix(span, rule, msg, self.say_there(read))
    }

    pub(crate) fn null_operand<T>(&self, t: &Ty, span: Span) -> C<T> {
        if self.holds_unknown(t) {
            return self.one_part_first(t, span);
        }
        let msg = format!(
            "{} may be {}: {}, or use `??`",
            self.name(t),
            nothing(t),
            self.how_to_check(t, span)
        );
        self.fail_marked((span, MAY_BE_NULL), &msg, span)
    }

    pub(crate) fn past_the_end(&self, on: &Expr) -> bool {
        let of_match = match &on.kind {
            Kind::Field(x, _) => self.patterned(&x.ty) == Some(MATCH),
            _ => false,
        };
        of_match || Fact::element(&on.ty).ty.nil().is_none()
    }

    pub(crate) fn is_an_element(&self, x: &Expr) -> bool {
        if !matches!(x.ty, Ty::Null(..)) {
            return false;
        }
        match &x.kind {
            Kind::Index(on, _) => self.past_the_end(on),
            Kind::After(first, given) => self.given_an_element(first, given),
            _ => self.read_as_there(x.span),
        }
    }

    fn given_an_element(&self, first: &[Stmt], given: &Expr) -> bool {
        let Kind::Local(id) = given.kind else {
            return false;
        };
        first.iter().any(|s| match &s.kind {
            StmtKind::Let(l, x) | StmtKind::Set(Place::Local(l), x) => {
                *l == id && self.is_an_element(x)
            }
            _ => false,
        })
    }
}
