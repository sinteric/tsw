use std::rc::Rc;

use oxc_ast::ast::{
    ArrowFunctionExpression, Class, ClassElement, Expression, FormalParameter, PropertyDefinition,
    PropertyKey,
};
use oxc_span::{GetSpan, Span};

use crate::ir::FuncId;
use crate::syntax::unparen;
use crate::types::{FnSig, Ty};

use super::class::constructor;
use super::decl::Work;
use super::flow::Fact;
use super::infer::{Code, no_element};
use super::{C, Check, Fail, Frame, fail};

const TYPE_RULE: &str = "write-types";

pub(crate) fn field_param<'s>(
    c: &'s Class<'s>,
    p: &PropertyDefinition<'s>,
) -> Option<&'s FormalParameter<'s>> {
    let params = &constructor(c)?.value.params.items;
    params.iter().find(|prm| prm.span == p.span)
}

fn untyped<'s>(c: &'s Class<'s>) -> impl Iterator<Item = (&'s PropertyDefinition<'s>, &'s str)> {
    c.body.body.iter().filter_map(|el| match el {
        ClassElement::PropertyDefinition(p) if p.type_annotation.is_none() => match &p.key {
            PropertyKey::StaticIdentifier(k) => Some((&**p, k.name.as_str())),
            _ => None,
        },
        _ => None,
    })
}

pub(crate) fn own_arrow<'s>(v: &'s Expression<'s>) -> Option<&'s ArrowFunctionExpression<'s>> {
    match unparen(v) {
        Expression::ArrowFunctionExpression(f) => Some(f),
        _ => None,
    }
}

fn by_its_body(p: &PropertyDefinition<'_>) -> bool {
    let Some(Expression::ArrowFunctionExpression(f)) = p.value.as_ref().map(unparen) else {
        return false;
    };
    let code = Code::Arrow(f, None);
    code.ret().is_none() && !code.gives_nothing()
}

impl<'s> Check<'s> {
    pub(crate) fn types_later(&mut self, ci: usize, c: &'s Class<'s>) {
        let st = self.t.classes[ci].st;
        if !self.t.fields(st).iter().any(|(_, t)| *t == Ty::Void) {
            return;
        }
        let func = self.type_job(Work::Fields { class: ci, c });
        self.t.untyped.insert(st, func);
        for (p, name) in untyped(c).filter(|(p, _)| by_its_body(p)) {
            let at = self.t.field_named(st, name);
            let at = at.expect("the class has its fields");
            let func = self.type_job(Work::Field { class: ci, at, p });
            self.t.untyped_arrows.insert((st, at), func);
        }
    }

    fn type_job(&mut self, work: Work<'s>) -> FuncId {
        let func = self.reserve(Rc::new(FnSig {
            params: vec![],
            rest: false,
            ret: Ty::Void,
            asy: false,
        }));
        self.open.insert(func, self.jobs.len());
        self.push_job(func, work);
        func
    }

    pub(crate) fn field_types(&mut self, func: FuncId, ci: usize, c: &'s Class<'s>) {
        if self.t.unknown.contains(&func) {
            return;
        }
        let st = self.t.classes[ci].st;
        let func = self.t.untyped.remove(&st);
        self.typing = Some(st);
        self.types_of_base(ci);
        self.frame_of_class(ci);
        self.nothing_set(ci);
        for el in &c.body.body {
            let ClassElement::PropertyDefinition(p) = el else {
                continue;
            };
            let (PropertyKey::StaticIdentifier(k), Some(v)) = (&p.key, &p.value) else {
                continue;
            };
            let name = k.name.as_str();
            let i = self.t.field_named(st, name);
            let i = i.expect("the class has its fields");
            if !by_its_body(p) && self.t.field(st, i).1 == Ty::Void {
                let r = match own_arrow(v) {
                    Some(f) => self.type_as_written(f),
                    None => self.type_of_value(p, v),
                };
                if let Some(made) = self.told(r) {
                    let def = Rc::make_mut(&mut self.t.structs[st]);
                    def.set_type(i, made.ty, made.known);
                }
                if !self.needs.is_empty() {
                    break;
                }
            }
            self.f().flow.set_field(name);
        }
        self.frames.pop();
        self.typing = None;
        self.t.untyped.extend(func.map(|f| (st, f)));
    }

