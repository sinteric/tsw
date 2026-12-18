use std::path::PathBuf;

fn probe() -> Option<Vec<u8>> {
    let path = PathBuf::from(std::env::var_os("TSW_WEB_PROBE")?);
    Some(std::fs::read(&path).expect("reads the probe module"))
}

fn on_wasmtime(wasm: &[u8], export: &str) -> Result<u32, String> {
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, wasm).map_err(|e| e.to_string())?;
    let mut store = wasmtime::Store::new(&engine, ());
    let inst = wasmtime::Linker::new(&engine)
        .instantiate(&mut store, &module)
        .map_err(|e| e.to_string())?;
    let f = inst
        .get_typed_func::<(), u32>(&mut store, export)
        .map_err(|e| e.to_string())?;
    f.call(&mut store, ()).map_err(|e| format!("{e:?}"))
}

fn on_wasmi(wasm: &[u8], export: &str) -> Result<u32, String> {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, wasm).map_err(|e| e.to_string())?;
    let mut store = wasmi::Store::new(&engine, ());
    let inst = wasmi::Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| e.to_string())?;
    let f = inst
        .get_typed_func::<(), u32>(&store, export)
        .map_err(|e| e.to_string())?;
    f.call(&mut store, ()).map_err(|e| e.to_string())
}

#[test]
fn the_compiler_runs_inside_wasm32_unknown_unknown() {
    let Some(wasm) = probe() else {
        eprintln!("TSW_WEB_PROBE is not set; CI's web job sets it");
        return;
    };
    assert_eq!(
        on_wasmtime(&wasm, "compile_all"),
        Ok(5),
        "every program compiles on wasmtime"
    );
    assert_eq!(
        on_wasmi(&wasm, "compile_all"),
        Ok(5),
        "every program compiles on wasmi"
    );
}

#[test]
fn tsw_host_runs_a_program_inside_wasm32_unknown_unknown() {
    let Some(wasm) = probe() else {
        eprintln!("TSW_WEB_PROBE is not set; CI's web job sets it");
        return;
    };
    assert_eq!(
        on_wasmtime(&wasm, "host_all"),
        Ok(web_probe::host::ALL),
        "every tsw-host check inside the probe on wasmtime"
    );
    assert_eq!(
        on_wasmi(&wasm, "host_all"),
        Ok(web_probe::host::ALL),
        "every tsw-host check inside the probe on wasmi"
    );
}
