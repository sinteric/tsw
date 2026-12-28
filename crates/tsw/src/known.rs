use std::rc::Rc;

use crate::textform::TextForm;
use crate::wit::text_ts;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Value {
    Str(Rc<str>),
    Form(TextForm),
    Num(u64),
    Bool(bool),
    Regex(usize, Rc<str>),
}

impl Value {
    pub(crate) fn num(v: f64) -> Value {
        Value::Num(if v == 0.0 { 0 } else { v.to_bits() })
    }

    pub(crate) fn number(&self) -> f64 {
        match self {
            Value::Num(bits) => f64::from_bits(*bits),
            _ => f64::NAN,
        }
    }

    pub(crate) fn truthy(&self) -> bool {
        match self {
            Value::Str(s) => !s.is_empty(),
            Value::Num(bits) => *bits != 0,
            Value::Bool(b) => *b,
            Value::Form(_) | Value::Regex(..) => true,
        }
    }

    pub(crate) fn shown(&self) -> String {
        match self {
            Value::Str(s) => text_ts(s),
            Value::Form(f) => f.ts(),
            Value::Num(bits) => f64::from_bits(*bits).to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Regex(_, text) => text.to_string(),
        }
    }

    pub(crate) fn of_form(form: &TextForm) -> Value {
        match form.literal() {
            Some(text) => Value::Str(text.into()),
            None => Value::Form(form.clone()),
        }
    }

    pub(crate) fn form(&self) -> Option<TextForm> {
        match self {
            Value::Str(s) => Some((**s).into()),
            Value::Form(f) => Some(f.clone()),
            _ => None,
        }
    }

    fn by_form(&self, other: &Value, test: fn(&TextForm, &TextForm) -> bool) -> bool {
        let open = [self, other].iter().any(|v| matches!(v, Value::Form(_)));
        open && self
            .form()
            .zip(other.form())
            .is_some_and(|(a, b)| test(&a, &b))
    }

    pub(crate) fn takes(&self, other: &Value) -> bool {
        self == other || self.by_form(other, TextForm::takes)
    }

    fn may_be(&self, other: &Value) -> bool {
        self == other || self.by_form(other, TextForm::may_be)
    }

    fn compares(&self, other: &Value) -> bool {
        self == other || self.by_form(other, TextForm::compares)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Known {
    pub(crate) vals: Rc<[Value]>,
    pub(crate) fresh: bool,
    pub(crate) sure: bool,
}

impl Known {
    pub(crate) fn one(v: Value) -> Known {
        Known {
            vals: Rc::new([v]),
            fresh: true,
            sure: true,
        }
    }

    pub(crate) fn text(s: &str) -> Known {
        Known::one(Value::Str(s.into()))
    }

    pub(crate) fn none() -> Known {
        Known::of(vec![], true)
    }

    pub(crate) fn of(vals: Vec<Value>, fresh: bool) -> Known {
        Known {
            vals: vals.into(),
            fresh,
            sure: true,
        }
    }

    pub(crate) fn listed(vals: Rc<[Value]>) -> Known {
        Known {
            vals,
            fresh: false,
            sure: true,
        }
    }

    pub(crate) fn met_by(&self, got: Option<&Known>) -> Known {
        let met = |own: &Value, v: &Value| {
            let both = own.form().zip(v.form());
            both.is_some_and(|(own, v)| own.takes(&v))
        };
        let given = |own: &&Value| got.is_none_or(|k| k.vals.iter().any(|v| met(own, v)));
        let some: Rc<[Value]> = self.vals.iter().filter(given).cloned().collect();
        match some.is_empty() {
            true => self.clone(),
            false => Known::listed(some),
        }
    }

    pub(crate) fn kept(&self) -> Known {
        let mut vals = self.vals.to_vec();
        vals.sort_unstable();
        Known {
            sure: false,
            ..Known::of(vals, self.fresh)
        }
    }

    pub(crate) fn only(&self, keep: impl Fn(&Value) -> bool) -> Known {
        let vals = self.vals.iter().filter(|v| keep(v)).cloned().collect();
        Known {
            sure: self.sure,
            ..Known::of(vals, self.fresh)
        }
    }

    pub(crate) fn or(&self, other: &Known) -> Known {
        let more = other.vals.iter().filter(|v| !self.vals.contains(v));
        let vals = self.vals.iter().chain(more).cloned().collect();
        let old = |k: &Known| !k.fresh && !k.is_empty();
        Known {
            sure: self.sure && other.sure,
            ..Known::of(vals, !old(self) && !old(other))
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.vals.is_empty()
    }

    pub(crate) fn within(&self, other: &Known) -> bool {
        self.vals.iter().all(|v| other.takes(v))
    }

    pub(crate) fn meets(&self, other: &Known) -> bool {
        let by = |v: &Value| self.vals.iter().any(|own| own.compares(v));
        other.vals.iter().any(by)
    }

    pub(crate) fn takes(&self, v: &Value) -> bool {
        self.vals.iter().any(|own| own.takes(v))
    }

    pub(crate) fn may_be(&self, v: &Value) -> bool {
        self.vals.iter().any(|own| own.may_be(v))
    }

    pub(crate) fn has_form(&self) -> bool {
        self.vals.iter().any(|v| matches!(v, Value::Form(_)))
    }

    pub(crate) fn single(&self) -> Option<&Value> {
        match &self.vals[..] {
            [Value::Form(_)] => None,
            [one] => Some(one),
            _ => None,
        }
    }

    pub(crate) fn shared(&self, other: &Known) -> Known {
        let mut vals = vec![];
        for a in &*self.vals {
            for b in &*other.vals {
                let both = if a.takes(b) { b } else { a };
                if a.may_be(b) && !vals.contains(both) {
                    vals.push(both.clone());
                }
            }
        }
        Known {
            sure: self.sure,
            ..Known::of(vals, self.fresh)
        }
    }

    pub(crate) fn shown(&self, or: &str) -> String {
        let all: Vec<String> = self.vals.iter().map(Value::shown).collect();
        all.join(or)
    }
}
