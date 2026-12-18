use std::fmt;

use tsw::{TrapKind, TrapSite};

use crate::host::MAX_NESTED;

#[derive(Debug)]
pub enum Error {
    Trap(Box<Trap>),
    Host(Box<dyn std::error::Error + Send + Sync>),
    Link(String),
    Abi { want: u32, got: Option<u32> },
    Type(String),
    Engine(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Budget,
    Memory,
    Stack,
    Nested,
    Freed,
    Guest(TrapKind),
    Engine,
}

impl Stop {
    pub fn message(self) -> String {
        match self {
            Stop::Budget => TrapKind::Budget.message().to_owned(),
            Stop::Memory => TrapKind::Memory.message().to_owned(),
            Stop::Stack => "the program called too deep and ran out of stack".to_owned(),
            Stop::Nested => {
                format!("the host called back into the program more than {MAX_NESTED} levels deep")
            }
            Stop::Freed => {
                "the program used a handle that was freed or never given to it".to_owned()
            }
            Stop::Guest(k) => k.message().to_owned(),
            Stop::Engine => "the engine stopped the program".to_owned(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Trap {
    pub stop: Stop,
    pub message: String,
    pub site: Option<TrapSite>,
    pub stack: Vec<TrapSite>,
}

impl Error {
    pub fn host(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
        Error::Host(e.into())
    }

    pub fn trap(&self) -> Option<&Trap> {
        match self {
            Error::Trap(t) => Some(t),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn mismatch(what: &str, v: &crate::val::Val) -> Error {
        Error::Type(format!("want {what}, got {v:?}"))
    }

    pub(crate) fn ty(m: impl Into<String>) -> Error {
        Error::Type(m.into())
    }

    pub(crate) fn engine(m: impl fmt::Display) -> Error {
        Error::Engine(m.to_string())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Trap(t) => match &t.site {
                Some(s) => write!(
                    f,
                    "the program stopped: {} at {}:{}:{} ({:?})",
                    t.message,
                    s.file.as_deref().unwrap_or("main.ts"),
                    s.line,
                    s.col,
                    s.kind
                ),
                None => write!(f, "the program stopped: {}", t.message),
            },
            Error::Host(e) => write!(f, "host function failed: {e}"),
            Error::Link(m) => write!(f, "cannot link the program: {m}"),
            Error::Abi { want, got } => match got {
                Some(g) => write!(
                    f,
                    "the program was compiled for tsw ABI {g}, and this host runs ABI {want}"
                ),
                None => write!(
                    f,
                    "the program has no tsw ABI version, and this host runs ABI {want}"
                ),
            },
            Error::Type(m) => write!(f, "type mismatch: {m}"),
            Error::Engine(m) => write!(f, "engine error: {m}"),
        }
    }
}

impl std::error::Error for Error {}
