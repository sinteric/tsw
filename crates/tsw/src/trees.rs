use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::kinds::Kinds;
use crate::wit::{Field, FuncType, Wit};

pub const MAX_DEEP: u32 = 128;

#[derive(Clone, Debug)]
pub struct Tree {
    defs: Arc<[Wit]>,
    at: usize,
}

impl Tree {
    pub fn defs(&self) -> &[Wit] {
        &self.defs
    }

    pub fn at(&self) -> usize {
        self.at
    }

    pub fn def(&self) -> &Wit {
        &self.defs[self.at]
    }

    pub fn body(&self) -> Wit {
        self.close(self.def())
    }

    pub fn close(&self, w: &Wit) -> Wit {
        renamed(w, &mut |i| Wit::Tree(self.beside(i as usize)))
    }

    pub fn all(&self) -> impl Iterator<Item = Tree> {
        (0..self.defs.len()).map(|at| self.beside(at))
    }

    pub(crate) fn table(&self) -> &Arc<[Wit]> {
        &self.defs
    }

    pub(crate) fn whole(defs: &[Wit]) -> bool {
        defs.iter().all(|w| is_compound(w) && within(w, defs.len()))
    }

    pub(crate) fn among(defs: &Arc<[Wit]>, at: usize) -> Option<Tree> {
        (at < defs.len()).then(|| Tree {
            defs: Arc::clone(defs),
            at,
        })
    }

    fn beside(&self, at: usize) -> Tree {
        Tree {
            defs: Arc::clone(&self.defs),
            at,
        }
    }

    pub(crate) fn with_nodes(&self, to: &mut dyn FnMut(Tree) -> Wit) -> Wit {
        renamed(self.def(), &mut |i| to(self.beside(i as usize)))
    }

    pub(crate) fn loops_past(&self, stop: &dyn Fn(&Tree) -> bool) -> bool {
        let n = self.defs.len();
        let mut after: Vec<Vec<usize>> = vec![vec![]; n];
        let mut seen = vec![false; n];
        let mut left = vec![self.at];
        while let Some(i) = left.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            nodes(&self.defs[i], &mut after[i]);
            after[i].retain(|j| !stop(&self.beside(*j)));
            left.extend(&after[i]);
        }
        (0..n).any(|i| seen[i] && walk(&after, i)[i])
    }

    pub fn same_table(&self, other: &Tree) -> bool {
        Arc::ptr_eq(&self.defs, &other.defs)
    }

    pub fn same_place(&self, other: &Tree) -> bool {
        self.at == other.at && self.same_table(other)
    }

    fn defs_in_order(&self) -> Vec<Wit> {
        let order = reached(&self.defs, self.at);
        let place: HashMap<usize, u32> = order.iter().copied().zip(0..).collect();
        let mut moved = |i: u32| Wit::Node(place[&(i as usize)]);
        let all = order.iter();
        all.map(|i| renamed(&self.defs[*i], &mut moved)).collect()
    }
}

impl PartialEq for Tree {
    fn eq(&self, other: &Tree) -> bool {
        self.same_place(other)
            || self.defs.len() == other.defs.len() && self.defs_in_order() == other.defs_in_order()
    }
}

impl Eq for Tree {}

impl Hash for Tree {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.defs.len().hash(state);
    }
}

fn is_compound(w: &Wit) -> bool {
    matches!(
        w,
        Wit::Record(_) | Wit::Tagged(..) | Wit::Tuple(_) | Wit::Union(_)
    )
}

pub(crate) fn loops_bare(defs: &[Wit], at: usize) -> bool {
    let after = defs.iter().map(|w| {
        let mut to = vec![];
        if !matches!(w, Wit::Record(_) | Wit::Tagged(..)) {
            nodes(w, &mut to);
        }
        to
    });
    walk(&after.collect::<Vec<_>>(), at)[at]
}

fn within(w: &Wit, n: usize) -> bool {
    match w {
        Wit::Node(i) => (*i as usize) < n,
        Wit::Tree(_) => true,
        w => w.parts().into_iter().all(|w| within(w, n)),
    }
}

fn renamed(w: &Wit, to: &mut dyn FnMut(u32) -> Wit) -> Wit {
    match w {
        Wit::Node(i) => to(*i),
        w => w.each(&mut |w| renamed(w, to)),
    }
}

