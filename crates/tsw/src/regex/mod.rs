use oxc_ast::ast::{RegExpFlags, RegExpLiteral};
use wasm_encoder::Function as WFunction;

mod emit;
mod forms;
mod graph;
pub(crate) mod help;
mod set;
mod table;
mod tree;

pub(crate) use emit::Room;
use graph::Graph;
pub(crate) use table::CHARACTER_TABLE;
pub(crate) use tree::Refusal;

pub(crate) struct Regex {
    pub(crate) source: String,
    pub(crate) flags: String,
    pub(crate) global: bool,
    pub(crate) sticky: bool,
    pub(crate) names: Vec<Option<String>>,
    pub(crate) sure: Vec<bool>,
    graph: Graph,
}

impl Regex {
    pub(crate) fn read(lit: &RegExpLiteral<'_>) -> Result<Regex, Box<Refusal>> {
        let tree = tree::read(lit)?;
        let groups = tree.names.len() as u32;
        let Ok(graph) = Graph::of(&tree.node, groups) else {
            return Err(Box::new(Refusal {
                span: lit.span,
                rule: "regex-size",
                msg: "this pattern is too long once its repeats are written out: make the counts smaller, or check the length of the match in the program".to_owned(),
                fix: None,
            }));
        };
        Ok(Regex {
            source: lit.regex.pattern.text.to_string(),
            flags: lit.regex.flags.to_string(),
            global: lit.regex.flags.contains(RegExpFlags::G),
            sticky: lit.regex.flags.contains(RegExpFlags::Y),
            sure: tree.node.sure(groups),
            names: tree.names,
            graph,
        })
    }

    pub(crate) fn function(&self, room: &mut Room<'_>) -> WFunction {
        emit::function(&self.graph, self.sticky, room)
    }
}
