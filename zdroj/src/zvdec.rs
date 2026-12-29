//! Pomocník pro Android a zkoušky: zvdec soubor přípona největší_strana nejvíc_bodů
//! → stdout: "ZV01", šířka, výška, původní šířka a výška, počet snímků a pak [čekání ms, body RGBA]…
use std::io::Write;
use std::time::Duration;
use zeroview::{decode::{load_bytes, Kind}, picture::{Picture, Scaler}};

fn fit(p: &Picture, side: u32, pixels: u64) -> Option<(u32, u32, Vec<u32>)> {
    let k = (side as f64 / p.w.max(p.h) as f64).min((pixels as f64 / (p.w as f64 * p.h as f64)).sqrt());
    if k >= 1.0 { return None; }
    let (w, h) = (((p.w as f64 * k) as u32).max(1), ((p.h as f64 * k) as u32).max(1));
    let mut out = Vec::new();
    let l = p.level(k);
    Scaler::default().scale(l, (0.0, 0.0, l.0 as f64, l.1 as f64), w, h, &mut out);
    Some((w, h, out))
}
fn put(o: &mut impl Write, px: &[u32], wait: u32) -> std::io::Result<()> {
    o.write_all(&wait.to_le_bytes())?;
    let mut b = Vec::with_capacity(1 << 20);
    for c in px.chunks(1 << 18) {
        b.clear();
        for p in c { b.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]); }
        o.write_all(&b)?;
    }
    Ok(())
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let side = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(16384);
    let pixels = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(400_000_000);
    // velký zásobník: i hodně zanořené SVG musí projít
    let r = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
        std::panic::set_hook(Box::new(|_| {}));
        let data = if a.get(1).is_none_or(|p| p == "-") { let mut v = Vec::new(); std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut v).ok(); v } else { std::fs::read(&a[1]).unwrap_or_default() };
        let l = match load_bytes(data, a.get(2).map(|s| s.as_str()).unwrap_or("")) { Ok(l) => l, Err(e) => { println!("CHYBA {}", e.text()); return 2; } };
        let o = &mut std::io::stdout().lock();
        let vector = matches!(l.kind, Kind::Svg(_));
        let pic = match &l.kind {
            Kind::Svg(s) => { // vektor rovnou na velikost obrazovky, s rezervou na přiblížení
                let k = (side.min(4096) as f64 / s.w.max(s.h) as f64).min((pixels as f64 / (s.w as f64 * s.h as f64)).sqrt());
                let (w, h) = (((s.w as f64 * k) as u32).max(1), ((s.h as f64 * k) as u32).max(1));
                std::sync::Arc::new(s.render(k, 0.0, 0.0, w, h).unwrap_or_else(|| Picture::raw(1, 1, vec![0])))
            }
            _ => l.pic.clone(),
        };
        let small = fit(&pic, side, pixels);
        let (w, h, px) = match &small { Some(s) => (s.0, s.1, &s.2[..]), None => (pic.w, pic.h, &pic.px[..]) };
        let mut head = b"ZV01".to_vec();
        for v in [w, h, pic.w, pic.h, vector as u32, matches!(l.kind, Kind::Anim(_)) as u32] { head.extend_from_slice(&v.to_le_bytes()); }
        if o.write_all(&head).is_err() { return 0; }
        if let Kind::Anim(anim) = l.kind {
            anim.play(|(p, t): (std::sync::Arc<Picture>, Duration)| {
                let s = fit(&p, side, pixels);
                put(o, s.as_ref().map(|s| &s.2[..]).unwrap_or(&p.px), t.as_millis() as u32).and_then(|_| o.flush()).is_ok()
            });
        } else { let _ = put(o, px, 0); }
        let _ = o.flush();
        0
    }).ok().and_then(|t| t.join().ok()).unwrap_or(3);
    std::process::exit(r);
}
