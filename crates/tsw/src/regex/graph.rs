use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::set::Set;
use super::tree::{Assert, Look, Node, Repeat};

pub(super) type Id = usize;

const MOST: usize = 4000;
const FEW: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Next {
    still: Id,
    moved: Id,
}

impl Next {
    fn both(id: Id) -> Next {
        Next {
            still: id,
            moved: id,
        }
    }
}

pub(super) struct Run {
    pub(super) set: Set,
    pub(super) min: u32,
    pub(super) max: Option<u32>,
    pub(super) greedy: bool,
}

pub(super) enum Op {
    Fail,
    Match,
    Char {
        set: Set,
        ahead: bool,
        next: Id,
    },
    Assert(Assert, Id),
    Save(u32, Id),
    Clear(std::ops::Range<u32>, Id),
    Split(Id, Id),
    Run(Rc<Run>, Id),
    Again {
        run: Rc<Run>,
        next: Id,
    },
    Look {
        look: usize,
        not: bool,
        inner: Id,
        next: Id,
    },
    Found {
        look: usize,
    },
    Back {
        group: u32,
        ahead: bool,
        next: Id,
    },
    Open,
}

pub(super) struct Graph {
    pub(super) ops: Vec<Op>,
    pub(super) entry: Id,
    pub(super) looks: Vec<LookAt>,
    pub(super) groups: u32,
    pub(super) again: HashMap<Id, Id>,
}

#[derive(Clone, Copy)]
pub(super) struct LookAt {
    pub(super) not: bool,
    pub(super) next: Id,
}

pub(super) struct TooBig;

type Made<T> = Result<T, TooBig>;

pub(super) const FAIL: Id = 0;
const MATCH: Id = 1;

impl Graph {
    pub(super) fn of(node: &Node, groups: u32) -> Made<Graph> {
        let mut g = Graph {
            ops: vec![Op::Fail, Op::Match],
            entry: MATCH,
            looks: vec![],
            groups,
            again: HashMap::new(),
        };
        g.entry = g.node(node, true, Next::both(MATCH))?.still;
        g.shorten()?;
        Ok(g)
    }

    fn shorten(&mut self) -> Made<()> {
        for id in 0..self.ops.len() {
            let Op::Run(run, next) = &self.ops[id] else {
                continue;
            };
            let (run, next) = (Rc::clone(run), *next);
            if self.possessive(&run, next) {
                continue;
            }
            let again = self.push(Op::Again { run, next })?;
            self.again.insert(id, again);
        }
        Ok(())
    }

    fn possessive(&self, run: &Run, next: Id) -> bool {
        run.max == Some(run.min) || run.greedy && !self.first(next).set.meets(&run.set)
    }

    fn push(&mut self, op: Op) -> Made<Id> {
        if self.ops.len() >= MOST {
            return Err(TooBig);
        }
        self.ops.push(op);
        Ok(self.ops.len() - 1)
    }

    fn each(&mut self, next: Next, op: impl Fn(Id) -> Op) -> Made<Next> {
        let moved = self.push(op(next.moved))?;
        let still = if next.still == next.moved {
            moved
        } else {
            self.push(op(next.still))?
        };
        Ok(Next { still, moved })
    }

    fn node(&mut self, node: &Node, ahead: bool, next: Next) -> Made<Next> {
        match node {
            Node::Empty => Ok(next),
            Node::Set(set) if set.is_empty() => Ok(Next::both(FAIL)),
            Node::Set(set) => Ok(Next::both(self.push(Op::Char {
                set: set.clone(),
                ahead,
                next: next.moved,
            })?)),
            Node::Seq(all) if ahead => {
                let mut parts = all.iter().rev();
                parts.try_fold(next, |next, n| self.node(n, ahead, next))
            }
            Node::Seq(all) => all
                .iter()
                .try_fold(next, |next, n| self.node(n, ahead, next)),
            Node::Alt(all) => {
                let made: Vec<Next> = all
                    .iter()
                    .map(|n| self.node(n, ahead, next))
                    .collect::<Made<_>>()?;
                let mut ways = made.into_iter().rev();
                let last = ways.next().unwrap_or(next);
                ways.try_fold(last, |rest, way| self.split(way, rest))
            }
            Node::Repeat(r) => self.repeat(r, ahead, next),
            Node::Group(index, inner) => {
                let (first, last) = (index * 2, index * 2 + 1);
                let (enter, leave) = if ahead { (first, last) } else { (last, first) };
                let next = self.each(next, |id| Op::Save(leave, id))?;
                let next = self.node(inner, ahead, next)?;
                self.each(next, |id| Op::Save(enter, id))
            }
            Node::Assert(a) => self.each(next, |id| Op::Assert(a.clone(), id)),
            Node::Look(l) => self.look(l, next),
            Node::Back(group) => self.each(next, |id| Op::Back {
                group: *group,
                ahead,
                next: id,
            }),
        }
    }

    fn split(&mut self, first: Next, second: Next) -> Made<Next> {
        let moved = self.push(Op::Split(first.moved, second.moved))?;
        let still = if first.still == first.moved && second.still == second.moved {
            moved
        } else {
            self.push(Op::Split(first.still, second.still))?
        };
        Ok(Next { still, moved })
    }

    fn look(&mut self, l: &Look, next: Next) -> Made<Next> {
        let moved = self.one_look(l, next.moved)?;
        let still = if next.still == next.moved {
            moved
        } else {
            self.one_look(l, next.still)?
        };
        Ok(Next { still, moved })
    }

