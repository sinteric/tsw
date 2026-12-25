use std::fmt;

use tsw::{TrapKind, TrapSite};

#[derive(Debug)]
pub enum Error {
    Trap(Box<Trap>),
    Thrown(Box<Thrown>),
    Host(Box<HostError>),
    Link(String),
    Abi { want: u32, got: Option<u32> },
    Type(String),
    Engine(String),
    World(String),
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
                "the host called back into the program past the host's nesting limit".to_owned()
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

#[derive(Clone, Debug)]
pub struct Thrown {
    pub name: String,
    pub message: String,
    pub site: Option<TrapSite>,
    pub stack: Vec<TrapSite>,
    pub(crate) live: Option<LiveError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LiveError {
    pub(crate) prog: u64,
    pub(crate) call_gen: u64,
    pub(crate) at: u32,
}

impl Thrown {
    pub fn new(message: impl Into<String>) -> Thrown {
        Thrown::named("Error", message)
    }

    pub fn named(name: impl Into<String>, message: impl Into<String>) -> Thrown {
        Thrown {
            name: name.into(),
            message: message.into(),
            site: None,
            stack: Vec::new(),
            live: None,
        }
    }
}

impl From<Thrown> for Error {
    fn from(t: Thrown) -> Error {
        Error::Thrown(Box::new(t))
    }
}

#[derive(Debug)]
pub struct HostError {
    pub error: Box<dyn std::error::Error + Send + Sync>,
    pub site: Option<TrapSite>,
    pub stack: Vec<TrapSite>,
}

impl Error {
    pub fn host(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
        Error::Host(Box::new(HostError {
            error: e.into(),
            site: None,
            stack: Vec::new(),
        }))
    }

    pub fn trap(&self) -> Option<&Trap> {
        match self {
            Error::Trap(t) => Some(t),
            _ => None,
        }
    }

    pub fn thrown(&self) -> Option<&Thrown> {
        match self {
            Error::Thrown(t) => Some(t),
            _ => None,
        }
    }

    pub(crate) fn ty(m: impl Into<String>) -> Error {
        Error::Type(m.into())
    }

    pub(crate) fn engine(m: impl fmt::Display) -> Error {
        Error::Engine(m.to_string())
    }
}

fn place(s: &TrapSite) -> String {
    let file = s.file.as_deref().unwrap_or("main.ts");
    format!("{file}:{}:{}", s.line, s.col)
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Trap(t) => match &t.site {
                Some(s) => write!(
                    f,
                    "the program stopped: {} at {} ({:?})",
                    t.message,
                    place(s),
                    s.kind
                ),
                None => write!(f, "the program stopped: {}", t.message),
            },
            Error::Thrown(t) => {
                write!(f, "the program threw {}", t.name)?;
                if !t.message.is_empty() {
                    write!(f, ": {}", t.message)?;
                }
                match &t.site {
                    Some(s) => write!(f, " at {}", place(s)),
                    None => Ok(()),
                }
            }
            Error::Host(e) => match &e.site {
                Some(s) => write!(
                    f,
                    "the host function called at {} failed: {}",
                    place(s),
                    e.error
                ),
                None => write!(f, "host function failed: {}", e.error),
            },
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
            Error::World(m) => write!(f, "cannot build the host's world: {m}"),
        }
    }
}

impl std::error::Error for Error {}
