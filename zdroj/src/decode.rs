//! Rozpoznání formátu podle obsahu a jeho přečtení.
use crate::{color, heif, misc, picture::{backing, Picture, BACK}, raw, svg, Error, Result};
use image::{codecs, metadata::Orientation, AnimationDecoder, ColorType, DynamicImage, ImageDecoder, ImageFormat, Limits};
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub enum Kind { Still, Anim(Anim), Svg(Arc<svg::Svg>) }
#[derive(Clone)]
pub struct Loaded { pub pic: Arc<Picture>, pub kind: Kind }

/// Přečte a rozluští soubor. Nikdy nespadne, v nejhorším vrátí chybu.
pub fn load(path: &Path) -> Result<Loaded> {
    let data = read(path)?;
    guard(|| decode(data, &misc::ext_of(path), misc::max_pixels()))
}
pub fn load_bytes(data: Vec<u8>, ext: &str) -> Result<Loaded> { guard(|| decode(data, ext, misc::max_pixels())) }

pub fn guard<T>(f: impl FnOnce() -> Result<T>) -> Result<T> { catch_unwind(AssertUnwindSafe(f)).unwrap_or(Err(Error::Damaged)) }

fn read(path: &Path) -> Result<Vec<u8>> {
    let m = std::fs::metadata(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Error::Missing } else { Error::Unreadable })?;
    if !m.is_file() { return Err(Error::Unknown); }
    if m.len() == 0 { return Err(Error::Empty); }
    if m.len() > (misc::free_memory() / 3).min(4 << 30) { return Err(Error::TooBig); }
    std::fs::read(path).map_err(|_| Error::Unreadable)
}

fn bad(e: image::ImageError) -> Error {
    match e {
        image::ImageError::Limits(_) => Error::TooBig,
        image::ImageError::Unsupported(_) => Error::Unknown,
        _ => Error::Damaged,
    }
}
fn still(p: Picture) -> Result<Loaded> { Ok(Loaded { pic: Arc::new(p.with_mips()), kind: Kind::Still }) }

fn decode(data: Vec<u8>, ext: &str, max: u64) -> Result<Loaded> {
    let d = &data[..];
    if d.is_empty() { return Err(Error::Empty); }
    if d.starts_with(&[0x1f, 0x8b]) {
        use std::io::Read;
        let mut out = Vec::new();
        const LIMIT: u64 = 128 << 20;
        flate2::read::GzDecoder::new(d).take(LIMIT + 1).read_to_end(&mut out).map_err(|_| Error::Damaged)?;
        if out.len() as u64 > LIMIT { return Err(Error::TooBig); }
        return if svg::looks_like(&out) { vector(&out) } else { Err(Error::Unknown) };
    }
    if d.len() > 12 && &d[4..8] == b"ftyp" && &d[8..12] != b"crx " { return still(heif::decode(d, max)?); }
    if d.starts_with(b"\xff\x0a") || d.starts_with(b"\0\0\0\x0cJXL ") { return jxl(d, max); }
    if d.starts_with(b"\0\0\0\x0cjP  ") || d.starts_with(b"\xff\x4f\xff\x51") { return still(jp2(d, max)?); }
    if d.starts_with(b"8BPS") { return still(psd(d, max)?); }
    if d.starts_with(b"DDS ") { return still(dds_tex(d, max)?); }
    if raw::is_raw(d, ext) { return still(raw_photo(d, max)?); }
    if d.starts_with(b"\xff\xd8\xff") { return still(jpeg(d, max)?); }
    let f = match image::guess_format(d) {
        Ok(f) => f,
        Err(_) if d.starts_with(&[0, 0, 2, 0]) && ext == "cur" => ImageFormat::Ico,
        Err(_) if d.len() > 128 && d[0] == 10 && d[1] <= 5 && d[2] <= 1 && matches!(d[3], 1 | 2 | 4 | 8) => return still(pcx(d, max)?),
        Err(_) if svg::looks_like(d) => return vector(d),
        Err(_) if ext == "tga" => ImageFormat::Tga,
        Err(_) => return Err(Error::Unknown),
    };
    match f {
        ImageFormat::Gif | ImageFormat::WebP | ImageFormat::Png => {
            let data: Arc<[u8]> = data.into();
            if let Some(l) = animated(&data, f, max)? { return Ok(l); }
            still(common(&data, f, max)?)
        }
        ImageFormat::Ico => {
            if let Some(png) = ico_png(&data) { return still(common(png, ImageFormat::Png, max)?); }
            let mut v = data;
            if v.len() > 4 { v[2] = 1; } // kurzor má stejnou stavbu jako ikona
            still(common(&v, f, max)?)
        }
        _ => still(common(d, f, max)?),
    }
}

