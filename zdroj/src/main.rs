#![windows_subsystem = "windows"]
use std::path::PathBuf;
use std::time::{Duration, Instant};
use zeroview::{decode, picture::Picture, svg, update, view};

/// Zkouška nové verze před výměnou: umí ještě otevřít základní druhy obrázků?
fn self_test() -> bool {
    let ok = |d: &[u8], e: &str| decode::load_bytes(d.to_vec(), e).is_ok_and(|l| l.pic.w >= 16 && l.pic.px.iter().any(|p| *p != l.pic.px[0]));
    ok(include_bytes!("../assets/zkouska.jpg"), "jpg") && ok(include_bytes!("../assets/zkouska.png"), "png") && ok(include_bytes!("../assets/zkouska.heic"), "heic")
        && ok(include_bytes!("../assets/zkouska.avif"), "avif") && ok(include_bytes!("../assets/ikona.svg"), "svg")
        && svg::message(&[("Zkouška", 20.0, 0xffffff)], 300, 100).is_some_and(|p: Picture| p.px.iter().any(|x| *x != p.px[0]))
}

fn start_instead(exe: PathBuf) -> ! {
    let mut c = std::process::Command::new(exe);
    c.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; let _ = c.exec(); }
    #[cfg(not(unix))]
    let _ = c.spawn();
    std::process::exit(0)
}

fn main() {
    let started = Instant::now();
    std::panic::set_hook(Box::new(|_| {})); // chyby v obrázcích se hlásí větou v okně
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|a| a.to_str()) {
        Some("--zkouska") => std::process::exit(if self_test() { 0 } else { 1 }),
        Some("--aktualizovat") => { let v = update::background(true); update::apply(); println!("{}", v.unwrap_or("nic nového".into())); return; }
        #[cfg(windows)]
        Some("--odinstalovat") => return zeroview::register::uninstall(args.iter().any(|a| a == "--tise")),
        _ => {}
    }
    if let Some(exe) = update::on_start() { start_instead(exe); }

    let path = args.iter().find(|a| !a.to_string_lossy().starts_with("--")).map(|a| {
        let p = PathBuf::from(a);
        std::path::absolute(&p).unwrap_or(p)
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let r = view::run(path, started, Box::new(move || {
        update::mark_good();
        // až když je obrázek vidět a je klid
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            let _ = decode::guard(|| Ok(update::background(false)));
            let _ = tx.send(());
        });
    }));
    if r == Ok(true) {
        update::apply();
        if let Some(p) = update::program() { let _ = std::process::Command::new(p).spawn(); }
        return;
    }
    if let Err(_e) = r {
        #[cfg(not(windows))]
        eprintln!("ZeroView: okno se nepodařilo otevřít ({_e})");
        std::process::exit(1);
    }
    // okno je zavřené; rozdělané stahování smí doběhnout, pak se vymění soubory
    let _ = rx.recv_timeout(Duration::from_secs(120));
    update::apply();
}
