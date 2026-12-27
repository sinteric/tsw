use oxc_ast::ast::{Class, ClassElement, MethodDefinition, MethodDefinitionKind};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, FuncId, Kind, StmtKind, Target};
use crate::types::{FnSig, Ty};

use super::assign::{Spot, To};
use super::flow::Fact;
use super::infer::Code;
use super::members::not_null;
use super::{C, Check, fail};

pub(crate) const RULE: &str = "getters-and-setters";

pub(crate) const GET: &str = "get ";

pub(crate) fn getter(name: &str) -> String {
    format!("{GET}{name}")
}

pub(crate) fn setter(name: &str) -> String {
    format!("set {name}")
}

pub(crate) fn plain(member: &str) -> &str {
    let bare = member.strip_prefix(GET);
    bare.or_else(|| member.strip_prefix("set "))
        .unwrap_or(member)
}

fn beside<'s>(c: &'s Class<'s>, m: &MethodDefinition<'s>) -> Option<&'s MethodDefinition<'s>> {
    let want = match m.kind {
        MethodDefinitionKind::Get => MethodDefinitionKind::Set,
        _ => MethodDefinitionKind::Get,
    };
    let name = m.key.static_name();
    c.body.body.iter().find_map(|el| match el {
        ClassElement::MethodDefinition(x) if x.kind == want && x.key.static_name() == name => {
            Some(&**x)
        }
        _ => None,
    })
}

impl<'s> Check<'s> {
    pub(crate) fn has_accessor(&self, ot: &Ty, name: &str) -> bool {
        self.has_method(ot, &getter(name)) || self.has_method(ot, &setter(name))
    }

    pub(crate) fn accessor_sig(
        &mut self,
        c: &'s Class<'s>,
        m: &'s MethodDefinition<'s>,
    ) -> C<(FnSig, bool)> {
        let code = Code::Fn(&m.value);
        let other = beside(c, m).map(|x| Code::Fn(&x.value));
        if m.kind == MethodDefinitionKind::Get {
            if let Some(t) = code.ret()
                && self.promise_of(&t.type_annotation)?.is_some()
            {
                return fail(
                    t.span,
                    RULE,
                    "a getter does not wait: write an async method",
                );
            }
            let (mut sig, open) = self.fn_sig(code)?;
            let set = other.and_then(|x| x.params().items.first());
            let Some(prm) = set.filter(|p| code.ret().is_none() && p.type_annotation.is_some())
            else {
                return Ok((sig, open));
            };
            sig.ret = self.param_type(prm)?;
            return Ok((sig, false));
        }
        let ret = Ty::Void;
        let [prm] = &code.params().items[..] else {
            return fail(m.span, "valid-syntax", "a setter takes one value");
        };
        let from = other.and_then(Code::ret);
        let param = match (&prm.type_annotation, from) {
            (None, Some(t)) => self.result_type(&t.type_annotation)?,
            (None, None) => {
                return fail(
                    prm.span,
                    "write-types",
                    format!(
                        "a setter's value needs a type: `{}: T`",
                        self.text(prm.pattern.span())
                    ),
                );
            }
            _ => self.param_type(prm)?,
        };
        let sig = FnSig {
            params: vec![param],
            ret,
            asy: false,
        };
        Ok((sig, false))
    }

    fn accessor(&self, ot: &Ty, member: &str, span: Span) -> C<Option<FuncId>> {
        let own = self.t.class_of(ot).and_then(|c| self.method_of(c, member));
        let Some(func) = own.map(|(_, m)| m.func) else {
            return Ok(None);
        };
        self.private_ok(ot, member, span)?;
        self.method_may_change(ot, span)?;
        Ok(Some(func))
    }

    pub(crate) fn got(&mut self, on: Expr, name: &str, span: Span) -> C<Expr> {
        let Some(func) = self.accessor(&on.ty, &getter(name), span)? else {
            return fail(
                span,
                RULE,
                format!("`{name}` has only a setter, so it cannot be read: add `get {name}()`"),
            );
        };
        self.getters.insert(span);
        let gives = self.result_of(Target::Func(func))?;
        Ok(Expr::new(Kind::Call(func, vec![on]), gives.ty, span).with(gives.known))
    }

    pub(crate) fn setter_spot(&self, on: Expr, name: &'s str, span: Span) -> C<Spot<'s>> {
        let Some(func) = self.accessor(&on.ty, &setter(name), span)? else {
            return fail(
                span,
                RULE,
                format!("`{name}` has only a getter, so it cannot be set: add `set {name}(...)`"),
            );
        };
        Ok(Spot {
            to: Fact::bare(self.sigs[func].params[0].clone()),
            place: To::Setter { on, func, name },
            from: None,
            path: None,
            of_this: None,
            element: false,
            touches: vec![],
        })
    }

    pub(crate) fn how_to_check(&self, t: &Ty, span: Span) -> String {
        let all = self.getters.iter();
        let inside = all.filter(|g| g.start == span.start && g.end <= span.end);
        let Some(got) = inside.max_by_key(|g| g.end).map(|g| self.text(*g)) else {
            return format!("check `{}` first", not_null(t));
        };
        format!(
            "`{got}` is a getter, which may give another value at each read, so keep it, `const value = {got};`, and check `value`"
        )
    }
}

pub(crate) fn always_there(text: &str) -> String {
    if !text.ends_with(']') || text.starts_with('[') || text.contains(char::is_whitespace) {
        return String::new();
    }
    format!(", or `{text}!` when it is always there, which stops the program if it is not")
}

pub(crate) fn set_call(on: Expr, func: FuncId, x: Expr, span: Span) -> StmtKind {
    StmtKind::Expr(Expr::new(Kind::Call(func, vec![on, x]), Ty::Void, span))
}
