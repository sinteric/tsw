use wasm_encoder::{BlockType, Ieee32, Ieee64, Instruction as I, ValType};

use crate::ir::{Expr, FuncId, Kind, Lam, LamBody, Lib, MathOp, Stmt};
use crate::layout::{F_SLEN, ma};
use crate::mixes::unfolded;
use crate::sites::TrapKind;
use crate::types::{Num, Ty};

use super::{Label, Out};

impl<'c> Out<'c> {
    pub(crate) fn expr(&mut self, x: &'c Expr) {
        let prev = std::mem::replace(&mut self.cur_span, x.span);
        self.expr_at(x);
        self.cur_span = prev;
    }

    pub(crate) fn exprs(&mut self, xs: &'c [Expr]) {
        for x in xs {
            self.expr(x);
        }
    }

    pub(crate) fn drop_vals(&mut self, t: &Ty) {
        for _ in t.vals() {
            self.e(I::Drop);
        }
    }

    fn expr_at(&mut self, x: &'c Expr) {
        match &x.kind {
            Kind::Int(_)
            | Kind::Float(_)
            | Kind::Bool(_)
            | Kind::Str(_)
            | Kind::Dec(_)
            | Kind::Null
            | Kind::Regex(_)
            | Kind::Lit(_) => self.constant(x),
            Kind::Not(_)
            | Kind::Neg(_)
            | Kind::Flip(_)
            | Kind::Chain(..)
            | Kind::Compare(..)
            | Kind::IsNull(..)
            | Kind::NotNull(_)
            | Kind::Sure(_)
            | Kind::Truthy(_)
            | Kind::Short(_)
            | Kind::Safe(_)
            | Kind::Keyed(_)
            | Kind::All(_)
            | Kind::Any(_)
            | Kind::Pick(_)
            | Kind::OrElse(_) => self.operator(x),
            Kind::Local(id) => self.get_local(*id),
            Kind::Fit(from) if matches!(from.kind, Kind::Int(_)) && x.ty == Ty::F64 => {
                self.whole_literal(from);
            }
            Kind::Fit(from) => {
                self.expr(from);
                self.coerce(&from.ty, &x.ty);
            }
            Kind::Narrow(from, check) => {
                self.expr(from);
                self.narrow(&from.ty, &x.ty, *check);
            }
            Kind::Cast(from, to) => {
                self.expr(from);
                self.cast(&from.ty, to);
            }
            Kind::Field(on, i) => {
                self.expr(on);
                let (off, ty) = self.field_at(&on.ty, *i);
                self.load(&ty, off);
            }
            Kind::Index(on, at) => self.index_get(on, at),
            Kind::ToNum(from) => {
                self.expr(from);
                let (Ty::Num(a), Ty::Num(b)) = (&from.ty, &x.ty) else {
                    unreachable!("only a number converts to a number")
                };
                self.num_convert(*a, *b);
            }
            Kind::Object(parts) => self.object(&x.ty, parts),
            Kind::Array(pieces) => self.array(super::stmt::element(&x.ty), pieces),
            Kind::Join(parts) => self.join_parts(parts),
            Kind::Template(bits) => self.template(bits),
            Kind::Each(each) => self.each(each, &x.ty),
            Kind::Walk(w) => self.walk(w),
            Kind::Lib(lib, args) => self.lib(*lib, args, x),
            Kind::Begin(f, args) => self.begin(*f, args),
            Kind::Call(f, args) => self.call(*f, args),
            Kind::Host(h, args) => {
                self.exprs(args);
                let host = &self.hosts[*h];
                self.call_import(self.host_at[*h].idx, &host.params, &host.ret);
            }
            Kind::CallValue(f, args) => self.call_value(f, args),
            Kind::Inline(lam, args) => {
                let func = self.func.expect("a function is being written");
                let lam = &func.lams[*lam];
                self.exprs(args);
                for p in lam.params.iter().rev() {
                    let at = self.var(*p);
                    self.set_vals(at, self.local_ty(*p));
                }
                self.lam_body(lam);
            }
            Kind::Closure(f) => self.closure(*f),
            Kind::Generator(f, kept) => self.generator(*f, kept),
            Kind::IsA(on, class) => self.is_a(on, *class),
            Kind::Is(on, to) => {
                self.expr(on);
                self.holds(&on.ty, to);
            }
            Kind::TypeOf(on) => self.typeof_word(on),
            Kind::ErrorText(on) => self.error_text(on),
            Kind::After(ss, x) => self.after(ss, x),
            Kind::Listed(_) => unreachable!("a loop reads it value by value"),
            Kind::Await(_) => unreachable!("an await is a statement when it is written"),
        }
    }

