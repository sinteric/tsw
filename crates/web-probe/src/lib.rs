pub mod host;

const SAMPLES: [&str; 4] = [
    include_str!("../../../samples/async.ts"),
    include_str!("../../../samples/business.ts"),
    include_str!("../../../samples/event.ts"),
    include_str!("../../../samples/sync.ts"),
];

const MAIN: &str = "import { half } from \"./half.ts\";\nexport function run(n: i64): i64 {\n  return half(n) + 1;\n}\n";

const HALF: &str = "export function half(n: i64): i64 {\n  return idiv(n, 2);\n}\n";

fn read(path: &str) -> Option<String> {
    match path {
        "main.ts" => Some(MAIN.to_owned()),
        "half.ts" => Some(HALF.to_owned()),
        _ => None,
    }
}

pub fn compiled() -> u32 {
    let single = SAMPLES
        .iter()
        .filter(|src| tsw::compile(src).is_ok_and(|out| !out.wasm.is_empty()))
        .count();
    let files = usize::from(tsw::compile_files("main.ts", &read).is_ok());
    u32::try_from(single + files).unwrap_or(u32::MAX)
}

#[unsafe(no_mangle)]
pub extern "C" fn compile_all() -> u32 {
    compiled()
}

#[unsafe(no_mangle)]
pub extern "C" fn host_all() -> u32 {
    host::hosted()
}
