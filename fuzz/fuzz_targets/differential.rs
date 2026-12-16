#![no_main]

use std::cell::RefCell;

use harness::{Checker, generate};
use libfuzzer_sys::fuzz_target;

thread_local! {
    static CHECKER: RefCell<Checker> = RefCell::new(Checker::new().expect("node and wasmtime start"));
}

fuzz_target!(|data: &[u8]| {
    let src = generate(data);
    CHECKER.with_borrow_mut(|c| {
        if let Err(m) = c.check(&src) {
            panic!("{m}");
        }
    });
});
