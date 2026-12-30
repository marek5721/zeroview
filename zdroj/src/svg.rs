//! SVG: kreslí se vždy přesně na potřebnou velikost, proto je ostré i po přiblížení.
use crate::{picture::{backing, Picture}, Error, Result};
use resvg::{tiny_skia, usvg};

pub struct Svg { tree: usvg::Tree, pub w: f32, pub h: f32, back: u32, ms: std::sync::atomic::AtomicU32 }

fn has(d: &[u8], what: &[u8]) -> bool { memchr::memmem::find(d, what).is_some() }

pub fn looks_like(d: &[u8]) -> bool {
    let head = &d[..d.len().min(256 * 1024)];
    let t = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head);
    if t.starts_with(b"\xff\xfe") || t.starts_with(b"\xfe\xff") { return utf16(head).is_some_and(|s| s.contains("<svg")); }
    let first = t.iter().position(|b| !b.is_ascii_whitespace()).map(|i| t[i]);
    first == Some(b'<') && (has(t, b"<svg") || has(t, b":svg"))
}
fn utf16(d: &[u8]) -> Option<String> {
    let le = d.starts_with(b"\xff\xfe");
    if !le && !d.starts_with(b"\xfe\xff") { return None; }
    let u: Vec<u16> = d[2..].chunks_exact(2).map(|b| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) }).collect();
    Some(String::from_utf16_lossy(&u))
}

pub fn parse(d: &[u8]) -> Result<Svg> {
    let text = match utf16(d) { Some(s) => s, None => match std::str::from_utf8(d) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => d.iter().map(|b| *b as char).collect(), // starší soubory v jiném kódování
    } };
    build(&text, system_fonts) // písma se hledají, jen když je v kresbě opravdu text
}

fn system_fonts() -> usvg::fontdb::Database {
    let mut db = usvg::fontdb::Database::new();
    db.load_system_fonts();
    if cfg!(target_env = "musl") { db.load_fonts_dir("/system/fonts"); } // Android
    if db.is_empty() { db.load_font_data(FONT.to_vec()); }
    if cfg!(not(windows)) {
        let pick = |db: &usvg::fontdb::Database, names: &[&str]| names.iter().find(|n| db.faces().any(|f| f.families.iter().any(|x| x.0 == **n))).map(|s| s.to_string());
        let sans = pick(&db, &["Arial", "Liberation Sans", "Noto Sans", "Roboto", "DejaVu Sans", "Cantarell"]);
        let serif = pick(&db, &["Times New Roman", "Liberation Serif", "Noto Serif", "DejaVu Serif"]).or(sans.clone());
        let mono = pick(&db, &["Courier New", "Liberation Mono", "Noto Sans Mono", "DejaVu Sans Mono"]).or(sans.clone());
        if let Some(s) = sans { db.set_sans_serif_family(s); }
        if let Some(s) = serif { db.set_serif_family(s); }
        if let Some(s) = mono { db.set_monospace_family(s); }
    }
    db
}

fn build(text: &str, fonts: impl FnOnce() -> usvg::fontdb::Database + Send + 'static) -> Result<Svg> {
    let opt = usvg::Options::default();
    let font = usvg::FontdbResolver::new(fonts);
    let data = usvg::ImageHrefResolver::default_data_resolver();
    // nic z internetu a žádné jiné soubory; jen obrázky vložené přímo uvnitř, a ty v rozumné velikosti
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(move |m, d, o, r| {
                let ok = image::ImageReader::new(std::io::Cursor::new(&d[..])).with_guessed_format().ok()
                    .and_then(|r| r.into_dimensions().ok()).is_none_or(|(w, h)| w as u64 * h as u64 <= 100_000_000);
                if ok { data(m, d, o, r) } else { None }
            }),
            resolve_string: Box::new(|_, _, _| None),
        },
        font: &font,
    };
    let tree = usvg::Tree::from_str(text, &opt, &resolvers).map_err(|_| Error::Damaged)?;
    let s = tree.size();
    if !(s.width() > 0.0 && s.height() > 0.0 && s.width() < 1e7 && s.height() < 1e7) { return Err(Error::Damaged); }
    let mut svg = Svg { w: s.width(), h: s.height(), tree, back: 0, ms: Default::default() };
    // malá zkušební kresba rozhodne o podkladu průhledných obrázků
    let k = 160.0 / svg.w.max(svg.h);
    let (w, h) = (((svg.w * k) as u32).max(1), ((svg.h * k) as u32).max(1));
    let pm = svg.draw(k, 0.0, 0.0, w, h).ok_or(Error::Damaged)?;
    let straight: Vec<[u8; 4]> = pm.pixels().iter().map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    svg.back = backing(&straight);
    Ok(svg)
}

