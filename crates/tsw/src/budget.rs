use oxc_span::Span;
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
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
    code: Vec<I<'static>>,
}

impl Made {
    pub(crate) fn of(code: &[I<'static>], locals: &[ValType], entry: Option<Span>) -> Made {
        let mut calls = vec![];
        let mut indirect = false;
        for i in code {
            match i {
                I::Call(f) => calls.push(*f),
                I::CallIndirect { .. } => indirect = true,
                _ => {}
            }
        }
        Made {
            calls,
            indirect,
            user: entry.map(|span| UserBody {
                span,
                locals: locals.to_vec(),
                code: code.to_vec(),
            }),
        }
    }
}

impl Cx<'_> {
    pub(crate) fn spend(&mut self) {
        self.spend_at(self.cur_span);
    }

    pub(crate) fn spend_at(&mut self, span: Span) {
        let check = self.spend_code(span);
        self.code.extend(check);
    }

    fn spend_code(&self, span: Span) -> Vec<I<'static>> {
        let site = if span.is_empty() {
            crate::sites::site_value(0, TrapKind::Budget)
        } else {
            self.sites.borrow_mut().id(span, TrapKind::Budget)
        };
        vec![
            I::GlobalGet(G_BUDGET),
            I::I64Eqz,
            I::If(BlockType::Empty),
            I::I32Const(site),
            I::GlobalSet(G_SITE),
            I::Unreachable,
            I::End,
            I::GlobalGet(G_BUDGET),
            I::I64Const(1),
            I::I64Sub,
            I::GlobalSet(G_BUDGET),
        ]
    }

    pub(crate) fn spend_on_entry(
        &self,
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
        for (k, m) in made.into_iter().enumerate() {
            let Some(UserBody { span, locals, code }) = m.and_then(|m| m.user) else {
                continue;
            };
            if !on_cycle[k] {
                continue;
            }
            let mut f = WFunction::new(locals.iter().map(|v| (1u32, *v)));
            for i in self.spend_code(span).iter().chain(&code) {
                f.instruction(i);
            }
            bodies[k] = f;
        }
    }
}

fn cyclic(adj: &[Vec<usize>]) -> Vec<bool> {
    let n = adj.len();
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut stack = vec![];
    let mut out = vec![false; n];
    let mut next = 0usize;
    for root in 0..n {
        if index[root] != usize::MAX {
            continue;
        }
        let mut work = vec![(root, 0usize)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(top) = work.last_mut() {
            let v = top.0;
            if let Some(&w) = adj[v].get(top.1) {
                top.1 += 1;
                if index[w] == usize::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    work.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            work.pop();
            if let Some(&(u, _)) = work.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                let scc = pop_component(&mut stack, &mut on_stack, v);
                let looped = scc.len() > 1 || adj[v].contains(&v);
                for w in scc {
                    out[w] = looped;
                }
            }
        }
    }
    out
}

fn pop_component(stack: &mut Vec<usize>, on_stack: &mut [bool], root: usize) -> Vec<usize> {
    let mut scc = vec![];
    while let Some(w) = stack.pop() {
        on_stack[w] = false;
        scc.push(w);
        if w == root {
            break;
        }
    }
    scc
}
