use tsw::Wit;

use crate::canon::{AbiError, Val};

pub trait Shape: Sized {
    fn wit() -> Wit;
    fn to_val(&self) -> Val;
    fn from_val(v: Val) -> Result<Self, AbiError>;
}

fn mismatch<T>(want: &Wit, got: &Val) -> Result<T, AbiError> {
    Err(AbiError(format!("{got:?} is not a {want:?}")))
}

impl Shape for i64 {
    fn wit() -> Wit {
        Wit::S64
    }

    fn to_val(&self) -> Val {
        Val::S64(*self)
    }

    fn from_val(v: Val) -> Result<Self, AbiError> {
        match v {
            Val::S64(x) => Ok(x),
            v => mismatch(&Self::wit(), &v),
        }
    }
}

impl Shape for f64 {
    fn wit() -> Wit {
        Wit::F64
    }

    fn to_val(&self) -> Val {
        Val::F64(*self)
    }

    fn from_val(v: Val) -> Result<Self, AbiError> {
        match v {
            Val::F64(x) => Ok(x),
            v => mismatch(&Self::wit(), &v),
        }
    }
}

impl Shape for bool {
    fn wit() -> Wit {
        Wit::Bool
    }

    fn to_val(&self) -> Val {
        Val::Bool(*self)
    }

    fn from_val(v: Val) -> Result<Self, AbiError> {
        match v {
            Val::Bool(x) => Ok(x),
            v => mismatch(&Self::wit(), &v),
        }
    }
}

impl Shape for String {
    fn wit() -> Wit {
        Wit::String
    }

    fn to_val(&self) -> Val {
        Val::Str(self.clone())
    }

    fn from_val(v: Val) -> Result<Self, AbiError> {
        match v {
            Val::Str(x) => Ok(x),
            v => mismatch(&Self::wit(), &v),
        }
    }
}

impl<T: Shape> Shape for Vec<T> {
    fn wit() -> Wit {
        Wit::List(Box::new(T::wit()))
    }

    fn to_val(&self) -> Val {
        Val::List(self.iter().map(Shape::to_val).collect())
    }

    fn from_val(v: Val) -> Result<Self, AbiError> {
        match v {
            Val::List(xs) => xs.into_iter().map(T::from_val).collect(),
            v => mismatch(&Self::wit(), &v),
        }
    }
}

impl<T: Shape> Shape for Option<T> {
    fn wit() -> Wit {
        Wit::Option(Box::new(T::wit()))
    }

    fn to_val(&self) -> Val {
        Val::Opt(self.as_ref().map(|x| Box::new(x.to_val())))
    }

    fn from_val(v: Val) -> Result<Self, AbiError> {
        match v {
            Val::Opt(x) => x.map(|x| T::from_val(*x)).transpose(),
            v => mismatch(&Self::wit(), &v),
        }
    }
}
