//! Zápis mezi programy pro obrázky (Windows, jen pro přihlášeného uživatele). Na Linuxu to dělá balíček .deb.
#[cfg(not(windows))]
pub fn refresh() {}

#[cfg(windows)]
pub use win::*;
#[cfg(windows)]
mod win {
    use crate::{misc::EXT, VERSION};
    use std::path::Path;
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ZeroView";
    pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn set(key: &str, name: &str, value: &str) {
        let v = wide(value);
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2); }
    }
    fn num(key: &str, name: &str, v: u32) { unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_DWORD, (&v as *const u32).cast(), 4); } }
    fn unset(key: &str, name: &str) { unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()); } }
    fn drop_tree(key: &str) { unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()); } }
    fn changed() { unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()); } }

    pub fn register(exe: &Path) {
        let exe = exe.to_string_lossy();
        let cmd = format!("\"{exe}\" \"%1\"");
        let c = r"Software\Classes";
        set(&format!(r"{c}\ZeroView.Image"), "", "Obrázek");
        set(&format!(r"{c}\ZeroView.Image"), "FriendlyTypeName", "Obrázek");
        set(&format!(r"{c}\ZeroView.Image\DefaultIcon"), "", &format!("{exe},0"));
        set(&format!(r"{c}\ZeroView.Image\shell\open\command"), "", &cmd);
        let app = format!(r"{c}\Applications\ZeroView.exe");
        set(&app, "FriendlyAppName", "ZeroView");
        set(&format!(r"{app}\shell\open\command"), "", &cmd);
        let cap = r"Software\ZeroView\Capabilities";
        set(cap, "ApplicationName", "ZeroView");
        set(cap, "ApplicationDescription", "Prohlížeč obrázků");
        set(cap, "ApplicationIcon", &format!("{exe},0"));
        for e in EXT {
            set(&format!(r"{app}\SupportedTypes"), &format!(".{e}"), "");
            set(&format!(r"{cap}\FileAssociations"), &format!(".{e}"), "ZeroView.Image");
            set(&format!(r"{c}\.{e}\OpenWithProgids"), "ZeroView.Image", "");
        }
        set(r"Software\RegisteredApplications", "ZeroView", cap);
        set(UNINSTALL, "DisplayName", "ZeroView");
        set(UNINSTALL, "DisplayVersion", VERSION);
        set(UNINSTALL, "DisplayIcon", &format!("{exe},0"));
        set(UNINSTALL, "Publisher", "ZeroView");
        set(UNINSTALL, "UninstallString", &format!("\"{exe}\" --odinstalovat"));
        num(UNINSTALL, "NoModify", 1);
        num(UNINSTALL, "NoRepair", 1);
        num(UNINSTALL, "EstimatedSize", 14_000);
        changed();
    }
    pub fn unregister() {
        let c = r"Software\Classes";
        for e in EXT { unset(&format!(r"{c}\.{e}\OpenWithProgids"), "ZeroView.Image"); }
        drop_tree(&format!(r"{c}\ZeroView.Image"));
        drop_tree(&format!(r"{c}\Applications\ZeroView.exe"));
        drop_tree(r"Software\ZeroView");
        unset(r"Software\RegisteredApplications", "ZeroView");
        drop_tree(UNINSTALL);
        changed();
    }
    /// Po aktualizaci: nová čísla a případné nové přípony.
    pub fn refresh() {
        if let Ok(e) = std::env::current_exe() { if e.parent().is_some_and(|d| d.join("odinstalovat.txt").exists()) { register(&e); } }
    }
    pub fn ask(text: &str, flags: u32) -> i32 {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("ZeroView").as_ptr(), flags) }
    }
    pub fn uninstall(quiet: bool) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) else { return };
        if !dir.join("odinstalovat.txt").exists() { return; } // smazat jen to, co založila instalace
        if !quiet && ask("Odinstalovat ZeroView?\n\nObrázky zůstanou, smaže se jen program.", MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
        unregister();
        if let Some(d) = crate::update::data_dir() { let _ = std::fs::remove_dir_all(d); }
        if let Ok(l) = std::fs::read_to_string(dir.join("odinstalovat.txt")) { let _ = std::fs::remove_file(l.trim_start_matches('\u{feff}').trim()); } // zástupce v nabídce Start
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() { let _ = std::fs::remove_file(e.path()); }
        // vlastní soubor se smaže, až program skončí
        use std::os::windows::process::CommandExt;
        let d = dir.to_string_lossy();
        let _ = std::process::Command::new("cmd").raw_arg(format!("/d /c \"ping -n 3 127.0.0.1 >nul & del /q \"{d}\\ZeroView.exe\" \"{d}\\*.old*\" & rmdir \"{d}\"\""))
            .creation_flags(0x0800_0000).current_dir(std::env::temp_dir()).spawn();
        if !quiet { ask("Hotovo, ZeroView je pryč.", MB_OK | MB_ICONINFORMATION); }
    }
}
