pub(crate) const WIT_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wit {
    S8,
    S16,
    S32,
    S64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Bool,
    String,
    List(Box<Wit>),
    Record(Vec<(String, Wit)>),
    Option(Box<Wit>),
    Handle(String),
    Func,
    Enum(String, Vec<String>),
    Tagged(String, Vec<(String, Vec<(String, Wit)>)>),
    Decimal,
    Places,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub params: Vec<Wit>,
    pub result: Option<Wit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnParam {
    pub import: String,
    pub index: usize,
    pub export: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Interface {
    pub imports: Vec<Item>,
    pub exports: Vec<Item>,
    pub fn_params: Vec<FnParam>,
}

impl Interface {
    pub fn import(&self, name: &str) -> Option<&Item> {
        self.imports.iter().find(|i| i.name == name)
    }

    pub fn export(&self, name: &str) -> Option<&Item> {
        self.exports.iter().find(|i| i.name == name)
    }
}
