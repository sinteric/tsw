#![no_main]

use std::cell::RefCell;

use harness::{Checker, generate, generate_dates, generate_json, generate_maps, generate_members, generate_objects, generate_patterns, generate_records, generate_steps, generate_texts, generate_together, split};
use libfuzzer_sys::fuzz_target;

thread_local! {
    static CHECKER: RefCell<Checker> = RefCell::new(Checker::new().expect("node and wasmtime start").skipping_slow());
}

fuzz_target!(|data: &[u8]| {
    let first = data.first().map_or(0, |b| usize::from(*b));
    let (src, parts) = if first >= 240 {
        (generate_maps(data), 0)
    } else if first >= 224 {
        (generate_records(data), 0)
    } else if first >= 212 {
        (generate_dates(data), 0)
    } else if first >= 200 {
        (generate_texts(data), 0)
    } else if first >= 188 {
        (generate_patterns(data), 0)
    } else if first >= 176 {
        (generate_json(data), 0)
    } else if first >= 164 {
        (generate_members(data), 0)
    } else if first >= 152 {
        (generate_steps(data), 0)
    } else if first >= 142 {
        (generate_together(data), 0)
    } else if first >= 132 {
        (generate_objects(data), 0)
    } else {
        (generate(data), first % 4)
    };
    CHECKER.with_borrow_mut(|c| {
        let got = if parts == 0 {
            c.check(&src)
        } else {
            let files = split(&src, parts);
            let refs: Vec<(&str, &str)> = files
                .iter()
                .map(|(p, s)| (p.as_str(), s.as_str()))
                .collect();
            c.check_files(&refs)
        };
        match got {
            Ok(r) => assert!(r.slow == 0 || src.contains("function patterns0"), "Node gave no answer: {src}"),
            Err(m) => panic!("{m}"),
        }
    });
});
