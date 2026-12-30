//! Okno s obrázkem.
use crate::{decode::{self, Frame, Kind, Loaded}, misc, picture::{Picture, Scaler, BACK}, svg, update::{self, Outcome}, Error, VERSION};
use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{CursorIcon, Icon, Theme, Window, WindowId};

// ---------------------------------------------------------------- čtení na pozadí

type Shot = (f64, f64, f64, u32, u32); // měřítko, posun, velikost výřezu
enum Done { File(PathBuf, crate::Result<Loaded>), Detail(Arc<svg::Svg>, Shot, Option<Picture>), Update(String, Next) }
/// Co udělá tlačítko na úvodní obrazovce.
#[derive(Clone, Copy, PartialEq)]
enum Next { Check, Busy, Restart }
#[derive(Default)]
struct Jobs { want: Option<PathBuf>, ahead: VecDeque<PathBuf>, detail: Option<(Arc<svg::Svg>, Shot)>, busy: Vec<PathBuf>, done: Vec<Done>, quit: bool }
#[derive(Default)]
pub struct Loader { jobs: Mutex<Jobs>, work: Condvar, ready: Condvar, wake: Mutex<Option<EventLoopProxy<()>>> }

impl Loader {
    pub fn start(first: Option<PathBuf>) -> Arc<Loader> {
        let l = Arc::new(Loader::default());
        l.jobs.lock().unwrap().want = first;
        for _ in 0..2 {
            let l = l.clone();
            // velký zásobník kvůli hodně zanořeným SVG
            let _ = std::thread::Builder::new().stack_size(64 << 20).spawn(move || l.run());
        }
        l
    }
    fn run(&self) {
        let mut j = self.jobs.lock().unwrap();
        loop {
            if j.quit { return; }
            if let Some((s, shot)) = j.detail.take() {
                drop(j);
                let p = decode::guard(|| Ok(s.render(shot.0, shot.1, shot.2, shot.3, shot.4))).ok().flatten();
                j = self.jobs.lock().unwrap();
                j.done.push(Done::Detail(s, shot, p));
            } else if let Some(p) = j.want.take().or_else(|| j.ahead.pop_front()) {
                if j.busy.contains(&p) { continue; }
                j.busy.push(p.clone());
                drop(j);
                let r = decode::load(&p);
                j = self.jobs.lock().unwrap();
                j.busy.retain(|x| *x != p);
                j.done.push(Done::File(p, r));
            } else { j = self.work.wait(j).unwrap(); continue; }
            self.ready.notify_all();
            if let Some(w) = &*self.wake.lock().unwrap() { let _ = w.send_event(()); }
        }
    }
    fn wait_first(&self, limit: Duration) {
        let j = self.jobs.lock().unwrap();
        if j.want.is_none() && j.busy.is_empty() && j.done.is_empty() { return; }
        let _ = self.ready.wait_timeout_while(j, limit, |j| j.done.is_empty());
    }
    fn ask(&self, f: impl FnOnce(&mut Jobs)) { f(&mut self.jobs.lock().unwrap()); self.work.notify_all(); }
    fn tell(&self, text: String, next: Next) {
        self.jobs.lock().unwrap().done.push(Done::Update(text, next));
        if let Some(w) = &*self.wake.lock().unwrap() { let _ = w.send_event(()); }
    }
    fn take(&self) -> Vec<Done> { std::mem::take(&mut self.jobs.lock().unwrap().done) }
}

// ---------------------------------------------------------------- okno

struct Player { rx: Receiver<Frame>, next: Instant }
struct Shown { pic: Arc<Picture>, svg: Option<Arc<svg::Svg>>, detail: Option<(Shot, Picture)>, asked: Option<Shot>, play: Option<Player> }
impl Shown {
    fn size(&self) -> (f64, f64) { match &self.svg { Some(s) => (s.w as f64, s.h as f64), None => (self.pic.w as f64, self.pic.h as f64) } }
}
struct Win { w: Rc<Window>, surface: softbuffer::Surface<Rc<Window>, Rc<Window>>, _ctx: softbuffer::Context<Rc<Window>> }

