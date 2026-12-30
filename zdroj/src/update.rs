//! Aktualizace z GitHubu: na pozadí stáhnout, ověřit podpis, vyzkoušet a po zavření okna vyměnit.
use crate::{pack, VERSION};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const URL: &str = "https://raw.githubusercontent.com/marek5721/zeroview/main/latest.json";
const KEY: &[u8; 32] = include_bytes!("../assets/klic.pub");
const PLATFORM: &str = if cfg!(windows) { "windows" } else { "linux" };
const EVERY: u64 = 4 * 3600;
const MAX_SIZE: u64 = 90 << 20;

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

pub fn parse(v: &str) -> Option<[u32; 3]> {
    let p: Vec<u32> = v.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    p.try_into().ok()
}
fn newer(a: &str, b: &str) -> bool { matches!((parse(a), parse(b)), (Some(x), Some(y)) if x > y) }

/// Složka na stav a stažené věci.
pub fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("ZeroView"));
    #[cfg(not(windows))]
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).map(|d| d.join("zeroview"))
}
fn exe_dir() -> Option<PathBuf> { std::env::current_exe().ok()?.canonicalize().ok()?.parent().map(|p| p.to_path_buf()) }
/// Kam patří nová verze. Na Windows vedle programu, na Linuxu do domovské složky (do /usr smí jen správce).
fn target_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return exe_dir().filter(|d| d.join("odinstalovat.txt").exists());
    #[cfg(not(windows))]
    data_dir().map(|d| d.join("app"))
}

fn state_file() -> Option<PathBuf> { data_dir().map(|d| d.join("stav.json")) }
fn state() -> Value { state_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or(json!({})) }
fn change(f: impl FnOnce(&mut Value)) {
    let Some(p) = state_file() else { return };
    let mut s = state();
    f(&mut s);
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    if std::fs::write(&tmp, s.to_string()).is_ok() && std::fs::rename(&tmp, &p).is_err() { let _ = std::fs::remove_file(&tmp); }
}

/// Počítá starty nové verze, která ještě nedošla až k obrázku. Vrací true, když je čas ji vrátit.
fn gave_up(version: &str) -> bool {
    let s = state();
    if s["zkouska"].as_str() != Some(version) { return false; }
    let (starts, last, t) = (s["starty"].as_u64().unwrap_or(0), s["start"].as_u64().unwrap_or(0), now());
    // několik obrázků otevřených najednou se počítá jako jeden start
    if t.saturating_sub(last) <= 10 { return false; }
    if starts >= 2 {
        change(|s| { s["vadna"] = json!(version); s["zkouska"] = Value::Null; s["starty"] = json!(0); });
        return true;
    }
    change(|s| { s["starty"] = json!(starts + 1); s["start"] = json!(t); });
    false
}
/// Hned po spuštění. Když nová verze opakovaně nedojde až k obrázku, vrátí předchozí.
/// Vrací program, který se má spustit místo tohoto.
#[cfg(windows)]
pub fn on_start() -> Option<PathBuf> {
    let me = exe_dir()?;
    (gave_up(VERSION) && pack::restore(&me)).then(|| me.join(pack::EXE))
}
/// Na Linuxu program ze systému jen předá slovo novější verzi v domovské složce a hlídá, že naběhla.
#[cfg(not(windows))]
pub fn on_start() -> Option<PathBuf> {
    let (me, app) = (exe_dir()?, target_dir()?);
    if app.canonicalize().is_ok_and(|a| a == me) { return None; }
    let exe = app.join(pack::EXE);
    if !exe.exists() { return None; }
    let ver = || std::fs::read_to_string(app.join("VERZE")).unwrap_or_default().trim().to_string();
    if newer(&ver(), VERSION) && gave_up(&ver()) && !pack::restore(&app) { let _ = std::fs::remove_dir_all(&app); }
    if exe.exists() && newer(&ver(), VERSION) { return Some(exe); }
    let _ = std::fs::remove_dir_all(&app); // systém už má stejnou nebo novější
    None
}
/// Obrázek je na obrazovce → tahle verze funguje.
pub fn mark_good() {
    if state()["zkouska"].as_str() == Some(VERSION) {
        change(|s| { s["zkouska"] = Value::Null; s["starty"] = json!(0); });
        crate::register::refresh();
    }
    if let Some(d) = exe_dir().filter(|d| pack::old(&d.join(pack::EXE)).exists()) { pack::clean(&d); }
}

