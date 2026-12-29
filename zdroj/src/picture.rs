//! Hotový obrázek: neprůhledné body 0x00RRGGBB, tak jak jdou na obrazovku.
use rayon::prelude::*;

pub const BACK: u32 = 0x0018_181a; // tmavé pozadí okna

pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u32>,
    pub mips: Vec<(u32, u32, Vec<u32>)>, // postupně poloviční zmenšeniny velkých fotek
}

/// Čím podložit průhledný obrázek, aby byl vidět.
pub fn backing(px: &[[u8; 4]]) -> u32 {
    let step = (px.len() / 200_000).max(1);
    let (mut seen, mut dark, mut light, mut clear) = (0u64, 0u64, 0u64, 0u64);
    for p in px.iter().step_by(step) {
        if p[3] < 250 { clear += 1; }
        if p[3] < 100 { continue; }
        seen += 1;
        let y = (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8;
        if y < 72 { dark += 1 } else if y > 200 { light += 1 }
    }
    if clear == 0 || seen == 0 || dark * 100 < seen * 8 { return BACK; }
    if light * 100 > seen * 15 { 0x008a_8a8e } else { 0x00f2_f2f2 }
}

#[inline(always)]
fn over(p: [u8; 4], b: u32, premul: bool) -> u32 {
    let a = p[3] as u32;
    if a == 255 { return (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32; }
    let f = |c: u8, b: u32| {
        let v = if premul { c as u32 * 255 } else { c as u32 * a } + b * (255 - a) + 127;
        (v / 255).min(255)
    };
    f(p[0], b >> 16 & 255) << 16 | f(p[1], b >> 8 & 255) << 8 | f(p[2], b & 255)
}

impl Picture {
    pub fn raw(w: u32, h: u32, px: Vec<u32>) -> Self { Picture { w, h, px, mips: Vec::new() } }

    pub fn from_rgba(w: u32, h: u32, data: &[u8], premul: bool, back: Option<u32>) -> Self {
        let px: &[[u8; 4]] = bytemuck::cast_slice(&data[..w as usize * h as usize * 4]);
        let b = back.unwrap_or_else(|| backing(px));
        let out = px.par_iter().with_min_len(1 << 16).map(|p| over(*p, b, premul)).collect();
        Picture::raw(w, h, out)
    }
    pub fn from_rgb(w: u32, h: u32, data: &[u8]) -> Self {
        let n = w as usize * h as usize;
        let out = data[..n * 3].par_chunks_exact(3).with_min_len(1 << 16)
            .map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
        Picture::raw(w, h, out)
    }

    /// Otočení podle EXIF (1–8).
    pub fn oriented(self, o: u8) -> Self {
        if !(2..=8).contains(&o) { return self; }
        let (w, h) = (self.w as usize, self.h as usize);
        let (nw, nh) = if o >= 5 { (h, w) } else { (w, h) };
        let src = &self.px;
        let mut out = vec![0u32; nw * nh];
        const B: usize = 64; // po blocích, ať se neskáče po paměti
        out.par_chunks_mut(nw * B).enumerate().for_each(|(k, rows)| {
            let y0 = k * B;
            let nrows = rows.len() / nw;
            for x0 in (0..nw).step_by(B) {
                for dy in 0..nrows {
                    let y = y0 + dy;
                    let row = &mut rows[dy * nw..(dy + 1) * nw];
                    for x in x0..(x0 + B).min(nw) {
                        let (sx, sy) = match o {
                            2 => (w - 1 - x, y),
                            3 => (w - 1 - x, h - 1 - y),
                            4 => (x, h - 1 - y),
                            5 => (y, x),
                            6 => (y, h - 1 - x),
                            7 => (w - 1 - y, h - 1 - x),
                            _ => (w - 1 - y, x),
                        };
                        row[x] = src[sy * w + sx];
                    }
                }
            }
        });
        Picture::raw(nw as u32, nh as u32, out)
    }

    /// Připraví poloviční zmenšeniny, aby velká fotka šla plynule přibližovat a posouvat.
    pub fn with_mips(mut self) -> Self {
        let (mut w, mut h) = (self.w as usize, self.h as usize);
        while w * h > 6_000_000 && w > 64 && h > 64 {
            let src: &[u32] = self.mips.last().map(|m| &m.2[..]).unwrap_or(&self.px);
            let (nw, nh) = (w / 2, h / 2);
            let mut out = vec![0u32; nw * nh];
            out.par_chunks_mut(nw).enumerate().for_each(|(y, row)| {
                let a = &src[2 * y * w..2 * y * w + nw * 2];
                let b = &src[(2 * y + 1) * w..(2 * y + 1) * w + nw * 2];
                for (d, (p, q)) in row.iter_mut().zip(a.chunks_exact(2).zip(b.chunks_exact(2))) {
                    let rb = (p[0] & 0xff00ff) + (p[1] & 0xff00ff) + (q[0] & 0xff00ff) + (q[1] & 0xff00ff) + 0x20002;
                    let g = (p[0] & 0xff00) + (p[1] & 0xff00) + (q[0] & 0xff00) + (q[1] & 0xff00) + 0x200;
                    *d = (rb >> 2 & 0xff00ff) | (g >> 2 & 0xff00);
                }
            });
            self.mips.push((nw as u32, nh as u32, out));
            w = nw; h = nh;
        }
        self
    }
    /// Zdroj pro dané měřítko: vždy nejmíň dvakrát jemnější, než je potřeba.
    pub fn level(&self, scale: f64) -> (u32, u32, &[u32]) {
        let mut best = (self.w, self.h, &self.px[..]);
        for m in &self.mips {
            if m.0 as f64 / self.w as f64 >= scale * 2.0 { best = (m.0, m.1, &m.2[..]); }
        }
        best
    }
}

/// Kvalitní změna velikosti výřezu na přesný rozměr.
pub struct Scaler(fast_image_resize::Resizer);
impl Default for Scaler { fn default() -> Self { Scaler(fast_image_resize::Resizer::new()) } }
impl Scaler {
    /// `crop` = x, y, šířka, výška v bodech zdroje
    pub fn scale(&mut self, src: (u32, u32, &[u32]), crop: (f64, f64, f64, f64), dw: u32, dh: u32, out: &mut Vec<u32>) {
        use fast_image_resize::{images::{Image, ImageRef}, FilterType, PixelType, ResizeAlg, ResizeOptions};
        out.clear();
        out.resize(dw as usize * dh as usize, 0);
        if dw == 0 || dh == 0 { return; }
        let (sw, sh) = (src.0 as f64, src.1 as f64);
        let cw = crop.2.min(sw).max(1e-3);
        let ch = crop.3.min(sh).max(1e-3);
        let cx = crop.0.clamp(0.0, sw - cw);
        let cy = crop.1.clamp(0.0, sh - ch);
        let whole = |v: f64| (v - v.round()).abs() < 1e-6;
        if cw == dw as f64 && ch == dh as f64 && whole(cx) && whole(cy) {
            let (x, y) = (cx.round() as usize, cy.round() as usize);
            for (i, row) in out.chunks_exact_mut(dw as usize).enumerate() {
                let s = (y + i) * src.0 as usize + x;
                row.copy_from_slice(&src.2[s..s + dw as usize]);
            }
            return;
        }
        let filter = if cw > dw as f64 { FilterType::Lanczos3 } else { FilterType::CatmullRom };
        let Ok(s) = ImageRef::new(src.0, src.1, bytemuck::cast_slice(src.2), PixelType::U8x4) else { return };
        let Ok(mut d) = Image::from_slice_u8(dw, dh, bytemuck::cast_slice_mut(&mut out[..]), PixelType::U8x4) else { return };
        let opt = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(filter)).crop(cx, cy, cw, ch).use_alpha(false);
        let _ = self.0.resize(&s, &mut d, &opt);
    }
}
