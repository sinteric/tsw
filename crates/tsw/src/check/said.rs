use oxc_ast::ast::{ArrayExpressionElement, BinaryOperator, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;

use super::Check;
use super::rest::Args;
use crate::TextAt;

struct Place<'n> {
    call: &'n str,
    param: &'n str,
}

impl<'s> Check<'s> {
    pub(crate) fn note_texts(&mut self, host: usize, args: &Args<'s>) {
        let host = &self.hosts[host];
        let own = usize::from(host.name.starts_with("[method]"));
        let mut found = vec![];
        for (i, (e, _)) in args.after(0).enumerate() {
            let Some(p) = host.names.get(i + own).or(host.names.last()) else {
                break;
            };
            let place = Place {
                call: &host.name,
                param: &p.name,
            };
            place.texts(e, &mut vec![], &mut found);
        }
        self.texts
            .extend(found.into_iter().map(|t| ((t.start, t.end), t)));
    }
}

impl Place<'_> {
    fn texts(&self, e: &Expression<'_>, path: &mut Vec<String>, out: &mut Vec<TextAt>) {
        match e.get_inner_expression() {
            Expression::StringLiteral(s) => {
                self.found(
                    e,
                    vec![s.value.as_str().unwrap_or_default().to_owned()],
                    path,
                    out,
                );
            }
            Expression::TemplateLiteral(t) => {
                let parts = t.quasis.iter().map(|q| {
                    let text = q.value.cooked.as_ref().and_then(|c| c.as_str());
                    text.unwrap_or_default().to_owned()
                });
                self.found(e, parts.collect(), path, out);
            }
            Expression::ConditionalExpression(c) => {
                self.texts(&c.consequent, path, out);
                self.texts(&c.alternate, path, out);
            }
            Expression::LogicalExpression(l) => {
                self.texts(&l.left, path, out);
                self.texts(&l.right, path, out);
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                self.texts(&b.left, path, out);
                self.texts(&b.right, path, out);
            }
            Expression::ArrayExpression(a) => {
                for x in &a.elements {
                    match x {
                        ArrayExpressionElement::SpreadElement(s) => {
                            self.texts(&s.argument, path, out);
                        }
                        ArrayExpressionElement::Elision(_) => {}
                        x => self.texts(x.to_expression(), path, out),
                    }
                }
            }
            Expression::ObjectExpression(o) => {
                for p in &o.properties {
                    self.field(p, path, out);
                }
            }
            _ => {}
        }
    }

    fn field(&self, p: &ObjectPropertyKind<'_>, path: &mut Vec<String>, out: &mut Vec<TextAt>) {
        match p {
            ObjectPropertyKind::MethodProperty(_) => {}
            ObjectPropertyKind::SpreadProperty(s) => self.texts(&s.argument, path, out),
            ObjectPropertyKind::ObjectProperty(p) => {
                let above = path.len();
                let name = p.key.static_name();
                path.extend(name.and_then(|n| Some(n.as_str()?.to_owned())));
                self.texts(&p.value, path, out);
                path.truncate(above);
            }
        }
    }

    fn found(
        &self,
        e: &Expression<'_>,
        parts: Vec<String>,
        path: &[String],
        out: &mut Vec<TextAt>,
    ) {
        if parts.iter().all(String::is_empty) {
            return;
        }
        let span = e.get_inner_expression().span();
        out.push(TextAt {
            start: span.start,
            end: span.end,
            call: self.call.to_owned(),
            param: self.param.to_owned(),
            path: path.to_vec(),
            parts,
        });
    }
}