    fn one_look(&mut self, l: &Look, next: Id) -> Made<Id> {
        let look = self.looks.len();
        self.looks.push(LookAt { not: l.not, next });
        let found = self.push(Op::Found { look })?;
        let inner = self.node(&l.node, l.ahead, Next::both(found))?.still;
        self.push(Op::Look {
            look,
            not: l.not,
            inner,
            next,
        })
    }

    fn repeat(&mut self, r: &Repeat, ahead: bool, next: Next) -> Made<Next> {
        if let Node::Set(set) = &r.node
            && ahead
            && (r.min > 0 || next.still == next.moved)
            && !(set.is_empty() || !r.greedy && r.max.is_some())
        {
            if r.max == Some(r.min) && r.min <= FEW {
                return self.few(set, r.min, next.moved);
            }
            let run = Rc::new(Run {
                set: set.clone(),
                min: r.min,
                max: r.max,
                greedy: r.greedy,
            });
            return Ok(Next::both(self.push(Op::Run(run, next.moved))?));
        }
        let rest = match r.max {
            None => self.star(r, ahead, next)?,
            Some(max) => (r.min..max).try_fold(next, |rest, _| {
                let body = self.round(
                    r,
                    ahead,
                    Next {
                        still: FAIL,
                        ..rest
                    },
                )?;
                self.choose(r, body, next)
            })?,
        };
        (0..r.min).try_fold(rest, |rest, _| self.round(r, ahead, rest))
    }

    fn few(&mut self, set: &Set, count: u32, next: Id) -> Made<Next> {
        let last = (0..count).try_fold(next, |next, _| {
            self.push(Op::Char {
                set: set.clone(),
                ahead: true,
                next,
            })
        })?;
        Ok(Next::both(last))
    }

    fn round(&mut self, r: &Repeat, ahead: bool, next: Next) -> Made<Next> {
        let entry = self.node(&r.node, ahead, next)?;
        if r.groups.is_empty() {
            return Ok(entry);
        }
        let slots = r.groups.start * 2..r.groups.end * 2;
        self.each(entry, |id| Op::Clear(slots.clone(), id))
    }

    fn choose(&mut self, r: &Repeat, body: Next, skip: Next) -> Made<Next> {
        let body = Next::both(body.still);
        if r.greedy {
            self.split(body, skip)
        } else {
            self.split(skip, body)
        }
    }

    fn star(&mut self, r: &Repeat, ahead: bool, next: Next) -> Made<Next> {
        let head = self.push(Op::Open)?;
        let round = Next {
            still: FAIL,
            moved: head,
        };
        let body = self.round(r, ahead, round)?.still;
        let ways = |skip: Id| {
            if r.greedy {
                Op::Split(body, skip)
            } else {
                Op::Split(skip, body)
            }
        };
        self.ops[head] = ways(next.moved);
        let still = if next.still == next.moved {
            head
        } else {
            self.push(ways(next.still))?
        };
        Ok(Next { still, moved: head })
    }

    pub(super) fn after(&self, id: Id) -> Vec<Id> {
        match &self.ops[id] {
            Op::Fail | Op::Match | Op::Open => vec![],
            Op::Char { next, .. }
            | Op::Assert(_, next)
            | Op::Save(_, next)
            | Op::Clear(_, next)
            | Op::Run(_, next)
            | Op::Again { next, .. }
            | Op::Back { next, .. } => vec![*next],
            Op::Split(a, b) => vec![*a, *b],
            Op::Look {
                inner,
                next,
                not: true,
                ..
            } => vec![*inner, *next],
            Op::Look { inner, .. } => vec![*inner],
            Op::Found { look } => {
                let at = self.looks[*look];
                if at.not { vec![] } else { vec![at.next] }
            }
        }
    }

    pub(super) fn anchored(&self, id: Id) -> bool {
        let mut seen = HashSet::new();
        let mut todo = vec![id];
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            match &self.ops[id] {
                Op::Fail | Op::Assert(Assert::Start, _) => {}
                Op::Save(_, next) | Op::Clear(_, next) | Op::Assert(_, next) => todo.push(*next),
                Op::Split(a, b) => todo.extend([*a, *b]),
                _ => return false,
            }
        }
        true
    }

    pub(super) fn first(&self, id: Id) -> First {
        let mut out = First::default();
        let mut seen = HashSet::new();
        let mut todo = vec![id];
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            match &self.ops[id] {
                Op::Fail | Op::Open => {}
                Op::Char { set, .. } => out.set = out.set.or(set),
                Op::Assert(Assert::End, _) => out.at_end = true,
                Op::Match | Op::Back { .. } | Op::Found { .. } => return First::any(),
                Op::Run(run, next) | Op::Again { run, next } => {
                    out.set = out.set.or(&run.set);
                    if run.min == 0 {
                        todo.push(*next);
                    }
                }
                Op::Look { next, .. } => todo.push(*next),
                Op::Assert(_, next) | Op::Save(_, next) | Op::Clear(_, next) => todo.push(*next),
                Op::Split(a, b) => todo.extend([*a, *b]),
            }
        }
        out
    }
}

#[derive(Default)]
pub(super) struct First {
    pub(super) set: Set,
    pub(super) at_end: bool,
}

impl First {
    fn any() -> First {
        First {
            set: Set::all(),
            at_end: true,
        }
    }
}
