//! Balíček programu (instalace i aktualizace): gzip, v něm soubory za sebou – délka jména, jméno, délka, obsah.
use std::io::Read;
use std::path::Path;

pub const EXE: &str = if cfg!(windows) { "ZeroView.exe" } else { "zeroview" };

fn name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() < 80 && !n.starts_with('.') && !n.contains("..") && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
/// Rozbalí do paměti; jména smí být jen holá, bez cest.
pub fn unpack(data: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut raw = Vec::new();
    const LIMIT: u64 = 200 << 20;
    flate2::read::GzDecoder::new(data).take(LIMIT + 1).read_to_end(&mut raw).ok()?;
    if raw.len() as u64 > LIMIT { return None; }
    let (mut o, mut out) = (0usize, Vec::new());
    while o < raw.len() {
        let n = u16::from_le_bytes(raw.get(o..o + 2)?.try_into().ok()?) as usize;
        let name = std::str::from_utf8(raw.get(o + 2..o + 2 + n)?).ok()?.to_string();
        o += 2 + n;
        let len = u32::from_le_bytes(raw.get(o..o + 4)?.try_into().ok()?) as usize;
        let body = raw.get(o + 4..o + 4 + len)?.to_vec();
        o += 4 + len;
        if !name_ok(&name) { return None; }
        out.push((name, body));
    }
    out.iter().any(|f| f.0 == EXE).then_some(out)
}
pub fn write_all(files: &[(String, Vec<u8>)], dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (n, b) in files {
        let p = dir.join(n);
        std::fs::write(&p, b)?;
        #[cfg(unix)]
        if n == EXE { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))?; }
    }
    Ok(())
}
/// Vymění soubory v `to` za ty z `from`; původní nechá vedle jako *.old. Když něco selže, vrátí vše zpátky.
pub fn swap(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let names: Vec<_> = std::fs::read_dir(from)?.flatten().map(|e| e.file_name()).collect();
    let mut done: Vec<(std::path::PathBuf, bool)> = Vec::new();
    let r = (|| {
        for n in &names {
            let dst = to.join(n);
            let had = dst.exists();
            if had { drop_old(&dst); std::fs::rename(&dst, old(&dst))?; }
            done.push((dst.clone(), had));
            if std::fs::rename(from.join(n), &dst).is_err() { std::fs::copy(from.join(n), &dst)?; }
        }
        Ok(())
    })();
    if r.is_err() {
        for (dst, had) in done { let _ = std::fs::remove_file(&dst); if had { let _ = std::fs::rename(old(&dst), &dst); } }
    }
    r
}
pub fn old(p: &Path) -> std::path::PathBuf { let mut s = p.as_os_str().to_owned(); s.push(".old"); s.into() }
/// Smaže starou zálohu; když ji ještě drží běžící program, aspoň ji uhne z cesty.
fn drop_old(p: &Path) {
    let o = old(p);
    if o.exists() && std::fs::remove_file(&o).is_err() {
        for i in 0..50 { let mut s = o.clone().into_os_string(); s.push(format!("{i}")); if std::fs::rename(&o, &s).is_ok() { break; } }
    }
}
/// Uklidí všechny zálohy.
pub fn clean(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.split(".old").nth(1).is_some_and(|t| t.bytes().all(|b| b.is_ascii_digit())) { let _ = std::fs::remove_file(e.path()); }
    }
}
/// Vrátí předchozí verzi ze záloh. Vrací false, když žádná není.
pub fn restore(dir: &Path) -> bool {
    if !old(&dir.join(EXE)).exists() { return false; }
    let mut ok = true;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if let Some(base) = n.strip_suffix(".old") {
            let (dst, bad) = (dir.join(base), dir.join(format!("{base}.vadny")));
            let _ = std::fs::remove_file(&bad);
            let _ = std::fs::rename(&dst, &bad);
            ok &= std::fs::rename(e.path(), &dst).is_ok();
            let _ = std::fs::remove_file(&bad);
        }
    }
    ok
}