pub struct App {
    loader: Arc<Loader>,
    path: Option<PathBuf>, // co má být na obrazovce
    waiting: bool,
    dir: i32,
    list: Vec<PathBuf>,
    listed: Option<Instant>,
    cache: Vec<(PathBuf, Loaded)>,
    shown: Option<Shown>,
    error: Option<Error>,
    zoom: Option<f64>, // None = celý obrázek v okně
    mid: (f64, f64),   // bod obrázku uprostřed okna
    mouse: (f64, f64),
    inside: bool,
    press: Option<(f64, f64, bool)>,
    wheel: f64,
    scaler: Scaler,
    buf: Vec<u32>,
    buf_key: Option<(usize, [f64; 3], u32, u32)>,
    win: Option<Win>,
    sf: f64,
    started: Instant,
    measured: bool,
    on_shown: Option<Box<dyn FnOnce()>>,
    pub failed: bool,
    news: (String, Next),
    restart: bool,
}

struct Place { scale: f64, left: f64, top: f64, w: f64, h: f64 }

impl App {
    fn fit(&self) -> f64 {
        let (Some(s), Some(w)) = (&self.shown, &self.win) else { return 1.0 };
        let (iw, ih) = s.size();
        let z = w.w.inner_size();
        let k = (z.width.max(1) as f64 / iw).min(z.height.max(1) as f64 / ih);
        if s.svg.is_some() { k } else { k.min(1.0) } // menší fotky se nezvětšují, SVG vyplní okno
    }
    fn place(&self) -> Option<Place> {
        let s = self.shown.as_ref()?;
        let z = self.win.as_ref()?.w.inner_size();
        let (iw, ih) = s.size();
        let scale = self.zoom.unwrap_or_else(|| self.fit());
        let (w, h) = ((iw * scale).round().max(1.0), (ih * scale).round().max(1.0));
        let axis = |win: f64, len: f64, mid: f64| if len <= win { ((win - len) / 2.0).floor() } else { (win / 2.0 - mid * scale).round().clamp(win - len, 0.0) };
        Some(Place { scale, left: axis(z.width as f64, w, self.mid.0), top: axis(z.height as f64, h, self.mid.1), w, h })
    }
    fn redraw(&self) { if let Some(w) = &self.win { w.w.request_redraw(); } }

    fn title(&self) {
        let Some(w) = &self.win else { return };
        match self.path.as_ref().and_then(|p| p.file_name()) {
            Some(n) => w.w.set_title(&format!("{} – ZeroView", n.to_string_lossy())),
            None => w.w.set_title("ZeroView"),
        }
    }
    fn open(&mut self, p: PathBuf) {
        self.path = Some(p.clone());
        if let Some(i) = self.cache.iter().position(|c| c.0 == p) {
            let l = self.cache.remove(i).1;
            self.show(p, Ok(l));
        } else {
            self.waiting = true; // starý obrázek zůstane, dokud není nový hotový
            self.loader.ask(|j| { j.ahead.clear(); j.want = Some(p); });
        }
        self.title();
    }
    fn show(&mut self, p: PathBuf, r: crate::Result<Loaded>) {
        self.waiting = false;
        self.zoom = None;
        self.press = None;
        self.buf_key = None;
        match r {
            Ok(l) => {
                self.keep(p, l.clone());
                self.error = None;
                let play = if let Kind::Anim(a) = l.kind.clone() {
                    let (tx, rx) = sync_channel(3);
                    std::thread::spawn(move || a.play(|f| tx.send(f).is_ok()));
                    Some(Player { rx, next: Instant::now() })
                } else { None };
                let svg = if let Kind::Svg(s) = l.kind { Some(s) } else { None };
                let s = Shown { pic: l.pic, svg, detail: None, asked: None, play };
                let z = s.size();
                self.mid = (z.0 / 2.0, z.1 / 2.0);
                self.shown = Some(s);
            }
            Err(e) => { self.shown = None; self.error = Some(e); }
        }
        // další obrázek připravit dopředu, ale až když uživatel opravdu listuje
        if self.dir != 0 && misc::free_memory() > 1 << 30 {
            if let Some(n) = self.neighbour(self.dir).filter(|n| !self.cache.iter().any(|c| c.0 == *n)) { self.loader.ask(|j| { j.ahead.clear(); j.ahead.push_back(n); }); }
        }
        self.cursor();
        self.redraw();
    }
    fn keep(&mut self, p: PathBuf, l: Loaded) {
        self.cache.retain(|c| c.0 != p);
        self.cache.insert(0, (p, l));
        let room = (misc::free_memory() / 6) as usize;
        let mut sum = 0;
        let mut n = 0;
        self.cache.retain(|c| { sum += c.1.pic.px.len() * 4; n += 1; n == 1 || (n <= 3 && sum < room) });
    }
    fn events(&mut self) {
        for d in self.loader.take() {
            match d {
                Done::File(p, r) => if self.waiting && self.path.as_ref() == Some(&p) { self.show(p, r) } else if let Ok(l) = r {
                    // dopředu připravený soused; nesmí vytlačit to, co je na obrazovce
                    let cur = self.cache.first().filter(|c| Some(&c.0) == self.path.as_ref()).cloned();
                    self.keep(p, l);
                    if let Some(c) = cur { self.keep(c.0, c.1); }
                },
                Done::Update(t, n) => { self.news = (t, n); self.cursor(); self.redraw(); }
                Done::Detail(s, shot, pic) => if let Some(sh) = &mut self.shown {
                    if sh.svg.as_ref().is_some_and(|x| Arc::ptr_eq(x, &s)) {
                        if sh.asked == Some(shot) { sh.asked = None; }
                        if let Some(p) = pic { sh.detail = Some((shot, p)); self.redraw(); }
                    }
                },
            }
        }
    }

