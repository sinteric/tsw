use oxc_ast::ast::{
    BinaryOperator, CallExpression, Expression, LogicalOperator, Statement, SwitchStatement,
    UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use crate::{R, err};

pub(crate) fn unparen<'a, 'b>(e: &'b Expression<'a>) -> &'b Expression<'a> {
    match e {
        Expression::ParenthesizedExpression(p) => unparen(&p.expression),
        _ => e,
    }
}

fn radix(raw: &str) -> Option<(u32, &str)> {
    let digits = raw.get(2..)?;
    match raw.get(..2)? {
        "0x" | "0X" => Some((16, digits)),
        "0o" | "0O" => Some((8, digits)),
        "0b" | "0B" => Some((2, digits)),
        _ => None,
    }
}

pub(crate) fn float_text(raw: &str) -> bool {
    radix(raw).is_none() && raw.contains(['.', 'e', 'E'])
}

pub(crate) fn int_text(raw: &str) -> Option<u64> {
    let raw = raw.replace('_', "");
    match radix(&raw) {
        Some((r, digits)) => u64::from_str_radix(digits, r).ok(),
        None if float_text(&raw) => None,
        None => raw.parse().ok(),
    }
}

pub(crate) fn float_lit(src: &str, e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(n) => src
            .get(n.span.start as usize..n.span.end as usize)
            .is_some_and(float_text),
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && float_lit(src, &u.argument)
        }
        _ => false,
    }
}

pub(crate) fn flexible(src: &str, e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_) => !float_lit(src, e),
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && flexible(src, &u.argument)
        }
        Expression::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::Addition
                    | BinaryOperator::Subtraction
                    | BinaryOperator::Multiplication
            ) && flexible(src, &b.left)
                && flexible(src, &b.right)
        }
        Expression::ConditionalExpression(c) => {
            flexible(src, &c.consequent) && flexible(src, &c.alternate)
        }
        _ => false,
    }
}

pub(crate) fn ident_of<'a>(e: &Expression<'a>) -> Option<&'a str> {
    match unparen(e) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

pub(crate) fn null_test<'a>(e: &Expression<'a>, want_eq: bool) -> Option<&'a str> {
    if let Expression::BinaryExpression(b) = unparen(e) {
        let op_ok = if want_eq {
            b.operator == BinaryOperator::StrictEquality
        } else {
            b.operator == BinaryOperator::StrictInequality
        };
        if op_ok && matches!(unparen(&b.right), Expression::NullLiteral(_)) {
            return ident_of(&b.left);
        }
        if op_ok && matches!(unparen(&b.left), Expression::NullLiteral(_)) {
            return ident_of(&b.right);
        }
    }
    None
}

pub(crate) fn and_nonnull<'a>(e: &Expression<'a>, out: &mut Vec<&'a str>) {
    match unparen(e) {
        Expression::LogicalExpression(l) if l.operator == LogicalOperator::And => {
            and_nonnull(&l.left, out);
            and_nonnull(&l.right, out);
        }
        e => {
            if let Some(n) = null_test(e, false) {
                out.push(n)
            }
        }
    }
}

pub(crate) fn or_isnull<'a>(e: &Expression<'a>, out: &mut Vec<&'a str>) -> bool {
    match unparen(e) {
        Expression::LogicalExpression(l) if l.operator == LogicalOperator::Or => {
            or_isnull(&l.left, out) && or_isnull(&l.right, out)
        }
        e => match null_test(e, true) {
            Some(n) => {
                out.push(n);
                true
            }
            None => false,
        },
    }
}

pub(crate) fn jumps_out(s: &Statement) -> bool {
    match s {
        Statement::ReturnStatement(_)
        | Statement::BreakStatement(_)
        | Statement::ContinueStatement(_) => true,
        Statement::BlockStatement(b) => b.body.last().is_some_and(jumps_out),
        Statement::IfStatement(i) => {
            jumps_out(&i.consequent) && i.alternate.as_ref().is_some_and(jumps_out)
        }
        _ => false,
    }
}

pub(crate) fn always_returns(s: &Statement) -> bool {
    match s {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(b) => b.body.iter().any(always_returns),
        Statement::IfStatement(i) => {
            always_returns(&i.consequent) && i.alternate.as_ref().is_some_and(always_returns)
        }
        Statement::SwitchStatement(sw) => {
            !sw.cases.is_empty()
                && sw.cases.iter().all(|c| {
                    c.consequent.is_empty() || c.consequent.last().is_some_and(always_returns)
                })
        }
        _ => false,
    }
}

pub(crate) fn builtin(n: &str) -> bool {
    matches!(
        n,
        "toF64"
            | "toI64"
            | "idiv"
            | "drop"
            | "assert"
            | "decimal"
            | "parseDecimal"
            | "toDecimal"
            | "places"
            | "parseInt"
            | "parseFloat"
            | "Number"
    )
}

