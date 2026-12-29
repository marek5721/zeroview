// zkouška spojení: cargo run --release --features desktop --example sit -- <adresa>
fn main() {
    for u in std::env::args().skip(1) { println!("{u}: {:?} bajtů", zeroview::update::get(&u, 1 << 20).map(|v| v.len())); }
}
