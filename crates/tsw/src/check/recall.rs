use std::collections::HashMap;

use oxc_span::Span;

use crate::ir::{Expr, Func, Kind};
use crate::visit::each_expr;

use super::regex::{MEMORY_RULE, without_g};
use super::{C, Check, fail_fix};

struct Pass<'a> {
    from: Option<(usize, usize)>,
    to: (usize, usize),
    x: &'a Expr,
}

fn unfitted(x: &Expr) -> &Expr {
    match &x.kind {
        Kind::Fit(x) => unfitted(x),
        _ => x,
    }
}

fn passes(done: &[Option<Func>]) -> Vec<Pass<'_>> {
    let mut out = vec![];
    for (id, f) in done.iter().enumerate() {
        let Some(f) = f else { continue };
        each_expr(f, |x| {
            let Kind::Call(to, args) = &x.kind else {
                return;
            };
            out.extend(args.iter().map(unfitted).enumerate().map(|(i, x)| Pass {
                from: match x.kind {
                    Kind::Local(l) => f.params.iter().position(|p| *p == l).map(|i| (id, i)),
                    _ => None,
                },
                to: (*to, i),
                x,
            }));
        });
    }
    out
}

impl Check<'_> {
    pub(crate) fn no_memory(&mut self) {
        if self.patterns.recalls.is_empty() || !self.patterns.all.iter().any(|r| r.global) {
            return;
        }
        let passes = passes(&self.done);
        let mut asks: HashMap<(usize, usize), (Span, &str)> = HashMap::new();
        for p in passes.iter().filter(|p| p.to.1 == 0) {
            if let (Some(from), Some(method)) = (p.from, self.patterns.recalls.get(&p.to.0)) {
                asks.insert(from, (p.x.span, *method));
            }
        }
        loop {
            let before = asks.len();
            for p in &passes {
                if let (Some(from), Some(at)) = (p.from, asks.get(&p.to).copied()) {
                    asks.entry(from).or_insert(at);
                }
            }
            if asks.len() == before {
                break;
            }
        }
        let global = |x: &Expr| {
            let all = self.known_patterns(x);
            all.is_some_and(|all| all.iter().any(|r| r.global))
        };
        let mut found: Vec<(Span, (Span, &str))> = passes
            .iter()
            .filter(|p| global(p.x))
            .filter_map(|p| Some((p.x.span, *asks.get(&p.to)?)))
            .collect();
        found.sort_unstable_by_key(|(span, _)| span.start);
        found.dedup_by_key(|(span, _)| span.start);
        for (span, (at, method)) in found {
            let r = self.remembered_there(span, at, method);
            self.told(r);
        }
    }

    fn remembered_there(&self, span: Span, at: Span, method: &str) -> C<()> {
        let line = self.line(at, span.start);
        let way = if self.text(span).ends_with('y') {
            "leave `gy` out, and begin the pattern with `^` to look only at the start"
        } else {
            "leave `g` out"
        };
        fail_fix(
            span,
            MEMORY_RULE,
            format!(
                "this pattern has the flag `g` and goes where {line} calls `{method}` on it, and with `g` JavaScript's `{method}` goes on from where the last call stopped: {way}"
            ),
            without_g(self.text(span)).map(|t| (span, t)),
        )
    }
}
