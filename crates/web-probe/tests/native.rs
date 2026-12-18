#[test]
fn every_probe_program_compiles() {
    assert_eq!(
        web_probe::compiled(),
        5,
        "four samples and one program in two files"
    );
}

#[test]
fn the_host_checks_pass_natively() {
    assert_eq!(
        web_probe::host::hosted(),
        web_probe::host::ALL,
        "every tsw-host check on wasmi"
    );
}
