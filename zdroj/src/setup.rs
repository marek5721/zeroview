//! Instalace pro Windows: jeden soubor, bez práv správce.
#![windows_subsystem = "windows"]
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::path::PathBuf;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use zeroview::{pack, register::*, VERSION};
    static DATA: &[u8] = include_bytes!(env!("ZV_PAYLOAD"));
    let quiet = std::env::args().any(|a| a == "--tise");
    let fail = |t: &str| { if !quiet { ask(t, MB_OK | MB_ICONERROR); } std::process::exit(1) };
    if !quiet && ask(&format!("Nainstalovat ZeroView {VERSION}?\n\nProhlížeč obrázků – jen pro tebe, bez práv správce."), MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { return fail("Nenašel jsem složku uživatele.") };
    let dir = PathBuf::from(base).join("Programs").join("ZeroView");
    let Some(mut files) = pack::unpack(DATA) else { return fail("Instalační soubor je poškozený, stáhni ho znovu.") };
    // zástupce v nabídce Start
    let link = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\ZeroView.lnk"));
    files.push(("odinstalovat.txt".into(), link.as_ref().map(|l| l.to_string_lossy().into_owned()).unwrap_or_default().into_bytes()));
    let tmp = dir.with_file_name("ZeroView.nova");
    let _ = std::fs::remove_dir_all(&tmp);
    if pack::write_all(&files, &tmp).and_then(|_| pack::swap(&tmp, &dir)).is_err() { let _ = std::fs::remove_dir_all(&tmp); return fail("Nepodařilo se zapsat program na disk."); }
    let _ = std::fs::remove_dir_all(&tmp);
    pack::clean(&dir);
    let exe = dir.join(pack::EXE);
    register(&exe);
    if let Some(l) = link { shortcut(&exe, &l); }
    if quiet { return; }
    if ask("Hotovo, ZeroView je nainstalovaný.\n\nTeď se otevře Nastavení Windows, kde ho zvolíš jako výchozí program pro obrázky. Windows to programům samotným nedovolí.\n\nOtevřít nastavení?", MB_YESNO | MB_ICONINFORMATION) == IDYES {
        let url = wide("ms-settings:defaultapps?registeredAppUser=ZeroView");
        unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL); }
    }
}

/// Zástupce v nabídce Start vytvoří samy Windows (IShellLink); bez něj se program obejde.
#[cfg(windows)]
fn shortcut(exe: &std::path::Path, link: &std::path::Path) {
    use std::ffi::c_void;
    use windows_sys::{core::GUID, Win32::System::Com::*};
    use zeroview::register::wide;
    type Obj = *mut *const usize;
    const LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const ISHELLLINKW: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const IPERSISTFILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    if let Some(d) = link.parent() { let _ = std::fs::create_dir_all(d); }
    let (exe, link) = (wide(&exe.to_string_lossy()), wide(&link.to_string_lossy()));
    // pořadí funkcí v rozhraních je dané Windows: 17 = ikona, 20 = cesta; 0 = jiné rozhraní, 2 = uvolnit, 6 = uložit
    unsafe {
        let f = |o: Obj, i: usize| *(*o).add(i);
        if CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) < 0 { return; }
        let mut l: Obj = std::ptr::null_mut();
        if CoCreateInstance(&LINK, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &ISHELLLINKW, (&mut l as *mut Obj).cast()) >= 0 && !l.is_null() {
            std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const u16) -> i32>(f(l, 20))(l, exe.as_ptr());
            std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const u16, i32) -> i32>(f(l, 17))(l, exe.as_ptr(), 0);
            let mut p: Obj = std::ptr::null_mut();
            if std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const GUID, *mut *mut c_void) -> i32>(f(l, 0))(l, &IPERSISTFILE, (&mut p as *mut Obj).cast()) >= 0 && !p.is_null() {
                std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const u16, i32) -> i32>(f(p, 6))(p, link.as_ptr(), 1);
                std::mem::transmute::<usize, unsafe extern "system" fn(Obj) -> u32>(f(p, 2))(p);
            }
            std::mem::transmute::<usize, unsafe extern "system" fn(Obj) -> u32>(f(l, 2))(l);
        }
        CoUninitialize();
    }
}
