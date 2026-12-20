use oxc_ast::ast::{BinaryOperator as B, Expression};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::{F_ALLOC, TID_RAW, ma};
use crate::types::Ty;
use crate::{R, err_rule};

struct Run {
    src: u32,
    dst: u32,
    a: u32,
    b: u32,
    k: u32,
    mid: u32,
    hi: u32,
    shift: i32,
    el: Ty,
    xs: (u32, u32),
    call: Vec<I<'static>>,
    gt: Vec<I<'static>>,
    span: Span,
}

impl<'s> Cx<'s> {
    pub(crate) fn sort(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        let copy = method == "toSorted";
        self.sort_target(object, method, args, span, copy)?;
        let cb = self.callback(args[0])?;
        let Ty::Array(el, ro) = self.expr(object, None)? else {
            unreachable!()
        };
        let el = *el;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        let cb = self.hold(cb)?;
        let n = self.tmp(ValType::I32);
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        if copy {
            self.copy_elems(arr, n, &el);
        }
        let xs = (self.new_local(&el), self.new_local(&el));
        let given = [(xs.0, el.clone()), (xs.1, el.clone())];
        let (rt, call) = self.buffered(|s| s.invoke(cb, &given, None, false, span))?;
        let gt = match rt {
            Ty::Num(n) => {
                let ((), code) = self.buffered(|s| {
                    s.num_const_int(n, 0);
                    s.num_order(n, B::GreaterThan);
                    Ok(())
                })?;
                code
            }
            t => {
                return err_rule(
                    args[0].span(),
                    "sort-returns-number",
                    format!(
                        "{method}'s function returns a number, negative when `a` goes first and positive when `b` does, got {}",
                        self.ty_name(&t)
                    ),
                );
            }
        };
        let r = Run {
            src: self.tmp(ValType::I32),
            dst: self.tmp(ValType::I32),
            a: self.tmp(ValType::I32),
            b: self.tmp(ValType::I32),
            k: self.tmp(ValType::I32),
            mid: self.tmp(ValType::I32),
            hi: self.tmp(ValType::I32),
            shift: el.elem_shift() as i32,
            el,
            xs,
            call,
            gt,
            span,
        };
        self.merge_sort(&r, arr, n);
        self.e(I::LocalGet(arr));
        Ok(if copy {
            Ty::arr(r.el)
        } else {
            Ty::Array(Box::new(r.el), ro)
        })
    }

    fn sort_target(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
        copy: bool,
    ) -> R<()> {
        if args.len() != 1 {
            return err_rule(
                span,
                "sort-compares",
                format!(
                    "{method} needs one function that compares two elements, `xs.{method}((a, b) => a - b)`: without one, JavaScript compares them as text"
                ),
            );
        }
        if copy {
            return Ok(());
        }
        let at = self.expr_type_of_code(object)?;
        self.check_frozen(object)?;
        if at.readonly() {
            let text = self.text(object.span());
            return err_rule(
                span,
                "sort-readonly",
                format!(
                    "sort changes the array, and `{text}` is {}: `{text}.toSorted(...)` gives a sorted copy",
                    self.ty_name(&at)
                ),
            );
        }
        Ok(())
    }

