use oxc_span::Span;
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use super::Out;
use super::groups::groups;
use crate::layout::{G_BUDGET, G_SITE};
use crate::sites::TrapKind;

#[derive(Clone)]
pub(crate) struct Made {
    calls: Vec<u32>,
    indirect: bool,
    user: Option<UserBody>,
}

#[derive(Clone)]
struct UserBody {
    span: Span,
    locals: Vec<ValType>,
}

impl Made {
    pub(crate) fn of(
        code: &[I<'static>],
        locals: &[ValType],
        entry: Option<Span>,
        wakes: usize,
    ) -> Made {
        let mut calls = vec![];
        let mut indirect = 0;
        for i in code {
            match i {
                I::Call(f) => calls.push(*f),
                I::CallIndirect { .. } => indirect += 1,
                _ => {}
            }
        }
        Made {
            calls,
            indirect: indirect > wakes,
            user: entry.map(|span| UserBody {
                span,
                locals: locals.to_vec(),
            }),
        }
    }
}

impl Out<'_> {
    pub(crate) fn spend(&mut self) {
        self.spend_at(self.cur_span);
    }

    pub(crate) fn spend_round(&mut self) {
        if !self.in_library {
            self.spend();
        }
    }

    pub(crate) fn spend_at(&mut self, span: Span) {
        let check = self.spend_code(span);
        self.code.extend(check);
    }

    fn spend_code(&mut self, span: Span) -> Vec<I<'static>> {
        let (site, _) = self.site(span, TrapKind::Budget);
        let mut out = vec![I::GlobalGet(G_BUDGET), I::I64Eqz, I::If(BlockType::Empty)];
        out.extend(site);
        out.extend([
            I::GlobalSet(G_SITE),
            I::Unreachable,
            I::End,
            I::GlobalGet(G_BUDGET),
            I::I64Const(1),
            I::I64Sub,
            I::GlobalSet(G_BUDGET),
        ]);
        out
    }

    pub(crate) fn spend_on_entry(
        &mut self,
        base: u32,
        lifts_from: usize,
        made: Vec<Option<Made>>,
        bodies: &mut [WFunction],
    ) {
        let n = made.len();
        let adj: Vec<Vec<usize>> = made
            .iter()
            .map(|m| {
                let Some(m) = m else {
                    return vec![];
                };
                let mut out: Vec<usize> = m
                    .calls
                    .iter()
                    .filter_map(|&f| f.checked_sub(base))
                    .map(|k| k as usize)
                    .filter(|&k| k < n)
                    .collect();
                if m.indirect || m.calls.iter().any(|&f| f < self.fb) {
                    out.extend(lifts_from..n);
                }
                out
            })
            .collect();
        let on_cycle = cyclic(&adj);
        self.in_library = false;
        for (k, m) in made.into_iter().enumerate() {
            let Some(UserBody { span, locals }) = m.and_then(|m| m.user) else {
                continue;
            };
            if !on_cycle[k] {
                continue;
            }
            let mut f = WFunction::new(locals.iter().map(|v| (1u32, *v)));
            let head = f.byte_len();
            for i in &self.spend_code(span) {
                f.instruction(i);
            }
            let body = std::mem::replace(&mut bodies[k], f).into_raw_body();
            bodies[k].raw(body.into_iter().skip(head));
        }
    }
}

fn cyclic(adj: &[Vec<usize>]) -> Vec<bool> {
    let mut out = vec![false; adj.len()];
    for group in groups(adj) {
        let looped = group.len() > 1 || group.iter().any(|v| adj[*v].contains(v));
        for v in group {
            out[v] = looped;
        }
    }
    out
}
