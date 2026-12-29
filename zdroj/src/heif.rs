//! HEIC, HEIF a AVIF přes knihovnu zvheif (libheif + libde265 + dav1d).
use crate::{color, picture::Picture, Error, Result};

#[repr(C)]
struct Out {
    w: u32, h: u32, bits: u32, has_alpha: u32, premul: u32, primaries: u32, transfer: u32,
    px: *mut u8, px_len: usize, icc: *mut u8, icc_len: usize,
}
type DecodeFn = unsafe extern "C" fn(*const u8, usize, u64, i32, *mut Out) -> i32;
type FreeFn = unsafe extern "C" fn(*mut Out);

#[cfg(feature = "heif-static")]
fn funcs() -> Option<(DecodeFn, FreeFn)> {
    extern "C" {
        fn zv_heif_decode(d: *const u8, n: usize, max: u64, threads: i32, o: *mut Out) -> i32;
        fn zv_heif_free(o: *mut Out);
    }
    Some((zv_heif_decode, zv_heif_free))
}
#[cfg(all(not(feature = "heif-static"), feature = "desktop"))]
fn funcs() -> Option<(DecodeFn, FreeFn)> {
    use std::sync::OnceLock;
    static F: OnceLock<Option<(DecodeFn, FreeFn)>> = OnceLock::new();
    *F.get_or_init(|| unsafe {
        // jen ze složky programu, nikdy ze složky s obrázkem
        let dir = std::env::current_exe().ok()?.canonicalize().ok()?.parent()?.to_path_buf();
        let lib = libloading::Library::new(dir.join(if cfg!(windows) { "zvheif.dll" } else { "libzvheif.so" })).ok()?;
        let d = *lib.get::<DecodeFn>(b"zv_heif_decode\0").ok()?;
        let f = *lib.get::<FreeFn>(b"zv_heif_free\0").ok()?;
        std::mem::forget(lib);
        Some((d, f))
    })
}
#[cfg(all(not(feature = "heif-static"), not(feature = "desktop")))]
fn funcs() -> Option<(DecodeFn, FreeFn)> { None }

pub fn decode(data: &[u8], max_pixels: u64) -> Result<Picture> {
    let (dec, free) = funcs().ok_or(Error::NoLibrary)?;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16) as i32;
    unsafe {
        let mut o: Out = std::mem::zeroed();
        match dec(data.as_ptr(), data.len(), max_pixels, threads, &mut o) { 0 => {} 2 => return Err(Error::TooBig), _ => return Err(Error::Damaged) }
        let px = std::slice::from_raw_parts(o.px, o.px_len).to_vec();
        let icc = if o.icc.is_null() { Vec::new() } else { std::slice::from_raw_parts(o.icc, o.icc_len).to_vec() };
        let (w, h, bits, prim, trc, pre) = (o.w, o.h, o.bits, o.primaries, o.transfer, o.has_alpha != 0 && o.premul != 0);
        free(&mut o);
        let px = if icc.is_empty() || trc == 16 || trc == 18 { color::from_cicp(px, bits, prim, trc) } else {
            let mut p = color::from_cicp(px, bits, 1, 13);
            color::apply_icc(&mut p, 4, &icc);
            p
        };
        Ok(Picture::from_rgba(w, h, &px, pre, None))
    }
}
