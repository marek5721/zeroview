//! Fotky z foťáků (RAW): ukáže se velký JPG náhled, který do nich foťák ukládá.
use memchr::memmem;

pub fn is_raw(d: &[u8], ext: &str) -> bool {
    const EXT: &[&str] = &["cr2", "nef", "nrw", "arw", "sr2", "srf", "dng", "pef", "srw", "3fr", "fff", "iiq", "erf", "mef", "mos", "dcr", "kdc", "rwl", "mrw", "x3f", "orf", "rw2", "raf", "cr3", "crw", "raw"];
    if d.starts_with(b"FUJIFILMCCD-RAW") || d.starts_with(b"IIU\0") || d.starts_with(b"IIRO") || d.starts_with(b"IIRS") || d.starts_with(b"MMOR") || d.starts_with(b"FOVb") || d.starts_with(b"\0MRM") { return true; }
    if d.len() > 12 && &d[4..12] == b"ftypcrx " { return true; }
    if !(d.starts_with(b"II*\0") || d.starts_with(b"MM\0*")) { return false; }
    d.get(8..10) == Some(b"CR") || EXT.contains(&ext) || Tiff::new(d).is_some_and(|t| t.looks_raw())
}

struct Tiff<'a> { d: &'a [u8], le: bool }
impl<'a> Tiff<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        match d.get(..2)? { b"II" => Some(Tiff { d, le: true }), b"MM" => Some(Tiff { d, le: false }), _ => None }
    }
    fn u16(&self, o: usize) -> Option<u32> { let b = self.d.get(o..o.checked_add(2)?)?.try_into().ok()?; Some(if self.le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) } as u32) }
    fn u32(&self, o: usize) -> Option<u32> { let b = self.d.get(o..o.checked_add(4)?)?.try_into().ok()?; Some(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }) }
    fn tags(&self, ifd: usize) -> Vec<(u32, u32, u32, usize)> {
        let n = self.u16(ifd).unwrap_or(0).min(500) as usize;
        (0..n).map_while(|i| { let o = ifd + 2 + i * 12; Some((self.u16(o)?, self.u16(o + 2)?, self.u32(o + 4)?, o + 8)) }).collect()
    }
    fn value(&self, t: &(u32, u32, u32, usize)) -> Option<u32> { if t.1 == 3 { self.u16(t.3) } else { self.u32(t.3) } }
    fn orientation(&self) -> Option<u8> {
        let ifd = self.u32(4)? as usize;
        self.tags(ifd).iter().find(|t| t.0 == 0x112).and_then(|t| self.value(t)).map(|v| v as u8)
    }
    fn looks_raw(&self) -> bool {
        let Some(ifd) = self.u32(4) else { return false };
        let top = self.tags(ifd as usize);
        let cfa = |t: &(u32, u32, u32, usize)| t.0 == 0x106 && matches!(self.value(t), Some(32803 | 34892));
        if top.iter().any(|t| t.0 == 0xc612 || cfa(t)) { return true; }
        top.iter().filter(|t| t.0 == 0x14a).any(|t| {
            let first = if t.2 <= 1 { self.u32(t.3) } else { self.u32(t.3).and_then(|o| self.u32(o as usize)) };
            first.is_some_and(|o| self.tags(o as usize).iter().any(cfa))
        })
    }
}

/// Rozměry běžného JPG začínajícího na daném místě (bezztrátový JPG se surovými daty se přeskočí).
fn jpeg_size(d: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    for _ in 0..200 {
        if *d.get(i)? != 0xff { return None; }
        let m = *d.get(i + 1)?;
        if m == 0xff { i += 1; continue; }
        if m == 0xd8 || (0xd0..=0xd7).contains(&m) || m == 1 { i += 2; continue; }
        let len = u16::from_be_bytes([*d.get(i + 2)?, *d.get(i + 3)?]) as usize;
        if len < 2 { return None; }
        match m {
            0xc0 | 0xc1 | 0xc2 => {
                let s = d.get(i + 4..i + 10)?;
                let (h, w, n) = (u16::from_be_bytes([s[1], s[2]]) as u32, u16::from_be_bytes([s[3], s[4]]) as u32, s[5]);
                return (s[0] == 8 && w > 0 && h > 0 && (n == 1 || n == 3)).then_some((w, h));
            }
            0xc3..=0xcf if m != 0xc4 && m != 0xc8 && m != 0xcc => return None,
            0xda | 0xd9 => return None,
            _ => i += 2 + len,
        }
    }
    None
}

/// Místa s náhledy od největšího.
pub fn previews(d: &[u8]) -> Vec<usize> {
    let mut found: Vec<(u64, usize)> = memmem::find_iter(d, b"\xff\xd8\xff")
        .filter_map(|p| jpeg_size(&d[p..]).map(|(w, h)| (w as u64 * h as u64, p))).take(64).collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|f| f.1).collect()
}

/// Otočení zapsané v samotném RAWu.
pub fn orientation(d: &[u8]) -> u8 {
    if d.starts_with(b"II") || d.starts_with(b"MM") { return Tiff::new(d).and_then(|t| t.orientation()).unwrap_or(1); }
    if d.len() > 12 && &d[4..8] == b"ftyp" {
        let head = &d[..d.len().min(1 << 20)];
        if let Some(p) = memmem::find(head, b"CMT1") { return Tiff::new(&d[p + 4..]).and_then(|t| t.orientation()).unwrap_or(1); }
    }
    1
}
