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
        "toI8"
            | "toI16"
            | "toI32"
            | "toI64"
            | "toU8"
            | "toU16"
            | "toU32"
            | "toU64"
            | "toF32"
            | "toF64"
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

enum WaitKind {
    Stmt,
    Await,
    Seq(Vec<WaitNode>),
    Branch(Vec<WaitNode>),
    Loop(Box<WaitNode>),
}

struct WaitNode {
    span: Span,
    returns: bool,
    kind: WaitKind,
}

enum Follow {
    Wait(Span),
    Returns,
    FallsThrough,
}

pub(crate) struct Waits {
    root: WaitNode,
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn span_of(nodes: &[WaitNode]) -> Span {
    match (nodes.first(), nodes.last()) {
        (Some(a), Some(b)) => Span::new(a.span.start, b.span.end),
        _ => Span::new(0, 0),
    }
}

impl WaitNode {
    fn from_stmts(stmts: &[Statement], span: Option<Span>) -> WaitNode {
        let items: Vec<WaitNode> = stmts.iter().map(WaitNode::from_stmt).collect();
        let returns = items.iter().any(|n| n.returns);
        let span = span.unwrap_or_else(|| span_of(&items));
        WaitNode {
            span,
            returns,
            kind: WaitKind::Seq(items),
        }
    }

    fn from_stmt(s: &Statement) -> WaitNode {
        let span = s.span();
        let returns = always_returns(s);
        let kind = match s {
            Statement::BlockStatement(b) => {
                return WaitNode::from_stmts(&b.body, Some(span));
            }
            Statement::IfStatement(i) => {
                let mut arms = vec![WaitNode::from_stmt(&i.consequent)];
                if let Some(a) = &i.alternate {
                    arms.push(WaitNode::from_stmt(a));
                }
                WaitKind::Branch(arms)
            }
            Statement::WhileStatement(l) => WaitKind::Loop(Box::new(WaitNode::from_stmt(&l.body))),
            Statement::ForStatement(l) => WaitKind::Loop(Box::new(WaitNode::from_stmt(&l.body))),
            Statement::ForOfStatement(l) => WaitKind::Loop(Box::new(WaitNode::from_stmt(&l.body))),
            Statement::SwitchStatement(sw) => {
                let arms = sw
                    .cases
                    .iter()
                    .map(|c| WaitNode::from_stmts(&c.consequent, Some(c.span)))
                    .collect();
                WaitKind::Branch(arms)
            }
            Statement::LabeledStatement(l) => return WaitNode::from_stmt(&l.body),
            _ if is_await_stmt(s) => WaitKind::Await,
            _ => WaitKind::Stmt,
        };
        WaitNode {
            span,
            returns,
            kind,
        }
    }

    fn first_await(&self) -> Option<Span> {
        match &self.kind {
            WaitKind::Stmt => None,
            WaitKind::Await => Some(self.span),
            WaitKind::Seq(items) | WaitKind::Branch(items) => {
                items.iter().find_map(WaitNode::first_await)
            }
            WaitKind::Loop(body) => body.first_await(),
        }
    }

    fn follow(&self, at: Span) -> Follow {
        match &self.kind {
            WaitKind::Stmt => {
                if self.returns {
                    Follow::Returns
                } else {
                    Follow::FallsThrough
                }
            }
            WaitKind::Await => Follow::Wait(self.span),
            WaitKind::Seq(items) => follow_seq(items, at),
            WaitKind::Branch(arms) => match arms.iter().find(|a| contains(a.span, at)) {
                Some(a) => a.follow(at),
                None => self
                    .first_await()
                    .map_or(Follow::FallsThrough, Follow::Wait),
            },
            WaitKind::Loop(body) => match body.follow(at) {
                Follow::Wait(w) => Follow::Wait(w),
                Follow::Returns => Follow::Returns,
                Follow::FallsThrough => {
                    if body.first_await().is_some() {
                        Follow::Wait(self.span)
                    } else {
                        Follow::FallsThrough
                    }
                }
            },
        }
    }
}

fn follow_seq(items: &[WaitNode], at: Span) -> Follow {
    let Some(k) = items.iter().position(|n| contains(n.span, at)) else {
        return Follow::FallsThrough;
    };
    match items[k].follow(at) {
        Follow::FallsThrough => {}
        other => return other,
    }
    for next in &items[k + 1..] {
        if let Some(w) = next.first_await() {
            return Follow::Wait(w);
        }
        if next.returns {
            return Follow::Returns;
        }
    }
    Follow::FallsThrough
}

impl Waits {
    pub(crate) fn empty() -> Waits {
        Waits {
            root: WaitNode {
                span: Span::new(0, 0),
                returns: false,
                kind: WaitKind::Stmt,
            },
        }
    }

    pub(crate) fn single_await(span: Span) -> Waits {
        Waits {
            root: WaitNode {
                span,
                returns: false,
                kind: WaitKind::Await,
            },
        }
    }

    pub(crate) fn of(stmts: &[Statement]) -> Waits {
        Waits {
            root: WaitNode::from_stmts(stmts, None),
        }
    }

    pub(crate) fn follows(&self, at: Span) -> Option<Span> {
        match self.root.follow(at) {
            Follow::Wait(w) => Some(w),
            Follow::Returns | Follow::FallsThrough => None,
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
