use std::rc::Rc;

use oxc_ast::ast::{
    Class, ClassElement, Expression, FormalParameter, PropertyDefinition, PropertyKey,
};
use oxc_span::{GetSpan, Span};

use crate::ir::FuncId;
use crate::types::{FnSig, Ty};

use super::class::constructor;
use super::decl::{Job, Work};
use super::flow::Fact;
use super::infer::no_element;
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

impl<'s> Check<'s> {
    pub(crate) fn types_later(&mut self, ci: usize, c: &'s Class<'s>) {
        let st = self.t.classes[ci].st;
        if !self.t.fields(st).iter().any(|(_, t)| *t == Ty::Void) {
            return;
        }
        let func = self.reserve(Rc::new(FnSig {
            params: vec![],
            ret: Ty::Void,
            asy: false,
        }));
        self.open.insert(func, self.jobs.len());
        self.t.untyped.insert(st, func);
        self.jobs.push(Job {
            func,
            gcx: self.gcx.clone(),
            work: Work::Fields { class: ci, c },
            ran: false,
        });
    }

    pub(crate) fn field_types(&mut self, func: FuncId, ci: usize, c: &'s Class<'s>) {
        if self.t.unknown.contains(&func) {
            return;
        }
        let st = self.t.classes[ci].st;
        let func = self.t.untyped.remove(&st);
        self.typing = Some(st);
        self.types_of_base(ci);
        let mut fr = Frame::new();
        fr.class = Some(ci);
        fr.ctor = true;
        self.frames.push(fr);
        let this = self.new_local(self.class_ty(ci));
        self.f().this = Some(this);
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
            if self.t.fields(st)[i].1 == Ty::Void {
                let r = self.type_of_value(p, v);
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

    fn types_of_base(&mut self, ci: usize) {
        let Some(base) = self.t.classes[ci].base else {
            return;
        };
        let (st, from) = (self.t.classes[ci].st, self.t.classes[base].st);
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
            i.is_some_and(|i| self.t.fields(st)[i].1 == Ty::Void)
        };
        let Some((p, name)) = untyped(c).find(|(_, name)| open(name)) else {
            return Err(Fail::Told);
        };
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