/// Největší obrázek v ikoně, když je uložený jako PNG.
fn ico_png(d: &[u8]) -> Option<&[u8]> {
    let n = u16::from_le_bytes([*d.get(4)?, *d.get(5)?]) as usize;
    let e = (0..n).filter_map(|i| d.get(6 + i * 16..22 + i * 16)).max_by_key(|e| {
        let side = |b: u8| if b == 0 { 256u32 } else { b as u32 };
        (side(e[0]) * side(e[1]), u16::from_le_bytes([e[6], e[7]]))
    })?;
    let at = u32::from_le_bytes(e[12..16].try_into().ok()?) as usize;
    let len = u32::from_le_bytes(e[8..12].try_into().ok()?) as usize;
    d.get(at..at.checked_add(len)?).filter(|x| x.starts_with(b"\x89PNG"))
}

fn limits(max: u64) -> Limits {
    let mut l = Limits::no_limits();
    l.max_alloc = Some(max * 8);
    l.max_image_width = Some(1 << 20);
    l.max_image_height = Some(1 << 20);
    l
}
fn check(w: u32, h: u32, max: u64) -> Result<()> {
    if w == 0 || h == 0 { Err(Error::Damaged) } else if w as u64 * h as u64 > max { Err(Error::TooBig) } else { Ok(()) }
}

fn common(d: &[u8], f: ImageFormat, max: u64) -> Result<Picture> {
    let mut r = image::ImageReader::with_format(Cursor::new(d), f);
    r.limits(limits(max));
    let dec = r.into_decoder().map_err(bad)?;
    finish(dec, max, None)
}

fn finish(mut dec: impl ImageDecoder, max: u64, orient: Option<u8>) -> Result<Picture> {
    let (w, h) = dec.dimensions();
    check(w, h, max)?;
    let icc = dec.icc_profile().ok().flatten();
    let o = orient.unwrap_or_else(|| match dec.orientation() {
        Ok(Orientation::NoTransforms) | Err(_) => 1,
        Ok(o) => o.to_exif(),
    });
    let img = DynamicImage::from_decoder(dec).map_err(bad)?;
    Ok(paint(img, icc.as_deref(), None).oriented(o))
}

fn paint(img: DynamicImage, icc: Option<&[u8]>, back: Option<u32>) -> Picture {
    let (w, h) = (img.width(), img.height());
    match img.color() {
        ColorType::Rgb32F | ColorType::Rgba32F => {
            let v = img.into_rgba32f().into_raw();
            Picture::from_rgba(w, h, &color::from_linear(bytemuck::cast_slice(&v)), false, back)
        }
        c if c.has_alpha() => {
            let mut v = img.into_rgba8().into_raw();
            if let Some(i) = icc { color::apply_icc(&mut v, 4, i); }
            Picture::from_rgba(w, h, &v, false, back)
        }
        ColorType::L8 => {
            let v = img.into_luma8().into_raw();
            Picture::raw(w, h, v.into_iter().map(|g| g as u32 * 0x010101).collect())
        }
        _ => {
            let mut v = img.into_rgb8().into_raw();
            if let Some(i) = icc { color::apply_icc(&mut v, 3, i); }
            Picture::from_rgb(w, h, &v)
        }
    }
}

