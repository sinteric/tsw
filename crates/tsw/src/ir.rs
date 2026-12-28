use std::rc::Rc;

use oxc_ast::ast::BinaryOperator;
use oxc_span::Span;

use crate::known::Known;
use crate::types::{Num, Ty};

pub(crate) const NOWHERE: Span = Span::new(u32::MAX, u32::MAX);

pub(crate) type LocalId = usize;
pub(crate) type FuncId = usize;
pub(crate) type HostId = usize;

#[derive(Clone)]
pub(crate) struct ParamName {
    pub(crate) name: String,
    pub(crate) optional: bool,
}

impl ParamName {
    pub(crate) fn plain(name: impl Into<String>) -> ParamName {
        ParamName {
            name: name.into(),
            optional: false,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Host {
    pub(crate) name: String,
    pub(crate) names: Vec<ParamName>,
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Ty,
    pub(crate) asy: bool,
}

pub(crate) struct Export {
    pub(crate) name: String,
    pub(crate) names: Vec<ParamName>,
    pub(crate) func: FuncId,
}

#[derive(Clone)]
pub(crate) struct Local {
    pub(crate) ty: Ty,
    pub(crate) cell: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Way {
    Shares,
    Leaves,
    ToHost,
    Changes,
}

impl Way {
    pub(crate) fn shares(self) -> bool {
        matches!(self, Way::Shares | Way::Changes)
    }
}

pub(crate) enum Src {
    Cell(LocalId),
    Value(Expr),
    Me,
}

pub(crate) struct Capture {
    pub(crate) src: Src,
    pub(crate) inner: LocalId,
}

pub(crate) enum Shape {
    Plain,
    Constant,
    Through,
    Ctor {
        this: LocalId,
    },
    Value {
        ty: usize,
        caps: Vec<Capture>,
        changes: bool,
    },
    Steps(usize),
    Named {
        ty: usize,
        target: Target,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Target {
    Func(FuncId),
    Host(HostId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stands {
    Named(Target),
    Wraps,
    Marked,
}

pub(crate) struct Func {
    pub(crate) name: String,
    pub(crate) span: Span,
    pub(crate) shape: Shape,
    pub(crate) locals: Vec<Local>,
    pub(crate) lams: Vec<Rc<Lam>>,
    pub(crate) params: Vec<LocalId>,
    pub(crate) ret: Ty,
    pub(crate) asy: bool,
    pub(crate) body: Vec<Stmt>,
}

pub(crate) struct Lam {
    pub(crate) params: Vec<LocalId>,
    pub(crate) ret: Ty,
    pub(crate) body: LamBody,
}

pub(crate) enum LamBody {
    Value(Expr),
    Block(Vec<Stmt>),
}

pub(crate) struct Stmt {
    pub(crate) kind: StmtKind,
    pub(crate) span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum PartId {
    Whole(u32),
    Round(u32),
}

pub(crate) enum StmtKind {
    Let(LocalId, Expr),
    Wait(Option<LocalId>, Wait),
    Set(Place, Expr),
    Bump(Place, BinaryOperator, Expr),
    Expr(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    Loop(Box<Loop>),
    Each(Box<ForOf>),
    Switch(Box<Switch>),
    Break,
    Continue,
    Return(Option<Expr>),
    Block(Vec<Stmt>),
    Part(PartId, Vec<Stmt>),
    Leave(PartId),
    Throw(Expr),
    Catch(Box<Catch>),
    Finally(Box<Finally>),
    Close(LocalId, Expr),
}

pub(crate) struct Catch {
    pub(crate) body: Vec<Stmt>,
    pub(crate) err: Option<LocalId>,
    pub(crate) handler: Vec<Stmt>,
}

pub(crate) struct Finally {
    pub(crate) body: Vec<Stmt>,
    pub(crate) how: LocalId,
    pub(crate) err: LocalId,
    pub(crate) last: Vec<Stmt>,
}

pub(crate) enum Wait {
    Call(FuncId, Vec<Expr>),
    Host(HostId, Vec<Expr>),
    Value(Expr, Vec<Expr>),
    Yield(Expr),
    All(Box<Together>),
    Group(Expr),
}

pub(crate) struct Together {
    pub(crate) begin: Vec<Stmt>,
    pub(crate) group: Expr,
    pub(crate) ended: Expr,
    pub(crate) gives: Expr,
}

pub(crate) enum Place {
    Local(LocalId),
    Field(Expr, usize),
    Index(Expr, Expr),
    Keyed(Expr, Expr, Vec<(usize, usize)>),
}

pub(crate) struct Loop {
    pub(crate) test: Option<Expr>,
    pub(crate) after: bool,
    pub(crate) step: Vec<Stmt>,
    pub(crate) body: Vec<Stmt>,
}

pub(crate) struct Listed {
    pub(crate) tuple: LocalId,
    pub(crate) first: Vec<Stmt>,
    pub(crate) count: usize,
    pub(crate) at: LocalId,
    pub(crate) read: Expr,
}

pub(crate) struct ForOf {
    pub(crate) list: Expr,
    pub(crate) item: LocalId,
    pub(crate) held: LocalId,
    pub(crate) at: LocalId,
    pub(crate) body: Vec<Stmt>,
}

pub(crate) enum On {
    Lit(Expr),
    Tests,
}

pub(crate) struct Switch {
    pub(crate) on: On,
    pub(crate) arms: Vec<Arm>,
    pub(crate) rest: Option<Vec<Stmt>>,
}

pub(crate) struct Arm {
    pub(crate) before: Vec<Stmt>,
    pub(crate) test: ArmTest,
    pub(crate) body: Vec<Stmt>,
}

pub(crate) enum ArmTest {
    Cases(Vec<usize>),
    When(Expr),
}

pub(crate) struct Expr {
    pub(crate) kind: Kind,
    pub(crate) ty: Ty,
    pub(crate) span: Span,
    pub(crate) known: Option<Known>,
    pub(crate) loose: bool,
}

pub(crate) struct Held {
    pub(crate) value: Expr,
    pub(crate) at: LocalId,
    pub(crate) kept: Expr,
}

pub(crate) struct Short {
    pub(crate) and: bool,
    pub(crate) parts: Vec<Held>,
    pub(crate) last: Expr,
}

#[derive(Clone, Copy)]
pub(crate) struct Moved {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) set_before: bool,
    pub(crate) if_there: bool,
}

impl Moved {
    pub(crate) fn new(from: usize, to: usize) -> Moved {
        Moved {
            from,
            to,
            set_before: false,
            if_there: false,
        }
    }
}

pub(crate) struct Safe {
    pub(crate) on: Expr,
    pub(crate) at: LocalId,
    pub(crate) rest: Expr,
}

pub(crate) struct Keyed {
    pub(crate) on: Expr,
    pub(crate) at: LocalId,
    pub(crate) key: Expr,
    pub(crate) arms: Vec<(usize, Expr)>,
}

pub(crate) struct Step {
    pub(crate) op: BinaryOperator,
    pub(crate) right: Expr,
    pub(crate) span: Span,
}

pub(crate) enum Piece {
    One(Expr),
    Spread(Expr),
}

pub(crate) enum Part {
    Field(usize, Expr),
    All(Expr),
    Some(Expr, Vec<Moved>),
    Rest(Expr, Vec<Moved>),
}

pub(crate) enum Kind {
    Int(i128),
    Float(f64),
    Bool(bool),
    Str(String),
    Dec([u8; 16]),
    Null,
    Lit(usize),
    Regex(usize),
    Local(LocalId),
    Fit(Box<Expr>),
    Narrow(Box<Expr>, bool),
    Cast(Box<Expr>, Ty),
    Field(Box<Expr>, usize),
    Index(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Flip(Box<Expr>),
    Chain(Box<Expr>, Vec<Step>),
    Join(Vec<Expr>),
    Compare(BinaryOperator, Box<Expr>, Box<Expr>),
    IsNull(Box<Expr>, bool),
    NotNull(Box<Expr>),
    Sure(Box<Expr>),
    Truthy(Box<Expr>),
    Short(Box<Short>),
    Safe(Box<Safe>),
    Keyed(Box<Keyed>),
    All(Vec<Expr>),
    Any(Vec<Expr>),
    Pick(Box<[Expr; 3]>),
    OrElse(Box<[Expr; 2]>),
    Call(FuncId, Vec<Expr>),
    Host(HostId, Vec<Expr>),
    CallValue(Box<Expr>, Vec<Expr>),
    Inline(usize, Vec<Expr>),
    ToNum(Box<Expr>),
    Object(Vec<Part>),
    Array(Vec<Piece>),
    Template(Vec<Bit>),
    Lib(Lib, Vec<Expr>),
    Each(Box<Each>),
    Walk(Box<Walked>),
    Closure(FuncId),
    IsA(Box<Expr>, usize),
    Is(Box<Expr>, Ty),
    TypeOf(Box<Expr>),
    ErrorText(Box<Expr>),
    Await(Box<Wait>),
    After(Vec<Stmt>, Box<Expr>),
    Listed(Box<Listed>),
    Begin(FuncId, Vec<Expr>),
    Generator(FuncId, Vec<LocalId>),
}

impl Kind {
    pub(crate) fn as_listed(&self) -> Option<&Listed> {
        match self {
            Self::Listed(l) => Some(l),
            _ => None,
        }
    }
}

pub(crate) enum Bit {
    Text(String),
    Value(Expr),
}

pub(crate) struct Each {
    pub(crate) op: EachOp,
    pub(crate) list: Expr,
    pub(crate) back: Back,
    pub(crate) start: Option<Expr>,
}

pub(crate) struct Walked {
    pub(crate) held: LocalId,
    pub(crate) walk: Expr,
    pub(crate) step: Expr,
    pub(crate) given: Vec<Expr>,
    pub(crate) back: Back,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EachOp {
    ForEach,
    Map,
    Filter,
    Some,
    Every,
    Find,
    FindIndex,
    Reduce,
    Sort,
    ToSorted,
}

pub(crate) enum Back {
    Inline(Rc<Lam>),
    Named(Target),
    Value(Expr),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MathOp {
    Round,
    Sqrt,
    Floor,
    Ceil,
    Abs,
    Trunc,
    Min,
    Max,
}

impl Back {
    pub(crate) fn value(&mut self) -> Option<&mut Expr> {
        match self {
            Back::Value(x) => Some(x),
            Back::Inline(_) | Back::Named(_) => None,
        }
    }
}

impl MathOp {
    pub(crate) fn of(name: &str) -> Option<MathOp> {
        Some(match name {
            "sqrt" => MathOp::Sqrt,
            "floor" => MathOp::Floor,
            "ceil" => MathOp::Ceil,
            "abs" => MathOp::Abs,
            "trunc" => MathOp::Trunc,
            "round" => MathOp::Round,
            "min" => MathOp::Min,
            "max" => MathOp::Max,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DecOp {
    Add,
    Sub,
    Mul,
    Div,
    Round,
    Neg,
    Abs,
    Text,
    Fixed,
    Cmp,
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
    Parse,
    From,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lib {
    Length,
    Push,
    Includes,
    IndexOf,
    Slice,
    Reverse,
    ToReversed,
    JoinArray,
    Text(StrOp),
    Dec(DecOp),
    Math(MathOp),
    Divide,
    Assert,
    Drop,
    At,
    Put,
    Resize,
    Copy,
    Hash,
    Same,
    Key,
    Forget,
    Rank,
    Found,
    Spend,
    Resume,
    Turns,
    Turn,
    Answer,
    Answered,
    Wake,
    Given,
    Whole,
    ToBits,
    FromBits,
    OrderWord,
    OrderHalf,
    Bytes(ByteOp),
    ParseInt,
    Fixed,
    Places,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StrOp {
    Includes,
    IndexOf,
    StartsWith,
    EndsWith,
    Slice,
    Trim,
    TrimStart,
    TrimEnd,
    Split,
    Repeat,
    PadStart,
    PadEnd,
    Lower,
    Upper,
    At,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ByteOp {
    Length,
    Find,
    Holds,
    Place,
    Units,
    Cut,
    Code,
    Byte,
    Char,
    Written,
    Listed,
    IsUtf8,
}

impl Expr {
    pub(crate) fn for_key(self, keys: &Ty) -> Expr {
        let Ty::Nums(..) = keys else {
            return self;
        };
        let span = self.span;
        Expr {
            ty: keys.clone(),
            ..Expr::new(Kind::Fit(Box::new(self)), keys.clone(), span)
        }
    }

    pub(crate) fn new(kind: Kind, ty: Ty, span: Span) -> Expr {
        let (ty, known) = ty.opened();
        Expr {
            kind,
            ty,
            span,
            known,
            loose: false,
        }
    }

    pub(crate) fn with(self, known: Option<Known>) -> Expr {
        let known = known.or(self.known);
        Expr { known, ..self }
    }

    pub(crate) fn num(&self) -> Option<Num> {
        self.ty.num()
    }
}