pub(crate) fn is_await_stmt(s: &Statement) -> bool {
    match s {
        Statement::VariableDeclaration(v) => v
            .declarations
            .iter()
            .any(|d| matches!(d.init, Some(Expression::AwaitExpression(_)))),
        Statement::ExpressionStatement(e) => match unparen(&e.expression) {
            Expression::AwaitExpression(_) => true,
            Expression::AssignmentExpression(a) => {
                matches!(a.right, Expression::AwaitExpression(_))
            }
            _ => false,
        },
        Statement::ReturnStatement(r) => matches!(r.argument, Some(Expression::AwaitExpression(_))),
        _ => false,
    }
}

pub(crate) fn count_awaits(s: &Statement) -> i64 {
    match s {
        Statement::VariableDeclaration(v) => v
            .declarations
            .iter()
            .filter(|d| matches!(d.init, Some(Expression::AwaitExpression(_))))
            .count() as i64,
        Statement::ExpressionStatement(_) | Statement::ReturnStatement(_) => {
            is_await_stmt(s) as i64
        }
        Statement::BlockStatement(b) => b.body.iter().map(count_awaits).sum(),
        Statement::IfStatement(i) => {
            count_awaits(&i.consequent) + i.alternate.as_ref().map_or(0, count_awaits)
        }
        Statement::WhileStatement(w) => count_awaits(&w.body),
        Statement::ForStatement(f) => count_awaits(&f.body),
        Statement::ForOfStatement(f) => count_awaits(&f.body),
        Statement::SwitchStatement(sw) => count_awaits_switch(sw),
        Statement::LabeledStatement(l) => count_awaits(&l.body),
        _ => 0,
    }
}

#[derive(Default)]
pub(crate) struct Waits {
    pub(crate) awaits: Vec<Span>,
    pub(crate) loops: Vec<Span>,
}

impl Waits {
    pub(crate) fn of(stmts: &[Statement]) -> Waits {
        let mut w = Waits::default();
        for s in stmts {
            w.add(s);
        }
        w
    }

    pub(crate) fn follows(&self, at: Span) -> Option<Span> {
        self.awaits
            .iter()
            .chain(&self.loops)
            .find(|a| a.end > at.start)
            .copied()
    }

    fn add(&mut self, s: &Statement) {
        match s {
            Statement::BlockStatement(b) => b.body.iter().for_each(|s| self.add(s)),
            Statement::IfStatement(i) => {
                self.add(&i.consequent);
                if let Some(a) = &i.alternate {
                    self.add(a);
                }
            }
            Statement::WhileStatement(l) => self.add_loop(s, &l.body),
            Statement::ForStatement(l) => self.add_loop(s, &l.body),
            Statement::ForOfStatement(l) => self.add_loop(s, &l.body),
            Statement::SwitchStatement(sw) => sw
                .cases
                .iter()
                .flat_map(|c| c.consequent.iter())
                .for_each(|s| self.add(s)),
            Statement::LabeledStatement(l) => self.add(&l.body),
            _ => {
                if is_await_stmt(s) {
                    self.awaits.push(s.span());
                }
            }
        }
    }

    fn add_loop(&mut self, s: &Statement, body: &Statement) {
        let before = self.awaits.len();
        self.add(body);
        if self.awaits.len() > before {
            self.loops.push(s.span());
        }
    }
}

pub(crate) fn count_awaits_switch(sw: &SwitchStatement) -> i64 {
    sw.cases
        .iter()
        .flat_map(|c| c.consequent.iter())
        .map(count_awaits)
        .sum()
}

pub(crate) fn kind_test<'a>(e: &Expression<'a>) -> Option<(&'a str, String, bool)> {
    let Expression::BinaryExpression(b) = unparen(e) else {
        return None;
    };
    let eq = match b.operator {
        BinaryOperator::StrictEquality => true,
        BinaryOperator::StrictInequality => false,
        _ => return None,
    };
    let (m, s) = match (unparen(&b.left), unparen(&b.right)) {
        (Expression::StaticMemberExpression(m), Expression::StringLiteral(s))
        | (Expression::StringLiteral(s), Expression::StaticMemberExpression(m)) => (m, s),
        _ => return None,
    };
    if m.property.name.as_str() != "kind" {
        return None;
    }
    let n = ident_of(&m.object)?;
    Some((n, s.value.as_str().unwrap_or("").to_owned(), eq))
}

pub(crate) fn plain_args<'s>(c: &'s CallExpression<'s>) -> R<Vec<&'s Expression<'s>>> {
    let mut args = vec![];
    for a in &c.arguments {
        match a.as_expression() {
            Some(e) => args.push(e),
            None => return err(c.span, "spread is not supported"),
        }
    }
    Ok(args)
}
