use oxc_span::Span;
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::layout::{G_DEPTH, G_SITE, STACK_AT, TID_RAW, ma};
use crate::sites::{KIND_BITS, STACK_SLOTS, TrapKind};
use crate::types::Ty;

use super::Out;

impl Out<'_> {
    pub(crate) fn tid_of(&mut self, t: &Ty) -> i32 {
        let key = match t.plain() {
            k @ (Ty::Struct(..) | Ty::Array(..)) => k,
            _ => return TID_RAW,
        };
        let next = self.tids.len();
        let pos = *self.tid_at.entry(key.clone()).or_insert(next);
        if pos == next {
            self.tids.push(key);
        }
        1 + pos as i32
    }

    pub(crate) fn type_idx(&mut self, p: Vec<ValType>, r: Vec<ValType>) -> u32 {
        if let Some(i) = self.types.iter().position(|(a, b)| *a == p && *b == r) {
            return i as u32;
        }
        self.types.push((p, r));
        (self.types.len() - 1) as u32
    }

    pub(crate) fn block_type(&mut self, t: &Ty) -> BlockType {
        let v = t.vals();
        match v.len() {
            0 => BlockType::Empty,
            1 => BlockType::Result(v[0]),
            _ => BlockType::FunctionType(self.type_idx(vec![], v)),
        }
    }

    pub(crate) fn intern(&mut self, s: &str) -> i32 {
        if let Some(p) = self.strings.get(s) {
            return *p;
        }
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let p = self.data.len() as i32;
        self.data.extend_from_slice(&(s.len() as u32).to_le_bytes());
        self.data
            .extend_from_slice(&(s.encode_utf16().count() as u32).to_le_bytes());
        self.data.extend_from_slice(s.as_bytes());
        self.strings.insert(s.to_owned(), p);
        p
    }

    pub(crate) fn intern_dec(&mut self, bytes: [u8; 16]) -> i32 {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let p = self.data.len() as i32;
        self.data.extend_from_slice(&bytes);
        p
    }

    pub(crate) fn e(&mut self, i: I<'static>) {
        match i {
            I::Call(_) | I::CallIndirect { .. } => {
                self.calls_values |= matches!(i, I::CallIndirect { .. });
                let id = self.mark(TrapKind::Call);
                if self.call_stack && !self.in_library {
                    self.code.extend([
                        I::GlobalGet(G_DEPTH),
                        I::I32Const(STACK_SLOTS as i32 - 1),
                        I::I32And,
                        I::I32Const(2),
                        I::I32Shl,
                        I::I32Const(id),
                        I::I32Store(ma(STACK_AT, 2)),
                        I::GlobalGet(G_DEPTH),
                        I::I32Const(1),
                        I::I32Add,
                        I::GlobalSet(G_DEPTH),
                        i,
                        I::GlobalGet(G_DEPTH),
                        I::I32Const(1),
                        I::I32Sub,
                        I::GlobalSet(G_DEPTH),
                    ]);
                    return;
                }
            }
            I::Unreachable => {
                self.mark(TrapKind::Stop);
            }
            I::Block(_) | I::Loop(_) | I::If(_) => self.depth += 1,
            I::End => {
                self.depth -= 1;
                self.close_labels();
            }
            _ => {}
        }
        self.code.push(i);
    }

    pub(crate) fn mark(&mut self, kind: TrapKind) -> i32 {
        let (site, id) = self.site(self.cur_span, kind);
        self.code.extend(site);
        self.code.push(I::GlobalSet(G_SITE));
        id
    }

    pub(crate) fn site(&mut self, span: Span, kind: TrapKind) -> (Vec<I<'static>>, i32) {
        let own = crate::sites::site_value(0, kind);
        if self.in_library {
            let caller = self.caller();
            let site = vec![I::LocalGet(caller), I::I32Const(own), I::I32Or];
            return (site, own);
        }
        let id = if span.is_empty() {
            own
        } else {
            self.sites.id(span, kind)
        };
        (vec![I::I32Const(id)], id)
    }

    fn caller(&mut self) -> u32 {
        if let Some(at) = self.caller {
            return at;
        }
        let at = self.tmp(ValType::I32);
        self.caller = Some(at);
        at
    }

    pub(crate) fn note_caller(&mut self) {
        if let Some(at) = self.caller.take() {
            let kinds = (1 << KIND_BITS) - 1;
            let first = [
                I::GlobalGet(G_SITE),
                I::I32Const(!kinds),
                I::I32And,
                I::LocalSet(at),
            ];
            self.code.splice(0..0, first);
        }
    }

    pub(crate) fn trap(&mut self, kind: TrapKind) {
        self.mark(kind);
        self.code.push(I::Unreachable);
    }

    pub(crate) fn marked(&mut self, kind: TrapKind, i: I<'static>) {
        self.mark(kind);
        self.code.push(i);
    }

    pub(crate) fn new_local(&mut self, t: &Ty) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.extend(t.vals());
        idx
    }

    pub(crate) fn zero(&mut self, v: ValType) {
        self.e(match v {
            ValType::I64 => I::I64Const(0),
            ValType::F64 => I::F64Const(0.0.into()),
            ValType::F32 => I::F32Const(0.0.into()),
            _ => I::I32Const(0),
        });
    }

    pub(crate) fn get_vals(&mut self, idx: u32, t: &Ty) {
        for k in 0..t.vals().len() as u32 {
            self.e(I::LocalGet(idx + k));
        }
    }

    pub(crate) fn set_vals(&mut self, idx: u32, t: &Ty) {
        for k in (0..t.vals().len() as u32).rev() {
            self.e(I::LocalSet(idx + k));
        }
    }

    pub(crate) fn tmp(&mut self, v: ValType) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.push(v);
        idx
    }
}
