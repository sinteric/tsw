use std::fmt::Write;

use harness::Checker;

const CHUNK: usize = 2048;

fn literal(cps: impl IntoIterator<Item = u32>) -> String {
    let mut out = String::from("\"");
    for cp in cps {
        let Some(ch) = char::from_u32(cp) else {
            continue;
        };
        if ch == '"' || ch == '\\' || ch.is_control() || cp == 0x2028 || cp == 0x2029 {
            let _ = write!(out, "\\u{{{cp:x}}}");
        } else {
            out.push(ch);
        }
    }
    out.push('"');
    out
}

fn program(texts: &[String]) -> String {
    let mut src = String::new();
    for (k, t) in texts.iter().enumerate() {
        let _ = writeln!(
            src,
            "export function lower{k}(): string {{\n  return {t}.toLowerCase();\n}}\nexport function upper{k}(): string {{\n  return {t}.toUpperCase();\n}}"
        );
    }
    src
}

fn check(texts: &[String]) {
    let mut c = Checker::new().expect("node and wasmtime start");
    for group in texts.chunks(32) {
        let r = c.check(&program(group)).map_err(|m| m.what).unwrap();
        assert_eq!(r.calls, group.len() * 2, "every export ran");
    }
}

fn all_code_points() -> Vec<u32> {
    (0..=0x10_ffff)
        .filter(|cp| !(0xd800..=0xdfff).contains(cp))
        .collect()
}

#[test]
fn every_code_point_matches_node() {
    let cps = all_code_points();
    let texts: Vec<String> = cps
        .chunks(CHUNK)
        .map(|c| literal(c.iter().copied()))
        .collect();
    check(&texts);
}

fn sigma_cases(x: u32) -> Vec<u32> {
    let a = u32::from('A');
    let sigma = 0x3a3;
    let space = 0x20;
    vec![
        x, sigma, space, a, x, sigma, space, sigma, x, space, a, sigma, x, space, a, sigma, x, a,
        space, a, x, x, sigma, x, x, a, space,
    ]
}

#[test]
fn final_sigma_matches_node() {
    let near: Vec<u32> = all_code_points()
        .into_iter()
        .filter(|&cp| cp < 0x2_0000 || (0xe_0000..0xe_1000).contains(&cp) || cp % 101 == 0)
        .collect();
    let texts: Vec<String> = near
        .chunks(CHUNK / 16)
        .map(|c| literal(c.iter().flat_map(|&x| sigma_cases(x))))
        .collect();
    check(&texts);
}

#[test]
fn mixed_text_matches_node() {
    let texts: Vec<String> = [
        "",
        "abc 123",
        "HeLLo World",
        "ÀÉÎ ÕÜ Ÿ ÿ µ ß ẞ",
        "İstanbul ı I",
        "ΟΔΟΣ ΣΑΣ Σ aΣ. Σ́a ΑΣ̈ ΣΣ",
        "straße ŉ ﬃ ΐ ǅ ǆ ǈ",
        "가나다 abc 😀 X 𐐨 𐐀 𞤢 𞤀",
        "ꞵꞴ Ⱥ ⱥ Ȿ ɀ",
        "\u{345} \u{3b9}\u{345} ᾳ ᾼ ῳ",
        "Ա և ﬓ",
        "a\u{0}b\u{7f}C",
    ]
    .iter()
    .map(|s| literal(s.chars().map(u32::from)))
    .collect();
    check(&texts);
}

#[test]
fn ascii_runs_match_node() {
    let body = "AbCdEfGhIjKlMnOpQ[@`{z";
    let mut texts = vec![];
    for pre in ["", "ß", "İ", "ﬃ", "Σ", "가", "a", "ÀÀ"] {
        for n in 0..=body.len() {
            for post in ["", "ß", "Σ", "é", "Z"] {
                let s = format!("{pre}{}{post}", &body[..n]);
                texts.push(literal(s.chars().map(u32::from)));
            }
        }
    }
    check(&texts);
}