    fn call(&mut self, f: FuncId, args: &'c [Expr]) {
        self.read_after(f);
        if self.fixed_read(f) || self.read_made(f) {
            return;
        }
        self.exprs(args);
        self.e(I::Call(self.fn_at[f].idx));
        self.after_call(self.throws.func(f), &self.func(f).ret);
    }

    fn after(&mut self, first: &'c [Stmt], x: &'c Expr) {
        let guarded = std::mem::replace(&mut self.guarded, true);
        self.stmts(first);
        self.expr(x);
        self.guarded = guarded;
    }

    fn constant(&mut self, x: &Expr) {
        match (&x.kind, &x.ty) {
            (Kind::Int(v), Ty::Num(n)) => self.num_const_int(*n, *v),
            (Kind::Int(v), _) => self.e(I::I32Const(*v as i32)),
            (Kind::Float(v), Ty::Num(Num::F32)) => {
                self.e(I::F32Const(Ieee32::from(*v as f32)));
            }
            (Kind::Float(v), _) => self.e(I::F64Const(Ieee64::from(*v))),
            (Kind::Bool(b), _) => self.e(I::I32Const(i32::from(*b))),
            (Kind::Str(s), _) => {
                let p = self.intern(s);
                self.e(I::I32Const(p));
            }
            (Kind::Dec(bytes), _) => {
                self.uses_dec = true;
                let p = self.intern_dec(*bytes);
                self.e(I::I32Const(p));
            }
            (Kind::Lit(k), t) => {
                let set = t.plain_lits().expect("a literal has its set");
                let id = self.lit_id(&self.t.lits[set].members[*k]);
                self.e(I::I32Const(id));
            }
            (Kind::Regex(r), Ty::Struct(st, _)) => {
                let at = self.regex_place(*r, *st);
                self.e(I::I32Const(at));
            }
            _ => {
                for v in x.ty.vals() {
                    self.zero(v);
                }
            }
        }
    }

    pub(crate) fn field_at(&self, on: &Ty, i: usize) -> (u32, Ty) {
        let st = self.t.members(on)[0];
        (self.field_off(st, i), self.t.fields(st)[i].1.clone())
    }

    pub(crate) fn tag_off(&self, u: usize) -> u32 {
        let def = &self.t.unions[u];
        let st = def.variants[0];
        let i = self.t.field_named(st, &def.tag);
        self.field_off(st, i.expect("each member has the tag"))
    }