fn nodes(w: &Wit, out: &mut Vec<usize>) {
    match w {
        Wit::Node(i) => out.push(*i as usize),
        Wit::Tree(_) => {}
        w => w.parts().into_iter().for_each(|w| nodes(w, out)),
    }
}

fn reached(defs: &[Wit], from: usize) -> Vec<usize> {
    let mut order = vec![];
    let mut seen = vec![false; defs.len()];
    let mut left = vec![from];
    while let Some(i) = left.pop() {
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        order.push(i);
        let from = left.len();
        nodes(&defs[i], &mut left);
        left[from..].reverse();
    }
    order
}

impl Wit {
    pub fn parts(&self) -> Vec<&Wit> {
        fn types(fs: &[Field]) -> impl Iterator<Item = &Wit> {
            fs.iter().map(|f| &f.ty)
        }
        match self {
            Wit::List(w) | Wit::Option(w) | Wit::Set(w) => vec![w],
            Wit::Tuple(ws) => ws.iter().collect(),
            Wit::Map(_, k, v) => vec![k, v],
            Wit::Record(fs) => types(fs).collect(),
            Wit::Tagged(_, _, cs) => cs.iter().flat_map(|(_, fs)| types(fs)).collect(),
            Wit::Func(f) => types(&f.params).chain(&f.result).collect(),
            Wit::Union(kinds) => kinds.members().iter().collect(),
            Wit::Tree(t) => t.defs().iter().collect(),
            _ => vec![],
        }
    }

    pub(crate) fn each(&self, f: &mut dyn FnMut(&Wit) -> Wit) -> Wit {
        let mut fields =
            |fs: &[Field]| -> Vec<Field> { fs.iter().map(|x| x.map(&mut *f)).collect() };
        match self {
            Wit::Record(fs) => Wit::Record(fields(fs)),
            Wit::Tagged(n, tag, cs) => {
                let cases = cs.iter().map(|(k, fs)| (k.clone(), fields(fs)));
                Wit::Tagged(n.clone(), tag.clone(), cases.collect())
            }
            Wit::Func(x) => Wit::Func(Box::new(FuncType {
                params: fields(&x.params),
                result: x.result.as_ref().map(f),
                is_async: x.is_async,
            })),
            Wit::List(w) => Wit::List(Box::new(f(w))),
            Wit::Option(w) => Wit::Option(Box::new(f(w))),
            Wit::Set(w) => Wit::Set(Box::new(f(w))),
            Wit::Tuple(ws) => Wit::Tuple(ws.iter().map(f).collect()),
            Wit::Map(kind, k, v) => Wit::Map(*kind, Box::new(f(k)), Box::new(f(v))),
            Wit::Union(kinds) => {
                Wit::Union(Kinds::in_order(kinds.members().iter().map(f).collect()))
            }
            w => w.clone(),
        }
    }

    pub fn with_defs(&self, defs: &[Wit]) -> Option<Wit> {
        if !self.mentions_types() {
            return Some(self.clone());
        }
        let mut graph = Graph::default();
        let root = graph.add(self, &mut Scope::over(defs))?;
        graph.close(&[root]).pop()
    }

    pub fn close_all(defs: &[Wit]) -> Option<Vec<Wit>> {
        let mut graph = Graph::default();
        let mut scope = Scope::over(defs);
        let roots = (0..defs.len() as u32).map(|i| graph.add(&Wit::Node(i), &mut scope));
        let roots = roots.collect::<Option<Vec<_>>>()?;
        Some(graph.close(&roots))
    }

    pub(crate) fn settled(&self) -> Wit {
        let closed = self.with_defs(&[]);
        closed.expect("a whole type names nothing outside it")
    }

    fn mentions_types(&self) -> bool {
        matches!(self, Wit::Node(_) | Wit::Tree(_))
            || self.parts().into_iter().any(Wit::mentions_types)
    }

    pub fn opened(&self) -> Cow<'_, Wit> {
        match self {
            Wit::Tree(t) => Cow::Owned(t.body()),
            w => Cow::Borrowed(w),
        }
    }
}

