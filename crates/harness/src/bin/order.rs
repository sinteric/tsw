fn main() -> std::io::Result<()> {
    let to = harness::root().join("crates/tsw/src/order/weights.bin");
    std::fs::write(to, harness::order_table())
}