fn jpeg(d: &[u8], max: u64) -> Result<Picture> { jpeg_as(d, max, None) }
fn jpeg_as(d: &[u8], max: u64, orient: Option<u8>) -> Result<Picture> {
    let dec = codecs::jpeg::JpegDecoder::new(Cursor::new(d)).map_err(bad)?;
    finish(dec, max, orient)
}

fn raw_photo(d: &[u8], max: u64) -> Result<Picture> {
    let list = raw::previews(d);
    let o = raw::orientation(d);
    for p in list.iter().take(4) {
        let part = &d[*p..];
        // náhled si někdy nese vlastní otočení, jinak platí to z RAWu
        let own = codecs::jpeg::JpegDecoder::new(Cursor::new(part)).ok().and_then(|mut j| j.orientation().ok()).map(|x| x.to_exif()).unwrap_or(1);
        if let Ok(pic) = guard(|| jpeg_as(part, max, Some(if own > 1 { own } else { o }))) { return Ok(pic); }
    }
    Err(Error::NoPreview)
}

fn vector(d: &[u8]) -> Result<Loaded> {
    let s = Arc::new(svg::parse(d)?);
    // základ na běžnou obrazovku; okno si pak řekne o přesnou velikost
    let k = (1600.0 / s.w.max(s.h) as f64).min(64.0);
    let (w, h) = (((s.w as f64 * k).round() as u32).max(1), ((s.h as f64 * k).round() as u32).max(1));
    let pic = s.render(k, 0.0, 0.0, w, h).ok_or(Error::Damaged)?;
    Ok(Loaded { pic: Arc::new(pic), kind: Kind::Svg(s) })
}

fn jxl(d: &[u8], max: u64) -> Result<Loaded> {
    use jxl_oxide::{EnumColourEncoding, JxlImage, RenderingIntent};
    let mut j = JxlImage::builder().read(Cursor::new(d)).map_err(|_| Error::Damaged)?;
    check(j.width(), j.height(), max)?;
    let hdr = j.hdr_type().is_some();
    if hdr { j.request_color_encoding(EnumColourEncoding::bt2100_pq(RenderingIntent::Relative)); }
    else { j.request_color_encoding(EnumColourEncoding::srgb(RenderingIntent::Relative)); }
    let n = j.num_loaded_keyframes();
    if n == 0 { return Err(Error::Damaged); }
    let frame = |i: usize, back: Option<u32>| -> Result<(Picture, u32)> {
        let r = j.render_frame(i).map_err(|_| Error::Damaged)?;
        let mut s = r.stream();
        let (w, h, c) = (s.width(), s.height(), s.channels() as usize);
        let mut v = vec![0u16; w as usize * h as usize * c];
        s.write_to_buffer(&mut v);
        let mut px = Vec::with_capacity(w as usize * h as usize * 8);
        for p in v.chunks_exact(c) {
            let q = match c { 1 => [p[0], p[0], p[0], 65535], 2 => [p[0], p[0], p[0], p[1]], 3 => [p[0], p[1], p[2], 65535], _ => [p[0], p[1], p[2], p[3]] };
            px.extend(q.iter().flat_map(|x| x.to_le_bytes()));
        }
        let px = if hdr { color::from_cicp(px, 16, 9, 16) } else { color::from_cicp(px, 16, 1, 13) };
        Ok((Picture::from_rgba(w, h, &px, false, back), r.duration()))
    };
    if n > 1 && n as u64 * j.width() as u64 * j.height() as u64 <= max / 2 {
        if let Some(a) = &j.image_header().metadata.animation {
            let tick = a.tps_denominator as f64 / a.tps_numerator.max(1) as f64;
            let mut v = Vec::new();
            for i in 0..n { let (p, t) = frame(i, Some(BACK))?; v.push((Arc::new(p), delay(Duration::from_secs_f64((t as f64 * tick).min(60.0))))); }
            return Ok(Loaded { pic: v[0].0.clone(), kind: Kind::Anim(Anim { src: Source::Ready(Arc::new(v)), max, back: BACK }) });
        }
    }
    still(frame(0, None)?.0)
}