fn agent(roots: ureq::tls::RootCerts) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(roots).build();
    ureq::Agent::config_builder().tls_config(tls).max_redirects(4)
        .timeout_connect(Some(Duration::from_secs(10))).timeout_global(Some(Duration::from_secs(300)))
        .user_agent(format!("ZeroView/{VERSION}")).build().into()
}
fn safe(u: &str) -> bool { u.starts_with("https://") || u.starts_with("http://127.0.0.1:") }
/// Nejdřív s certifikáty uvnitř programu; když spojení kontroluje antivirus vlastním certifikátem, pak s těmi ze systému.
pub fn get(url: &str, max: u64) -> Option<Vec<u8>> { fetch(url, max, &mut |_| {}) }
fn fetch(url: &str, max: u64, got: &mut dyn FnMut(u64)) -> Option<Vec<u8>> {
    use std::io::Read;
    use ureq::tls::RootCerts;
    if !safe(url) { return None; }
    for roots in [RootCerts::WebPki, RootCerts::PlatformVerifier] {
        match agent(roots).get(url).header("Cache-Control", "no-cache").call() {
            Ok(mut r) => {
                let mut body = r.body_mut().with_config().limit(max).reader();
                let (mut out, mut b) = (Vec::new(), vec![0u8; 1 << 16]);
                loop { match body.read(&mut b) { Ok(0) => return Some(out), Ok(n) => { out.extend_from_slice(&b[..n]); got(out.len() as u64); } Err(_) => return None } }
            }
            Err(ureq::Error::StatusCode(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Timeout(_)) => return None,
            Err(_) => {}
        }
    }
    None
}
/// Adresa souboru je vždy vedle latest.json: jen holé jméno, nic jiného.
fn beside(base: &str, file: &str) -> Option<String> {
    let ok = !file.is_empty() && file.len() < 120 && !file.starts_with('.') && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    ok.then(|| format!("{}/{file}", base.rsplit_once('/').unwrap().0))
}
pub fn signed_text(version: &str, sha: &str) -> String { format!("zeroview\n{PLATFORM}\n{version}\n{sha}") }
fn verify(version: &str, sha: &str, sig: &str, data: &[u8]) -> bool {
    let real: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    let Some(sig) = unhex(sig).and_then(|b| <[u8; 64]>::try_from(b).ok()) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(KEY) else { return false };
    real == sha && key.verify_strict(signed_text(version, sha).as_bytes(), &Signature::from_bytes(&sig)).is_ok()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() { return None; }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}

/// Jen jeden ZeroView najednou.
struct Lock(PathBuf);
impl Lock {
    fn take(d: &Path) -> Option<Lock> {
        std::fs::create_dir_all(d).ok()?;
        let p = d.join("zamek");
        if std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 900) { let _ = std::fs::remove_file(&p); }
        std::fs::OpenOptions::new().write(true).create_new(true).open(&p).ok().map(|_| Lock(p))
    }
}
impl Drop for Lock { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }

/// Jak dopadla kontrola.
pub enum Outcome { Ready(String), Newest, Offline, Bad(String), Failed, NotInstalled }

/// Zkontroluje a připraví novou verzi na pozadí. Bez internetu mlčí.
pub fn background(force: bool) -> Option<String> { match check(force, &mut |_, _| {}) { Outcome::Ready(v) => Some(v), _ => None } }

