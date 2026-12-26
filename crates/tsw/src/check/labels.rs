use oxc_ast::ast::{
    BreakStatement, ContinueStatement, LabelIdentifier, LabeledStatement, Statement,
};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

use crate::ir::{PartId, Stmt, StmtKind};

use super::tries::leaves_finally;
use super::{Body, C, Check, LoopFlow, fail, fail_fix};

struct Uses<'s> {
    label: &'s str,
    found: bool,
}

impl<'a> Visit<'a> for Uses<'_> {
    fn visit_break_statement(&mut self, b: &BreakStatement<'a>) {
        self.found |= b.label.as_ref().is_some_and(|l| l.name == self.label);
    }

    fn visit_continue_statement(&mut self, c: &ContinueStatement<'a>) {
        self.found |= c.label.as_ref().is_some_and(|l| l.name == self.label);
    }
}

impl<'s> Check<'s> {
    pub(crate) fn labelled_stmt(&mut self, l: &'s LabeledStatement<'s>) -> C<StmtKind> {
        let label = l.label.name.as_str();
        let mut uses = Uses {
            label,
            found: false,
        };
        uses.visit_statement(&l.body);
        if !uses.found {
            return fail_fix(
                l.label.span,
                "label-is-used",
                format!(
                    "no `break` or `continue` names the label `{label}`: drop it, or write `({{ {label}: ... }})` if this is an object"
                ),
                Some((Span::new(l.span.start, l.body.span().start), String::new())),
            );
        }
        let mut whole = &l.body;
        while let Statement::LabeledStatement(inner) = whole {
            whole = &inner.body;
        }
        let at = whole.span().start;
        self.f().labels.push((label, at));
        let own = matches!(
            whole,
            Statement::WhileStatement(_)
                | Statement::DoWhileStatement(_)
                | Statement::ForStatement(_)
                | Statement::ForOfStatement(_)
                | Statement::SwitchStatement(_)
        );
        let nested = matches!(l.body, Statement::LabeledStatement(_));
        if !own && !nested {
            self.f().loops.push(LoopFlow::new(Body::Block, at));
        }
        let body = self.stmts(std::slice::from_ref(&l.body));
        if !own && !nested {
            let left = self.f().loops.pop().expect("the block pushed above");
            self.join_flow(left.breaks);
        }
        self.f().labels.pop();
        let part = PartId::Whole(at);
        if !nested && self.f().left.remove(&part) {
            return Ok(StmtKind::Part(part, body));
        }
        Ok(StmtKind::Block(body))
    }

    pub(crate) fn round(&mut self, s: &'s Statement<'s>) -> Vec<Stmt> {
        let body = self.block(s);
        let own = self.fr().loops.last().expect("a loop is being checked");
        let part = PartId::Round(own.at);
        if self.f().left.remove(&part) {
            let kind = StmtKind::Part(part, body);
            return vec![Stmt {
                kind,
                span: s.span(),
            }];
        }
        body
    }

    pub(crate) fn leave_loop(
        &mut self,
        out: bool,
        label: Option<&'s LabelIdentifier<'s>>,
        span: Span,
    ) -> C<StmtKind> {
        let named = label.and_then(|l| {
            let mut all = self.fr().labels.iter().rev();
            all.find(|(name, _)| *name == l.name).map(|(_, at)| *at)
        });
        let ends = |l: &LoopFlow| match (named, l.body) {
            (Some(at), _) => l.at == at,
            (None, Body::Loop) => true,
            (None, Body::Switch) => out,
            (None, Body::Block) => false,
        };
        let Some(at) = self.fr().loops.iter().rposition(ends) else {
            return fail(span, "known-statement", "break/continue outside a loop");
        };
        if self.finally_at().is_some_and(|k| at < k) {
            self.stop_here();
            return leaves_finally(span);
        }
        let flow = self.take_flow();
        let own = &mut self.f().loops[at];
        let slot = if out {
            &mut own.breaks
        } else {
            &mut own.continues
        };
        let before = std::mem::take(slot);
        let joined = self.join(before, flow);
        let own = &mut self.f().loops[at];
        if out {
            own.breaks = joined;
        } else {
            own.continues = joined;
        }
        let Some(at) = named else {
            return Ok(if out {
                StmtKind::Break
            } else {
                StmtKind::Continue
            });
        };
        let part = if out {
            PartId::Whole(at)
        } else {
            PartId::Round(at)
        };
        self.f().left.insert(part);
        Ok(StmtKind::Leave(part))
    }
}