    pub(crate) fn load(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::Null(x, _) if !x.is_ptr() => {
                let a = self.tmp(ValType::I32);
                self.e(I::LocalTee(a));
                self.load(x, off);
                self.e(I::LocalGet(a));
                self.e(I::I32Load(ma(off + 8, 2)));
            }
            Ty::Num(n) | Ty::Nums(n, _) => self.e(n.load(off)),
            Ty::Void | Ty::NullLit => self.e(I::Drop),
            Ty::Never => {
                self.e(I::Drop);
                self.trap(TrapKind::Assert);
            }
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    pub(crate) fn store(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::Null(x, _) if !x.is_ptr() => {
                let tag = self.tmp(ValType::I32);
                let v = self.new_local(x);
                let a = self.tmp(ValType::I32);
                self.e(I::LocalSet(tag));
                self.e(I::LocalSet(v));
                self.e(I::LocalTee(a));
                self.e(I::LocalGet(v));
                self.store(x, off);
                self.e(I::LocalGet(a));
                self.e(I::LocalGet(tag));
                self.e(I::I32Store(ma(off + 8, 2)));
            }
            Ty::Num(n) | Ty::Nums(n, _) => self.e(n.store(off)),
            t if t.vals().is_empty() => self.e(I::Drop),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    fn index_get(&mut self, on: &'c Expr, at: &'c Expr) {
        let el = super::stmt::element(&on.ty);
        self.expr(on);
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        self.expr(at);
        let ix = self.tmp(ValType::I64);
        self.e(I::LocalSet(ix));
        let inside = self.tmp(ValType::I32);
        self.e(I::LocalGet(ix));
        self.e(I::LocalGet(arr));
        self.e(I::I64Load32U(ma(0, 2)));
        self.e(I::I64LtU);
        self.e(I::LocalSet(inside));
        self.index_addr(arr, ix, el);
        self.e(I::I32Const(crate::layout::ZERO_ADDR));
        self.e(I::LocalGet(inside));
        self.e(I::Select);
        self.load(el, 0);
        match el {
            Ty::Null(x, _) if !x.is_ptr() => {
                let tag = self.tmp(ValType::I32);
                self.e(I::LocalSet(tag));
                for v in x.vals() {
                    self.zero(v);
                }
                self.e(I::LocalGet(inside));
                self.e(I::Select);
                self.e(I::LocalGet(tag));
                self.e(I::LocalGet(inside));
                self.e(I::I32And);
            }
            t if t.scalar_vt().is_some() => self.e(I::LocalGet(inside)),
            _ => {}
        }
    }

    fn narrow(&mut self, from: &Ty, to: &Ty, check: bool) {
        match (&unfolded(from), &unfolded(to)) {
            (from, Ty::Never) => {
                self.drop_vals(from);
                self.trap(TrapKind::Assert);
            }
            (Ty::Null(t, _), Ty::NullLit) => self.is_nothing(t, check),
            (Ty::Null(a, _), Ty::Null(b, _)) if matches!(**a, Ty::Mix(..)) && a != b => {
                self.mix_or_null(a, b, check);
            }
            (Ty::Null(a, _), Ty::Null(b, _)) if check && a != b => {
                let p = self.tmp(ValType::I32);
                self.e(I::LocalTee(p));
                self.e(I::If(BlockType::Empty));
                self.e(I::LocalGet(p));
                self.narrow(a, b, check);
                self.e(I::Drop);
                self.e(I::End);
                self.e(I::LocalGet(p));
            }
            (Ty::Null(a, _), b) if !matches!(b, Ty::Null(..)) => {
                self.not_null(a, check);
                self.narrow(a, b, check);
            }
            (Ty::Mix(..), to) => self.part_of_mix(from, to, check),
            (Ty::Union(..) | Ty::Cases(..), Ty::Struct(..) | Ty::Cases(..)) if check => {
                let p = self.tmp(ValType::I32);
                self.e(I::LocalTee(p));
                self.holds(from, to);
                self.stop_if_zero();
                self.e(I::LocalGet(p));
            }
            (Ty::Made, to) if check => self.cast(&Ty::Made, to),
            (from @ Ty::Struct(..), to @ Ty::Struct(st, _)) if check && from != to => {
                self.still_a(*st);
            }
            _ => {}
        }
    }

    pub(crate) fn is_nothing(&mut self, t: &Ty, check: bool) {
        if check {
            self.e(I::I32Eqz);
            self.stop_if_zero();
        } else {
            self.e(I::Drop);
        }
        if !t.is_ptr() {
            self.e(I::Drop);
        }
    }

    pub(crate) fn there(&mut self, t: &Ty) {
        let Ty::Null(t, _) = t else {
            unreachable!("only a nullable value is asserted")
        };
        self.not_null(t, true);
    }

    fn not_null(&mut self, t: &Ty, check: bool) {
        if !check {
            if !t.is_ptr() {
                self.e(I::Drop);
            }
            return;
        }
        if t.is_ptr() {
            let p = self.tmp(ValType::I32);
            self.e(I::LocalTee(p));
            self.stop_if_zero();
            self.e(I::LocalGet(p));
        } else {
            self.stop_if_zero();
        }
    }

    pub(crate) fn stop_if_zero(&mut self) {
        self.e(I::I32Eqz);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Assert);
        self.e(I::End);
    }

    pub(crate) fn is_of_kinds(&mut self, u: usize, to: &Ty) {
        let kept = self.t.members(to);
        let all = self.kind_ids(u);
        let kept = self.t.cases_of(u, |st| kept.contains(&st));
        let ids: Vec<i32> = kept.into_iter().map(|v| all[v]).collect();
        let tag = self.tmp(ValType::I32);
        self.e(I::I32Load(ma(self.tag_off(u), 2)));
        self.e(I::LocalSet(tag));
        self.is_one_of(tag, &ids);
    }

    pub(crate) fn lam_body(&mut self, lam: &'c Lam) {
        let guarded = std::mem::replace(&mut self.guarded, true);
        match &lam.body {
            LamBody::Value(x) => {
                self.expr(x);
                if lam.ret == Ty::Void {
                    self.drop_vals(&x.ty);
                }
            }
            LamBody::Block(ss) => {
                let bt = self.block_type(&lam.ret);
                self.e(I::Block(bt));
                self.label(Label::Ret);
                self.in_lams += 1;
                self.stmts(ss);
                self.in_lams -= 1;
                if lam.ret != Ty::Void {
                    self.e(I::Unreachable);
                }
                self.e(I::End);
            }
        }
        self.guarded = guarded;
    }

    fn lib(&mut self, lib: Lib, args: &'c [Expr], x: &Expr) {
        match lib {
            Lib::Length => {
                self.look_at(&args[0]);
                self.e(if args[0].ty == Ty::Str {
                    I::Call(self.fb + F_SLEN)
                } else {
                    I::I64Load32U(ma(0, 2))
                });
            }
            Lib::Push => {
                let arr = self.push(&args[0], &args[1]);
                self.e(I::LocalGet(arr));
                self.e(I::I64Load32U(ma(0, 2)));
            }
            Lib::At => self.element_at(&args[0], &args[1]),
            Lib::Put => self.put(&args[0], &args[1], &args[2]),
            Lib::Resize => self.resize(&args[0], &args[1]),
            Lib::Copy => self.copy_elements(args),
            Lib::Hash => self.key_hash(&args[0]),
            Lib::Same => self.same_key(&args[0], &args[1]),
            Lib::Key => self.key_kept(&args[0]),
            Lib::Forget => self.forget(args),
            Lib::Rank => self.rank(&args[0]),
            Lib::Found => self.found(args),
            Lib::Spend => self.spend(),
            Lib::Resume => self.resume(&args[0]),
            Lib::Turns | Lib::Turn | Lib::Answer | Lib::Answered => self.turns(lib, args),
            Lib::Wake => self.wake(&args[0]),
            Lib::Given => self.given_by(&args[0], &x.ty),
            Lib::Whole => {
                self.expr(&args[0]);
                self.as_whole(args[0].ty.num().expect("a number is made whole"));
            }
            Lib::ToBits => {
                self.expr(&args[0]);
                self.e(I::I64ReinterpretF64);
            }
            Lib::FromBits => {
                self.expr(&args[0]);
                self.e(I::F64ReinterpretI64);
            }
            Lib::Bytes(op) => self.byte_op(op, args),
            Lib::OrderWord | Lib::OrderHalf => self.order_read(lib, &args[0]),
            Lib::Includes => self.array_search(&args[0], &args[1], true),
            Lib::IndexOf => self.array_search(&args[0], &args[1], false),
            Lib::Slice => self.array_slice(args),
            Lib::Reverse => self.array_reverse(&args[0], false),
            Lib::ToReversed => self.array_reverse(&args[0], true),
            Lib::JoinArray => self.join_array(args),
            Lib::Text(op) => self.string_op(op, args),
            Lib::Dec(op) => self.decimal_op(op, args),
            Lib::ParseInt | Lib::Fixed | Lib::Places => {
                self.exprs(args);
                self.number_text(lib);
            }
            Lib::Math(op) => {
                let n = x.num().expect("Math works on numbers");
                self.expr(&args[0]);
                if args.len() == 1 && !matches!(op, MathOp::Min | MathOp::Max) {
                    self.math(op, n);
                }
                for a in &args[1..] {
                    self.expr(a);
                    self.math(op, n);
                }
            }
            Lib::Divide => {
                self.exprs(args);
                self.int_divide(x.num().expect("idiv works on integers"));
            }
            Lib::Assert => {
                self.exprs(args);
                self.e(I::I32Eqz);
                self.e(I::If(BlockType::Empty));
                self.trap(TrapKind::Assert);
                self.e(I::End);
            }
            Lib::Drop => {
                self.exprs(args);
                let Ty::Res(r) = args[0].ty else {
                    unreachable!("only a resource is dropped")
                };
                let host = self.t.resources[r].drop;
                self.e(I::Call(self.host_at[host].idx));
            }
        }
    }

    pub(crate) fn flip(&mut self, n: Num) {
        self.num_const_int(n, if n.signed() { -1 } else { n.max() });
        self.e(if n.wide() { I::I64Xor } else { I::I32Xor });
    }
}
