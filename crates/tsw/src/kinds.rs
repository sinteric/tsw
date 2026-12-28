use crate::apart::{Has, telling};
use crate::wit::{DateKind, Field, MapKind, Wit};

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

#[derive(Clone, Copy, Debug)]
pub struct Kind<'w> {
    class: Class,
    fields: Option<&'w [Field]>,
}

impl<'w> Kind<'w> {
    pub fn of(w: &'w Wit, defs: &'w [Wit]) -> Option<Kind<'w>> {
        let w = resolved(w, defs)?;
        let fields = match w {
            Wit::Record(fs) => Some(&fs[..]),
            _ => None,
        };
        Class::plain(w).map(|class| Kind { class, fields })
    }

    pub fn class(&self) -> Class {
        self.class
    }

    pub fn fields(&self) -> Option<&'w [Field]> {
        self.fields
    }

    pub fn is_record(&self, names: &[&str]) -> bool {
        self.fields.is_some_and(|fs| {
            fs.len() == names.len() && fs.iter().all(|f| names.contains(&f.name.as_str()))
        })
    }

    pub fn same(&self, other: &Kind<'_>) -> bool {
        self.class == other.class && self.names() == other.names()
    }

    fn names(&self) -> Vec<&'w str> {
        let fields = self.fields.unwrap_or_default().iter();
        let mut names: Vec<&str> = fields.map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        names
    }

    pub(crate) fn place(self) -> (Class, Vec<String>) {
        let names = self.names().into_iter().map(str::to_owned);
        (self.class, names.collect())
    }

    fn has(&self, name: &str) -> Has {
        let mut fields = self.fields.unwrap_or_default().iter();
        match fields.find(|f| f.name == name) {
            Some(f) if f.is_optional() => Has::Maybe,
            Some(_) => Has::Always,
            None => Has::Never,
        }
    }
}

fn resolved<'w>(mut w: &'w Wit, mut defs: &'w [Wit]) -> Option<&'w Wit> {
    let mut left = defs.len();
    loop {
        w = match w {
            Wit::Tree(t) => {
                defs = t.defs();
                left = defs.len();
                t.def()
            }
            Wit::Node(i) => {
                left = left.checked_sub(1)?;
                defs.get(*i as usize)?
            }
            w => return Some(w),
        }
    }
}

impl Class {
    fn plain(w: &Wit) -> Option<Class> {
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
            Wit::Option(_)
            | Wit::Places
            | Wit::Union(_)
            | Wit::Never
            | Wit::Tree(_)
            | Wit::Node(_) => return None,
        })
    }
}

fn unnamed(w: &Wit, defs: &[Wit]) -> Option<Class> {
    let class = Kind::of(w, defs)?.class;
    let has_no_name = match class {
        Class::Decimal | Class::Shape => true,
        Class::Map => !matches!(w, Wit::Map(MapKind::Map, ..)),
        _ => false,
    };
    has_no_name.then_some(class)
}

fn told_by_fields(objects: &[Kind<'_>]) -> bool {
    let all = objects.iter().flat_map(|k| k.fields.unwrap_or_default());
    let names = all.map(|f| f.name.as_str());
    objects.len() < 2
        || objects.iter().all(|k| k.fields.is_some())
            && telling(objects.len(), names, |i, name| objects[i].has(name)).is_some()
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
        all.sort_by_cached_key(|w| {
            let place = Kind::of(w, defs).map(Kind::place);
            (place.is_none(), place)
        });
        Kinds(all)
    }

    pub(crate) fn in_order(members: Vec<Wit>) -> Kinds {
        Kinds(members)
    }

    pub fn members(&self) -> &[Wit] {
        &self.0
    }

    pub(crate) fn only_objects(&self, defs: &[Wit]) -> bool {
        let object = |w: &Wit| Kind::of(w, defs).is_some_and(|k| k.class == Class::Shape);
        self.0.iter().all(object)
    }

    pub fn told_apart(&self, defs: &[Wit]) -> bool {
        let kinds: Option<Vec<Kind<'_>>> = self.0.iter().map(|w| Kind::of(w, defs)).collect();
        let Some(kinds) = kinds else {
            return false;
        };
        let (objects, rest): (Vec<Kind<'_>>, Vec<Kind<'_>>) =
            kinds.iter().partition(|k| k.class == Class::Shape);
        let mut own: Vec<Class> = rest.iter().map(|k| k.class).collect();
        own.sort_unstable();
        let mut nameless: Vec<Class> = self.0.iter().filter_map(|w| unnamed(w, defs)).collect();
        nameless.sort_unstable();
        nameless.dedup();
        kinds.len() > 1
            && own.windows(2).all(|two| two[0] < two[1])
            && nameless.len() < 2
            && told_by_fields(&objects)
    }
}

impl Wit {
    pub fn kind_among(&self, all: &[&Wit]) -> Option<usize> {
        let own = Kind::of(self, &[])?;
        let same = |w: &&Wit| Kind::of(w, &[]).is_some_and(|k| k.same(&own));
        all.iter().position(same)
    }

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
