use std::time::{Duration, Instant};

const NESTED_ANGLE_PARENS: &str = "uS<(S<(nV=(S<(S<(S<(nV=(S<(S<(nV=S<(S<(nV=(S<(S<(nV=(un<(nV=S<(S<(nV=(S<(S<(S<(nV=(S<(S<(S<(nV=(S<(S<(nV=S<(S<(nV=(S<(S<(nV=(un<(nV=S<(S<(nV=(unnVown)";

#[test]
fn nested_angle_parens_are_rejected_quickly() {
    let start = Instant::now();
    assert!(tsw::compile(NESTED_ANGLE_PARENS).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
}
