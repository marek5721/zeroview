fn main() {
    println!("cargo:rerun-if-env-changed=ZV_LINK");
    println!("cargo:rerun-if-env-changed=ZV_RES");
    // hotové objekty/knihovny navíc (HEIC pro Android, ikona a údaje pro Windows)
    for a in std::env::var("ZV_LINK").unwrap_or_default().split_whitespace() { println!("cargo:rustc-link-arg={a}"); println!("cargo:rerun-if-changed={a}"); }
    if let Ok(r) = std::env::var("ZV_RES") { println!("cargo:rustc-link-arg-bins={r}"); println!("cargo:rerun-if-changed={r}"); }
}