fn jp2(d: &[u8], max: u64) -> Result<Picture> {
    use hayro_jpeg2000::{ColorSpace, DecodeSettings, DecoderContext, Image};
    let img = Image::new(d, &DecodeSettings::default()).map_err(|_| Error::Damaged)?;
    let (w, h) = (img.width(), img.height());
    check(w, h, max)?;
    let mut ctx = DecoderContext::default();
    let v = img.decode(&mut ctx).map_err(|_| Error::Damaged)?.data_u8().map_err(|_| Error::Damaged)?;
    let colors = img.color_space().num_channels() as usize;
    let n = colors + img.has_alpha() as usize;
    if n == 0 || v.len() < w as usize * h as usize * n { return Err(Error::Damaged); }
    let mut px = Vec::with_capacity(w as usize * h as usize * 4);
    for p in v.chunks_exact(n) {
        let a = if img.has_alpha() { p[n - 1] } else { 255 };
        match colors { 1 | 2 => px.extend([p[0], p[0], p[0], a]), 4 => { let c = cmyk(p[0], p[1], p[2], p[3]); px.extend([c[0], c[1], c[2], a]) } _ => px.extend([p[0], p[1], p[2], a]) }
    }
    if let ColorSpace::Icc { profile, num_channels: 3 } = img.color_space() { color::apply_icc(&mut px, 4, profile); }
    Ok(Picture::from_rgba(w, h, &px, false, None))
}

fn dds_tex(d: &[u8], max: u64) -> Result<Picture> {
    let mut dec = dds::Decoder::new(Cursor::new(d)).map_err(|_| Error::Damaged)?;
    let s = dec.main_size();
    check(s.width, s.height, max)?;
    let mut v = vec![0u8; s.width as usize * s.height as usize * 4];
    let view = dds::ImageViewMut::new(&mut v, s, dds::ColorFormat::RGBA_U8).ok_or(Error::Damaged)?;
    dec.read_surface(view).map_err(|_| Error::Damaged)?;
    Ok(Picture::from_rgba(s.width, s.height, &v, false, None))
}

fn cmyk(c: u8, m: u8, y: u8, k: u8) -> [u8; 3] { [c, m, y].map(|v| ((255 - v as u32) * (255 - k as u32) / 255) as u8) }

