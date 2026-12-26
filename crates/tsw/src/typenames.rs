pub(crate) fn words(text: &str) -> impl Iterator<Item = (bool, &str)> {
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

fn outside(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut depth = 0usize;
    let (mut quoted, mut escaped) = (false, false);
    let mut last = ' ';
    text.char_indices().filter(move |(_, c)| {
        let c = *c;
        let ends = c == '"' && !escaped;
        escaped = quoted && c == '\\' && !escaped;
        if ends {
            quoted = !quoted;
        }
        let before = std::mem::replace(&mut last, c);
        if quoted || ends {
            return false;
        }
        match c {
            '>' if before == '=' => {}
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => return depth == 0,
        }
        false
    })
}

fn in_list(el: &str) -> String {
    if outside(el).any(|(_, c)| c == ' ') {
        format!("({el})")
    } else {
        el.to_owned()
    }
}

pub fn list_name(el: &str) -> String {
    format!("{}[]", in_list(el))
}

pub fn type_args(name: &str) -> Option<(&str, Vec<String>)> {
    let (base, rest) = name.split_once('<')?;
    let inner = rest.strip_suffix('>')?;
    let mut args = vec![];
    let mut from = 0;
    for (at, _) in outside(inner).filter(|(_, c)| *c == ',') {
        args.push(inner[from..at].trim().to_owned());
        from = at + 1;
    }
    args.push(inner[from..].trim().to_owned());
    Some((base, args))
}

pub fn fill_name<'a>(text: &str, arg: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut out = String::new();
    let mut words = words(text).peekable();
    while let Some((word, s)) = words.next() {
        let of_list = words.peek().is_some_and(|(_, s)| s.starts_with("[]"));
        match arg(s).filter(|_| word) {
            Some(a) if of_list => out.push_str(&in_list(a)),
            Some(a) => out.push_str(a),
            None => out.push_str(s),
        }
    }
    out
}
