use std::collections::HashSet;

const IN_EVERY_OBJECT: [&str; 12] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
];

pub(crate) fn in_every_object(name: &str) -> bool {
    IN_EVERY_OBJECT.contains(&name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Has {
    Always,
    Maybe,
    Never,
}

pub(crate) fn telling<'n>(
    count: usize,
    names: impl Iterator<Item = &'n str>,
    has: impl Fn(usize, &str) -> Has,
) -> Option<Vec<String>> {
    let mut told: Vec<String> = vec![];
    for name in names {
        let all: Vec<Has> = (0..count).map(|i| has(i, name)).collect();
        let tells = all.contains(&Has::Never) && !all.contains(&Has::Maybe);
        if tells && !told.iter().any(|t| t == name) && !in_every_object(name) {
            told.push(name.to_owned());
        }
    }
    let mut apart = HashSet::new();
    let own = |i: usize| -> Vec<bool> { told.iter().map(|n| has(i, n) == Has::Always).collect() };
    let whole = (0..count).all(|i| apart.insert(own(i)));
    whole.then_some(told)
}