/// Photoshop: hotový sloučený obrázek na konci souboru.
fn psd(d: &[u8], max: u64) -> Result<Picture> {
    let e = Error::Damaged;
    let g16 = |o: usize| d.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize).ok_or(Error::Damaged);
    let g32 = |o: usize| d.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or(Error::Damaged);
    let big = match g16(4)? { 1 => false, 2 => true, _ => return Err(e) };
    let (ch, h, w, depth, mode) = (g16(12)?, g32(14)?, g32(18)?, g16(22)?, g16(24)?);
    check(w as u32, h as u32, max)?;
    if ch == 0 || ch > 56 || !matches!(depth, 8 | 16 | 32) { return Err(Error::Unknown); }
    let mut o = 26;
    let pal = d.get(o + 4..o + 4 + g32(o)?).ok_or(Error::Damaged)?;
    o += 4 + pal.len();
    let res = d.get(o + 4..o + 4 + g32(o)?).ok_or(Error::Damaged)?;
    o += 4 + res.len();
    let layers = if big { (g32(o)? << 32) + g32(o + 4)? } else { g32(o)? };
    let lay_at = o + if big { 8 } else { 4 };
    // záporný počet vrstev = první kanál navíc je průhlednost sloučeného obrázku
    let merged_alpha = layers > 6 && g16(lay_at + if big { 8 } else { 4 }).is_ok_and(|n| n as u16 as i16 <= 0 && n != 0);
    o = lay_at.checked_add(layers).ok_or(Error::Damaged)?;
    let comp = g16(o)?;
    o += 2;
    let colors = match mode { 0 | 1 | 2 | 8 => 1, 3 | 9 => 3, 4 => 4, _ => 1 };
    let want = if merged_alpha && ch > colors { colors + 1 } else { colors.min(ch) };
    if want < colors { return Err(e); }
    let bps = depth / 8;
    let row = w * bps;
    let mut planes = vec![vec![0u8; w * h]; want];
    let put = |plane: &mut [u8], y: usize, r: &[u8]| {
        for x in 0..w {
            plane[y * w + x] = match bps {
                4 => { let v = f32::from_be_bytes([r[x * 4], r[x * 4 + 1], r[x * 4 + 2], r[x * 4 + 3]]).clamp(0.0, 1.0); (if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } * 255.0 + 0.5) as u8 }
                b => r[x * b],
            }
        }
    };
    match comp {
        0 => for (c, plane) in planes.iter_mut().enumerate() { for y in 0..h {
            let s = o + (c * h + y) * row;
            put(plane, y, d.get(s..s + row).ok_or(Error::Damaged)?);
        } },
        1 => {
            let cl = if big { 4 } else { 2 };
            let mut p = o + ch * h * cl;
            let mut buf = vec![0u8; row];
            for (c, plane) in planes.iter_mut().enumerate() { for y in 0..h {
                let at = o + (c * h + y) * cl;
                let n = if big { g32(at)? } else { g16(at)? };
                unpack(d.get(p..p + n).ok_or(Error::Damaged)?, &mut buf);
                p += n;
                put(plane, y, &buf);
            } }
        }
        _ => return Err(Error::Unknown),
    }
    let mut px = Vec::with_capacity(w * h * 4);
    for i in 0..w * h {
        let a = if want > colors { planes[colors][i] } else { 255 };
        let c = match mode {
            2 if pal.len() >= 768 => { let k = planes[0][i] as usize; [pal[k], pal[256 + k], pal[512 + k]] }
            4 => cmyk(255 - planes[0][i], 255 - planes[1][i], 255 - planes[2][i], 255 - planes[3][i]),
            9 => lab(planes[0][i], planes[1][i], planes[2][i]),
            _ if colors == 3 => [planes[0][i], planes[1][i], planes[2][i]],
            _ => [planes[0][i]; 3],
        };
        px.extend([c[0], c[1], c[2], a]);
    }
    if mode == 3 { if let Some(icc) = resource(res, 1039) { color::apply_icc(&mut px, 4, icc); } }
    Ok(Picture::from_rgba(w as u32, h as u32, &px, false, None))
}
fn resource(mut r: &[u8], id: u16) -> Option<&[u8]> {
    while r.len() >= 12 && &r[..4] == b"8BIM" {
        let this = u16::from_be_bytes([r[4], r[5]]);
        let name = (r[6] as usize + 2) & !1;
        let n = u32::from_be_bytes(r.get(6 + name..10 + name)?.try_into().ok()?) as usize;
        let body = r.get(10 + name..10 + name + n)?;
        if this == id { return Some(body); }
        r = r.get(10 + name + ((n + 1) & !1)..)?;
    }
    None
}
fn unpack(s: &[u8], out: &mut [u8]) {
    let (mut i, mut o) = (0, 0);
    while i < s.len() && o < out.len() {
        let n = s[i] as i8; i += 1;
        if n >= 0 { let k = (n as usize + 1).min(s.len() - i).min(out.len() - o); out[o..o + k].copy_from_slice(&s[i..i + k]); i += k; o += k; }
        else if n != -128 { let Some(v) = s.get(i) else { break }; let k = ((-(n as i32)) as usize + 1).min(out.len() - o); out[o..o + k].fill(*v); i += 1; o += k; }
    }
    out[o..].fill(0);
}
fn lab(l: u8, a: u8, b: u8) -> [u8; 3] {
    let fy = (l as f32 / 255.0 * 100.0 + 16.0) / 116.0;
    let f = |t: f32| if t > 6.0 / 29.0 { t * t * t } else { (t - 4.0 / 29.0) * 108.0 / 841.0 };
    let (x, y, z) = (0.9642 * f(fy + (a as f32 - 128.0) / 500.0), f(fy), 0.8249 * f(fy - (b as f32 - 128.0) / 200.0));
    let c = [3.1339 * x - 1.6169 * y - 0.4906 * z, -0.9788 * x + 1.9161 * y + 0.0335 * z, 0.0719 * x - 0.2290 * y + 1.4052 * z];
    c.map(|v| { let v = v.clamp(0.0, 1.0); ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8 })
}

