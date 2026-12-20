use oxc_ast::ast::{Expression, TemplateLiteral};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::{
    F_ALLOC, F_CONCAT, F_DTOS, F_FTOS, F_ITOS, F_SLEN, F_STREQ, F_ULIM, STR_HEAD, TID_RAW, ma,
};
use crate::types::{Num, Ty};
use crate::{R, err, err_rule};

enum Piece {
    Text(i32, u32),
    Value(u32),
}

impl<'s> Cx<'s> {
    pub(crate) fn literal(&mut self, text: Option<&str>, span: Span) -> R<Ty> {
        let Some(text) = text else {
            return err(
                span,
                "this string has a lone surrogate (`\\uD800`-`\\uDFFF` without its pair); write the whole character",
            );
        };
        let p = self.intern(text);
        self.e(I::I32Const(p));
        Ok(Ty::Str)
    }

    pub(crate) fn concat(&mut self) {
        self.e(I::Call(self.fb + F_CONCAT));
    }

    pub(crate) fn str_eq(&mut self, equal: bool) {
        self.e(I::Call(self.fb + F_STREQ));
        if !equal {
            self.e(I::I32Eqz);
        }
    }

    pub(crate) fn str_len(&mut self) {
        self.e(I::Call(self.fb + F_SLEN));
    }

    pub(crate) fn mixed_add(&self, lt: &Ty, rt: &Ty, span: Span) -> R<()> {
        let scalar = |t: &Ty| matches!(t, Ty::Num(_) | Ty::Bool | Ty::Dec);
        let mixed = (*lt == Ty::Str && scalar(rt)) || (scalar(lt) && *rt == Ty::Str);
        if !mixed {
            return Ok(());
        }
        let other = if *lt == Ty::Str { rt } else { lt };
        err_rule(
            span,
            "string-plus-string",
            format!(
                "cannot add string and {}: `+` joins two strings only; put the value in a template, `text ${{value}}`",
                self.ty_name(other)
            ),
        )
    }

    pub(crate) fn num_text(&mut self, n: Num) {
        if n.is_float() {
            self.uses_ftos = true;
            if n == Num::F32 {
                self.e(I::F64PromoteF32);
            }
            self.e(I::I32Const(i32::from(n == Num::F32)));
            self.e(I::Call(self.fb + F_FTOS));
            return;
        }
        if !n.wide() {
            self.e(if n.signed() {
                I::I64ExtendI32S
            } else {
                I::I64ExtendI32U
            });
        }
        self.e(I::I32Const(i32::from(n.signed())));
        self.e(I::Call(self.fb + F_ITOS));
    }

    fn text_of(&mut self, e: &'s Expression<'s>) -> R<()> {
        let t = self.expr(e, None)?;
        match t {
            Ty::Str => {}
            Ty::Lits(set) => self.widen(set),
            Ty::Num(n) => self.num_text(n),
            Ty::Places => {
                self.e(I::I64ExtendI32U);
                self.e(I::I32Const(1));
                self.e(I::Call(self.fb + F_ITOS));
            }
            Ty::Dec => {
                self.uses_dec = true;
                self.e(I::Call(self.fb + F_DTOS));
            }
            Ty::Bool => {
                let (yes, no) = (self.intern("true"), self.intern("false"));
                let v = self.tmp(ValType::I32);
                self.e(I::LocalSet(v));
                self.e(I::I32Const(yes));
                self.e(I::I32Const(no));
                self.e(I::LocalGet(v));
                self.e(I::Select);
            }
            Ty::Null(_) | Ty::NullLit => {
                return err_rule(
                    e.span(),
                    "template-not-null",
                    format!(
                        "{} may be null, and a template does not print null: check `!== null` or use `??` first",
                        self.ty_name(&t)
                    ),
                );
            }
            t => {
                return err_rule(
                    e.span(),
                    "template-scalars",
                    format!(
                        "a template takes a string, a number, a decimal or a boolean, not {}: put a field of it in the template",
                        self.ty_name(&t)
                    ),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn template(&mut self, t: &'s TemplateLiteral<'s>) -> R<Ty> {
        let mut pieces = vec![];
        let mut fixed = 0u32;
        let mut fixed_units = 0u32;
        for (i, q) in t.quasis.iter().enumerate() {
            let Some(cooked) = q.value.cooked.as_ref() else {
                return err(q.span, "this template has an invalid escape");
            };
            let Some(text) = cooked.as_str() else {
                return err(
                    q.span,
                    "this template has a lone surrogate (`\\uD800`-`\\uDFFF` without its pair); write the whole character",
                );
            };
            if t.expressions.is_empty() {
                return self.literal(Some(text), t.span);
            }
            if !text.is_empty() {
                let p = self.intern(text);
                pieces.push(Piece::Text(p, text.len() as u32));
                fixed += text.len() as u32;
                fixed_units += text.encode_utf16().count() as u32;
            }
            if let Some(e) = t.expressions.get(i) {
                self.text_of(e)?;
                let v = self.tmp(ValType::I32);
                self.e(I::LocalSet(v));
                pieces.push(Piece::Value(v));
            }
        }
        let units = self.tmp(ValType::I32);
        self.e(I::I64Const(i64::from(fixed_units)));
        for p in &pieces {
            if let Piece::Value(v) = p {
                self.e(I::LocalGet(*v));
                self.e(I::I64Load32U(ma(4, 2)));
                self.e(I::I64Add);
            }
        }
        self.e(I::Call(self.fb + F_ULIM));
        self.e(I::LocalSet(units));
        let len = self.tmp(ValType::I32);
        self.e(I::I32Const(fixed as i32));
        for p in &pieces {
            if let Piece::Value(v) = p {
                self.e(I::LocalGet(*v));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Add);
            }
        }
        self.e(I::LocalSet(len));
        let out = self.tmp(ValType::I32);
        let pos = self.tmp(ValType::I32);
        self.e(I::LocalGet(len));
        self.e(I::I32Const(STR_HEAD));
        self.e(I::I32Add);
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(out));
        self.e(I::LocalGet(len));
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::LocalGet(out));
        self.e(I::LocalGet(units));
        self.e(I::I32Store(ma(4, 2)));
        self.e(I::LocalGet(out));
        self.e(I::I32Const(STR_HEAD));
        self.e(I::I32Add);
        self.e(I::LocalSet(pos));
        for p in &pieces {
            self.e(I::LocalGet(pos));
            match p {
                Piece::Text(addr, n) => {
                    self.e(I::I32Const(addr + STR_HEAD));
                    self.e(I::I32Const(*n as i32));
                }
                Piece::Value(v) => {
                    self.e(I::LocalGet(*v));
                    self.e(I::I32Const(STR_HEAD));
                    self.e(I::I32Add);
                    self.e(I::LocalGet(*v));
                    self.e(I::I32Load(ma(0, 2)));
                    self.e(I::LocalSet(len));
                    self.e(I::LocalGet(len));
                }
            }
            self.e(I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            });
            self.e(I::LocalGet(pos));
            match p {
                Piece::Text(_, n) => self.e(I::I32Const(*n as i32)),
                Piece::Value(_) => self.e(I::LocalGet(len)),
            }
            self.e(I::I32Add);
            self.e(I::LocalSet(pos));
        }
        self.e(I::LocalGet(out));
        Ok(Ty::Str)
    }
}
