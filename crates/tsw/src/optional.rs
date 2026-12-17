use oxc_ast::ast::{ChainElement, ChainExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::cx::Cx;
use crate::syntax::unparen;
use crate::{R, err_rule_fix};

struct Link<'a> {
    object: &'a Expression<'a>,
    call: bool,
}

fn links<'a>(ch: &'a ChainExpression<'a>) -> Vec<Link<'a>> {
    let mut out = vec![];
    let mut cur = match &ch.expression {
        ChainElement::StaticMemberExpression(m) => {
            if m.optional {
                out.push(Link {
                    object: &m.object,
                    call: false,
                });
            }
            &m.object
        }
        ChainElement::ComputedMemberExpression(m) => {
            if m.optional {
                out.push(Link {
                    object: &m.object,
                    call: false,
                });
            }
            &m.object
        }
        ChainElement::CallExpression(c) => {
            if c.optional {
                out.push(Link {
                    object: &c.callee,
                    call: true,
                });
            }
            &c.callee
        }
        _ => return out,
    };
    loop {
        cur = match unparen(cur) {
            Expression::StaticMemberExpression(m) => {
                if m.optional {
                    out.push(Link {
                        object: &m.object,
                        call: false,
                    });
                }
                &m.object
            }
            Expression::ComputedMemberExpression(m) => {
                if m.optional {
                    out.push(Link {
                        object: &m.object,
                        call: false,
                    });
                }
                &m.object
            }
            Expression::CallExpression(c) => {
                if c.optional {
                    out.push(Link {
                        object: &c.callee,
                        call: true,
                    });
                }
                &c.callee
            }
            _ => return out,
        };
    }
}

impl Cx<'_> {
    pub(crate) fn optional_chain<T>(&self, ch: &ChainExpression<'_>) -> R<T> {
        let ls = links(ch);
        let at = ls.last().map_or(ch.span, |l| l.object.span());
        if ls.iter().any(|l| l.call) {
            return err_rule_fix(
                at,
                "no-optional-chaining",
                "`?.` is not part of tsw: a function here is never `null`, so call it directly, `f(...)`",
                None,
            );
        }
        let fix = match ls.as_slice() {
            [l] => self.null_check(ch.span, l.object),
            _ => None,
        };
        let msg = match (ls.as_slice(), &fix) {
            ([_], Some(_)) => {
                "`?.` is not part of tsw: check for `null` first, `p !== null ? p.n : null`, or narrow with `if (p !== null) { ... }`"
            }
            ([_], None) => {
                "`?.` is not part of tsw: name the value first, `const p = ...;`, then check `p !== null ? p.n : null`"
            }
            _ => {
                "`?.` is not part of tsw: check each value for `null` with `if (p !== null) { ... }`, one step at a time"
            }
        };
        err_rule_fix(at, "no-optional-chaining", msg, fix)
    }

    fn null_check(&self, whole: Span, object: &Expression<'_>) -> Option<(Span, String)> {
        let Expression::Identifier(id) = unparen(object) else {
            return None;
        };
        let text = self.src.get(whole.start as usize..whole.end as usize)?;
        let from = (object.span().end - whole.start) as usize;
        let q = from + text.get(from..)?.find("?.")?;
        let after = text.get(q + 2..)?;
        let dot = if after.starts_with(['[', '(']) {
            ""
        } else {
            "."
        };
        let plain = format!("{}{dot}{}", &text[..q], after);
        let name = id.name.as_str();
        Some((whole, format!("({name} !== null ? {plain} : null)")))
    }
}