    fn copy_elems(&mut self, arr: u32, n: u32, el: &Ty) {
        let h = self.new_array(el, n, n);
        self.e(I::LocalGet(h));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(n));
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        self.e(I::LocalGet(h));
        self.e(I::LocalSet(arr));
    }

    fn merge_sort(&mut self, r: &Run, arr: u32, n: u32) {
        let data = self.tmp(ValType::I32);
        let width = self.tmp(ValType::I32);
        let i = self.tmp(ValType::I32);
        self.e(I::Block(BlockType::Empty));
        self.e(I::LocalGet(n));
        self.e(I::I32Const(2));
        self.e(I::I32LtU);
        self.e(I::BrIf(0));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalTee(data));
        self.e(I::LocalSet(r.src));
        self.e(I::LocalGet(n));
        self.e(I::I32Const(r.shift));
        self.e(I::I32Shl);
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalSet(r.dst));
        self.e(I::I32Const(1));
        self.e(I::LocalSet(width));
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.e(I::LocalGet(width));
        self.e(I::LocalGet(n));
        self.e(I::I32GeU);
        self.e(I::BrIf(1));
        self.e(I::I32Const(0));
        self.e(I::LocalSet(i));
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.e(I::LocalGet(i));
        self.e(I::LocalGet(n));
        self.e(I::I32GeU);
        self.e(I::BrIf(1));
        self.e(I::LocalGet(i));
        self.e(I::LocalSet(r.a));
        self.e(I::LocalGet(i));
        self.e(I::LocalSet(r.k));
        self.clamp(i, width, n, r.mid);
        self.e(I::LocalGet(r.mid));
        self.e(I::LocalSet(r.b));
        self.clamp(r.mid, width, n, r.hi);
        self.merge(r);
        self.e(I::LocalGet(r.hi));
        self.e(I::LocalSet(i));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
        self.e(I::LocalGet(r.src));
        self.e(I::LocalGet(r.dst));
        self.e(I::LocalSet(r.src));
        self.e(I::LocalSet(r.dst));
        self.e(I::LocalGet(width));
        self.e(I::I32Const(1));
        self.e(I::I32Shl);
        self.e(I::LocalSet(width));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
        self.e(I::LocalGet(r.src));
        self.e(I::LocalGet(data));
        self.e(I::I32Ne);
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(data));
        self.e(I::LocalGet(r.src));
        self.e(I::LocalGet(n));
        self.e(I::I32Const(r.shift));
        self.e(I::I32Shl);
        self.e(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        self.e(I::End);
        self.e(I::End);
    }

    fn clamp(&mut self, from: u32, width: u32, n: u32, out: u32) {
        self.e(I::LocalGet(from));
        self.e(I::LocalGet(width));
        self.e(I::I32Add);
        self.e(I::LocalTee(out));
        self.e(I::LocalGet(n));
        self.e(I::LocalGet(out));
        self.e(I::LocalGet(n));
        self.e(I::I32LtU);
        self.e(I::Select);
        self.e(I::LocalSet(out));
    }

    fn slot_of(&mut self, base: u32, idx: u32, shift: i32) {
        self.e(I::LocalGet(base));
        self.e(I::LocalGet(idx));
        self.e(I::I32Const(shift));
        self.e(I::I32Shl);
        self.e(I::I32Add);
    }

    fn take(&mut self, r: &Run, from: u32) {
        self.slot_of(r.dst, r.k, r.shift);
        self.slot_of(r.src, from, r.shift);
        self.load(&r.el, 0);
        self.store(&r.el, 0);
        self.e(I::LocalGet(from));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(from));
    }

    fn merge(&mut self, r: &Run) {
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.e(I::LocalGet(r.k));
        self.e(I::LocalGet(r.hi));
        self.e(I::I32GeU);
        self.e(I::BrIf(1));
        self.e(I::LocalGet(r.a));
        self.e(I::LocalGet(r.mid));
        self.e(I::I32LtU);
        self.e(I::If(BlockType::Result(ValType::I32)));
        self.e(I::LocalGet(r.b));
        self.e(I::LocalGet(r.hi));
        self.e(I::I32GeU);
        self.e(I::If(BlockType::Result(ValType::I32)));
        self.e(I::I32Const(1));
        self.e(I::Else);
        self.slot_of(r.src, r.a, r.shift);
        self.load(&r.el, 0);
        self.set_vals(r.xs.0, &r.el);
        self.slot_of(r.src, r.b, r.shift);
        self.load(&r.el, 0);
        self.set_vals(r.xs.1, &r.el);
        self.spend_at(r.span);
        self.splice(r.call.iter().chain(&r.gt).cloned());
        self.e(I::I32Eqz);
        self.e(I::End);
        self.e(I::Else);
        self.e(I::I32Const(0));
        self.e(I::End);
        self.e(I::If(BlockType::Empty));
        self.take(r, r.a);
        self.e(I::Else);
        self.take(r, r.b);
        self.e(I::End);
        self.e(I::LocalGet(r.k));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(r.k));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
    }
}
