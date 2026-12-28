use crate::textform::{Hole, TextForm};

use super::Regex;
use super::graph::Graph;
use super::set::Set;
use super::tree::{Assert, Node, Repeat};

fn text(t: &str) -> Node {
    let one = |c: char| Node::Set(Set::one(c as u32));
    Node::Seq(t.chars().map(one).collect())
}

fn any_of(chars: &str) -> Node {
    Node::Set(Set::of(
        chars.chars().map(|c| (c as u32, c as u32)).collect(),
    ))
}

fn repeat(node: Node, min: u32, max: Option<u32>) -> Node {
    Node::Repeat(Box::new(Repeat {
        node,
        min,
        max,
        greedy: true,
        groups: 0..0,
    }))
}

fn digits(min: u32) -> Node {
    repeat(Node::Set(Set::digits()), min, None)
}

fn maybe(all: Vec<Node>) -> Node {
    repeat(Node::Seq(all), 0, Some(1))
}

fn number() -> Node {
    let whole = vec![digits(1), maybe(vec![text("."), digits(0)])];
    let real = Node::Alt(vec![
        Node::Seq(whole),
        Node::Seq(vec![text("."), digits(1)]),
    ]);
    let power = vec![any_of("eE"), maybe(vec![any_of("+-")]), digits(1)];
    let plain = vec![maybe(vec![any_of("+-")]), real, maybe(power)];
    let words = Node::Seq(vec![maybe(vec![text("-")]), text("Infinity")]);
    Node::Alt(vec![Node::Seq(plain), text("NaN"), words])
}

fn hole(h: Hole) -> Node {
    match h {
        Hole::Text => repeat(Node::Set(Set::all()), 0, None),
        Hole::Number => number(),
        Hole::Whole => Node::Seq(vec![maybe(vec![text("-")]), digits(1)]),
    }
}

fn whole(form: &TextForm) -> Node {
    let (start, more) = form.parts();
    let more = more.flat_map(|(h, after)| [hole(h), text(after)]);
    let all = [Node::Assert(Assert::Start), text(start)];
    let end = [Node::Assert(Assert::End)];
    Node::Seq(all.into_iter().chain(more).chain(end).collect())
}

impl Regex {
    pub(crate) fn of_forms(forms: &[TextForm]) -> Regex {
        let node = Node::Alt(forms.iter().map(whole).collect());
        let Ok(graph) = Graph::of(&node, 0) else {
            unreachable!("the forms are counted before");
        };
        Regex {
            source: String::new(),
            flags: String::new(),
            global: false,
            sticky: true,
            names: vec![],
            sure: vec![],
            graph,
        }
    }
}
