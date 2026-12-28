use std::collections::HashMap;

#[derive(Clone, Default)]
pub(crate) struct Circles {
    pub(crate) turn: HashMap<u32, usize>,
    pub(crate) sizes: Vec<usize>,
}

impl Circles {
    pub(crate) fn holds(&self, name: u32) -> bool {
        self.turn.get(&name).is_some_and(|t| self.sizes[*t] > 1)
    }
}

struct Search<'a> {
    needs: &'a HashMap<u32, Vec<u32>>,
    low: HashMap<u32, usize>,
    open: Vec<u32>,
    path: Vec<(u32, usize, usize)>,
    found: Circles,
}

impl Search<'_> {
    fn enter(&mut self, name: u32) {
        let at = self.low.len();
        self.low.insert(name, at);
        self.open.push(name);
        self.path.push((name, at, 0));
    }

    fn lower(&mut self, name: u32, to: usize) {
        let low = self.low.get_mut(&name).expect("it was entered");
        *low = to.min(*low);
    }

    fn step(&mut self) -> bool {
        let Some((name, at, next)) = self.path.last_mut() else {
            return false;
        };
        let (name, at) = (*name, *at);
        let to = self.needs[&name].get(*next).copied();
        *next += 1;
        match to {
            Some(to) if !self.needs.contains_key(&to) => {}
            Some(to) => match self.low.get(&to).copied() {
                None => self.enter(to),
                Some(_) if self.found.turn.contains_key(&to) => {}
                Some(low) => self.lower(name, low),
            },
            None => self.leave(name, at),
        }
        true
    }

    fn leave(&mut self, name: u32, at: usize) {
        self.path.pop();
        let low = self.low[&name];
        if let Some((from, ..)) = self.path.last() {
            self.lower(*from, low);
        }
        if low < at {
            return;
        }
        let first = self.open.iter().rposition(|n| *n == name);
        let all = self.open.split_off(first.expect("it is still open"));
        let turn = self.found.sizes.len();
        self.found.sizes.push(all.len());
        self.found.turn.extend(all.iter().map(|n| (*n, turn)));
    }
}

pub(crate) fn circles(needs: &HashMap<u32, Vec<u32>>) -> Circles {
    let mut names: Vec<u32> = needs.keys().copied().collect();
    names.sort_unstable();
    let mut search = Search {
        needs,
        low: HashMap::new(),
        open: vec![],
        path: vec![],
        found: Circles::default(),
    };
    for name in names {
        if !search.low.contains_key(&name) {
            search.enter(name);
        }
        while search.step() {}
    }
    search.found
}
