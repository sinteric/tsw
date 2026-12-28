use crate::wit::{DateKind, MapKind, Wit};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Kinds(Vec<Wit>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Text,
    Number,
    Flag,
    Decimal,
    Func,
    List,
    Shape,
    Map,
    Set,
    Date(DateKind),
    Handle,
}

impl Class {
    pub fn of(w: &Wit, defs: &[Wit]) -> Option<Class> {
        Class::within(w, defs, defs.len())
    }

    fn within(w: &Wit, defs: &[Wit], left: usize) -> Option<Class> {
        Some(match w {
            Wit::String | Wit::Enum(..) | Wit::Form(_) => Class::Text,
            Wit::S8
            | Wit::S16
            | Wit::S32
            | Wit::S64
            | Wit::U8
            | Wit::U16
            | Wit::U32
            | Wit::U64
            | Wit::F32
            | Wit::F64
            | Wit::Choice(_) => Class::Number,
            Wit::Bool => Class::Flag,
            Wit::Decimal => Class::Decimal,
            Wit::Func(_) => Class::Func,
            Wit::List(_) | Wit::Tuple(_) => Class::List,
            Wit::Record(_) | Wit::Tagged(..) => Class::Shape,
            Wit::Map(..) => Class::Map,
            Wit::Set(_) => Class::Set,
            Wit::Date(kind) => Class::Date(*kind),
            Wit::Handle(_) => Class::Handle,
            Wit::Tree(t) => return Class::of(t.def(), t.defs()),
            Wit::Node(i) => {
                let def = defs.get(*i as usize)?;
                return Class::within(def, defs, left.checked_sub(1)?);
            }
            Wit::Option(_) | Wit::Places | Wit::Union(_) | Wit::Never => return None,
        })
    }
}

fn unnamed(w: &Wit, defs: &[Wit]) -> bool {
    match Class::of(w, defs) {
        Some(Class::Decimal | Class::Shape) => true,
        Some(Class::Map) => !matches!(w, Wit::Map(MapKind::Map, ..)),
        _ => false,
    }
}

fn flat(members: &[Wit], defs: &[Wit], left: usize, out: &mut Vec<Wit>) {
    for w in members {
        let inner = match w {
            Wit::Union(own) => Some(own.0.clone()),
            Wit::Tree(t) => match t.body() {
                Wit::Union(own) => Some(own.0),
                _ => None,
            },
            Wit::Node(i) => match defs.get(*i as usize) {
                Some(Wit::Union(own)) if left > 0 => Some(own.0.clone()),
                _ => None,
            },
            _ => None,
        };
        match inner {
            Some(inner) => flat(&inner, defs, left.saturating_sub(1), out),
            None if out.contains(w) => {}
            None => out.push(w.clone()),
        }
    }
}

impl Kinds {
    pub fn new(members: impl IntoIterator<Item = Wit>) -> Kinds {
        let members: Vec<Wit> = members.into_iter().collect();
        Kinds::with_defs(&members, &[])
    }

    pub(crate) fn with_defs(members: &[Wit], defs: &[Wit]) -> Kinds {
        let mut all = vec![];
        flat(members, defs, defs.len(), &mut all);
        all.sort_by_key(|w| {
            let class = Class::of(w, defs);
            (class.is_none(), class)
        });
        Kinds(all)
    }

    pub(crate) fn in_order(members: Vec<Wit>) -> Kinds {
        Kinds(members)
    }

    pub fn members(&self) -> &[Wit] {
        &self.0
    }

    pub fn told_apart(&self, defs: &[Wit]) -> bool {
        let classes: Option<Vec<Class>> = self.0.iter().map(|w| Class::of(w, defs)).collect();
        classes.is_some_and(|all| all.len() > 1 && all.windows(2).all(|two| two[0] < two[1]))
            && self.0.iter().filter(|w| unnamed(w, defs)).count() < 2
    }
}

impl Wit {
    pub(crate) fn either(members: impl IntoIterator<Item = Wit>) -> Wit {
        let mut missing = false;
        let there = members.into_iter().map(|w| match w {
            Wit::Option(w) => {
                missing = true;
                *w
            }
            w => w,
        });
        let kinds = Kinds::new(there.collect::<Vec<_>>());
        let one = match &kinds.0[..] {
            [w] => w.clone(),
            _ => Wit::Union(kinds),
        };
        if missing {
            Wit::Option(Box::new(one))
        } else {
            one
        }
    }

    pub fn unclear_union(&self) -> Option<&Kinds> {
        fn within<'w>(w: &'w Wit, defs: &[Wit]) -> Option<&'w Kinds> {
            match w {
                Wit::Union(kinds) if !kinds.told_apart(defs) => Some(kinds),
                Wit::Tree(t) => t.defs().iter().find_map(|w| within(w, t.defs())),
                w => w.parts().into_iter().find_map(|w| within(w, defs)),
            }
        }
        within(self, &[])
    }
}
