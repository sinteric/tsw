use oxc_ast::ast::{CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Bit, Expr, Host, HostId, Kind, ParamName, Target};
use crate::library::SHOWN;
use crate::types::Ty;
use crate::wit::Wit;
use crate::world::WorldFunc;
use crate::worldcheck::HOST_RULE;

use super::calls::Counted;
use super::rest::Args;
use super::temporal::TEMPORAL;
use super::{C, Check, fail, fail_fix};

pub(crate) const CONSOLE: &str = "console";
pub(crate) const GIVEN: [&str; 2] = [CONSOLE, TEMPORAL];
pub(crate) const LEVELS: [&str; 5] = ["log", "info", "warn", "error", "debug"];

fn fits(f: &WorldFunc, host: &Host, wit: impl Fn(&Ty) -> Option<Wit>) -> bool {
    let params = f.params.iter().map(|p| Some(p.ty.clone()));
    let result = (host.ret != Ty::Void).then(|| wit(&host.ret)).flatten();
    !f.is_async && params.eq(host.params.iter().map(&wit)) && f.result == result
}

impl<'s> Check<'s> {
    pub(crate) fn given(
        &mut self,
        name: &str,
        params: Vec<(&str, Ty)>,
        ret: Ty,
        span: Span,
    ) -> C<HostId> {
        let span = self.gcx.at.unwrap_or(span);
        let host = Host {
            name: name.to_owned(),
            names: params.iter().map(|(n, _)| ParamName::plain(*n)).collect(),
            params: params.into_iter().map(|(_, t)| t).collect(),
            ret,
            asy: false,
        };
        if let Some(world) = self.world {
            let Some(f) = world.import(name) else {
                return fail(
                    span,
                    HOST_RULE,
                    format!(
                        "this needs `{name}` from the host, and the host's world does not give it"
                    ),
                );
            };
            if !fits(f, &host, |t| self.t.wit(t)) {
                let (names, sig) = (&host.names, &host.params);
                let ps = names.iter().zip(sig);
                let ps = ps.map(|(n, t)| format!("{}: {}", n.name, self.name(t)));
                let ps = ps.collect::<Vec<_>>().join(", ");
                return fail(
                    span,
                    HOST_RULE,
                    format!(
                        "the host's world gives `{name}` with other types: it is ({ps}) => {}",
                        self.name(&host.ret)
                    ),
                );
            }
        }
        Ok(self.new_host(host))
    }

    pub(crate) fn console_call(
        &mut self,
        m: &'s StaticMemberExpression<'s>,
        c: &'s CallExpression<'s>,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let level = m.property.name.as_str();
        if !LEVELS.contains(&level) {
            return self.no_static(CONSOLE, level, m.span);
        }
        let mut bits = vec![];
        for a in args {
            if !bits.is_empty() {
                bits.push(Bit::Text(" ".to_owned()));
            }
            bits.push(self.logged(a)?);
        }
        let text = Expr::new(Kind::Template(bits), Ty::Str, c.span);
        let name = format!("{CONSOLE}.{level}");
        let host = self.given(&name, vec![("text", Ty::Str)], Ty::Void, m.span)?;
        self.note_texts(host, &Args::given(args.to_vec()));
        Ok(Expr::new(Kind::Host(host, vec![text]), Ty::Void, c.span))
    }

    fn logged(&mut self, a: &'s Expression<'s>) -> C<Bit> {
        let x = self.tried(|s| s.expr(a, None));
        let nil = x.as_ref().map(|x| x.ty.clone());
        match nil {
            Some(Ty::NullLit) => Ok(Bit::Text("null".to_owned())),
            Some(Ty::Null(t, _))
                if self.dated(&t).is_some()
                    || matches!(
                        *t,
                        Ty::Num(_) | Ty::Str | Ty::Lits(_) | Ty::Bool | Ty::Dec | Ty::Places
                    ) =>
            {
                let x = self.expr(a, None)?;
                let name = self
                    .gfns
                    .get_key_value(SHOWN)
                    .map(|(n, _)| *n)
                    .expect("the text names it");
                let t = x.ty.there().clone();
                let Target::Func(func) = self.inst_fn(name, vec![t.clone()], a.span())? else {
                    unreachable!("the library is part of the program")
                };
                let x = self.convert(x, &t.or_null());
                Ok(Bit::Value(Expr::new(
                    Kind::Call(func, vec![x]),
                    Ty::Str,
                    a.span(),
                )))
            }
            Some(t) if self.has_own_text(&t) => {
                let text = self.text(a.span());
                fail_fix(
                    a.span(),
                    "template-scalars",
                    "`console` shows an object in its own way, not by its `toString`: say that you want the text, `String(...)`",
                    Some((a.span(), format!("String({text})"))),
                )
            }
            _ => self.printed(a).map(Bit::Value),
        }
    }
}