#[derive(Default)]
pub struct Pairs(Vec<(Tree, Tree)>);

impl Pairs {
    pub fn met(&mut self, a: &Wit, b: &Wit) -> bool {
        let (Wit::Tree(a), Wit::Tree(b)) = (a, b) else {
            return false;
        };
        let met = |(x, y): &(Tree, Tree)| x.same_place(a) && y.same_place(b);
        if self.0.iter().any(met) {
            return true;
        }
        self.0.push((a.clone(), b.clone()));
        false
    }
}

struct Scope<'d> {
    defs: &'d [Wit],
    placed: Vec<Option<u32>>,
    open: Vec<usize>,
}

impl Scope<'_> {
    fn over(defs: &[Wit]) -> Scope<'_> {
        Scope {
            defs,
            placed: vec![None; defs.len()],
            open: vec![],
        }
    }
}

#[derive(Default)]
struct Graph {
    bodies: Vec<Wit>,
    taken: Vec<(Arc<[Wit]>, u32)>,
}

impl Graph {
    fn add(&mut self, w: &Wit, scope: &mut Scope<'_>) -> Option<Wit> {
        match w {
            Wit::Tree(t) => self.take(t),
            Wit::Node(i) => {
                let i = *i as usize;
                let defs = scope.defs;
                let def = defs.get(i)?;
                if is_compound(def) {
                    if let Some(at) = scope.placed[i] {
                        return Some(Wit::Node(at));
                    }
                    let at = self.room();
                    scope.placed[i] = Some(at);
                    return self.fill(at, def, scope);
                }
                if scope.open.contains(&i) {
                    return None;
                }
                scope.open.push(i);
                let done = self.add(def, scope);
                scope.open.pop();
                done
            }
            w if is_compound(w) => {
                let at = self.room();
                self.fill(at, w, scope)
            }
            w => self.inside(w, scope),
        }
    }

    fn take(&mut self, t: &Tree) -> Option<Wit> {
        let at = t.at as u32;
        if let Some((_, from)) = self.taken.iter().find(|(d, _)| Arc::ptr_eq(d, &t.defs)) {
            return Some(Wit::Node(from + at));
        }
        let from = self.bodies.len() as u32;
        self.taken.push((Arc::clone(&t.defs), from));
        let rooms = t.defs.iter().map(|_| Some(self.room())).collect();
        let mut scope = Scope {
            defs: &t.defs,
            placed: rooms,
            open: vec![],
        };
        for (at, def) in (from..).zip(&*t.defs) {
            self.fill(at, def, &mut scope)?;
        }
        Some(Wit::Node(from + at))
    }

    fn room(&mut self) -> u32 {
        self.bodies.push(Wit::Bool);
        (self.bodies.len() - 1) as u32
    }

    fn fill(&mut self, at: u32, w: &Wit, scope: &mut Scope<'_>) -> Option<Wit> {
        self.bodies[at as usize] = match w {
            Wit::Union(kinds) => {
                let sorted = Kinds::with_defs(kinds.members(), scope.defs);
                self.inside(&Wit::Union(sorted), scope)?
            }
            w => self.inside(w, scope)?,
        };
        Some(Wit::Node(at))
    }

    fn inside(&mut self, w: &Wit, scope: &mut Scope<'_>) -> Option<Wit> {
        let mut whole = true;
        let made = w.each(&mut |w| {
            let done = self.add(w, scope);
            whole &= done.is_some();
            done.unwrap_or(Wit::Bool)
        });
        whole.then_some(made)
    }

    fn classes(&self) -> Vec<u32> {
        let mut class = vec![0; self.bodies.len()];
        let mut count = 1;
        loop {
            let mut own: HashMap<Wit, u32> = HashMap::new();
            let next = self.bodies.iter().map(|w| {
                let seen = renamed(w, &mut |i| Wit::Node(class[i as usize]));
                let next = own.len() as u32;
                *own.entry(seen).or_insert(next)
            });
            class = next.collect();
            if own.len() == count {
                return class;
            }
            count = own.len();
        }
    }

