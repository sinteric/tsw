use crate::wit::{Field, FuncType, Wit};
use crate::world::{WorldType, wit_ts};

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
        let shown: Vec<String> = args.iter().map(|a| wit_ts(a, named)).collect();
        Ok(fill(&self.ty, &self.type_params, args, &shown))
    }

    pub fn fit(&self, w: &Wit, named: &[WorldType]) -> Option<Vec<Wit>> {
        if self.type_params.is_empty() {
            return None;
        }
        let mut binds = vec![None; self.type_params.len()];
        let mut names = vec![];
        if !bind(&self.ty, w, &self.type_params, &mut binds, &mut names) {
            return None;
        }
        let args: Vec<Wit> = binds.into_iter().collect::<Option<_>>()?;
        let shown: Vec<String> = args.iter().map(|a| wit_ts(a, named)).collect();
        names
            .iter()
            .all(|(t, n)| fill_name(t, &self.type_params, &shown) == *n)
            .then_some(args)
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

fn bind(
    t: &Wit,
    w: &Wit,
    params: &[String],
    binds: &mut [Option<Wit>],
    names: &mut Vec<(String, String)>,
) -> bool {
    match (t, w) {
        (Wit::Handle(h), _) if param_at(params, h).is_some() => {
            let i = param_at(params, h).unwrap_or_default();
            match &binds[i] {
                Some(b) => b == w,
                None => {
                    binds[i] = Some(w.clone());
                    true
                }
            }
        }
        (Wit::Handle(h), Wit::Handle(n)) if mentions(h, params) => {
            names.push((h.clone(), n.clone()));
            true
        }
        (Wit::List(a), Wit::List(b))
        | (Wit::Option(a), Wit::Option(b))
        | (Wit::Set(a), Wit::Set(b)) => bind(a, b, params, binds, names),
        (Wit::Tuple(xs), Wit::Tuple(ys)) => {
            xs.len() == ys.len()
                && xs
                    .iter()
                    .zip(ys)
                    .all(|(a, b)| bind(a, b, params, binds, names))
        }
        (Wit::Map(m, j, a), Wit::Map(n, k, b)) => {
            m == n && bind(j, k, params, binds, names) && bind(a, b, params, binds, names)
        }
        (Wit::Record(xs), Wit::Record(ys)) => bind_fields(xs, ys, params, binds, names),
        (Wit::Tagged(m, s, xs), Wit::Tagged(n, t, ys)) if s == t => {
            match (m, n) {
                (Some(m), Some(n)) if mentions(m, params) => names.push((m.clone(), n.clone())),
                _ if m != n => return false,
                _ => {}
            }
            xs.len() == ys.len()
                && xs
                    .iter()
                    .zip(ys)
                    .all(|((j, a), (k, b))| j == k && bind_fields(a, b, params, binds, names))
        }
        (Wit::Func(f), Wit::Func(g)) => {
            f.is_async == g.is_async
                && f.params.len() == g.params.len()
                && f.params
                    .iter()
                    .zip(&g.params)
                    .all(|(a, b)| bind(&a.ty, &b.ty, params, binds, names))
                && match (&f.result, &g.result) {
                    (Some(a), Some(b)) => bind(a, b, params, binds, names),
                    (None, None) => true,
                    _ => false,
                }
        }
        _ => t == w,
    }
}

fn bind_fields(
    xs: &[Field],
    ys: &[Field],
    params: &[String],
    binds: &mut [Option<Wit>],
    names: &mut Vec<(String, String)>,
) -> bool {
    xs.len() == ys.len()
        && xs.iter().zip(ys).all(|(a, b)| {
            a.name == b.name
                && a.is_optional() == b.is_optional()
                && bind(&a.ty, &b.ty, params, binds, names)
        })
}

fn fill(t: &Wit, params: &[String], args: &[Wit], shown: &[String]) -> Wit {
    let each = |w: &Wit| fill(w, params, args, shown);
    let fields = |fs: &[Field]| fs.iter().map(|f| f.map(each)).collect();
    match t {
        Wit::Handle(h) => match param_at(params, h) {
            Some(i) => args[i].clone(),
            None => Wit::Handle(fill_name(h, params, shown)),
        },
        Wit::List(w) => Wit::List(Box::new(each(w))),
        Wit::Option(w) => Wit::Option(Box::new(each(w))),
        Wit::Set(w) => Wit::Set(Box::new(each(w))),
        Wit::Tuple(ws) => Wit::Tuple(ws.iter().map(each).collect()),
        Wit::Map(kind, k, v) => Wit::Map(*kind, Box::new(each(k)), Box::new(each(v))),
        Wit::Record(fs) => Wit::Record(fields(fs)),
        Wit::Func(f) => Wit::Func(Box::new(FuncType {
            params: fields(&f.params),
            result: f.result.as_ref().map(each),
            is_async: f.is_async,
        })),
        Wit::Tagged(n, tag, cs) => Wit::Tagged(
            n.as_ref().map(|n| fill_name(n, params, shown)),
            tag.clone(),
            cs.iter().map(|(k, fs)| (k.clone(), fields(fs))).collect(),
        ),
        w => w.clone(),
    }
}

fn words(text: &str) -> impl Iterator<Item = (bool, &str)> {
    let mut out = vec![];
    let mut start = 0;
    let mut word = None;
    let (mut quoted, mut escaped) = (false, false);
    for (i, c) in text.char_indices() {
        quoted ^= c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        let w = !quoted && (c.is_alphanumeric() || c == '_' || c == '$');
        if word != Some(w) {
            if i > start {
                out.push((word == Some(true), &text[start..i]));
            }
            start = i;
            word = Some(w);
        }
    }
    if start < text.len() {
        out.push((word == Some(true), &text[start..]));
    }
    out.into_iter()
}

fn mentions(text: &str, params: &[String]) -> bool {
    words(text).any(|(w, s)| w && param_at(params, s).is_some())
}

fn fill_name(text: &str, params: &[String], shown: &[String]) -> String {
    words(text)
        .map(|(w, s)| match param_at(params, s) {
            Some(i) if w => shown[i].as_str(),
            _ => s,
        })
        .collect()
}

fn uses(t: &Wit, p: &str) -> bool {
    let one = [p.to_owned()];
    match t {
        Wit::Handle(h) | Wit::Enum(Some(h), _) => mentions(h, &one),
        Wit::List(w) | Wit::Option(w) | Wit::Set(w) => uses(w, p),
        Wit::Tuple(ws) => ws.iter().any(|w| uses(w, p)),
        Wit::Map(_, k, v) => uses(k, p) || uses(v, p),
        Wit::Record(fs) => fs.iter().any(|f| uses(&f.ty, p)),
        Wit::Tagged(_, _, cs) => cs.iter().flat_map(|(_, fs)| fs).any(|f| uses(&f.ty, p)),
        Wit::Func(f) => {
            f.params.iter().any(|x| uses(&x.ty, p)) || f.result.as_ref().is_some_and(|w| uses(w, p))
        }
        _ => false,
    }
}
