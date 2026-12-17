#[test]
fn every_probe_program_compiles() {
    assert_eq!(
        web_probe::compiled(),
        5,
        "four samples and one program in two files"
    );
}