/// `force` = hned, bez ohledu na čas poslední kontroly. `step` hlásí stahovanou verzi a procenta.
pub fn check(force: bool, step: &mut dyn FnMut(&str, u32)) -> Outcome {
    let (Some(_), Some(dir)) = (target_dir(), data_dir()) else { return Outcome::NotInstalled };
    // kontrola na pozadí i druhé okno smí napřed dodělat svoje
    let mut lock = Lock::take(&dir);
    if force { for _ in 0..240 { if lock.is_some() { break; } std::thread::sleep(Duration::from_millis(250)); lock = Lock::take(&dir); } }
    let Some(_lock) = lock else { return Outcome::Failed };
    if let Some((_, v)) = ready() { return Outcome::Ready(v); }
    let s = state();
    if !force && now().saturating_sub(s["kontrola"].as_u64().unwrap_or(0)) < EVERY { return Outcome::Newest; }
    let url = std::env::var("ZEROVIEW_URL").ok().filter(|u| safe(u)).unwrap_or(URL.into());
    let Some(text) = get(&url, 100_000) else { return Outcome::Offline };
    change(|s| s["kontrola"] = json!(now()));
    let info: Value = serde_json::from_slice(&text).unwrap_or(Value::Null);
    let Some(v) = info["version"].as_str().filter(|v| parse(v).is_some()).map(str::to_string) else { return Outcome::Failed };
    if !newer(&v, VERSION) { return Outcome::Newest; }
    if s["vadna"].as_str() == Some(&v) { return Outcome::Bad(v); }
    match prepare(&dir, &url, &info[PLATFORM], &v, step) { Some(true) => Outcome::Ready(v), Some(false) => Outcome::Bad(v), None => Outcome::Failed }
}
/// Stáhne, ověří a vyzkouší. Some(false) = na tomhle počítači nová verze nefunguje.
fn prepare(dir: &Path, url: &str, p: &Value, v: &str, step: &mut dyn FnMut(&str, u32)) -> Option<bool> {
    let (sha, sig, size) = (p["sha256"].as_str()?, p["sig"].as_str()?, p["size"].as_u64()?);
    if size == 0 || size > MAX_SIZE { return None; }
    let mut last = 0;
    let data = fetch(&beside(url, p["file"].as_str()?)?, size + 1, &mut |n| { let k = (n * 100 / size).min(100) as u32; if k != last { last = k; step(v, k); } })?;
    if data.len() as u64 != size || !verify(v, sha, sig, &data) { return None; }
    let (part, new) = (dir.join("nova.part"), dir.join("nova"));
    let _ = std::fs::remove_dir_all(&part);
    let _ = std::fs::remove_dir_all(&new);
    pack::write_all(&pack::unpack(&data)?, &part).ok()?;
    if !(std::fs::read_to_string(part.join("VERZE")).is_ok_and(|t| t.trim() == v) && try_out(&part.join(pack::EXE))) {
        let _ = std::fs::remove_dir_all(&part);
        change(|s| s["vadna"] = json!(v)); // tady nefunguje, počká se na další
        return Some(false);
    }
    std::fs::rename(&part, &new).ok()?;
    Some(true)
}
/// Program, který se má po výměně spustit znovu.
pub fn program() -> Option<PathBuf> {
    #[cfg(not(windows))]
    if let Some(p) = target_dir().map(|d| d.join(pack::EXE)).filter(|p| p.exists()) { return Some(p); }
    exe_dir().map(|d| d.join(pack::EXE))
}
/// Spustí novou verzi naprázdno: otevře si v paměti pár zkušebních obrázků.
fn try_out(exe: &Path) -> bool {
    let mut c = std::process::Command::new(exe);
    c.arg("--zkouska");
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let Ok(mut p) = c.spawn() else { return false };
    for _ in 0..200 {
        if let Ok(Some(s)) = p.try_wait() { return s.success(); }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = p.kill();
    let _ = p.wait();
    false
}
fn ready() -> Option<(PathBuf, String)> {
    let d = data_dir()?.join("nova");
    let v = std::fs::read_to_string(d.join("VERZE")).ok()?.trim().to_string();
    if newer(&v, VERSION) { return Some((d, v)); }
    let _ = std::fs::remove_dir_all(&d);
    None
}
/// Po zavření okna: vymění soubory za připravenou verzi.
pub fn apply() {
    let (Some((new, v)), Some(to), Some(dir)) = (ready(), target_dir(), data_dir()) else { return };
    let Some(_lock) = Lock::take(&dir) else { return };
    if pack::swap(&new, &to).is_ok() { change(|s| { s["zkouska"] = json!(v); s["starty"] = json!(0); s["start"] = json!(0); }); }
    let _ = std::fs::remove_dir_all(&new);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        let b = "https://raw.githubusercontent.com/a/b/main/latest.json";
        assert_eq!(beside(b, "x-1.zvu").unwrap(), "https://raw.githubusercontent.com/a/b/main/x-1.zvu");
        for f in ["../x", "a/b", "https://zlo.cz/x", "", ".x", "a?b", "a\\b"] { assert!(beside(b, f).is_none(), "{f}"); }
        assert!(newer("1.0.10", "1.0.9") && !newer("1.0.0", "1.0.0") && !newer("x", "1.0.0"));
    }
}