    // ---- aktualizace z úvodní obrazovky
    fn on_button(&self) -> bool {
        let Some(w) = &self.win else { return false };
        if self.path.is_some() || self.news.1 == Next::Busy || !self.inside { return false; }
        let z = w.w.inner_size();
        let (x, y, bw, bh) = svg::button(z.width, z.height, 20.0 * self.sf);
        self.mouse.0 >= x && self.mouse.0 < x + bw && self.mouse.1 >= y && self.mouse.1 < y + bh
    }
    fn press_button(&mut self, el: &ActiveEventLoop) {
        match self.news.1 {
            Next::Busy => {}
            Next::Restart => { self.restart = true; el.exit(); }
            Next::Check => {
                self.news = ("Kontroluji…".into(), Next::Busy);
                self.cursor();
                self.redraw();
                let l = self.loader.clone();
                std::thread::spawn(move || {
                    let r = decode::guard(|| Ok(update::check(true, &mut |v, k| l.tell(if k < 100 { format!("Stahuji verzi {v}… {k} %") } else { format!("Zkouším verzi {v}…") }, Next::Busy)))).unwrap_or(Outcome::Failed);
                    match r {
                        Outcome::Ready(v) => l.tell(format!("Verze {v} je připravená."), Next::Restart),
                        Outcome::Newest => l.tell("Máš nejnovější verzi.".into(), Next::Check),
                        Outcome::Offline => l.tell("Nejde se připojit, zkontroluj internet.".into(), Next::Check),
                        Outcome::Bad(v) => l.tell(format!("Verze {v} na tomhle počítači nefunguje, počká se na další."), Next::Check),
                        Outcome::NotInstalled => l.tell("Aktualizovat jde jen nainstalovaný ZeroView.".into(), Next::Check),
                        Outcome::Failed => l.tell("Aktualizace se nepovedla, zkus to za chvíli znovu.".into(), Next::Check),
                    }
                });
            }
        }
    }

