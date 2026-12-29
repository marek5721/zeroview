//! Barvy: profily uvnitř souborů, široké barvy z telefonů a HDR → běžný monitor (sRGB).
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use rayon::prelude::*;

/// Přepočítá RGB(A) po 8 bitech podle ICC profilu. Neznámý profil nechá být.
pub fn apply_icc(px: &mut [u8], channels: usize, icc: &[u8]) {
    let Ok(p) = ColorProfile::new_from_slice(icc) else { return };
    if p.color_space != DataColorSpace::Rgb { return; }
    let layout = if channels == 4 { Layout::Rgba } else { Layout::Rgb };
    let srgb = ColorProfile::new_srgb();
    let Ok(t) = p.create_transform_8bit(layout, &srgb, layout, TransformOptions::default()) else { return };
    // je to v podstatě sRGB? pak nemá smysl nic počítat
    let mut probe = Vec::new();
    for r in [0u8, 60, 128, 200, 255] { for g in [0u8, 60, 128, 200, 255] { for b in [0u8, 60, 128, 200, 255] {
        probe.extend_from_slice(&[r, g, b]);
        if channels == 4 { probe.push(255); }
    } } }
    let mut out = vec![0u8; probe.len()];
    if t.transform(&probe, &mut out).is_err() { return; }
    if probe.iter().zip(&out).all(|(a, b)| a.abs_diff(*b) <= 2) { return; }
    px.par_chunks_mut(channels * (1 << 15)).for_each(|c| {
        let src = c.to_vec();
        let _ = t.transform(&src, c);
    });
}

fn srgb_encode(v: f32) -> f32 { if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } }
fn srgb_decode(v: f32) -> f32 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }

struct Enc(Vec<u8>);
impl Enc {
    fn new() -> Self { Enc((0..=8191).map(|i| (srgb_encode(i as f32 / 8191.0) * 255.0 + 0.5) as u8).collect()) }
    #[inline(always)]
    fn at(&self, v: f32) -> u8 { self.0[(v.clamp(0.0, 1.0) * 8191.0 + 0.5) as usize] }
}

type M3 = [[f32; 3]; 3];
fn matrix(primaries: u32) -> Option<M3> {
    match primaries {
        9 => Some([[1.660491, -0.587641, -0.072850], [-0.124550, 1.132900, -0.008349], [-0.018151, -0.100579, 1.118730]]),
        11 | 12 => Some([[1.224940, -0.224940, 0.0], [-0.042057, 1.042057, 0.0], [-0.019638, -0.078636, 1.098274]]),
        _ => None,
    }
}
#[inline(always)]
fn mul(m: &M3, c: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| m[i][0] * c[0] + m[i][1] * c[1] + m[i][2] * c[2])
}
/// Stlačí jas nad bílou; barva zůstane, jen se nejjasnější místa sjednotí.
#[inline(always)]
fn tone(c: [f32; 3], peak: f32) -> [f32; 3] {
    let m = c[0].max(c[1]).max(c[2]);
    if m <= 0.6 || peak <= 1.0 { return c; }
    // do 0,6 beze změny, výš plynule k bílé (Reinhard s pevným vrcholem)
    let (x, p) = ((m - 0.6) / 0.4, (peak - 0.6) / 0.4);
    let y = x * (1.0 + x / (p * p)) / (1.0 + x);
    let k = (0.6 + 0.4 * y.min(1.0)) / m;
    c.map(|v| v * k)
}

/// Převod podle čísel CICP (HEIC/AVIF bez ICC). `data` je RGBA po 8 nebo 16 bitech; vrací RGBA8.
pub fn from_cicp(data: Vec<u8>, bits: u32, primaries: u32, transfer: u32) -> Vec<u8> {
    let m = matrix(primaries);
    let hdr = transfer == 16 || transfer == 18;
    if bits == 8 && m.is_none() && !hdr { return data; }
    let max = (1u32 << bits) - 1;
    if m.is_none() && !hdr {
        let s: &[u16] = &to_u16(&data);
        let mut out = vec![0u8; s.len()];
        out.par_chunks_mut(1 << 16).zip(s.par_chunks(1 << 16)).for_each(|(o, s)| {
            for (o, s) in o.iter_mut().zip(s) { *o = ((*s as u32).min(max) * 255 / max) as u8; }
        });
        return out;
    }
    let lut: Vec<f32> = (0..=max).map(|i| {
        let v = i as f32 / max as f32;
        match transfer {
            16 => { // PQ, 203 nitů = bílá
                let p = v.powf(1.0 / 78.84375);
                ((p - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.1593017578125) * 10000.0 / 203.0
            }
            18 => { // HLG, vrchol 1000 nitů
                let l = if v <= 0.5 { v * v / 3.0 } else { (((v - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.0 };
                l.powf(1.2) * 1000.0 / 203.0
            }
            8 => v,
            _ => srgb_decode(v),
        }
    }).collect();
    let enc = Enc::new();
    let peak = 1000.0 / 203.0;
    let id: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let m = m.unwrap_or(id);
    let conv = |p: [u32; 4]| -> [u8; 4] {
        let mut c = mul(&m, [lut[p[0].min(max) as usize], lut[p[1].min(max) as usize], lut[p[2].min(max) as usize]]);
        if hdr { c = tone(c, peak); }
        [enc.at(c[0]), enc.at(c[1]), enc.at(c[2]), (p[3].min(max) * 255 / max) as u8]
    };
    if bits == 8 {
        let mut d = data;
        d.par_chunks_exact_mut(4).with_min_len(1 << 14).for_each(|p| { let o = conv([p[0] as u32, p[1] as u32, p[2] as u32, p[3] as u32]); p.copy_from_slice(&o); });
        d
    } else {
        let s = to_u16(&data);
        s.par_chunks_exact(4).with_min_len(1 << 14).flat_map_iter(|p| conv([p[0] as u32, p[1] as u32, p[2] as u32, p[3] as u32])).collect()
    }
}
fn to_u16(d: &[u8]) -> Vec<u16> { d.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect() }

/// Lineární čísla (EXR, HDR) → RGBA8.
pub fn from_linear(px: &[[f32; 4]]) -> Vec<u8> {
    let step = (px.len() / 100_000).max(1);
    let mut lum: Vec<f32> = px.iter().step_by(step).map(|p| p[0].max(p[1]).max(p[2])).filter(|v| v.is_finite()).collect();
    lum.sort_by(f32::total_cmp);
    let q = |f: f32| lum.get(((lum.len().max(1) - 1) as f32 * f) as usize).copied().unwrap_or(1.0);
    // hodně tmavý nebo přepálený snímek srovnat, běžný nechat být
    let mid = q(0.5).max(1e-6);
    let gain = if mid > 1.0 { 0.35 / mid } else if q(0.99) < 0.2 { 0.8 / q(0.99).max(1e-6) } else { 1.0 };
    let peak = (q(0.998) * gain).max(1.0);
    let enc = Enc::new();
    px.par_iter().with_min_len(1 << 14).flat_map_iter(|p| {
        let f = |v: f32| if v.is_finite() { (v * gain).max(0.0) } else { 0.0 };
        let c = tone([f(p[0]), f(p[1]), f(p[2])], peak);
        [enc.at(c[0]), enc.at(c[1]), enc.at(c[2]), (p[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]
    }).collect()
}