fn pcx(d: &[u8], max: u64) -> Result<Picture> {
    let g = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]) as usize;
    let (x0, y0, x1, y1) = (g(4), g(6), g(8), g(10));
    if x1 < x0 || y1 < y0 { return Err(Error::Damaged); }
    let (w, h, bpp, planes, bpl) = (x1 - x0 + 1, y1 - y0 + 1, d[3] as usize, d[65] as usize, g(66));
    check(w as u32, h as u32, max)?;
    if planes == 0 || planes > 4 || bpl * 8 < w * bpp { return Err(Error::Damaged); }
    let line = bpl * planes;
    let mut raw = vec![0u8; line * h];
    let (mut i, mut o) = (128, 0);
    while o < raw.len() && i < d.len() {
        let b = d[i]; i += 1;
        if d[2] == 1 && b >= 0xc0 { let Some(v) = d.get(i) else { break }; i += 1; let k = ((b & 63) as usize).min(raw.len() - o); raw[o..o + k].fill(*v); o += k; }
        else { raw[o] = b; o += 1; }
    }
    if o == 0 { return Err(Error::Damaged); }
    let pal = if bpp == 8 && planes == 1 && d.len() >= 769 && d[d.len() - 769] == 12 { &d[d.len() - 768..] } else { &d[16..64] };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let r = &raw[y * line..(y + 1) * line];
        for x in 0..w {
            let c = if bpp == 8 && planes >= 3 { [r[x], r[bpl + x], r[2 * bpl + x]] } else {
                let v: usize = (0..planes).map(|p| { let b = r[p * bpl + x * bpp / 8] as usize; (b >> (8 - bpp - (x * bpp) % 8) & ((1 << bpp) - 1)) << (p * bpp) }).sum();
                if bpp * planes == 1 { [v as u8 * 255; 3] } else if pal.len() >= v * 3 + 3 { [pal[v * 3], pal[v * 3 + 1], pal[v * 3 + 2]] } else { [v as u8; 3] }
            };
            px.push((c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32);
        }
    }
    Ok(Picture::raw(w as u32, h as u32, px))
}

// ---------------------------------------------------------------- pohyblivé obrázky

pub type Frame = (Arc<Picture>, Duration);
#[derive(Clone)]
enum Source { File(Arc<[u8]>, ImageFormat), Ready(Arc<Vec<Frame>>) }
#[derive(Clone)]
pub struct Anim { src: Source, max: u64, back: u32 }

fn delay(d: Duration) -> Duration { if d < Duration::from_millis(11) { Duration::from_millis(100) } else { d } } // jako prohlížeče webu