    // ---- listování ve složce
    fn folder(&mut self) {
        if self.listed.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) { return; }
        let Some(p) = &self.path else { return };
        let dir = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten()
            .filter(|e| misc::is_image_name(Path::new(&e.file_name())) && !e.file_name().to_string_lossy().starts_with("._") && e.file_type().is_ok_and(|t| !t.is_dir()))
            .map(|e| dir.join(e.file_name())).collect();
        if !v.contains(p) { v.push(p.clone()); }
        v.sort_by_cached_key(|p| Name(p.file_name().unwrap_or_default().to_string_lossy().into_owned()));
        self.list = v;
        self.listed = Some(Instant::now());
    }
    fn neighbour(&mut self, dir: i32) -> Option<PathBuf> {
        self.folder();
        let n = self.list.len() as i32;
        let i = self.list.iter().position(|p| Some(p) == self.path.as_ref())? as i32;
        (n > 1).then(|| self.list[(i + dir).rem_euclid(n) as usize].clone())
    }
    fn step(&mut self, dir: i32) {
        self.dir = dir;
        if let Some(p) = self.neighbour(dir) { self.open(p); }
    }
    /// Je myš u kraje, kde je šipka?
    fn edge(&self) -> i32 {
        let Some(w) = &self.win else { return 0 };
        if !self.inside || self.list.len() < 2 || self.press.is_some_and(|p| p.2) { return 0; }
        let z = w.w.inner_size();
        let zone = (110.0 * self.sf).min(z.width as f64 * 0.2);
        if self.mouse.0 < zone { -1 } else if self.mouse.0 >= z.width as f64 - zone { 1 } else { 0 }
    }
    fn cursor(&self) {
        let Some(w) = &self.win else { return };
        let big = self.zoom.is_some();
        w.w.set_cursor(if self.edge() != 0 || self.on_button() { CursorIcon::Pointer } else if big { if self.press.is_some() { CursorIcon::Grabbing } else { CursorIcon::Grab } } else { CursorIcon::Default });
    }

    fn zoom_by(&mut self, notches: f64) {
        let Some(p) = self.place() else { return };
        let fit = self.fit();
        let top = if self.shown.as_ref().is_some_and(|s| s.svg.is_some()) { fit * 100.0 } else { (fit * 8.0).max(32.0) };
        let new = (p.scale * 1.25f64.powf(notches)).min(top);
        // bod pod myší zůstane pod myší
        let at = ((self.mouse.0 - p.left) / p.scale, (self.mouse.1 - p.top) / p.scale);
        if new <= fit * 1.0001 {
            if self.zoom.take().is_none() { return; }
        } else {
            self.zoom = Some(new);
            let z = self.win.as_ref().unwrap().w.inner_size();
            self.mid = (at.0 - (self.mouse.0 - z.width as f64 / 2.0) / new, at.1 - (self.mouse.1 - z.height as f64 / 2.0) / new);
            self.settle();
        }
        self.cursor();
        self.redraw();
    }
    /// Střed srovná podle toho, co je opravdu vidět, aby posun za okraj „nelepil".
    fn settle(&mut self) {
        let Some(p) = self.place() else { return };
        let z = self.win.as_ref().unwrap().w.inner_size();
        self.mid = ((z.width as f64 / 2.0 - p.left) / p.scale, (z.height as f64 / 2.0 - p.top) / p.scale);
    }

    // ---- kreslení
    fn draw(&mut self) {
        let Some(win) = &self.win else { return };
        let z = win.w.inner_size();
        let (Some(nw), Some(nh)) = (NonZeroU32::new(z.width), NonZeroU32::new(z.height)) else { return };
        let (ww, wh) = (z.width as usize, z.height as usize);
        let place = self.place();
        let edge = self.edge();
        let sf = self.sf;

        // 1) připravit viditelný výřez v přesné velikosti
        let mut out = None;
        if let (Some(p), Some(s)) = (&place, &mut self.shown) {
            let (x0, y0) = (p.left.max(0.0), p.top.max(0.0));
            let (x1, y1) = ((p.left + p.w).min(ww as f64), (p.top + p.h).min(wh as f64));
            let (vw, vh) = ((x1 - x0) as u32, (y1 - y0) as u32);
            let shot: Shot = (p.scale, p.left - x0, p.top - y0, vw, vh);
            let mut sharp = false;
            if let Some(v) = &s.svg {
                if s.detail.as_ref().is_none_or(|d| d.0 != shot) {
                    if v.last_ms() < 25 {
                        if let Some(pic) = decode::guard(|| Ok(v.render(shot.0, shot.1, shot.2, vw, vh))).ok().flatten() { s.detail = Some((shot, pic)); }
                    } else if s.asked != Some(shot) {
                        s.asked = Some(shot);
                        let job = (v.clone(), shot);
                        self.loader.ask(|j| j.detail = Some(job));
                    }
                }
                sharp = s.detail.as_ref().is_some_and(|d| d.0 == shot);
            }
            if !sharp {
                let key = (Arc::as_ptr(&s.pic) as usize, [p.scale, shot.1, shot.2], vw, vh);
                if self.buf_key != Some(key) {
                    let l = s.pic.level(p.w / s.pic.w as f64);
                    let (kx, ky) = (l.0 as f64 / p.w, l.1 as f64 / p.h);
                    self.scaler.scale(l, ((x0 - p.left) * kx, (y0 - p.top) * ky, vw as f64 * kx, vh as f64 * ky), vw, vh, &mut self.buf);
                    self.buf_key = Some(key);
                }
            }
            out = Some((sharp, x0 as usize, y0 as usize, vw as usize, vh as usize));
        }
        let note = if out.is_none() && !self.waiting {
            let f = 20.0 * sf;
            match &self.error {
                Some(e) => {
                    let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| shorten(&n.to_string_lossy(), 60)).unwrap_or_default();
                    svg::message(&[(e.text(), f, 0xe8e8ea), (&name, f * 0.75, 0x8c8c92)], z.width, z.height)
                }
                None => svg::start(VERSION, match self.news.1 { Next::Check => "Zkontrolovat aktualizace", Next::Restart => "Restartovat a aktualizovat", Next::Busy => "" }, &self.news.0, self.on_button(), z.width, z.height, f),
            }
        } else { None };

        // 2) složit na obrazovku
        let win = self.win.as_mut().unwrap();
        if win.surface.resize(nw, nh).is_err() { return; }
        let Ok(mut b) = win.surface.buffer_mut() else { return };
        if b.len() != ww * wh { return; }
        if let Some(n) = &note { b.copy_from_slice(&n.px); } else if let Some((sharp, x, y, w, h)) = out {
            let src: &[u32] = if sharp { &self.shown.as_ref().unwrap().detail.as_ref().unwrap().1.px } else { &self.buf };
            b[..y * ww].fill(BACK);
            b[(y + h) * ww..].fill(BACK);
            for r in 0..h {
                let row = &mut b[(y + r) * ww..(y + r + 1) * ww];
                row[..x].fill(BACK);
                row[x..x + w].copy_from_slice(&src[r * w..(r + 1) * w]);
                row[x + w..].fill(BACK);
            }
        } else { b.fill(BACK); }
        if edge != 0 { arrow(&mut b, ww, wh, edge, sf); }
        win.w.pre_present_notify();
        let _ = b.present();
        if !self.measured && (self.shown.is_some() || self.error.is_some() || self.path.is_none()) {
            self.measured = true;
            self.failed = self.error.is_some();
            if std::env::var_os("ZEROVIEW_CAS").is_some() { eprintln!("obrázek na obrazovce za {} ms", self.started.elapsed().as_millis()); }
            if let Some(f) = self.on_shown.take() { f(); }
        }
    }

    fn animate(&mut self, el: &ActiveEventLoop) {
        let mut wait = None;
        let hidden = self.win.as_ref().is_some_and(|w| w.w.is_minimized() == Some(true));
        if let Some(s) = &mut self.shown {
            if let Some(p) = &mut s.play {
                let now = Instant::now();
                if hidden { p.next = now + Duration::from_millis(400); }
                let mut over = false;
                if now >= p.next {
                    match p.rx.try_recv() {
                        Ok((pic, d)) => {
                            s.pic = pic;
                            // držet rytmus; po velkém zpoždění začít znovu od teď
                            p.next = if now - p.next > Duration::from_millis(200) { now + d } else { p.next + d };
                            if let Some(w) = &self.win { w.w.request_redraw(); }
                        }
                        Err(TryRecvError::Empty) => p.next = now + Duration::from_millis(5),
                        Err(TryRecvError::Disconnected) => over = true,
                    }
                }
                if over { s.play = None; } else { wait = Some(p.next); }
            }
        }
        el.set_control_flow(wait.map(ControlFlow::WaitUntil).unwrap_or(ControlFlow::Wait));
    }
}

