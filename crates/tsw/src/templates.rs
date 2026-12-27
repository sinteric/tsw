use crate::kinds::{Class, Kinds};
use crate::trees::Pairs;
use crate::typenames::{fill_name, words};
use crate::wit::{Field, Wit};
use crate::world::{Names, WorldType, wit_ts};

impl WorldType {
    pub fn plain(name: &str, ty: Wit) -> WorldType {
        WorldType {
            name: name.to_owned(),
            type_params: vec![],
            ty,
        }
    }

    pub fn instance(&self, args: &[Wit], named: &[WorldType]) -> Result<Wit, String> {
        if args.len() != self.type_params.len() {
            return Err(format!(
                "`{}` takes {} type arguments, and {} are given",
                self.name,
                self.type_params.len(),
                args.len()
            ));
        }
        let named = Names::of(named);
        let shown: Vec<String> = args.iter().map(|a| wit_ts(a, named)).collect();
        let given = Given {
            params: &self.type_params,
            args,
            shown: &shown,
        };
        Ok(given.fill(&self.ty).settled())
    }

    pub fn fit(&self, w: &Wit, named: &[WorldType]) -> Option<Vec<Wit>> {
        self.fit_among(w, Names::of(named))
    }

    pub(crate) fn fit_among(&self, w: &Wit, named: Names<'_>) -> Option<Vec<Wit>> {
        if self.type_params.is_empty() {
            return None;
        }
        let mut found = Fitting {
            params: &self.type_params,
            binds: vec![None; self.type_params.len()],
            names: vec![],
            met: Pairs::default(),
        };
        if !found.bind(&self.ty, w) {
            return None;
        }
        let args: Vec<Wit> = found.binds.into_iter().collect::<Option<_>>()?;
        let shown: Vec<String> = args.iter().map(|a| wit_ts(a, named)).collect();
        let names = found.names.iter();
        let mut filled = names.map(|(t, n)| filled(t, &self.type_params, &shown) == *n);
        filled.all(|same| same).then_some(args)
    }

    pub fn unused_param(&self) -> Option<&str> {
        self.type_params
            .iter()
            .find(|p| !uses(&self.ty, p))
            .map(String::as_str)
    }
}

fn param_at(params: &[String], h: &str) -> Option<usize> {
    params.iter().position(|p| p == h)
}

struct Fitting<'p> {
    params: &'p [String],
    binds: Vec<Option<Wit>>,
    names: Vec<(String, String)>,
    met: Pairs,
}

impl Fitting<'_> {
    fn bind(&mut self, t: &Wit, w: &Wit) -> bool {
        match (t, w) {
            (Wit::Handle(h), _) if let Some(i) = param_at(self.params, h) => {
                let bound = self.binds[i].get_or_insert_with(|| w.clone());
                bound == w
            }
            (Wit::Handle(h), Wit::Handle(n)) if mentions(h, self.params) => {
                self.names.push((h.clone(), n.clone()));
                true
            }
            (Wit::Tree(_), _) | (_, Wit::Tree(_)) => {
                self.met.met(t, w) || self.bind(&t.opened(), &w.opened())
            }
            (Wit::List(a), Wit::List(b))
            | (Wit::Option(a), Wit::Option(b))
            | (Wit::Set(a), Wit::Set(b)) => self.bind(a, b),
            (Wit::Tuple(xs), Wit::Tuple(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|(a, b)| self.bind(a, b))
            }
            (Wit::Map(m, j, a), Wit::Map(n, k, b)) => m == n && self.bind(j, k) && self.bind(a, b),
            (Wit::Record(xs), Wit::Record(ys)) => self.fields(xs, ys),
            (Wit::Tagged(m, s, xs), Wit::Tagged(n, t, ys)) if s == t => {
                match (m, n) {
                    (Some(m), Some(n)) if mentions(m, self.params) => {
                        self.names.push((m.clone(), n.clone()));
                    }
                    _ if m != n => return false,
                    _ => {}
                }
                let mut cases = xs.iter().zip(ys);
                xs.len() == ys.len() && cases.all(|((j, a), (k, b))| j == k && self.fields(a, b))
            }
            (Wit::Union(xs), _) => self.kinds(xs, w),
            (Wit::Func(f), Wit::Func(g)) => {
                let mut params = f.params.iter().zip(&g.params);
                f.is_async == g.is_async
                    && f.params.len() == g.params.len()
                    && params.all(|(a, b)| self.bind(&a.ty, &b.ty))
                    && match (&f.result, &g.result) {
                        (Some(a), Some(b)) => self.bind(a, b),
                        (None, None) => true,
                        _ => false,
                    }
            }
            _ => t == w,
        }
    }

    fn fields(&mut self, xs: &[Field], ys: &[Field]) -> bool {
        xs.len() == ys.len()
            && xs.iter().zip(ys).all(|(a, b)| {
                a.name == b.name && a.is_optional() == b.is_optional() && self.bind(&a.ty, &b.ty)
            })
    }

    fn kinds(&mut self, xs: &Kinds, w: &Wit) -> bool {
        let mut left: Vec<&Wit> = match w {
            Wit::Union(ys) => ys.members().iter().collect(),
            w => vec![w],
        };
        let mut open = vec![];
        for x in xs.members() {
            if matches!(x, Wit::Handle(h) if param_at(self.params, h).is_some()) {
                open.push(x);
                continue;
            }
            let class = Class::of(x, &[]);
            let Some(at) = left.iter().position(|y| Class::of(y, &[]) == class) else {
                return false;
            };
            if !self.bind(x, left.remove(at)) {
                return false;
            }
        }
        match (&open[..], left.is_empty()) {
            ([], done) => done,
            ([x], false) => self.bind(x, &Wit::either(left.into_iter().cloned())),
            _ => false,
        }
    }
}

struct Given<'g> {
    params: &'g [String],
    args: &'g [Wit],
    shown: &'g [String],
}

impl Given<'_> {
    fn fill(&self, t: &Wit) -> Wit {
        match t {
            Wit::Handle(h) => match param_at(self.params, h) {
                Some(i) => self.args[i].clone(),
                None => Wit::Handle(filled(h, self.params, self.shown)),
            },
            Wit::Tagged(Some(n), tag, cs) => {
                let name = Some(filled(n, self.params, self.shown));
                Wit::Tagged(name, tag.clone(), cs.clone()).each(&mut |w| self.fill(w))
            }
            Wit::Union(kinds) => Wit::either(kinds.members().iter().map(|w| self.fill(w))),
            Wit::Tree(t) => {
                let defs: Vec<Wit> = t.defs().iter().map(|w| self.fill(w)).collect();
                let whole = Wit::Node(t.at() as u32).with_defs(&defs);
                whole.unwrap_or_else(|| Wit::Tree(t.clone()))
            }
            w => w.each(&mut |w| self.fill(w)),
        }
    }
}

fn mentions(text: &str, params: &[String]) -> bool {
    words(text).any(|(w, s)| w && param_at(params, s).is_some())
}

fn filled(text: &str, params: &[String], shown: &[String]) -> String {
    fill_name(text, |w| param_at(params, w).map(|i| shown[i].as_str()))
}

fn uses(t: &Wit, p: &str) -> bool {
    let own = match t {
        Wit::Handle(n) | Wit::Enum(Some(n), _) => mentions(n, &[p.to_owned()]),
        _ => false,
    };
    own || t.parts().into_iter().any(|w| uses(w, p))
}