    fn frame_of_class(&mut self, ci: usize) {
        let mut fr = Frame::new();
        fr.class = Some(ci);
        fr.ctor = true;
        self.frames.push(fr);
        let this = self.new_local(self.class_ty(ci));
        self.f().this = Some(this);
    }

    fn type_as_written(&mut self, f: &'s ArrowFunctionExpression<'s>) -> C<Fact> {
        let sig = self.untyped_sig(Code::Arrow(f, None), None)?;
        Ok(Fact::bare(Ty::Fn(self.t.fn_index(sig))))
    }

    pub(crate) fn arrow_type(
        &mut self,
        func: FuncId,
        (ci, at): (usize, usize),
        p: &'s PropertyDefinition<'s>,
    ) {
        if self.t.unknown.contains(&func) {
            return;
        }
        let st = self.t.classes[ci].st;
        let own = self.t.untyped_arrows.remove(&(st, at));
        self.typing = Some(st);
        self.frame_of_class(ci);
        let v = p.value.as_ref().expect("its value is an arrow function");
        let r = self.type_of_value(p, v);
        if let Some(made) = self.told(r) {
            let def = Rc::make_mut(&mut self.t.structs[st]);
            def.set_type(at, made.ty, made.known);
        }
        self.frames.pop();
        self.typing = None;
        self.t.untyped_arrows.extend(own.map(|f| ((st, at), f)));
    }

    fn types_of_base(&mut self, ci: usize) {
        let Some(base) = self.t.classes[ci].base else {
            return;
        };
        let (st, from) = (self.t.classes[ci].st, self.t.classes[base].st);
        self.t.fields(from);
        let from = Rc::clone(&self.t.structs[from]);
        let own = Rc::make_mut(&mut self.t.structs[st]);
        for (i, (_, ty)) in from.fields.iter().enumerate() {
            if own.fields[i].1 == Ty::Void {
                own.set_type(i, ty.clone(), from.known.get(i).cloned().flatten());
            }
        }
    }

    fn type_of_value(&mut self, p: &'s PropertyDefinition<'s>, v: &'s Expression<'s>) -> C<Fact> {
        let x = loop {
            let m = self.mark();
            let r = self.initial(v, None);
            if self.widened.is_empty() || !self.keep_widened_in(v.span()) {
                break r?;
            }
            self.undo(&m);
        };
        let name = self.text(p.key.span());
        match &x.ty {
            Ty::NullLit => fail(
                p.span,
                "null-with-a-type",
                format!("`null` needs a type: `{name}: T | null = null`"),
            ),
            Ty::Void => fail(p.span, "void-is-not-a-value", "void value"),
            t if no_element(t) => fail(
                p.span,
                "typed-empty-array",
                format!("`[]` needs a type: `{name}: T[] = []`"),
            ),
            t if p.readonly => Ok(Fact::new(t.clone().value(), x.known.clone())),
            t => {
                let known = x.known.clone().filter(|k| !k.fresh);
                Ok(Fact::bare(Fact::new(t.clone().value(), known).held()))
            }
        }
    }

    pub(crate) fn typed_by<T>(&self, name: &str, st: usize, span: Span) -> C<T> {
        if self.typing != Some(st) {
            return Err(Fail::Told);
        }
        fail(
            span,
            TYPE_RULE,
            format!(
                "`{name}` has no type yet here, since it takes it from its value: write its type"
            ),
        )
    }

    pub(crate) fn no_field_type(&self, ci: usize, c: &'s Class<'s>) -> C<()> {
        let st = self.t.classes[ci].st;
        let open = |name: &str| {
            let i = self.t.field_named(st, name);
            i.is_some_and(|i| self.t.field(st, i).1 == Ty::Void)
        };
        let Some((p, _)) = untyped(c).find(|(p, name)| !by_its_body(p) && open(name)) else {
            return Err(Fail::Told);
        };
        self.type_goes_round(p)
    }

    pub(crate) fn type_goes_round<T>(&self, p: &PropertyDefinition<'s>) -> C<T> {
        let name = self.text(p.key.span());
        fail(
            p.span,
            TYPE_RULE,
            format!("the type of `{name}` depends on itself through its value: write its type"),
        )
    }

    pub(crate) fn value_of_field(&self, on: &Ty, name: &str) -> Option<&'s Expression<'s>> {
        if self.field_values.is_empty() {
            return None;
        }
        let ci = self.t.class_of(on)?;
        let from = |c: usize| self.field_values.get(&(c, name)).copied();
        self.t.bases(ci).filter_map(from).last()
    }
}
