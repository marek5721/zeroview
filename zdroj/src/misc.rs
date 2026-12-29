//! Drobnosti: přípony, řazení jmen jako v Průzkumníku, kolik paměti si smíme vzít.
use std::cmp::Ordering;

/// Přípony, které se nabízejí k otevření a listuje se jimi ve složce.
pub const EXT: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "gif", "bmp", "dib", "webp", "heic", "heif", "hif", "avif", "svg", "svgz", "tif", "tiff", "ico", "cur",
    "jxl", "jp2", "j2k", "jpf", "jpx", "psd", "psb", "tga", "exr", "hdr", "dds", "qoi", "pnm", "pbm", "pgm", "ppm", "pam", "pcx", "ff",
    "cr2", "cr3", "nef", "nrw", "arw", "sr2", "srf", "dng", "raf", "orf", "rw2", "pef", "srw", "3fr", "iiq", "erf", "rwl", "mrw", "x3f",
];
pub fn ext_of(p: &std::path::Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn is_image_name(p: &std::path::Path) -> bool { EXT.contains(&ext_of(p).as_str()) }

/// obrázek2 < obrázek10, velikost písmen a háčky nerozhodují (až když je zbytek stejný)
pub fn natural(a: &str, b: &str) -> Ordering {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let run = |v: &[char], mut k: usize| { while k < v.len() && v[k] == '0' { k += 1; } let s = k; while k < v.len() && v[k].is_ascii_digit() { k += 1; } (s, k) };
            let ((s1, e1), (s2, e2)) = (run(&x, i), run(&y, j));
            let o = (e1 - s1).cmp(&(e2 - s2)).then_with(|| x[s1..e1].cmp(&y[s2..e2]));
            if o != Ordering::Equal { return o; }
            i = e1; j = e2;
        } else {
            let o = fold(x[i]).cmp(&fold(y[j]));
            if o != Ordering::Equal { return o; }
            i += 1; j += 1;
        }
    }
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| a.cmp(b))
}
fn fold(c: char) -> (char, u8) {
    let c = c.to_lowercase().next().unwrap_or(c);
    const M: &[(&str, char)] = &[("áäâà", 'a'), ("čç", 'c'), ("ď", 'd'), ("éěëè", 'e'), ("í", 'i'), ("ĺľ", 'l'), ("ňñ", 'n'), ("óôöő", 'o'), ("řŕ", 'r'), ("š", 's'), ("ť", 't'), ("úůüű", 'u'), ("ý", 'y'), ("ž", 'z')];
    M.iter().find(|m| m.0.contains(c)).map(|m| (m.1, 1)).unwrap_or((c, 0))
}

/// Volná paměť v bajtech.
pub fn free_memory() -> u64 {
    #[cfg(all(windows, feature = "desktop"))]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 { return m.ullAvailPhys; }
    }
    #[cfg(unix)]
    if let Ok(s) = std::fs::read_to_string("/proc/meminfo") {
        if let Some(k) = s.lines().find_map(|l| l.strip_prefix("MemAvailable:")).and_then(|l| l.trim().trim_end_matches("kB").trim().parse::<u64>().ok()) { return k * 1024; }
    }
    2 << 30
}
/// Největší obrázek (v bodech), který se do paměti pohodlně vejde.
pub fn max_pixels() -> u64 { (free_memory() / 14).clamp(20_000_000, 1_000_000_000) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order() {
        let mut v = vec!["IMG_10.jpg", "img_9.jpg", "čáp.png", "cukr.png", "dům.png", "a002.jpg", "a10.jpg", "a1.jpg", "Žába.jpg"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["a1.jpg", "a002.jpg", "a10.jpg", "cukr.png", "čáp.png", "dům.png", "img_9.jpg", "IMG_10.jpg", "Žába.jpg"]);
    }
}