    fn close(self, roots: &[Wit]) -> Vec<Wit> {
        let class = self.classes();
        let mut to = |i: u32| Wit::Node(class[i as usize]);
        let count = class.iter().max().map_or(0, |most| most + 1);
        let mut bodies = vec![Wit::Bool; count as usize];
        for (w, c) in self.bodies.iter().zip(&class) {
            bodies[*c as usize] = renamed(w, &mut to);
        }
        let ring = rings(&bodies);
        let rings = ring.iter().flatten().max().map_or(0, |most| most + 1);
        let mut groups = Groups {
            place: vec![0; bodies.len()],
            made: vec![None; rings],
            bodies,
            ring,
        };
        for (defs, from) in &self.taken {
            let own = &class[*from as usize..][..defs.len()];
            groups.keep(defs, own);
        }
        let all = roots.iter();
        all.map(|w| groups.shown(&renamed(w, &mut to), None))
            .collect()
    }
}

struct Groups {
    bodies: Vec<Wit>,
    ring: Vec<Option<usize>>,
    place: Vec<u32>,
    made: Vec<Option<Arc<[Wit]>>>,
}

impl Groups {
    fn keep(&mut self, defs: &Arc<[Wit]>, own: &[u32]) {
        let Some(ring) = own.first().and_then(|c| self.ring[*c as usize]) else {
            return;
        };
        let members = self.ring.iter().filter(|r| **r == Some(ring)).count();
        let distinct: HashSet<u32> = own.iter().copied().collect();
        let whole = own.iter().all(|c| self.ring[*c as usize] == Some(ring));
        if whole && distinct.len() == members && own.len() == members && self.made[ring].is_none() {
            for (at, c) in (0..).zip(own) {
                self.place[*c as usize] = at;
            }
            self.made[ring] = Some(Arc::clone(defs));
        }
    }

    fn shown(&mut self, w: &Wit, here: Option<usize>) -> Wit {
        let Wit::Node(i) = w else {
            return w.each(&mut |w| self.shown(w, here));
        };
        let i = *i as usize;
        match self.ring[i] {
            None => {
                let body = self.bodies[i].clone();
                self.shown(&body, None)
            }
            Some(ring) if here == Some(ring) => Wit::Node(self.place[i]),
            Some(ring) => {
                let defs = self.table(ring, i);
                Wit::Tree(Tree {
                    defs,
                    at: self.place[i] as usize,
                })
            }
        }
    }

    fn table(&mut self, ring: usize, from: usize) -> Arc<[Wit]> {
        if let Some(made) = &self.made[ring] {
            return Arc::clone(made);
        }
        let mut all = reached(&self.bodies, from);
        all.retain(|i| self.ring[*i] == Some(ring));
        for (at, i) in (0..).zip(&all) {
            self.place[*i] = at;
        }
        let bodies: Vec<Wit> = all.iter().map(|i| self.bodies[*i].clone()).collect();
        let defs = bodies.iter();
        let defs: Arc<[Wit]> = defs
            .map(|w| w.each(&mut |w| self.shown(w, Some(ring))))
            .collect();
        self.made[ring] = Some(Arc::clone(&defs));
        defs
    }
}

fn rings(bodies: &[Wit]) -> Vec<Option<usize>> {
    let after: Vec<Vec<usize>> = bodies
        .iter()
        .map(|w| {
            let mut out = vec![];
            nodes(w, &mut out);
            out
        })
        .collect();
    let mut before: Vec<Vec<usize>> = vec![vec![]; bodies.len()];
    for (i, all) in after.iter().enumerate() {
        for j in all {
            before[*j].push(i);
        }
    }
    let mut ring = vec![None; bodies.len()];
    let mut next = 0;
    for i in 0..bodies.len() {
        if ring[i].is_some() {
            continue;
        }
        let (on, back) = (walk(&after, i), walk(&before, i));
        let mut own = (0..bodies.len()).filter(|j| on[*j] && back[*j]).peekable();
        if own.peek().is_some() {
            own.for_each(|j| ring[j] = Some(next));
            next += 1;
        }
    }
    ring
}

fn walk(to: &[Vec<usize>], from: usize) -> Vec<bool> {
    let mut seen = vec![false; to.len()];
    let mut left = to[from].clone();
    while let Some(i) = left.pop() {
        if !std::mem::replace(&mut seen[i], true) {
            left.extend(&to[i]);
        }
    }
    seen
}
