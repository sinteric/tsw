use crate::types::{Found, ParamDef, Rigid, Ty};
use crate::typetab::Types;

impl Types {
    pub(crate) fn param(&self, p: usize) -> ParamDef {
        self.params.borrow()[p].clone()
    }

    pub(crate) fn rigid(&self, rigid: Rigid, bound: Option<Ty>) -> Ty {
        let mut all = self.params.borrow_mut();
        let at = all.iter().position(|p| p.rigid == rigid);
        Ty::Param(at.unwrap_or_else(|| {
            all.push(ParamDef { rigid, bound });
            all.len() - 1
        }))
    }

    pub(crate) fn bind(&self, t: &Ty, bound: Ty) {
        if let Ty::Param(p) = t {
            self.params.borrow_mut()[*p].bound = Some(bound);
        }
    }

    pub(crate) fn rigid_name(&self, p: usize) -> String {
        match self.param(p).rigid {
            Rigid::Named(name, _) => name,
            Rigid::Part(p, t, _) => format!("{} & {}", self.rigid_name(p), self.name(&t)),
            Rigid::Keys(on) => format!("keyof {}", self.name(&on)),
            Rigid::At(on, key) => format!("{}[{}]", self.name(&on), self.name(&key)),
            Rigid::Made(name, args) => {
                let args: Vec<String> = args.iter().map(|t| self.name(t)).collect();
                format!("{name}<{}>", args.join(", "))
            }
        }
    }

    pub(crate) fn bound(&self, t: &Ty) -> Ty {
        match t {
            Ty::Param(p) => match self.param(*p).bound {
                Some(b) => self.bound(&b),
                None => t.clone(),
            },
            Ty::Null(t, n) => self.bound(t).or(Some(*n)),
            t => t.clone(),
        }
    }

    pub(crate) fn is_made(&self, p: usize, kind: &str) -> bool {
        matches!(self.param(p).rigid, Rigid::Made(name, _) if name == kind)
    }

    pub(crate) fn made_object(&self, p: usize) -> bool {
        const MADE: [&str; 5] = ["Partial", "Required", "Pick", "Omit", "Record"];
        matches!(self.param(p).rigid, Rigid::Made(name, _) if MADE.contains(&name.as_str()))
    }

    pub(crate) fn keys_of_records(&self, key: &Ty) -> bool {
        match self.bound(key) {
            Ty::Str | Ty::Lits(_) | Ty::Forms(_) => true,
            Ty::Nums(n, _) => !n.is_float(),
            Ty::Param(p) => !matches!(self.param(p).rigid, Rigid::Named(..)),
            _ => false,
        }
    }

    pub(crate) fn numbered_record(&self, on: &Ty) -> bool {
        let Ty::Param(p) = on else { return false };
        match self.param(*p).rigid {
            Rigid::Made(name, args) if name == "Record" => {
                matches!(self.bound(&args[0]), Ty::Nums(..))
            }
            Rigid::Made(name, args) if name == "Partial" || name == "Readonly" => {
                self.numbered_record(&args[0])
            }
            _ => false,
        }
    }

    pub(crate) fn there(&self, t: &Ty) -> Ty {
        self.rigid(Rigid::Made("NonNullable".to_owned(), vec![t.clone()]), None)
    }

    pub(crate) fn is_keys(&self, p: usize) -> bool {
        matches!(self.param(p).rigid, Rigid::Keys(_))
    }

    pub(crate) fn any_type(&self, t: &Ty) -> bool {
        matches!(self.bound(t), Ty::Param(_))
    }

    pub(crate) fn rigid_castable(&self, from: &Ty, to: &Ty) -> bool {
        let (from, to) = (self.bound(from), self.bound(to));
        let any = |t: &Ty| matches!(t.there(), Ty::Param(_));
        any(&from) || any(&to) || self.castable(&from, &to)
    }

    pub(crate) fn alike(&self, a: &Ty, b: &Ty) -> bool {
        self.whole_of(a.there()) == self.whole_of(b.there())
    }

    fn whole_of(&self, t: &Ty) -> Ty {
        let Ty::Param(p) = t else { return t.clone() };
        match self.param(*p).rigid {
            Rigid::Part(whole, ..) => Ty::Param(whole),
            Rigid::Made(name, args) if name == "NonNullable" => self.whole_of(&args[0]),
            _ => t.clone(),
        }
    }

    pub(crate) fn part_of(&self, whole: &Ty, part: Ty) -> Ty {
        self.found(whole, part, Found::Asked)
    }

    pub(crate) fn left_of(&self, whole: &Ty, part: Ty) -> Ty {
        self.found(whole, part, Found::Left)
    }

    pub(crate) fn is_left(&self, t: &Ty) -> bool {
        let Ty::Param(p) = t.there() else {
            return false;
        };
        matches!(self.param(*p).rigid, Rigid::Part(_, _, Found::Left))
    }

    fn found(&self, whole: &Ty, part: Ty, how: Found) -> Ty {
        match (whole, part) {
            (_, part @ (Ty::Never | Ty::Param(_))) => part,
            (Ty::Null(whole, _), Ty::Null(part, n)) => self.found(whole, *part, how).or(Some(n)),
            (Ty::Null(whole, _), part) => self.found(whole, part, how),
            (Ty::Param(p), part) => {
                let whole = match self.param(*p).rigid {
                    Rigid::Part(whole, ..) => whole,
                    _ => *p,
                };
                self.rigid(Rigid::Part(whole, part.clone(), how), Some(part))
            }
            (_, part) => part,
        }
    }
}
