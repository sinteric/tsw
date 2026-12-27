use wasm_encoder::Instruction as I;

use crate::ir::{Expr, Lib};
use crate::layout::ma;

use super::Out;

const WEIGHTS: &[u8] = include_bytes!("../order/weights.bin");

impl<'c> Out<'c> {
    pub(crate) fn order_read(&mut self, lib: Lib, at: &'c Expr) {
        let table = self.order_table();
        self.expr(at);
        self.e(I::I32WrapI64);
        let size = if lib == Lib::OrderWord { 2 } else { 1 };
        self.e(I::I32Const(size));
        self.e(I::I32Shl);
        self.e(match lib {
            Lib::OrderWord => I::I64Load32U(ma(table, 2)),
            _ => I::I64Load16U(ma(table, 1)),
        });
    }

    fn order_table(&mut self) -> u32 {
        if let Some(at) = self.order_at {
            return at;
        }
        let at = self.data.len().next_multiple_of(4);
        self.data.resize(at, 0);
        self.data.extend_from_slice(WEIGHTS);
        *self.order_at.insert(at as u32)
    }
}
