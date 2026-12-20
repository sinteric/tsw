use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::{F_STREQ, ma};
use crate::types::Ty;
use crate::{R, err, err_rule};

pub(crate) fn is_value_method(name: &str) -> bool {
    matches!(
        name,
        "includes" | "indexOf" | "slice" | "reverse" | "toReversed"
    )
}

impl<'s> Cx<'s> {
    pub(crate) fn array_value_method(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        match method {
            "includes" | "indexOf" => self.array_search(object, method, args, span),
            "slice" => self.array_slice(object, args, span),
            _ => self.array_reverse(object, method, args, span),
        }
    }

    fn array_search(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        if args.len() != 1 {
            return err(
                span,
                format!(
                    "{method} takes one value: `xs.{method}(x)`; to start further on, use `xs.slice(i).{method}(x)`"
                ),
            );
        }
        let at = self.expr_type_of_code(object)?;
        let Ty::Array(el, _) = &at else {
            unreachable!()
        };
        let el = (**el).clone();
        if !matches!(el, Ty::Num(_) | Ty::Bool | Ty::Str | Ty::Lits(_)) {
            let text = self.text(object.span());
            return err_rule(
                span,
                "search-compares-values",
                format!(
                    "{method} compares numbers, strings, booleans and string unions, not {}: say what matches, `{text}.{}(x => ...)`",
                    self.ty_name(&el),
                    if method == "includes" {
                        "some"
                    } else {
                        "findIndex"
                    }
                ),
            );
        }
        self.expr(object, None)?;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        self.expr_as(args[0], &el)?;
        let needle = self.new_local(&el);
        self.e(I::LocalSet(needle));
        let n = self.tmp(ValType::I32);
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        let found = self.tmp(ValType::I32);
        self.e(I::I32Const(-1));
        self.e(I::LocalSet(found));
        let i = self.tmp(ValType::I32);
        self.e(I::I32Const(0));
        self.e(I::LocalSet(i));
        let x = self.new_local(&el);
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.e(I::LocalGet(i));
        self.e(I::LocalGet(n));
        self.e(I::I32GeU);
        self.e(I::BrIf(1));
        self.elem_addr(arr, i, &el);
        self.load(&el, 0);
        self.e(I::LocalSet(x));
        self.same(&el, x, needle, method == "includes");
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(i));
        self.e(I::LocalSet(found));
        self.e(I::Br(2));
        self.e(I::End);
        self.e(I::LocalGet(i));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(i));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
        self.e(I::LocalGet(found));
        if method == "includes" {
            self.e(I::I32Const(0));
            self.e(I::I32GeS);
            return Ok(Ty::Bool);
        }
        self.e(I::I64ExtendI32S);
        Ok(Ty::I64)
    }

    fn same(&mut self, el: &Ty, x: u32, y: u32, nan_is_nan: bool) {
        self.e(I::LocalGet(x));
        self.e(I::LocalGet(y));
        match el {
            Ty::Num(n) if n.is_float() => {
                self.num_eq(*n, true);
                if nan_is_nan {
                    self.e(I::LocalGet(x));
                    self.e(I::LocalGet(x));
                    self.num_eq(*n, false);
                    self.e(I::LocalGet(y));
                    self.e(I::LocalGet(y));
                    self.num_eq(*n, false);
                    self.e(I::I32And);
                    self.e(I::I32Or);
                }
            }
            Ty::Num(n) => self.num_eq(*n, true),
            Ty::Str => self.e(I::Call(self.fb + F_STREQ)),
            _ => self.e(I::I32Eq),
        }
    }

    fn elem_addr(&mut self, arr: u32, i: u32, el: &Ty) {
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(i));
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
    }

    fn array_slice(
        &mut self,
        object: &'s Expression<'s>,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        if args.len() > 2 {
            return err(
                span,
                "slice takes at most a start and an end: `xs.slice(1, 3)`",
            );
        }
        let Ty::Array(el, _) = self.expr(object, None)? else {
            unreachable!()
        };
        let el = *el;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        let n = self.tmp(ValType::I64);
        self.e(I::LocalGet(arr));
        self.e(I::I64Load32U(ma(0, 2)));
        self.e(I::LocalSet(n));
        let start = self.slice_bound(args.first().copied(), n, None)?;
        let end = self.slice_bound(args.get(1).copied(), n, Some(n))?;
        let count = self.tmp(ValType::I32);
        self.e(I::LocalGet(end));
        self.e(I::LocalGet(start));
        self.e(I::I64Sub);
        self.e(I::I64Const(0));
        self.e(I::LocalGet(end));
        self.e(I::LocalGet(start));
        self.e(I::I64GtS);
        self.e(I::Select);
        self.e(I::I32WrapI64);
        self.e(I::LocalSet(count));
        let h = self.new_array(&el, count, count);
        let sh = el.elem_shift() as i32;
        self.e(I::LocalGet(h));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(start));
        self.e(I::I32WrapI64);
        self.e(I::I32Const(sh));
        self.e(I::I32Shl);
        self.e(I::I32Add);
        self.e(I::LocalGet(count));
        self.e(I::I32Const(sh));
        self.e(I::I32Shl);
        self.e(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        self.e(I::LocalGet(h));
        Ok(Ty::arr(el))
    }

    fn slice_bound(
        &mut self,
        arg: Option<&'s Expression<'s>>,
        n: u32,
        absent: Option<u32>,
    ) -> R<u32> {
        let Some(a) = arg else {
            if let Some(l) = absent {
                return Ok(l);
            }
            let zero = self.tmp(ValType::I64);
            self.e(I::I64Const(0));
            self.e(I::LocalSet(zero));
            return Ok(zero);
        };
        self.expr_as(a, &Ty::I64)?;
        let v = self.tmp(ValType::I64);
        self.e(I::LocalSet(v));
        let out = self.tmp(ValType::I64);
        self.e(I::LocalGet(n));
        self.e(I::LocalGet(v));
        self.e(I::I64Add);
        self.e(I::LocalTee(out));
        self.e(I::I64Const(0));
        self.e(I::LocalGet(out));
        self.e(I::I64Const(0));
        self.e(I::I64GtS);
        self.e(I::Select);
        self.e(I::LocalGet(v));
        self.e(I::LocalGet(n));
        self.e(I::LocalGet(v));
        self.e(I::LocalGet(n));
        self.e(I::I64LtS);
        self.e(I::Select);
        self.e(I::LocalGet(v));
        self.e(I::I64Const(0));
        self.e(I::I64LtS);
        self.e(I::Select);
        self.e(I::LocalSet(out));
        Ok(out)
    }

    fn array_reverse(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        if !args.is_empty() {
            return err(span, format!("{method} takes no arguments"));
        }
        let copy = method == "toReversed";
        if !copy {
            let at = self.expr_type_of_code(object)?;
            self.check_frozen(object)?;
            if at.readonly() {
                let text = self.text(object.span());
                return err_rule(
                    span,
                    "reverse-readonly",
                    format!(
                        "reverse changes the array, and `{text}` is {}: `{text}.toReversed()` gives a reversed copy",
                        self.ty_name(&at)
                    ),
                );
            }
        }
        let at = self.expr(object, None)?;
        let Ty::Array(el, _) = &at else {
            unreachable!()
        };
        let el = (**el).clone();
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        let n = self.tmp(ValType::I32);
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        let dst = if copy { self.new_array(&el, n, n) } else { arr };
        let i = self.tmp(ValType::I32);
        let j = self.tmp(ValType::I32);
        self.e(I::I32Const(0));
        self.e(I::LocalSet(i));
        self.e(I::LocalGet(n));
        self.e(I::I32Const(1));
        self.e(I::I32Sub);
        self.e(I::LocalSet(j));
        let a = self.new_local(&el);
        let b = self.new_local(&el);
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.e(I::LocalGet(j));
        self.e(I::LocalGet(i));
        if copy {
            self.e(I::I32LtS);
        } else {
            self.e(I::I32LeS);
        }
        self.e(I::BrIf(1));
        self.elem_addr(arr, i, &el);
        self.load(&el, 0);
        self.set_vals(a, &el);
        self.elem_addr(arr, j, &el);
        self.load(&el, 0);
        self.set_vals(b, &el);
        self.elem_addr(dst, i, &el);
        self.get_vals(b, &el);
        self.store(&el, 0);
        self.elem_addr(dst, j, &el);
        self.get_vals(a, &el);
        self.store(&el, 0);
        self.e(I::LocalGet(i));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(i));
        self.e(I::LocalGet(j));
        self.e(I::I32Const(1));
        self.e(I::I32Sub);
        self.e(I::LocalSet(j));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
        self.e(I::LocalGet(dst));
        Ok(if copy { Ty::arr(el) } else { at })
    }

    pub(crate) fn js_round(&mut self) {
        let x = self.tmp(ValType::F64);
        let r = self.tmp(ValType::F64);
        self.e(I::LocalTee(x));
        self.e(I::F64Floor);
        self.e(I::LocalTee(r));
        self.e(I::F64Const(1.0.into()));
        self.e(I::F64Add);
        self.e(I::LocalGet(r));
        self.e(I::LocalGet(x));
        self.e(I::LocalGet(r));
        self.e(I::F64Sub);
        self.e(I::F64Const(0.5.into()));
        self.e(I::F64Ge);
        self.e(I::Select);
        self.e(I::LocalGet(x));
        self.e(I::F64Copysign);
    }
}
