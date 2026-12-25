use wasm_encoder::ValType;

use crate::known::Value;
use crate::types::Ty;
use crate::wit::{FuncType, Interface, Item, Tag, Wit};

use super::Out;

pub(crate) const MAX_FLAT_PARAMS: usize = 16;

pub(crate) type Sig = (Vec<ValType>, Vec<ValType>);

pub(crate) fn align_to(n: u32, a: u32) -> u32 {
    n.div_ceil(a) * a
}

pub(crate) fn is_compound(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Struct(..) | Ty::Array(..) | Ty::Null(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Dec
    )
}

pub(crate) fn tag_width(n: usize) -> u32 {
    match n {
        0..=256 => 1,
        257..=65536 => 2,
        _ => 4,
    }
}

impl Out<'_> {
    pub(crate) fn wit(&self, t: &Ty) -> Option<Wit> {
        Some(match t {
            Ty::Void | Ty::NullLit | Ty::Never | Ty::Is(_) | Ty::Unknown => return None,
            Ty::Num(n) => n.wit(),
            Ty::Bool => Wit::Bool,
            Ty::Str => Wit::String,
            Ty::Array(el, ..) => Wit::List(Box::new(self.wit(el)?)),
            Ty::Null(x, _) => Wit::Option(Box::new(self.wit(x)?)),
            Ty::Struct(i, _) => Wit::Record(
                self.t.structs[*i]
                    .fields
                    .iter()
                    .map(|(n, f)| Some((n.clone(), self.wit(f)?)))
                    .collect::<Option<_>>()?,
            ),
            Ty::Res(i) => Wit::Handle(self.t.resources[*i].name.clone()),
            Ty::Lits(i) => Wit::Enum(self.t.lits_name(*i), self.t.lits[*i].members.clone()),
            Ty::Union(u, _) | Ty::Cases(u, _, _) => self.wit_union(*u)?,
            Ty::Dec => Wit::Decimal,
            Ty::Places => Wit::Places,
            Ty::Fn(k) => {
                let f = &self.t.fns[*k];
                Wit::Func(Box::new(FuncType::new(
                    f.params
                        .iter()
                        .map(|t| self.wit(t))
                        .collect::<Option<_>>()?,
                    self.wit(&f.ret),
                    f.asy,
                )))
            }
        })
    }

    fn wit_union(&self, u: usize) -> Option<Wit> {
        let def = &self.t.unions[u];
        let mut bools = false;
        let mut cases = vec![];
        for (v, st) in def.variants.iter().enumerate() {
            let kind = match self.t.kind_of(u, v)? {
                Value::Str(s) => s.to_string(),
                Value::Bool(b) => {
                    bools = true;
                    b.to_string()
                }
                Value::Num(_) => return None,
            };
            let own = self.t.fields(*st).iter().filter(|(n, _)| *n != def.tag);
            let fields = own.map(|(n, f)| Some((n.clone(), self.wit(f)?)));
            cases.push((kind, fields.collect::<Option<_>>()?));
        }
        let tag = Tag {
            field: def.tag.clone(),
            bools,
        };
        Some(Wit::Tagged(def.name.clone(), tag, cases))
    }

    fn item(&self, name: &str, params: &[Ty], ret: &Ty) -> Item {
        Item {
            name: name.to_owned(),
            params: params.iter().filter_map(|t| self.wit(t)).collect(),
            result: self.wit(ret),
        }
    }

    pub(crate) fn interface(&self) -> Interface {
        let mut imports: Vec<Item> = self
            .wit_imports
            .iter()
            .map(|(n, p, r)| self.item(n, p, r))
            .collect();
        imports.sort_by(|a, b| a.name.cmp(&b.name));
        imports.dedup_by(|a, b| a.name == b.name);
        let mut exports: Vec<Item> = self
            .boundary
            .iter()
            .map(|(n, (p, r))| self.item(n, p, r))
            .collect();
        for (n, p, r) in self.call_items() {
            exports.push(self.item(&n, &p, &r));
        }
        exports.sort_by(|a, b| a.name.cmp(&b.name));
        Interface { imports, exports }
    }

    pub(crate) fn cflat(&self, t: &Ty) -> Vec<ValType> {
        match t {
            Ty::Void | Ty::NullLit | Ty::Never => vec![],
            Ty::Num(n) => vec![n.val()],
            Ty::Str | Ty::Array(..) => vec![ValType::I32; 2],
            Ty::Dec => vec![ValType::I64; 2],
            Ty::Struct(i, _) => self.t.structs[*i]
                .fields
                .iter()
                .flat_map(|(_, f)| self.cflat(f))
                .collect(),
            Ty::Null(x, _) => {
                let mut v = vec![ValType::I32];
                v.extend(self.cflat(x));
                v
            }
            Ty::Union(u, _) | Ty::Cases(u, _, _) => {
                let mut v = vec![ValType::I32];
                v.extend(self.tagged_join(*u));
                v
            }
            _ => vec![ValType::I32],
        }
    }

    pub(crate) fn case_flat(&self, fields: &[Ty]) -> Vec<ValType> {
        fields.iter().flat_map(|f| self.cflat(f)).collect()
    }

    fn case_fields(&self, u: usize, st: usize) -> Vec<(usize, Ty)> {
        let tag = &self.t.unions[u].tag;
        let all = self.t.fields(st).iter().enumerate();
        all.filter(|(_, (n, _))| n != tag)
            .map(|(k, (_, t))| (k, t.clone()))
            .collect()
    }

    pub(crate) fn all_cases(&self, u: usize) -> Vec<Vec<Ty>> {
        let all = self.t.unions[u].variants.iter();
        all.map(|st| {
            self.case_fields(u, *st)
                .into_iter()
                .map(|(_, t)| t)
                .collect()
        })
        .collect()
    }

    pub(crate) fn case_parts(&self, u: usize, st: usize) -> Vec<(usize, u32)> {
        let (at, types): (Vec<usize>, Vec<Ty>) = self.case_fields(u, st).into_iter().unzip();
        at.into_iter().zip(self.case_layout(&types).2).collect()
    }

    pub(crate) fn tagged_join(&self, u: usize) -> Vec<ValType> {
        let mut out: Vec<ValType> = vec![];
        for case in self.all_cases(u) {
            for (j, t) in self.case_flat(&case).into_iter().enumerate() {
                match out.get(j) {
                    None => out.push(t),
                    Some(w) => out[j] = join_flat(*w, t),
                }
            }
        }
        out
    }

    pub(crate) fn case_layout<'t>(
        &self,
        fields: impl IntoIterator<Item = &'t Ty>,
    ) -> (u32, u32, Vec<u32>) {
        let (mut s, mut a, mut offs) = (0, 1, vec![]);
        for f in fields {
            let (fs, fa) = self.size_align(f);
            s = align_to(s, fa);
            offs.push(s);
            s += fs;
            a = a.max(fa);
        }
        (align_to(s, a), a, offs)
    }

    pub(crate) fn tagged_layout(&self, u: usize) -> (u32, u32, u32, u32) {
        let all = self.all_cases(u);
        let tag = tag_width(all.len());
        let (mut ps, mut pa) = (0, 1);
        for case in &all {
            let (s, a, _) = self.case_layout(case);
            ps = ps.max(s);
            pa = pa.max(a);
        }
        let align = pa.max(tag);
        let off = align_to(tag, pa);
        (tag, off, align_to(off + ps, align), align)
    }

    pub(crate) fn size_align(&self, t: &Ty) -> (u32, u32) {
        match t {
            Ty::Void | Ty::NullLit | Ty::Never => (0, 1),
            Ty::Num(n) => (n.bytes(), n.bytes()),
            Ty::Dec => (16, 8),
            Ty::Bool => (1, 1),
            Ty::Lits(i) => {
                let w = self.enum_width(*i);
                (w, w)
            }
            Ty::Str | Ty::Array(..) => (8, 4),
            Ty::Struct(i, _) => {
                let (s, a, _) = self.case_layout(self.t.fields(*i).iter().map(|(_, t)| t));
                (s, a)
            }
            Ty::Union(u, _) | Ty::Cases(u, _, _) => {
                let (_, _, s, a) = self.tagged_layout(*u);
                (s, a)
            }
            Ty::Null(x, _) => {
                let (s, a) = self.size_align(x);
                (align_to(align_to(1, a) + s, a), a)
            }
            _ => (4, 4),
        }
    }

    pub(crate) fn field_offsets(&self, i: usize) -> Vec<u32> {
        self.case_layout(self.t.fields(i).iter().map(|(_, t)| t)).2
    }

    pub(crate) fn payload_off(&self, x: &Ty) -> u32 {
        align_to(1, self.size_align(x).1)
    }

    pub(crate) fn host_sig(&self, params: &[Ty], ret: &Ty) -> Sig {
        let mut pv: Vec<ValType> = params.iter().flat_map(|t| self.cflat(t)).collect();
        if pv.len() > MAX_FLAT_PARAMS {
            pv = vec![ValType::I32];
        }
        let rf = self.cflat(ret);
        if rf.len() > 1 {
            pv.push(ValType::I32);
            return (pv, vec![]);
        }
        (pv, rf)
    }
}

fn join_flat(a: ValType, b: ValType) -> ValType {
    match (a, b) {
        _ if a == b => a,
        (ValType::I32, ValType::F32) | (ValType::F32, ValType::I32) => ValType::I32,
        _ => ValType::I64,
    }
}