#[derive(PartialEq, Eq)]
struct Name(String);
impl PartialOrd for Name { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Name { fn cmp(&self, o: &Self) -> std::cmp::Ordering { misc::natural(&self.0, &o.0) } }

fn shorten(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n { return s.into(); }
    c[..n / 2].iter().chain(['…'].iter()).chain(&c[c.len() - n / 2..]).collect()
}

/// Nenápadná šipka u kraje.
fn arrow(b: &mut [u32], ww: usize, wh: usize, dir: i32, sf: f64) {
    let r = 24.0 * sf;
    let cx = if dir < 0 { r + 18.0 * sf } else { ww as f64 - r - 18.0 * sf };
    let cy = wh as f64 / 2.0;
    let (a, t) = (8.0 * sf, 1.6 * sf);
    let tip = (cx + dir as f64 * a * 0.5, cy);
    let tail = |s: f64| (cx - dir as f64 * a * 0.5, cy + s * a);
    let seg = |p: (f64, f64), q: (f64, f64), x: f64, y: f64| {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let u = (((x - p.0) * dx + (y - p.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((x - p.0 - u * dx).powi(2) + (y - p.1 - u * dy).powi(2)).sqrt()
    };
    let mix = |b: u32, c: u32, k: f64| {
        let f = |s: u32| { let (x, y) = ((b >> s & 255) as f64, (c >> s & 255) as f64); ((x + (y - x) * k).round() as u32) << s };
        f(16) | f(8) | f(0)
    };
    for y in (cy - r - 1.0).max(0.0) as usize..((cy + r + 2.0) as usize).min(wh) {
        for x in (cx - r - 1.0).max(0.0) as usize..((cx + r + 2.0) as usize).min(ww) {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            let disc = (r - ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0);
            if disc == 0.0 { continue; }
            let line = (t - seg(tip, tail(-1.0), fx, fy).min(seg(tip, tail(1.0), fx, fy)) + 0.5).clamp(0.0, 1.0);
            let p = &mut b[y * ww + x];
            *p = mix(mix(*p, 0x101012, disc * 0.62), 0xffffff, line);
        }
    }
}

impl ApplicationHandler<()> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.win.is_some() { return; }
        // krátce počkat, ať má okno rovnou velikost podle obrázku
        self.loader.wait_first(Duration::from_millis(400));
        self.events();
        let mon = el.primary_monitor().or_else(|| el.available_monitors().next());
        let (m, at) = mon.as_ref().map(|m| (m.size(), m.position())).unwrap_or((PhysicalSize::new(1280, 800), PhysicalPosition::new(0, 0)));
        self.sf = mon.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let (mw, mh) = (m.width as f64 * 0.92, m.height as f64 * 0.86);
        let (w, h) = match &self.shown {
            Some(s) => { let (iw, ih) = s.size(); let k = (mw / iw).min(mh / ih); let k = if s.svg.is_some() { k * 0.8 } else { k.min(1.0) }; (iw * k, ih * k) }
            None if self.waiting => (mw * 0.8, mh * 0.8),
            None => (760.0 * self.sf, 420.0 * self.sf),
        };
        let size = PhysicalSize::new(w.round().max(420.0 * self.sf).min(mw) as u32, h.round().max(320.0 * self.sf).min(mh) as u32);
        let pos = PhysicalPosition::new(at.x + (m.width as i32 - size.width as i32) / 2, at.y + ((m.height as i32 - size.height as i32) / 2 - (16.0 * self.sf) as i32).max(0));
        #[cfg(not(windows))]
        let icon = Icon::from_rgba(include_bytes!("../assets/ikona-64.rgba").to_vec(), 64, 64).ok();
        #[cfg(windows)]
        let icon = { use winit::platform::windows::IconExtWindows; Icon::from_resource(1, None).ok() };
        #[allow(unused_mut)]
        let mut a = Window::default_attributes().with_title("ZeroView").with_inner_size(size).with_position(pos).with_visible(false)
            .with_min_inner_size(PhysicalSize::new(200, 150)).with_theme(Some(Theme::Dark)).with_window_icon(icon);
        #[cfg(windows)]
        { use winit::platform::windows::WindowAttributesExtWindows; a = a.with_taskbar_icon(Icon::from_rgba(include_bytes!("../assets/ikona-64.rgba").to_vec(), 64, 64).ok()); }
        #[cfg(all(unix, not(target_os = "macos")))]
        { use winit::platform::wayland::WindowAttributesExtWayland; a = a.with_name("zeroview", "zeroview"); }
        let Ok(w) = el.create_window(a) else { el.exit(); return };
        let w = Rc::new(w);
        let Ok(ctx) = softbuffer::Context::new(w.clone()) else { el.exit(); return };
        let Ok(surface) = softbuffer::Surface::new(&ctx, w.clone()) else { el.exit(); return };
        self.sf = w.scale_factor();
        self.win = Some(Win { w: w.clone(), surface, _ctx: ctx });
        self.title();
        // první snímek ještě před ukázáním okna, ať nic neblikne
        #[cfg(windows)]
        { let keep = (self.measured, self.on_shown.take()); self.measured = true; self.draw(); (self.measured, self.on_shown) = keep; }
        w.set_visible(true);
        w.focus_window();
        w.request_redraw();
    }
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) { self.events(); }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) { self.animate(el); }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(_) => { if self.zoom.is_some_and(|z| z <= self.fit()) { self.zoom = None; } self.settle(); self.redraw(); }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => { self.sf = scale_factor; self.redraw(); }
            WindowEvent::DroppedFile(p) => { self.listed = None; self.dir = 0; self.open(p); }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => match event.logical_key {
                Key::Named(NamedKey::Escape) => el.exit(),
                Key::Named(NamedKey::Enter) if self.path.is_none() && !event.repeat => self.press_button(el),
                Key::Named(NamedKey::ArrowRight | NamedKey::PageDown) => self.step(1),
                Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => self.step(-1),
                _ => {}
            },
            WindowEvent::MouseWheel { delta, .. } => {
                // kolečko chodí po celých krocích, touchpad po kouscích
                let n = match delta { MouseScrollDelta::LineDelta(_, y) => y as f64, MouseScrollDelta::PixelDelta(p) => p.y / (60.0 * self.sf) };
                self.wheel += n;
                if self.wheel.abs() > 0.02 { let n = std::mem::take(&mut self.wheel); self.zoom_by(n.clamp(-6.0, 6.0)); }
            }
            WindowEvent::CursorEntered { .. } => self.inside = true,
            WindowEvent::CursorLeft { .. } => { let had = self.edge(); self.inside = false; if had != 0 { self.redraw(); } }
            WindowEvent::CursorMoved { position, .. } => {
                let before = self.edge();
                let lit = self.on_button();
                let old = self.mouse;
                self.mouse = (position.x, position.y);
                self.inside = true;
                if self.listed.is_none() && self.path.is_some() && self.measured { self.folder(); }
                if let Some((x, y, moved)) = self.press {
                    if moved || (self.mouse.0 - x).hypot(self.mouse.1 - y) > 4.0 * self.sf {
                        let from = if moved { old } else { (x, y) };
                        self.press = Some((x, y, true));
                        if let (true, Some(p)) = (self.zoom.is_some(), self.place()) {
                            self.mid.0 -= (self.mouse.0 - from.0) / p.scale;
                            self.mid.1 -= (self.mouse.1 - from.1) / p.scale;
                            self.settle();
                            self.redraw();
                        }
                    }
                }
                if self.edge() != before || self.on_button() != lit { self.redraw(); }
                self.cursor();
            }
            WindowEvent::MouseInput { state, button, .. } => match (button, state) {
                (MouseButton::Left, ElementState::Pressed) => { self.press = Some((self.mouse.0, self.mouse.1, false)); self.cursor(); }
                (MouseButton::Left, ElementState::Released) => {
                    let e = self.edge();
                    if self.press.take().is_some_and(|p| !p.2) { if self.on_button() { self.press_button(el); } else if e != 0 { self.step(e); } }
                    self.cursor();
                    self.redraw();
                }
                (MouseButton::Back, ElementState::Pressed) => self.step(-1),
                (MouseButton::Forward, ElementState::Pressed) => self.step(1),
                _ => {}
            },
            _ => {}
        }
    }
}

/// Otevře okno a vrátí se, až ho uživatel zavře (true = chce restart do nové verze). `on_shown` se zavolá, jakmile je obrázek vidět.
pub fn run(path: Option<PathBuf>, started: Instant, on_shown: Box<dyn FnOnce()>) -> Result<bool, String> {
    let loader = Loader::start(path.clone());
    let el = EventLoop::<()>::with_user_event().build().map_err(|e| e.to_string())?;
    *loader.wake.lock().unwrap() = Some(el.create_proxy());
    let mut app = App {
        waiting: path.is_some(), path, dir: 0, list: Vec::new(), listed: None, cache: Vec::new(), shown: None, error: None, zoom: None, mid: (0.0, 0.0), mouse: (0.0, 0.0),
        inside: false, press: None, wheel: 0.0, scaler: Scaler::default(), buf: Vec::new(), buf_key: None, win: None, sf: 1.0, started, measured: false, on_shown: Some(on_shown), failed: false, news: (String::new(), Next::Check), restart: false, loader,
    };
    let r = el.run_app(&mut app).map_err(|e| e.to_string());
    app.loader.ask(|j| j.quit = true);
    r.map(|_| app.restart)
}
