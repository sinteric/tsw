#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let files: Vec<(String, &str)> = text
        .split('\u{0}')
        .enumerate()
        .map(|(i, s)| match s.split_once('\n') {
            Some((name, body)) if name.ends_with(".ts") => (name.to_owned(), body),
            _ => (format!("f{i}.ts"), s),
        })
        .collect();
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| n == p)
            .map(|(_, s)| (*s).to_owned())
    };
    if let Some((entry, _)) = files.first() {
        let _ = tsw::compile_files(entry, &read);
    }
});
