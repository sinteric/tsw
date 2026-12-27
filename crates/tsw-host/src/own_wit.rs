use std::any::TypeId;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use tsw::{Wit, World};

use crate::val::Value;

#[derive(Default)]
struct Making {
    naming: bool,
    open: HashMap<TypeId, u32>,
    defs: Vec<Wit>,
    named: Option<HashSet<TypeId>>,
}

thread_local! {
    static MAKING: RefCell<Making> = RefCell::default();
    static MADE: RefCell<HashMap<TypeId, Wit>> = RefCell::default();
}

struct Apart(Option<Making>);

impl Apart {
    fn new(making: Making) -> Apart {
        Apart(Some(MAKING.replace(making)))
    }
}

impl Drop for Apart {
    fn drop(&mut self) {
        if let Some(before) = self.0.take() {
            MAKING.set(before);
        }
    }
}

pub fn ts_name<V: Value>() -> String {
    let _apart = Apart::new(Making {
        naming: true,
        ..Making::default()
    });
    let mut named = Vec::new();
    V::named(&mut named);
    let mut types = Vec::new();
    let mut uses = Vec::new();
    for (n, t) in &named {
        let _ignored = crate::world::add_type(&mut types, &mut uses, n, t);
    }
    World {
        types,
        ..World::default()
    }
    .ts_type(&V::wit())
}

pub fn own_wit<V: Value>(name: impl FnOnce() -> String, make: impl FnOnce() -> Wit) -> Wit {
    if MAKING.with_borrow(|m| m.naming) {
        return Wit::Handle(name());
    }
    let id = TypeId::of::<V>();
    if let Some(w) = MADE.with_borrow(|made| made.get(&id).cloned()) {
        return w;
    }
    if let Some(at) = MAKING.with_borrow(|m| m.open.get(&id).copied()) {
        return Wit::Node(at);
    }
    let first = MAKING.with_borrow(|m| m.open.is_empty());
    let apart = first.then(|| Apart::new(Making::default()));
    let at = MAKING.with_borrow_mut(|m| {
        let at = u32::try_from(m.defs.len()).unwrap_or(u32::MAX);
        m.open.insert(id, at);
        m.defs.push(Wit::Bool);
        at
    });
    let w = make();
    MAKING.with_borrow_mut(|m| m.defs[at as usize] = w);
    let Some(apart) = apart else {
        return Wit::Node(at);
    };
    let Making { open, defs, .. } = MAKING.take();
    drop(apart);
    let all = Wit::close_all(&defs)
        .expect("a Rust type that holds itself has a struct or an enum between");
    MADE.with_borrow_mut(|made| {
        for (id, at) in open {
            made.insert(id, all[at as usize].clone());
        }
    });
    all[0].clone()
}

pub fn own_name<V: Value>(out: &mut Vec<(String, Wit)>, f: impl FnOnce(&mut Vec<(String, Wit)>)) {
    let first = MAKING.with_borrow(|m| m.named.is_none());
    let _apart = first.then(|| {
        let naming = MAKING.with_borrow(|m| m.naming);
        Apart::new(Making {
            naming,
            named: Some(HashSet::new()),
            ..Making::default()
        })
    });
    let seen = MAKING.with_borrow_mut(|m| {
        let named = m.named.get_or_insert_default();
        !named.insert(TypeId::of::<V>())
    });
    if !seen {
        f(out);
    }
}
