#![no_main]

use std::cell::RefCell;

use harness::{Checker, generate, split};
use libfuzzer_sys::fuzz_target;

thread_local! {
    static CHECKER: RefCell<Checker> = RefCell::new(Checker::new().expect("node and wasmtime start"));
}

fuzz_target!(|data: &[u8]| {
    let src = generate(data);
    let parts = data.first().map_or(0, |b| usize::from(b % 4));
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
        if let Err(m) = got {
            panic!("{m}");
        }
    });
});