impl Svg {
    fn draw(&self, scale: f32, dx: f32, dy: f32, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
        let mut pm = tiny_skia::Pixmap::new(w, h)?;
        resvg::render(&self.tree, tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy), &mut pm.as_mut());
        Some(pm)
    }
    /// Jak dlouho trvalo poslední kreslení.
    pub fn last_ms(&self) -> u32 { self.ms.load(std::sync::atomic::Ordering::Relaxed) }
    /// Výřez w×h bodů; měřítko a posun kresby v bodech.
    pub fn render(&self, scale: f64, dx: f64, dy: f64, w: u32, h: u32) -> Option<Picture> {
        let t = std::time::Instant::now();
        let pm = self.draw(scale as f32, dx as f32, dy as f32, w, h)?;
        self.ms.store(t.elapsed().as_millis() as u32, std::sync::atomic::Ordering::Relaxed);
        Some(Picture::from_rgba(w, h, pm.data(), true, Some(self.back)))
    }
}

static FONT: &[u8] = include_bytes!("../assets/font.ttf");

/// Krátká věta doprostřed okna, vlastním písmem – nezávisí na tom, co je v počítači.
pub fn message(lines: &[(&str, f64, u32)], w: u32, h: u32) -> Option<Picture> {
    let mut db = usvg::fontdb::Database::new();
    db.load_font_data(FONT.to_vec());
    let name = db.faces().next()?.families.first()?.0.clone();
    let total: f64 = lines.iter().map(|l| l.1 * 1.6).sum();
    let mut y = h as f64 / 2.0 - total / 2.0;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\"><rect width=\"100%\" height=\"100%\" fill=\"#{:06x}\"/>", crate::picture::BACK);
    for (t, size, col) in lines {
        y += size * 1.6;
        let fit = size.min(w as f64 * 0.94 / (t.chars().count().max(1) as f64 * 0.56));
        s += &format!("<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{name}\" font-size=\"{fit}\" fill=\"#{col:06x}\">{}</text>", w as f64 / 2.0, y - size * 0.5, t.replace('&', "&amp;").replace('<', "&lt;"));
    }
    s += "</svg>";
    build(&s, move || db).ok()?.render(1.0, 0.0, 0.0, w, h)
}

/// Tlačítko na úvodní obrazovce: x, y, šířka, výška. `f` je velikost písma.
pub fn button(w: u32, h: u32, f: f64) -> (f64, f64, f64, f64) {
    let bw = (f * 14.0).min(w as f64 * 0.9);
    ((w as f64 - bw) / 2.0, h as f64 / 2.0 + f * 0.6, bw, f * 2.4)
}
/// Úvodní obrazovka bez obrázku.
pub fn start(version: &str, label: &str, state: &str, hover: bool, w: u32, h: u32, f: f64) -> Option<Picture> {
    let mut db = usvg::fontdb::Database::new();
    db.load_font_data(FONT.to_vec());
    let name = db.faces().next()?.families.first()?.0.clone();
    let (bx, by, bw, bh) = button(w, h, f);
    let mid = h as f64 / 2.0;
    let text = |t: &str, y: f64, size: f64, col: &str| {
        let size = size.min(w as f64 * 0.94 / (t.chars().count().max(1) as f64 * 0.56));
        format!("<text x=\"{}\" y=\"{y}\" text-anchor=\"middle\" font-family=\"{name}\" font-size=\"{size}\" fill=\"{col}\">{}</text>", w as f64 / 2.0, t.replace('&', "&amp;").replace('<', "&lt;"))
    };
    let on = !label.is_empty();
    let s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\"><rect width=\"100%\" height=\"100%\" fill=\"#{:06x}\"/>{}{}{}{}{}</svg>", crate::picture::BACK,
        text("Obrázek otevřeš dvojklikem, nebo ho sem přetáhni.", mid - f * 2.6, f, "#e8e8ea"), text(&format!("ZeroView {version}"), mid - f, f * 0.75, "#8c8c92"),
        if on { format!("<rect x=\"{bx}\" y=\"{by}\" width=\"{bw}\" height=\"{bh}\" rx=\"{}\" fill=\"{}\"/>", bh / 2.0, if hover { "#ff9678" } else { "#ff7a59" }) } else { String::new() },
        if on { text(label, by + bh * 0.5 + f * 0.3, f * 0.85, "#18181a") } else { String::new() },
        if state.is_empty() { String::new() } else { text(state, if on { by + bh + f * 1.6 } else { by + bh * 0.65 }, f * 0.75, "#b4b4bc") });
    build(&s, move || db).ok()?.render(1.0, 0.0, 0.0, w, h)
}