fn frames(d: &Arc<[u8]>, f: ImageFormat, max: u64) -> Result<Option<(image::Frames<'static>, Option<u32>)>> {
    use image::metadata::LoopCount;
    let c = Cursor::new(d.clone());
    let n = |l: LoopCount| match l { LoopCount::Infinite => None, LoopCount::Finite(n) => Some(n.get()) };
    Ok(Some(match f {
        ImageFormat::Gif => { let mut x = codecs::gif::GifDecoder::new(c).map_err(bad)?; x.set_limits(limits(max)).map_err(bad)?; let l = gif_loops(d); (x.into_frames(), l) }
        ImageFormat::WebP => {
            let mut x = codecs::webp::WebPDecoder::new(c).map_err(bad)?;
            if !x.has_animation() { return Ok(None); }
            let _ = x.set_background_color(image::Rgba([0, 0, 0, 0]));
            let l = n(x.loop_count()); (x.into_frames(), l)
        }
        _ => {
            let x = codecs::png::PngDecoder::with_limits(c, limits(max)).map_err(bad)?;
            if !x.is_apng().unwrap_or(false) { return Ok(None); }
            let x = x.apng().map_err(bad)?;
            let l = n(x.loop_count()); (x.into_frames(), l)
        }
    }))
}
/// Kolikrát se má GIF přehrát; bez údaje jen jednou, stejně jako v prohlížečích webu.
fn gif_loops(d: &[u8]) -> Option<u32> {
    match memchr::memmem::find(d, b"NETSCAPE2.0\x03\x01").and_then(|p| d.get(p + 13..p + 15)) {
        None => Some(1),
        Some([0, 0]) => None,
        Some(b) => Some(u16::from_le_bytes([b[0], b[1]]) as u32 + 1),
    }
}
fn to_pic(f: &image::Frame, back: Option<u32>) -> Picture {
    let b = f.buffer();
    Picture::from_rgba(b.width(), b.height(), b.as_raw(), false, back)
}
fn animated(d: &Arc<[u8]>, f: ImageFormat, max: u64) -> Result<Option<Loaded>> {
    if f == ImageFormat::Gif { let (w, h) = codecs::gif::GifDecoder::new(Cursor::new(d.clone())).map_err(bad)?.dimensions(); check(w, h, max)?; }
    let Some((mut it, _)) = frames(d, f, max)? else { return Ok(None) };
    let Some(Ok(first)) = it.next() else { return Ok(None) };
    let back = backing(bytemuck::cast_slice(first.buffer().as_raw()));
    let pic = Arc::new(to_pic(&first, Some(back)));
    drop(first);
    if !matches!(it.next(), Some(Ok(_))) { return Ok(Some(Loaded { pic, kind: Kind::Still })); }
    Ok(Some(Loaded { pic, kind: Kind::Anim(Anim { src: Source::File(d.clone(), f), max, back }) }))
}

impl Anim {
    /// Dodává snímky dokola, dokud je `send` bere. Krátké animace drží v paměti, dlouhé čte znovu.
    pub fn play(self, mut send: impl FnMut(Frame) -> bool) {
        let (d, f) = match self.src {
            Source::Ready(v) => loop { for x in v.iter() { if !send(x.clone()) { return; } } },
            Source::File(d, f) => (d, f),
        };
        let keep_max = (misc::free_memory() / 8).min(400 << 20) as usize;
        let mut round = 0u32;
        loop {
            let Ok(Some((it, loops))) = frames(&d, f, self.max) else { return };
            let (mut keep, mut size, mut n) = (Some(Vec::new()), 0usize, 0);
            for x in it {
                let Ok(x) = x else { break };
                n += 1;
                let fr: Frame = (Arc::new(to_pic(&x, Some(self.back))), delay(x.delay().into()));
                size += fr.0.px.len() * 4;
                if size > keep_max { keep = None; }
                if let Some(k) = &mut keep { k.push(fr.clone()); }
                if !send(fr) { return; }
            }
            round += 1;
            if n < 2 || loops.is_some_and(|l| round >= l) { return; }
            if let Some(k) = keep {
                loop {
                    for x in &k { if !send(x.clone()) { return; } }
                    round += 1;
                    if loops.is_some_and(|l| round >= l) { return; }
                }
            }
        }
    }
}
