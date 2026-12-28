use wasm_encoder::ValType;

use crate::types::Ty;

use super::Out;

pub(crate) const MAX_FLAT_PARAMS: usize = 16;

pub(crate) type Sig = (Vec<ValType>, Vec<ValType>);

#[derive(Clone, Copy)]
pub(crate) struct CasesAt {
    pub(crate) tag: u32,
    pub(crate) first: u32,
    size: u32,
    align: u32,
}

pub(crate) fn align_to(n: u32, a: u32) -> u32 {
    n.div_ceil(a) * a
}

pub(crate) fn is_text(t: &Ty) -> bool {
    matches!(t, Ty::Str | Ty::Forms(_))
}

pub(crate) fn is_compound(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Struct(..)
            | Ty::Array(..)
            | Ty::Null(..)
            | Ty::Union(..)
            | Ty::Cases(..)
            | Ty::Mix(_)
            | Ty::Dec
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
    pub(crate) fn cflat(&self, t: &Ty) -> Vec<ValType> {
        match t {
            Ty::Void | Ty::NullLit | Ty::Never => vec![],
            Ty::Num(n) | Ty::Nums(n, _) => vec![n.val()],
            Ty::Str | Ty::Forms(_) | Ty::Array(..) => vec![ValType::I32; 2],
            Ty::Dec => vec![ValType::I64; 2],
            Ty::Struct(i, _) if let Some(w) = self.t.wires.get(i) => self.cflat(&w.flat()),
            t if self.t.is_tree(t) => vec![ValType::I32],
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
            t if let Some(cases) = self.cases_of(t) => {
                let mut v = vec![ValType::I32];
                v.extend(self.join_of(&cases));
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

    pub(crate) fn cases_of(&self, t: &Ty) -> Option<Vec<Vec<Ty>>> {
        if let Some(arms) = self.t.arms_across(t) {
            return Some(arms.into_iter().map(|t| vec![t]).collect());
        }
        let (Ty::Union(u, _) | Ty::Cases(u, ..)) = t else {
            return None;
        };
        let all = self.t.unions[*u].variants.iter();
        let types = |st: &usize| self.case_fields(*u, *st).into_iter().map(|(_, t)| t);
        Some(all.map(|st| types(st).collect()).collect())
    }

    pub(crate) fn case_parts(&self, u: usize, st: usize) -> Vec<(usize, u32)> {
        let (at, types): (Vec<usize>, Vec<Ty>) = self.case_fields(u, st).into_iter().unzip();
        at.into_iter().zip(self.case_layout(&types).2).collect()
    }

    pub(crate) fn join_of(&self, cases: &[Vec<Ty>]) -> Vec<ValType> {
        let mut out: Vec<ValType> = vec![];
        for case in cases {
            for (j, t) in self.case_flat(case).into_iter().enumerate() {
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

    pub(crate) fn cases_layout(&self, all: &[Vec<Ty>]) -> CasesAt {
        let tag = tag_width(all.len());
        let (mut ps, mut pa) = (0, 1);
        for case in all {
            let (s, a, _) = self.case_layout(case);
            ps = ps.max(s);
            pa = pa.max(a);
        }
        let align = pa.max(tag);
        let first = align_to(tag, pa);
        CasesAt {
            tag,
            first,
            size: align_to(first + ps, align),
            align,
        }
    }

    pub(crate) fn block_layout(&self, t: &Ty) -> (u32, u32) {
        if let Some(cases) = self.cases_of(t) {
            let at = self.cases_layout(&cases);
            return (at.size, at.align);
        }
        let Ty::Struct(i, _) = t else {
            unreachable!("only an object or a union has a block of its own")
        };
        let (s, a, _) = self.case_layout(self.t.fields(*i).iter().map(|(_, t)| t));
        (s, a)
    }

    pub(crate) fn size_align(&self, t: &Ty) -> (u32, u32) {
        match t {
            Ty::Void | Ty::NullLit | Ty::Never => (0, 1),
            Ty::Num(n) | Ty::Nums(n, _) => (n.bytes(), n.bytes()),
            Ty::Dec => (16, 8),
            Ty::Bool => (1, 1),
            Ty::Lits(i) => {
                let w = self.enum_width(*i);
                (w, w)
            }
            Ty::Str | Ty::Forms(_) | Ty::Array(..) => (8, 4),
            Ty::Struct(i, _) if let Some(w) = self.t.wires.get(i) => self.size_align(&w.flat()),
            t if self.t.is_tree(t) => (4, 4),
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Mix(_) => self.block_layout(t),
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
