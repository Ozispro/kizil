// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! +Fire sayfalarının video ve ses oynatıcısı (MP4 içinde H.264 ve AAC, düz MP3). Çözme bir iş parçacığında, kareyi renklendirip
//! zamanında gösterme başka bir iş parçacığında yapılır: sayfanın betiği meşgulken de görüntü akar. Saat, sesin duyulan
//! yeridir; ses aygıtı yoksa bilgisayarın saati. Zamanlar mikrosaniyedir.
use crate::{mp3::Mp3, mp4::{Conf, Data, Feed, Got, Sample}, wav::Wav};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use openh264::{decoder::{Decoder, DecoderConfig, Flush}, formats::YUVSource, OpenH264API};
use std::{collections::VecDeque, panic::{catch_unwind, AssertUnwindSafe}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc::{channel, Receiver, Sender, TryRecvError}, Arc, Condvar, Mutex, MutexGuard}, time::{Duration, Instant}};
use symphonia_bundle_mp3::MpaDecoder;
use symphonia_codec_aac::AacDecoder;
use symphonia_core::{codecs::audio::{well_known::{CODEC_ID_AAC, CODEC_ID_MP3}, AudioCodecParameters, AudioDecoder, AudioDecoderOptions}, packet::PacketRef, units::{Duration as Len, Timestamp}};

/// Örnekler arasındaki bu kadar boşluk kesinti sayılmaz
const GAP: i64 = 120_000;
/// Bir parça tamponunda en çok veri: video, ses
const MOST: [usize; 2] = [64 << 20, 8 << 20];
/// Önden çözülen kare sayısı ve ses süresi (saniye)
const QUEUE: usize = 4;
const AHEAD: f64 = 0.35;
/// Ara kare üretilen en düşük hız ve iki kare arasında en çok kaç adım (8 FPS'ten 56'ya)
const SLOW: f64 = 4.5;
const MANY: u32 = 8;
/// Donan görüntünün yeniden başlaması için gereken veri
const START: i64 = 300_000;

/// Kullanıcının video seçimleri
pub struct Wish {
    /// Akıcılık: 0 kapalı, 30, 45 ya da 60 kare. Az kareli videoların arasına yapay zekânın ürettiği kareler girer
    pub fps: AtomicU32,
    /// Ekranda kendi boyundan büyük duran videoyu yapay zekâ iki katına çıkarır
    pub net: AtomicBool,
    /// Videonun köşesinde istatistikler
    pub stats: AtomicBool,
}
impl Wish { pub const fn new(fps: u32, net: bool) -> Wish { Wish { fps: AtomicU32::new(fps), net: AtomicBool::new(net), stats: AtomicBool::new(false) } } }
pub static WISH: Wish = Wish::new(0, false);

/// Yetişemeyince kullanıcıya söylenenler
pub const TIRED: &str = "YDKOS bu bilgisayarda bu videoya yetişemiyor; video olduğu gibi oynuyor.";
pub const DIM: &str = "Görüntü kalitesini yükseltme bu bilgisayarda bu videoya yetişemiyor; video kendi kalitesinde oynuyor.";

pub enum Note { /** Bilgisayar yapay zekâya yetişemedi; kullanıcıya söylenecek */ Tired(&'static str), /** Durum değişti, betik baksın */ State, /** Ekranda gösterilecek yeni kare var */ Frame }
type Tell = Box<dyn Fn(Note) + Send + Sync>;

/// Ekrana hazır kare: 0x00RRGGBB
pub struct Frame { pub w: u32, pub h: u32, pub px: Vec<u32>, /** kalitesi yapay zekâyla yükseltildi */ pub fine: bool }

/// Çözücüden çıkan kare
#[derive(Default)]
pub struct Yuv { w: usize, h: usize, y: Vec<u8>, u: Vec<u8>, v: Vec<u8>, sy: usize, suv: usize, hd: bool, pts: i64, dur: i64, /** çözülme sırası; üretilen karede 0 */ id: u64, /** ardındaki aralığa bakıldı */ seen: bool, /** yerine ara kare gösterilecek */ skip: bool }
/// Bir renk düzleminin istenen boydaki satırlarını üretir
struct Lane<'a> { d: &'a [u8], w: usize, h: usize, s: usize, /** küçültmede ortalaması alınan kare */ n: usize, small: Vec<u8>, cols: ara::Cols, /** eni ayarlanmış son iki satır ve sıraları */ wide: [(usize, Vec<u8>); 2], row: Vec<u8> }
impl<'a> Lane<'a> {
    fn new(d: &'a [u8], w: usize, h: usize, s: usize, ow: usize, oh: usize) -> Self {
        // Yarıdan fazla küçültmede önce komşu noktaların ortalaması alınır, yoksa görüntü titrer
        let n = (w / ow.max(1)).min(h / oh.max(1)).clamp(1, 8);
        let mut l = Lane { d, w, h, s, n, small: vec![], cols: Default::default(), wide: [(usize::MAX, vec![]), (usize::MAX, vec![])], row: vec![0; ow] };
        if n > 1 {
            let (nw, nh) = (w / n, h / n);
            let mut sum = vec![0u32; nw];
            l.small = vec![0; nw * nh];
            for y in 0..nh {
                sum.fill(0);
                for k in 0..n { let r = &d[(y * n + k) * s..][..nw * n]; for (a, c) in sum.iter_mut().zip(r.chunks_exact(n)) { *a += c.iter().map(|v| *v as u32).sum::<u32>() } }
                let q = 65536 / (n * n) as u32;
                for (o, a) in l.small[y * nw..][..nw].iter_mut().zip(&sum) { *o = ((a * q + 32768) >> 16) as u8 }
            }
            (l.w, l.h, l.s) = (nw, nh, nw);
        }
        if l.w != ow {
            l.cols = ara::Cols::new(l.w, ow);
        }
        l
    }
    fn row(&mut self, y: usize, oh: usize) -> &[u8] {
        let src: &[u8] = if self.n > 1 { &self.small } else { self.d };
        let p = if self.h == oh { y as f32 } else { ((y as f32 + 0.5) * self.h as f32 / oh as f32 - 0.5).clamp(0.0, (self.h - 1) as f32) };
        let (i, f) = (p as usize, (p.fract() * 256.0) as u16);
        let get = |i: usize| &src[i * self.s..][..self.w];
        if self.cols.is_empty() {
            if f < 8 { return get(i) }
            ara::blend(get(i), get((i + 1).min(self.h - 1)), f, &mut self.row);
            return &self.row
        }
        // Büyütürken aynı satırlar art arda okunur: her biri bir kez genişletilir
        let j = if f < 8 { i } else { (i + 1).min(self.h - 1) };
        if self.wide[0].0 != i { self.wide.swap(0, 1) }
        for (k, i) in [(0, i), (1, j)] { if self.wide[k].0 != i && (k == 0 || i != self.wide[0].0) { let w = &mut self.wide[k]; w.0 = i; w.1.resize(self.row.len(), 0); self.cols.run(get(i), &mut w.1) } }
        if i == j { return &self.wide[0].1 }
        ara::blend(&self.wide[0].1, &self.wide[1].1, f, &mut self.row);
        &self.row
    }
}
impl Yuv {
    fn pic(&self) -> ara::Pic<'_> { ara::Pic { w: self.w, h: self.h, y: &self.y, u: &self.u, v: &self.v, sy: self.sy, suv: self.suv } }
    /// BT.601 ya da BT.709 renkleri, istenen boyda. `big`: parlaklığın yapay zekâyla iki katına çıkarılmış hali ve
    /// işin bölüneceği iş parçacığı sayısı
    fn paint(&self, w: u32, h: u32, big: Option<(&[u8], usize)>) -> Frame {
        let (ow, oh) = (w as usize, h as usize);
        let mut px = vec![0u32; ow * oh];
        if self.w == 0 || self.h == 0 || ow == 0 || oh == 0 { return Frame { w, h, px, fine: false } }
        let part = oh.div_ceil(big.map_or(1, |b| b.1.max(1)));
        std::thread::scope(|t| {
            let mut l = px.chunks_mut(part * ow).enumerate();
            let first = l.next();
            for (i, d) in l { t.spawn(move || self.rows(d, ow, oh, i * part, big.map(|b| b.0))); }
            if let Some((_, d)) = first { self.rows(d, ow, oh, 0, big.map(|b| b.0)) }
        });
        Frame { w, h, px, fine: big.is_some() }
    }
    /// `paint`in `at`tan başlayan satırları
    fn rows(&self, px: &mut [u32], ow: usize, oh: usize, at: usize, big: Option<&[u8]>) {
        let (cw, ch) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let y = match big { Some(d) => Lane::new(d, self.w * 2, self.h * 2, self.w * 2, ow, oh), None => Lane::new(&self.y, self.w, self.h, self.sy, ow, oh) };
        let mut l = [y, Lane::new(&self.u, cw, ch, self.suv, ow, oh), Lane::new(&self.v, cw, ch, self.suv, ow, oh)];
        for (j, o) in px.chunks_exact_mut(ow).enumerate() {
            let (j, [a, b, c]) = (j + at, &mut l);
            ara::rgb(a.row(j, oh), b.row(j, oh), c.row(j, oh), self.hd, o);
        }
    }
}

/// Ses aygıtına giden sıra; aygıtın iş parçacığı yalnızca bunu kilitler
#[derive(Default)]
struct Ring {
    q: VecDeque<[f32; 2]>,
    /// Baştaki örneğin zamanı ve örnek başına ilerleyiş
    pts: f64,
    step: f64,
    run: bool,
    vol: f32,
    now: f32,
    /// (duyulacağı an, zamanı)
    mark: Option<(Instant, f64)>,
    /// Aygıtın son veri istediği an
    beat: Option<Instant>,
    /// Kesinti var; bir önceki örnek sesti; son çıkış; yeni sese geçerken sönen fark
    cut: bool,
    live: bool,
    last: [f32; 2],
    tail: [f32; 2],
}
impl Ring {
    fn fill<T: cpal::SizedSample + cpal::FromSample<f32>>(&mut self, d: &mut [T], ch: usize, late: Duration) {
        let zero = T::from_sample(0.0f32);
        let t = Instant::now();
        self.beat = Some(t);
        if self.run && !self.q.is_empty() { self.mark = Some((t + late, self.pts)) }
        for o in d.chunks_mut(ch.max(1)) {
            // Ses düzeyi adım adım değişir, çıtırtı olmaz
            self.now += (self.vol - self.now) * 0.01;
            let v = if self.run { self.q.pop_front() } else { None };
            let live = v.is_some();
            let v = v.map_or([0.0; 2], |v| { self.pts += self.step; [v[0] * self.now, v[1] * self.now] });
            // Sarmada, durup başlamada çıtırtı olmasın: eski değerden yenisine kısa sürede kayılır
            if live != self.live || self.cut { (self.live, self.cut, self.tail) = (live, false, [self.last[0] - v[0], self.last[1] - v[1]]) }
            let v = [v[0] + self.tail[0], v[1] + self.tail[1]];
            (self.last, self.tail) = (v, [self.tail[0] * 0.98, self.tail[1] * 0.98]);
            match o { [m] => *m = T::from_sample(((v[0] + v[1]) / 2.0).clamp(-1.0, 1.0)), [l, r, rest @ ..] => { *l = T::from_sample(v[0].clamp(-1.0, 1.0)); *r = T::from_sample(v[1].clamp(-1.0, 1.0)); rest.fill(zero) } [] => {} }
        }
    }
}
/// Kutudan pencereye giden sesin hızı ve sayfada çözülmesinden duyulmasına kadar geçen süre
const HZ: u32 = 48000;
const LATE: Duration = Duration::from_millis(90);
/// Kutudaki oynatıcının pencereye verdikleri: gösterilen kare (hızı, gösterilen ve atlanan sayısı, üretilmiş mi, üretme süresi) ve ses
pub enum Cast<'a> { Frame(&'a Yuv, [u32; 5]), Sound(&'a [i16]) }
type Far = Box<dyn Fn(u32, Cast) + Send + Sync>;
/// Kutudaki süreçte pencereye giden yol. Çözücüler kutuda çalışır; penceredeki `Mirror` yalnızca gösterir ve çalar
pub static FAR: std::sync::OnceLock<Far> = std::sync::OnceLock::new();

/// Açık ses aygıtı. Kendi iş parçacığında açılır ve kapanır: açılması bir saniyeyi bulabilir, bu sırada görüntü çözülür
struct Out { rate: u32, bad: Arc<AtomicBool>, _live: Sender<()> }
impl Out {
    fn start(node: u32, ring: Arc<Mutex<Ring>>) -> Receiver<Option<Out>> {
        let (tx, rx) = channel();
        if let Some(far) = FAR.get() {
            let _ = std::thread::Builder::new().name("ses".into()).spawn(move || {
                let (live, end) = channel::<()>();
                if tx.send(Some(Out { rate: HZ, bad: Arc::default(), _live: live })).is_ok() { Out::cast(&ring, &end, |d| far(node, Cast::Sound(d))) }
            });
            return rx;
        }
        let _ = std::thread::Builder::new().name("ses".into()).spawn(move || {
            let Some((s, rate, bad)) = catch_unwind(AssertUnwindSafe(|| Out::open(&ring))).ok().flatten() else { let _ = tx.send(None); return };
            let (live, end) = channel::<()>();
            if tx.send(Some(Out { rate, bad, _live: live })).is_ok() { let _ = end.recv(); }
            drop(s);
        });
        rx
    }
    /// Kutuda ses aygıtı yoktur. Aygıtın yerini saat tutar: zamanı gelen ses pencereye gider, orada çalınır
    fn cast(ring: &Mutex<Ring>, end: &Receiver<()>, say: impl Fn(&[i16])) {
        let (mut from, mut done, mut mute) = (Instant::now(), 0u64, true);
        let (mut d, mut o) = (vec![], vec![]);
        while end.recv_timeout(Duration::from_millis(10)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            let due = (from.elapsed().as_secs_f64() * HZ as f64) as u64;
            // Bilgisayar uyuduysa kaçan ses çalınmaz
            if due - done > HZ as u64 / 4 { (from, done) = (Instant::now(), 0); continue }
            d.clear();
            d.resize((due - done) as usize * 2, 0.0f32);
            done = due;
            ring.lock().unwrap_or_else(|e| e.into_inner()).fill(&mut d, 2, LATE);
            let quiet = d.iter().all(|v| v.abs() < 1e-5);
            if quiet && mute { continue }
            mute = quiet;
            o.clear();
            o.extend(d.iter().map(|v| (v * 32767.0) as i16));
            say(&o);
        }
    }
    fn open(ring: &Arc<Mutex<Ring>>) -> Option<(cpal::Stream, u32, Arc<AtomicBool>)> {
        kutu::hold_sound();
        let d = cpal::default_host().default_output_device()?;
        let c = d.default_output_config().ok()?;
        let (f, rate, ch, bad) = (c.sample_format(), c.sample_rate(), c.channels() as usize, Arc::new(AtomicBool::new(false)));
        fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(d: &cpal::Device, c: cpal::StreamConfig, ch: usize, ring: Arc<Mutex<Ring>>, bad: Arc<AtomicBool>) -> Option<cpal::Stream> {
            d.build_output_stream::<T, _, _>(c, move |b, i| { let t = i.timestamp(); ring.lock().unwrap_or_else(|e| e.into_inner()).fill(b, ch, t.playback.duration_since(t.callback).min(Duration::from_secs(1))) },
                // Başka hatalar gelip geçici olabilir (PulseAudio açılırken birkaç tane verir): aygıtın öldüğü, veri istemeyişinden anlaşılır
                move |e| if matches!(e.kind(), cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated) { bad.store(true, Relaxed) }, None).ok()
        }
        use cpal::SampleFormat as F;
        // Kısa tampon: ses hemen başlar, görüntüyle arası açılmaz. Aygıt kabul etmezse kendi boyu
        let s = [cpal::BufferSize::Fixed(rate / 32), cpal::BufferSize::Default].into_iter().find_map(|z| {
            let (r, b, c) = (ring.clone(), bad.clone(), cpal::StreamConfig { buffer_size: z, ..c.config() });
            match f { F::F32 => build::<f32>(&d, c, ch, r, b), F::I16 => build::<i16>(&d, c, ch, r, b), F::I32 => build::<i32>(&d, c, ch, r, b), F::U16 => build::<u16>(&d, c, ch, r, b), F::I24 => build::<cpal::I24>(&d, c, ch, r, b), F::U8 => build::<u8>(&d, c, ch, r, b), F::F64 => build::<f64>(&d, c, ch, r, b), _ => None }
        })?;
        ring.lock().unwrap_or_else(|e| e.into_inner()).beat = Some(Instant::now());
        s.play().ok()?;
        Some((s, rate, bad))
    }
}

/// Örnekleme hızını çevirir (pencerelenmiş sinc)
struct Rate { step: f64, pos: f64, tail: Vec<[f32; 2]>, bank: Vec<f32> }
const TAPS: usize = 16;
const PHASES: usize = 256;
impl Rate {
    fn new(from: u32, to: u32) -> Self {
        let cut = (to as f64 / from as f64).min(1.0) * 0.96;
        let pi = std::f64::consts::PI;
        let bank = (0..=PHASES).flat_map(|p| {
            let l: Vec<f64> = (0..TAPS).map(|i| { let x = i as f64 - (TAPS / 2 - 1) as f64 - p as f64 / PHASES as f64; let s = if x.abs() < 1e-9 { cut } else { (pi * x * cut).sin() / (pi * x) }; let u = x / (TAPS / 2) as f64; s * if u.abs() < 1.0 { 0.42 + 0.5 * (pi * u).cos() + 0.08 * (2.0 * pi * u).cos() } else { 0.0 } }).collect();
            let sum: f64 = l.iter().sum();
            l.into_iter().map(move |v| (v / sum) as f32)
        }).collect();
        Rate { step: from as f64 / to as f64, pos: 0.0, tail: vec![[0.0; 2]; TAPS / 2 - 1], bank }
    }
    fn go(&mut self, d: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
        if self.step == 1.0 { return d }
        self.tail.extend(d);
        let mut out = Vec::with_capacity((self.tail.len() as f64 / self.step) as usize + 1);
        while (self.pos as usize) + TAPS < self.tail.len() {
            let (i, f) = (self.pos as usize, self.pos.fract() * PHASES as f64);
            let (p, t) = (f as usize, f.fract() as f32);
            let (a, b) = (&self.bank[p * TAPS..][..TAPS], &self.bank[(p + 1) * TAPS..][..TAPS]);
            let mut v = [0.0f32; 2];
            for ((s, a), b) in self.tail[i..i + TAPS].iter().zip(a).zip(b) { let k = a + (b - a) * t; v[0] += s[0] * k; v[1] += s[1] * k }
            out.push(v);
            self.pos += self.step;
        }
        let n = self.pos as usize;
        self.tail.drain(..n);
        self.pos -= n as f64;
        out
    }
}
/// Hızlı ya da yavaş oynatırken sesin perdesini korur: benzeyen dalgalar üst üste bindirilir
struct Speed { k: f64, buf: Vec<[f32; 2]>, pos: f64, next: Option<usize> }
const HOP: usize = 512;
const SEEK: usize = 300;
impl Speed {
    fn go(&mut self, d: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
        if self.k == 1.0 { return d }
        self.buf.extend(d);
        let mut out = vec![];
        while self.pos as usize + SEEK + HOP * 2 < self.buf.len() && self.next.is_none_or(|n| n + HOP < self.buf.len()) {
            let p = self.pos as usize;
            let b = &self.buf;
            let at = match self.next {
                None => p,
                // Öncekinin doğal devamına en çok benzeyen yer
                Some(n) => {
                    let mono = |i: usize| b[i][0] + b[i][1];
                    let like = |c: usize, by: usize| { let (mut s, mut e) = (0.0f32, 1e-6f32); for i in (0..HOP).step_by(by) { let v = mono(c + i); s += v * mono(n + i); e += v * v } s / e.sqrt() };
                    let best = |l: &mut dyn Iterator<Item = usize>, by| l.map(|c| (like(c, by), c)).fold((f32::MIN, p), |a, b| if b.0 > a.0 { b } else { a }).1;
                    let c = best(&mut (p.saturating_sub(SEEK)..p + SEEK).step_by(6), 4);
                    best(&mut (c.saturating_sub(5)..c + 6), 2)
                }
            };
            for i in 0..HOP {
                let (v, t) = (b[at + i], i as f32 / HOP as f32);
                out.push(match self.next { Some(n) => { let o = b[n + i]; [o[0] + (v[0] - o[0]) * t, o[1] + (v[1] - o[1]) * t] } None => v });
            }
            self.next = Some(at + HOP);
            self.pos += HOP as f64 * self.k;
        }
        let cut = (self.pos as usize).saturating_sub(SEEK).min(self.next.unwrap_or(0));
        self.buf.drain(..cut);
        self.pos -= cut as f64;
        self.next = self.next.map(|n| n - cut);
        out
    }
}

/// Bir parça tamponundaki video ya da ses, çözülme sırasında
#[derive(Default)]
struct Row { on: bool, l: Vec<Sample>, spans: Vec<(i64, i64)>, bytes: usize, /** süren kare grubunun en geç bitişi ve son örneğin çözülme zamanı */ top: Option<i64>, tail: i64, wait: bool }
fn weight(s: &Sample) -> usize { if let Data::Own(d) = &s.data { d.len() } else { 0 } }
fn alike(a: &Arc<Conf>, b: &Arc<Conf>) -> bool { Arc::ptr_eq(a, b) || a == b }
impl Row {
    fn count(&mut self) {
        self.bytes = self.l.iter().map(weight).sum();
        self.spans.clear();
        let mut end = 0;
        for s in &self.l {
            match self.spans.last_mut().filter(|_| s.dts - end <= GAP) { Some(x) => { x.0 = x.0.min(s.pts); x.1 = x.1.max(s.pts + s.dur) } None => self.spans.push((s.pts, s.pts + s.dur)) }
            end = s.dts + s.dur;
        }
    }
    fn span(&self, t: i64) -> Option<(i64, i64)> { self.spans.iter().copied().find(|s| t >= s.0 - GAP && t < s.1) }
    fn stop(&self) -> i64 { self.spans.last().map_or(0, |s| s.1) }
    /// `a..b` arasını siler; videoda silinen karelere dayananlar da gider
    fn cut(&mut self, a: i64, b: i64, video: bool) {
        if !self.l.iter().any(|s| s.pts >= a && s.pts < b) { return }
        let b = if video { self.l.iter().filter(|s| s.key && s.pts >= b).map(|s| s.pts).min().unwrap_or(i64::MAX) } else { b };
        self.l.retain(|s| s.pts < a || s.pts >= b);
    }
    /// Yeni örnekler, aynı zamana denk gelen eskilerin yerine geçer
    fn put(&mut self, new: Vec<Sample>, video: bool) {
        let mut group: Vec<Sample> = vec![];
        for s in new {
            // Zaman geri gittiyse ya da atladıysa yeni bir grup başlar
            if self.top.is_some() && (s.dts < self.tail - s.dur * 2 || s.dts - self.tail > GAP.max(s.dur * 2)) { self.place(std::mem::take(&mut group), video); (self.top, self.wait) = (None, video) }
            if self.top.is_none() && self.wait && !s.key { continue }
            self.wait = false;
            self.tail = s.dts + s.dur;
            // Süren grubun içindeki kareler silinmez: yeni kare yalnızca grubun bitişinden sonrasının yerine geçer
            let from = self.top.unwrap_or(s.pts);
            let to = s.pts + s.dur;
            if to > from { self.cut(from, to, video) }
            self.top = Some(self.top.map_or(to, |t| t.max(to)));
            group.push(s);
        }
        self.place(group, video);
        self.count();
    }
    fn place(&mut self, mut g: Vec<Sample>, _video: bool) {
        let Some(f) = g.first() else { return };
        let low = g.iter().map(|s| s.pts).min().unwrap_or(f.pts);
        let i = self.l.partition_point(|s| s.dts < f.dts).max(self.l.iter().rposition(|s| s.pts < low && s.dts < f.dts + 1_000_000).map_or(0, |i| i + 1));
        // Sıra her zaman çözülme zamanına göre artar
        let mut last = i.checked_sub(1).map_or(i64::MIN, |j| self.l[j].dts);
        for s in &mut g { s.dts = s.dts.max(last.saturating_add(1)); last = s.dts }
        for s in &mut self.l[i..] { if s.dts > last { break } s.dts = last + 1; last = s.dts }
        self.l.splice(i..i, g);
    }
}

/// Paketlerine burada bölünen düz ses dosyası
enum Plain { Mp3(Mp3), Wav(Wav) }

/// `hold`: baştan sona gelen dosyanın henüz kullanılmayan baytları (`base` yerinden başlar), `table`: verisi beklenen örnekler
#[derive(Default)]
struct Buf { id: u32, feed: Feed, /** MP3 ya da WAV dosyasıysa `feed` yerine bu okur */ plain: Option<Plain>, size: usize, rows: [Row; 2], hold: Vec<u8>, base: usize, table: VecDeque<Sample> }
/// Baştan sona indirilen dosyanın en büyük boyu
const WHOLE: usize = 160 << 20;
impl Buf {
    /// Dosyanın gelen bölümündeki örnekler
    fn whole(&mut self, d: &[u8]) -> Result<Vec<Sample>, String> {
        if self.hold.len() + d.len() > WHOLE { return Err("Dosya çok büyük".into()) }
        self.hold.extend_from_slice(d);
        let mut out = vec![];
        while let Some(Data::At(at, n)) = self.table.front().map(|s| s.data.clone()) {
            let Some(from) = (at as usize).checked_sub(self.base) else { self.table.pop_front(); continue };
            let Some(b) = self.hold.get(from..from + n as usize) else { break };
            let b: Arc<[u8]> = b.into();
            if let Some(s) = self.table.pop_front() { out.push(Sample { data: Data::Own(b), ..s }) }
        }
        // Başı belli olan dosyanın kullanılmış baytları bırakılır
        if self.feed.ready {
            let keep = match self.table.front().map(|s| &s.data) { Some(Data::At(at, _)) => (*at as usize).saturating_sub(self.base).min(self.hold.len()), _ => self.hold.len() };
            if keep > 1 << 20 || keep == self.hold.len() { self.hold.drain(..keep); self.base += keep }
        }
        Ok(out)
    }
}

struct State {
    bufs: Vec<Buf>,
    last_id: u32,
    quit: bool,
    play: bool,
    rate: f64,
    vol: f32,
    mute: bool,
    /// Sekme görünür: değilse yalnızca ses çözülür
    show: bool,
    seeking: bool,
    ended: bool,
    /// Veri bekliyor
    stuck: bool,
    /// Akışın sonu bildirildi
    end: bool,
    dur: Option<i64>,
    fail: Option<String>,
    /// Saat: `at` varsa işliyor
    base: i64,
    at: Option<Instant>,
    /// Sesin gerçekten başlaması bekleniyor
    arm: Option<Instant>,
    told: i64,
    /// Video ve ses için: başlangıç sayısı, başlangıç yeri, son çözülen örnek (sırası, bitişi)
    turns: [u32; 2],
    from: [i64; 2],
    last: [Option<(i64, i64)>; 2],
    /// Bu zamandan önce biten kareler gösterilmez
    skip: i64,
    eye: Option<Arc<Conf>>,
    drained: bool,
    frames: VecDeque<Arc<Yuv>>,
    /// Son çözülen karenin sırası; ara kare üretimi: açık mı, kaç kez yetişemedi, ne zaman yeniden denenir
    count: u64,
    /// Videonun kendi kare hızı
    pace: u32,
    smooth: bool,
    tired: u32,
    rest: Option<Instant>,
    /// Bilgisayar her kareye yetişemiyorsa bir ara kareye ayrılan süre (µs); 0: sınır yok
    fit: f64,
    /// Kuyruğa son giren karenin seyrek örneği ve zamanı: yinelenen kareler bununla bulunur
    mark: (Vec<u8>, i64),
    /// Kalite yükseltme: kaç kez yetişemedi, ne zaman yeniden denenir
    dull: u32,
    nap: Option<Instant>,
    /// Üretilip gösterilen kare
    made: u32,
    /// Son bir saniyede gösterilenler: (ne zaman, üretildi mi, kaç µs geç)
    log: VecDeque<(Instant, bool, i64)>,
    /// Kare başına süre (µs): kare üretme, kalite yükseltme
    toil: [f64; 2],
    spare: Vec<Yuv>,
    /// Başlangıçtan sonra henüz kare gösterilmedi
    blank: bool,
    cur: Option<Arc<Yuv>>,
    frame: Option<Arc<Frame>>,
    want: (u32, u32),
    size: (u32, u32),
    shown: u32,
    lost: u32,
    drift: Drift,
    /// Ses aygıtı açık; açılıyorsa ne zamandan beri
    loud: bool,
    wait: Option<Instant>,
}
/// Saat ile sesin farkı. Ses aygıtının bildirdiği an her seferinde birkaç ms oynar; olduğu gibi izlenirse kareler ekranın
/// bir önceki ya da bir sonraki yenilenmesine düşer ve video titrer. Farkın ortalaması alınır, yavaşça kapatılır
struct Drift(f64);
impl Drift {
    /// `d`: ölçülen fark (µs). Saatin ne kadar kaydırılacağını verir
    fn step(&mut self, d: i64) -> i64 {
        if d > 80_000 { self.0 = 0.0; return d }
        self.0 += (d as f64 - self.0) / 16.0;
        (self.0 / 40.0) as i64
    }
}
struct Shared { /** sayfadaki öğesi */ node: u32, wish: &'static Wish, m: Mutex<State>, cv: Condvar, ring: Arc<Mutex<Ring>>, tell: Tell }
impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> { self.m.lock().unwrap_or_else(|e| e.into_inner()) }
    fn ring(&self) -> MutexGuard<'_, Ring> { self.ring.lock().unwrap_or_else(|e| e.into_inner()) }
}

impl State {
    fn new() -> Self {
        State { bufs: vec![], last_id: 0, quit: false, play: false, rate: 1.0, vol: 1.0, mute: false, show: true, seeking: false, ended: false, stuck: true, end: false, dur: None, fail: None, base: 0, at: None, arm: None, told: 0, turns: [0; 2], from: [0; 2], last: [None; 2], skip: 0, eye: None, drained: false, frames: VecDeque::new(), count: 0, pace: 0, smooth: false, tired: 0, rest: None, fit: 0.0, mark: (vec![], 0), dull: 0, nap: None, made: 0, log: VecDeque::new(), toil: [0.0; 2], spare: vec![], blank: true, cur: None, frame: None, want: (0, 0), size: (0, 0), shown: 0, lost: 0, drift: Drift(0.0), loud: false, wait: None }
    }
    fn row(&self, k: usize) -> Option<&Row> { self.bufs.iter().map(|b| &b.rows[k]).find(|r| r.on) }
    fn rows(&self) -> impl Iterator<Item = &Row> { (0..2).filter_map(|k| self.row(k)) }
    /// Görüntüsü olmayan ses dosyası mı? Sayfada onlarcası olabilir (sunular)
    fn only_sound(&self) -> bool { self.row(1).is_some() && self.row(0).is_none() }
    /// Bütün parçaların bitişi
    fn finish(&self) -> i64 { self.rows().map(Row::stop).max().unwrap_or(0) }
    fn now(&mut self, sh: &Shared) -> i64 {
        let Some(at) = self.at else { return self.base };
        let t = Instant::now();
        let mark = sh.ring().mark.take();
        if let Some(a) = self.arm {
            // Görüntü, sesin duyulacağı anda başlar; ses gecikirse beklenmez
            match mark {
                Some((m, pts)) => { self.drift = Drift(0.0); (self.base, self.at, self.arm) = (pts as i64, Some(m), None) }
                None if t - a < Duration::from_millis(1200) => return self.told,
                None => (self.at, self.arm) = (Some(t), None),
            }
            self.told = self.told.max(self.base);
            return self.told;
        }
        let mut n = self.base + ((t - at).as_secs_f64() * 1e6 * self.rate) as i64;
        if let Some((m, pts)) = mark {
            let gone = if t > m { (t - m).as_secs_f64() } else { -(m - t).as_secs_f64() };
            let d = (pts + gone * 1e6 * self.rate) as i64 - n;
            if d < -80_000 {
                // Ses geride kaldı: saat geri gidemez, sesin kaçan bölümü atlanır
                let mut r = sh.ring();
                let k = (-d as f64 / r.step.max(1.0)) as usize;
                if k < r.q.len() { r.q.drain(..k); r.pts += k as f64 * r.step; r.cut = true } else { drop(r); self.start(1, n, sh) }
            } else {
                n += self.drift.step(d);
            }
            (self.base, self.at) = (n, Some(t));
        }
        self.told = self.told.max(n);
        self.told
    }
    fn halt(&mut self, sh: &Shared) { self.base = self.now(sh); (self.at, self.arm) = (None, None); sh.ring().run = false }
    /// Çözmeyi verilen yerden yeniden başlatır (0: video, 1: ses)
    fn start(&mut self, k: usize, t: i64, sh: &Shared) {
        self.turns[k] = self.turns[k].wrapping_add(1);
        (self.from[k], self.last[k]) = (t, None);
        if k == 0 { (self.skip, self.drained) = (t, false); while let Some(f) = self.frames.pop_front() { self.keep(f) } } else { let mut r = sh.ring(); r.q.clear(); (r.mark, r.cut) = (None, true) }
    }
    fn keep(&mut self, y: Arc<Yuv>) { if self.spare.len() < 6 { if let Some(y) = Arc::into_inner(y) { self.spare.push(y) } } }
    /// Bu kare yapay zekâyla büyütülecek mi: ekrandaki yeri kendi boyundan belirgin büyükse
    fn fine(&self, sh: &Shared, y: &Yuv) -> bool {
        sh.wish.net.load(Relaxed) && self.show && self.dull < 3 && self.nap.is_none() && y.w.min(y.h) >= 64 && y.w <= 2560 && self.want.0 as usize * 20 >= y.w * 23
    }
    /// Kalite yükseltmeye yetişilemedi: bir süre videonun kendisi gösterilir. `true`: artık denenmeyecek, kullanıcıya söylenir
    fn dim(&mut self) -> bool { self.dull += 1; self.nap = Some(Instant::now() + Duration::from_secs(20)); self.dull == 3 }
    /// Bekleyen gerçek kareler
    fn real(&self) -> usize { self.frames.iter().filter(|f| f.id > 0).count() }
    /// Buradan sonra kesintisiz ne kadar veri var; `true`: sonuna kadar
    fn ahead(&self, now: i64) -> (i64, bool) {
        let (mut least, mut any) = (i64::MAX, false);
        for r in self.rows() {
            any = true;
            match r.span(now) {
                Some(s) if !(self.end && s.1 >= r.stop()) => least = least.min(s.1 - now),
                None if !(self.end && now >= r.stop() - GAP) => return (0, false),
                _ => {}
            }
        }
        if !any { (0, false) } else if least == i64::MAX { (self.finish() - now, true) } else { (least, false) }
    }
    /// Sıradaki örnek; `true`: çözücü baştan başlamalı
    fn next(&self, k: usize) -> Option<(Sample, bool)> {
        let row = self.row(k)?;
        let Some((dts, tail)) = self.last[k] else {
            let t = self.from[k];
            let s = row.span(t).or_else(|| self.end.then(|| row.spans.last().copied().filter(|s| t >= s.1 && t < s.1 + GAP)).flatten())?;
            // Videoda önceki anahtar kare; seste bir önceki paket, çözücü ısınsın
            let i = if k == 0 { row.l.iter().rposition(|x| x.key && x.pts <= t.max(s.0) && x.pts >= s.0)? } else { let i = row.l.iter().position(|x| x.pts + x.dur > t && x.pts >= s.0)?; if i > 0 && row.l[i - 1].pts >= s.0 { i - 1 } else { i } };
            return Some((row.l[i].clone(), true));
        };
        let i = row.l.partition_point(|s| s.dts <= dts);
        let s = row.l.get(i).filter(|s| s.dts - tail <= GAP)?;
        if k == 0 && !s.key && !self.eye.as_ref().is_some_and(|c| alike(c, &s.conf)) {
            // Kalite değişti ama yeni parçanın başı kaçırıldı: önceki anahtar kareden yetişilir
            let j = (0..i).rev().find(|j| row.l[*j].key)?;
            return Some((row.l[j].clone(), true));
        }
        Some((s.clone(), false))
    }
}

/// Uzunluk önekli NAL birimlerini Annex B'ye çevirir; `true`: başka kare buna dayanmıyor
fn annexb(d: &[u8], n: usize, out: &mut Vec<u8>) -> bool {
    let (mut i, mut idle) = (0, true);
    while i + n < d.len() {
        let l = d[i..i + n].iter().fold(0usize, |a, b| a << 8 | *b as usize);
        i += n;
        let u = &d[i..(i + l).min(d.len())];
        i += u.len().max(l);
        let Some(h) = u.first() else { continue };
        if matches!(h & 31, 1 | 5) && h & 0x60 != 0 { idle = false }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(u);
    }
    idle
}

struct Eye { conf: Arc<Conf>, d: Decoder, due: Vec<(i64, i64)>, bad: u32 }
struct Ear { conf: Arc<Conf>, /** WAV'da çözülecek bir şey yoktur */ d: Option<Box<dyn AudioDecoder>>, rate: Rate, speed: Speed, next: Option<i64>, pcm: Vec<f32> }
enum Do { Video(Sample, bool), Audio(Sample, bool), Drain, Open, Opened(Option<Out>), Close }

/// Çözen iş parçacığı
fn work(sh: &Shared) {
    let (mut eye, mut ear, mut out): (Option<Eye>, Option<Ear>, Option<Out>) = (None, None, None);
    let (mut tried, mut used, mut coming) = (None::<Instant>, Instant::now(), None::<Receiver<Option<Out>>>);
    loop {
        let (job, turns, rate) = {
            let mut s = sh.lock();
            let j = loop {
                if s.quit { return }
                let lost = out.as_ref().is_some_and(|o| o.bad.load(Relaxed) || sh.ring().beat.is_some_and(|b| b.elapsed() > Duration::from_secs(3)));
                if s.play && !s.ended { used = Instant::now() }
                if lost || out.is_some() && used.elapsed() > Duration::from_secs(60) { break Do::Close }
                if let Some(r) = &coming { match r.try_recv() { Ok(o) => break Do::Opened(o), Err(TryRecvError::Disconnected) => break Do::Opened(None), Err(TryRecvError::Empty) => {} } }
                // Videonun ses aygıtı, ses verisi gelince açılır; oynat düğmesine basılana kadar hazır olur
                if out.is_none() && coming.is_none() && s.row(1).is_some() && (s.play || !s.only_sound()) && tried.is_none_or(|t| s.play && t.elapsed() > Duration::from_secs(5)) { break Do::Open }
                if s.fail.is_none() {
                    if let Some(o) = &out { if (sh.ring().q.len() as f64) < o.rate as f64 * AHEAD { if let Some((x, r)) = s.next(1) { break Do::Audio(x, r) } } }
                    if s.show && s.real() < QUEUE {
                        match s.next(0) {
                            Some((x, r)) => break Do::Video(x, r),
                            None if s.end && !s.drained && s.last[0].is_some() => break Do::Drain,
                            None => {}
                        }
                    }
                }
                let t = if s.at.is_some() || coming.is_some() { 25 } else { 1000 };
                s = sh.cv.wait_timeout(s, Duration::from_millis(t)).unwrap_or_else(|e| e.into_inner()).0;
            };
            (j, s.turns, s.rate)
        };
        match job {
            Do::Open => {
                tried = Some(Instant::now());
                coming = Some(Out::start(sh.node, sh.ring.clone()));
                sh.lock().wait = Some(Instant::now());
            }
            Do::Opened(o) => {
                (out, coming) = (o, None);
                let mut s = sh.lock();
                (s.loud, s.wait) = (out.is_some(), None);
                ear = None;
                if s.loud { let t = s.now(sh); s.start(1, t, sh); let mut r = sh.ring(); r.run = s.at.is_some(); r.vol = if s.mute { 0.0 } else { s.vol * s.vol }; r.now = r.vol }
                drop(s);
                sh.cv.notify_all();
            }
            // Kaybolan aygıtın yerine yarım saniye sonra yenisi aranır; boşta kapanan, oynat düğmesine basılınca açılır
            Do::Close => { (out, tried) = (None, Instant::now().checked_sub(Duration::from_millis(4500))); let mut s = sh.lock(); s.loud = false; s.start(1, 0, sh) }
            Do::Audio(x, reset) => {
                let (asc, hz) = match &*x.conf { Conf::Audio { asc, rate, .. } => (Some(asc), rate), Conf::Mp3 { rate, .. } | Conf::Pcm { rate } => (None, rate), _ => continue };
                let to = out.as_ref().map_or(48000, |o| o.rate);
                if reset || !ear.as_ref().is_some_and(|e| alike(&e.conf, &x.conf)) {
                    let (mut p, o) = (AudioCodecParameters { codec: CODEC_ID_AAC, ..Default::default() }, AudioDecoderOptions::default());
                    let d: Result<Option<Box<dyn AudioDecoder>>, _> = match asc {
                        Some(a) => { p.extra_data = Some(a.clone().into()); AacDecoder::try_new(&p, &o).map(|d| Some(Box::new(d) as _)) }
                        None if matches!(&*x.conf, Conf::Pcm { .. }) => Ok(None),
                        None => { p.codec = CODEC_ID_MP3; MpaDecoder::try_new(&p, &o).map(|d| Some(Box::new(d) as _)) }
                    };
                    match d {
                        Ok(d) => ear = Some(Ear { conf: x.conf.clone(), d, rate: Rate::new(*hz, to), speed: Speed { k: rate, buf: vec![], pos: 0.0, next: None }, next: None, pcm: vec![] }),
                        Err(e) => { let mut s = sh.lock(); s.fail = Some(format!("ses: {e}")); drop(s); (sh.tell)(Note::State); continue }
                    }
                }
                let Some(e) = ear.as_mut() else { continue };
                let Data::Own(d) = &x.data else { continue };
                // Bozuk paket sessizlik olur
                let hz = *hz as i64;
                let mut pcm: Vec<[f32; 2]> = match e.d.as_mut().map(|c| c.decode_ref(&PacketRef::new(0, Timestamp::new(0), Len::new(0), d))) {
                    None => d.chunks_exact(4).map(|b| [i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])].map(|v| v as f32 / 32768.0)).collect(),
                    Some(Ok(b)) => { let ch = b.num_planes().max(1); b.copy_to_vec_interleaved(&mut e.pcm); e.pcm.chunks_exact(ch).map(|c| [c[0], c[if ch > 1 { 1 } else { 0 }]]).collect() }
                    Some(Err(_)) => vec![[0.0; 2]; (x.dur * hz / 1_000_000).clamp(0, 8192) as usize],
                };
                let mut s = sh.lock();
                if s.turns != turns { continue }
                s.last[1] = Some((x.dts, x.dts + x.dur));
                let mut at = x.pts;
                let from = e.next.unwrap_or(s.from[1]);
                if from - at > 3000 { let n = (((from - at) * hz / 1_000_000) as usize).min(pcm.len()); pcm.drain(..n); at += n as i64 * 1_000_000 / hz }
                if pcm.is_empty() { continue }
                if e.next.is_some() && at - from > 3000 { let n = ((at - from).min(500_000) * hz / 1_000_000) as usize; pcm.splice(0..0, vec![[0.0; 2]; n]); at = from }
                let first = e.next.is_none();
                e.next = Some(at + pcm.len() as i64 * 1_000_000 / hz);
                drop(s);
                let pcm = e.rate.go(e.speed.go(pcm));
                let s = sh.lock();
                if s.turns != turns { continue }
                let mut r = sh.ring();
                if first { r.pts = at as f64 }
                r.step = 1e6 / to as f64 * rate;
                r.q.extend(pcm);
                drop(r);
                drop(s);
                sh.cv.notify_all();
            }
            Do::Video(x, reset) => {
                let Conf::Video { head, nal, hd, .. } = &*x.conf else { continue };
                let mut got = vec![];
                let fresh = !eye.as_ref().is_some_and(|e| alike(&e.conf, &x.conf));
                if reset || fresh {
                    // Kalite değişirken eski çözücüde bekleyen kareler de gösterilir
                    if let Some(mut e) = eye.take().filter(|_| !reset) { rest(&mut e, sh, &mut got) }
                    match Decoder::with_api_config(OpenH264API::from_source(), DecoderConfig::new().flush_after_decode(Flush::NoFlush)) {
                        Ok(d) => eye = Some(Eye { conf: x.conf.clone(), d, due: vec![], bad: 0 }),
                        Err(e) => { sh.lock().fail = Some(format!("görüntü: {e}")); (sh.tell)(Note::State); continue }
                    }
                }
                let Some(e) = eye.as_mut() else { continue };
                let mut b = if x.key { head.clone() } else { vec![] };
                let Data::Own(d) = &x.data else { continue };
                let idle = annexb(d, *nal, &mut b);
                // Geride kalındıysa ya da kare zaten gösterilmeyecekse başka karelerin dayanmadığı kareler çözülmez
                let drop_it = { let mut s = sh.lock(); let now = s.now(sh); let late = s.at.is_some() && !s.blank && now - x.pts > 150_000; if idle && late { s.lost += 1; s.shown += 1 } idle && (late || x.pts + x.dur <= s.skip) };
                if !drop_it {
                    let i = e.due.partition_point(|d| d.0 < x.pts);
                    e.due.insert(i, (x.pts, x.dur));
                    let spare = sh.lock().spare.pop();
                    match e.d.decode(&b) {
                        Ok(Some(y)) => { let t = if e.due.is_empty() { (x.pts, x.dur) } else { e.due.remove(0) }; got.push(copy(&y, spare.unwrap_or_default(), *hd, t)); e.bad = 0 }
                        Ok(None) => {}
                        Err(_) => { e.due.retain(|d| d.0 != x.pts); e.bad += 1 }
                    }
                }
                let bad = e.bad;
                let mut s = sh.lock();
                if s.turns[0] != turns[0] { continue }
                s.last[0] = Some((x.dts, x.dts + x.dur));
                s.eye = Some(x.conf.clone());
                // Ardı ardına çözülemeyen kareler: bir sonraki anahtar kareye atlanır, o da olmazsa hata verilir
                if bad > 200 { s.fail = Some("görüntü çözülemedi".into()); drop(s); (sh.tell)(Note::State); continue }
                queue(&mut s, got, sh.wish.fps.load(Relaxed) > 0);
                // Çok geride kalındı: araya giren anahtar kareye atla
                if s.at.is_some() && !s.blank {
                    let now = s.now(sh);
                    if now - x.pts > 1_200_000 {
                        let jump = s.row(0).and_then(|r| r.l.iter().rev().find(|k| k.key && k.pts <= now && k.pts > x.pts + 500_000)).map(|k| k.pts);
                        if let Some(p) = jump { let n = s.frames.len() as u32; s.lost += n; s.start(0, p, sh) }
                    }
                }
                drop(s);
                sh.cv.notify_all();
            }
            Do::Drain => {
                let mut got = vec![];
                if let Some(mut e) = eye.take() { rest(&mut e, sh, &mut got) }
                let mut s = sh.lock();
                if s.turns[0] != turns[0] { continue }
                s.drained = true;
                queue(&mut s, got, sh.wish.fps.load(Relaxed) > 0);
                drop(s);
                sh.cv.notify_all();
            }
        }
    }
}
/// Karenin seyrek örneği: dört pikselde bir, yalnızca ışıklılık
fn sparse(y: &Yuv, o: &mut Vec<u8>) { o.clear(); for r in y.y.chunks(y.sy.max(1)).take(y.h).step_by(4) { o.extend(r.iter().take(y.w).step_by(4)) } }
/// İki örnek aynı kareden mi: hiçbir yerinde sıkıştırma farkından büyük bir değişiklik yok. `w`: örneğin eni
fn same(a: &[u8], b: &[u8], w: usize) -> bool {
    a.len() == b.len() && !a.is_empty() && a.chunks(w * 8).zip(b.chunks(w * 8)).all(|(a, b)| {
        let mut sum = vec![(0u32, 0u32); w.div_ceil(8)];
        for (a, b) in a.chunks(w).zip(b.chunks(w)) { for ((a, b), s) in a.chunks(8).zip(b.chunks(8)).zip(&mut sum) { s.0 += a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>(); s.1 += a.len() as u32 } }
        sum.iter().all(|s| s.0 < s.1 * 3)
    })
}
/// `smooth`: ara kare isteniyor. 8 ya da 15 FPS'lik görüntü çoğu zaman 30 ya da 60 FPS'lik dosyada, aynı kare
/// yinelenerek durur. Yinelenenler atılmazsa video zaten akıcı sanılır ve araya kare üretilmez
fn queue(s: &mut State, l: Vec<Yuv>, smooth: bool) {
    let mut thin = vec![];
    for mut y in l {
        if smooth {
            sparse(&y, &mut thin);
            let gap = y.pts - s.mark.1;
            // Duran görüntüde de arada bir kare kalır, yoksa kuyruk hiç dolmaz
            if !s.blank && gap > 0 && ((gap + y.dur) as f64) < 1e6 / SLOW && same(&thin, &s.mark.0, y.w.div_ceil(4)) { s.skip = s.skip.max(y.pts + 1); s.keep(Arc::new(y)); continue }
        }
        if y.pts + y.dur <= s.skip && !(s.end && y.pts + y.dur >= s.finish() - 1000) { s.keep(Arc::new(y)); continue }
        s.count += 1;
        (y.id, y.seen, y.skip) = (s.count, false, false);
        s.size = (y.w as u32, y.h as u32);
        if y.dur > 0 { s.pace = (1e6 / y.dur as f64).round() as u32 }
        s.skip = y.pts + 1;
        if smooth { std::mem::swap(&mut s.mark.0, &mut thin); s.mark.1 = y.pts } else { s.mark.0.clear() }
        s.frames.push_back(Arc::new(y));
    }
}
/// Çözücüde sırasını bekleyen son kareler
fn rest(e: &mut Eye, sh: &Shared, got: &mut Vec<Yuv>) {
    let hd = matches!(&*e.conf, Conf::Video { hd: true, .. });
    if let Ok(l) = e.d.flush_remaining() { for y in l { if e.due.is_empty() { break } let t = e.due.remove(0); let spare = sh.lock().spare.pop(); got.push(copy(&y, spare.unwrap_or_default(), hd, t)) } }
}
fn copy(y: &impl YUVSource, mut o: Yuv, hd: bool, t: (i64, i64)) -> Yuv {
    let ((w, h), s) = (y.dimensions(), y.strides());
    for (d, s) in [(&mut o.y, y.y()), (&mut o.u, y.u()), (&mut o.v, y.v())] { d.clear(); d.extend_from_slice(s) }
    Yuv { w, h, sy: s.0, suv: s.1, hd, pts: t.0, dur: t.1, ..o }
}

/// Kareyi ekrandaki boyuna getirir, istenirse önce yapay zekâyla iki katına çıkarır; süresini tutar
#[derive(Default)]
struct Lens { net: Option<ara::Net>, big: Vec<u8>, /** kare başına süre (µs, yürüyen ortalama) */ cost: f64, n: u32, /** kaç kez geç kalındı, eskidikçe unutulur */ late: f64 }
impl Lens {
    /// `share`: işlemci kare üretmeyle paylaşılıyor
    fn paint(&mut self, y: &Yuv, want: (u32, u32), fine: bool, share: bool) -> Frame {
        if !fine { return y.paint(want.0, want.1, None) }
        let t = Instant::now();
        let net = self.net.get_or_insert_with(ara::Net::new);
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        net.threads = if share { cores / 2 } else { cores.saturating_sub(1) }.clamp(1, 4);
        net.make(&y.y, y.w, y.h, y.sy, &mut self.big);
        let f = y.paint(want.0, want.1, Some((&self.big, net.threads)));
        self.n += 1;
        self.cost += (t.elapsed().as_secs_f64() * 1e6 - self.cost) / self.n.min(12) as f64;
        f
    }
    fn clear(&mut self) { (self.cost, self.n, self.late) = (0.0, 0, 0.0) }
    /// Yetişilemiyor mu? `room`: bir sonraki kareye kadar olan süre, `late`: bu kare geç kaldı
    fn behind(&mut self, room: f64, late: bool) -> bool {
        self.late = self.late * 0.95 + late as u8 as f64;
        self.n >= 6 && self.cost > room * 0.92 || self.late > 4.0
    }
}
/// Kareleri zamanında gösteren iş parçacığı
fn show(sh: &Shared) {
    let mut next: Option<(u32, Arc<Yuv>, Option<Arc<Frame>>)> = None;
    let mut tick = Instant::now();
    let mut lens = Lens::default();
    let mut s = sh.lock();
    loop {
        if s.quit { return }
        if next.as_ref().is_some_and(|n| n.0 != s.turns[0]) { if let Some(n) = next.take() { s.keep(n.1) } }
        if !sh.wish.net.load(Relaxed) { (s.dull, s.nap) = (0, None); if lens.net.is_some() { lens = Lens::default() } }
        if s.nap.is_some_and(|t| t <= Instant::now()) { s.nap = None }
        let now = s.now(sh);
        // Yerine ara kare gösterilecek kareler atlanır
        while next.is_none() && s.frames.len() > 1 && s.frames[0].skip { if let Some(f) = s.frames.pop_front() { s.shown += 1; s.keep(f) } }
        // Ardındaki aralığa ara kare üretilecekse, zamanı gelene kadar beklenir
        let early = s.smooth && s.at.is_some() && !s.blank && s.frames.front().is_some_and(|f| f.id > 0 && !f.seen && f.pts > now + 12_000);
        if next.is_none() && !s.frames.is_empty() && !early {
            // Zamanı geçmiş kareler boyanmaz
            while !s.blank && s.at.is_some() && s.frames.get(1).is_some_and(|f| f.pts <= now) { if let Some(f) = s.frames.pop_front() { if f.id > 0 { s.lost += 1; s.shown += 1 } s.keep(f) } }
            let Some(y) = s.frames.pop_front() else { continue };
            sh.cv.notify_all();
            let (turn, want) = (s.turns[0], s.want);
            // Bir sonraki kareye kadar olan süre; ilk karede ve dururken acele yoktur
            let room = if s.at.is_some() && !s.blank { s.frames.front().map_or(y.dur, |n| n.pts - y.pts) as f64 / s.rate } else { 0.0 };
            let (fine, lost, share) = (s.fine(sh, &y), s.lost, s.smooth);
            let f = if s.show && want.0 > 0 {
                drop(s);
                let f = Arc::new(lens.paint(&y, want, fine, share));
                s = sh.lock();
                if fine && room > 0.0 && s.turns[0] == turn {
                    let now = s.now(sh);
                    if lens.behind(room, y.pts + 4000 < now || s.lost > lost) && s.nap.is_none() {
                        if crate::noisy() { eprintln!("kalite: yetişmedi, {:.1} ms / {:.1} ms", lens.cost / 1e3, room / 1e3) }
                        lens.clear();
                        if s.dim() { drop(s); (sh.tell)(Note::Tired(DIM)); s = sh.lock() }
                    }
                    s.toil[1] = lens.cost;
                }
                Some(f)
            } else { None };
            next = Some((turn, y, f));
            continue;
        }
        if let Some(n) = next.take_if(|n| s.blank || s.at.is_some() && n.1.pts <= now + 1500) {
            if n.1.id > 0 { s.shown += 1 } else { s.made += 1 }
            let (t, late) = (Instant::now(), if s.blank { 0 } else { (now - n.1.pts).max(0) });
            s.log.push_back((t, n.1.id == 0, late));
            while s.log.front().is_some_and(|l| t - l.0 > Duration::from_secs(1)) { s.log.pop_front(); }
            if let Some(o) = s.cur.replace(n.1) { s.keep(o) }
            s.frame = n.2;
            let far = FAR.get().zip(s.cur.clone().filter(|_| s.show)).map(|(f, y)| { let n = [s.pace, s.shown, s.lost, (y.id == 0) as u32, s.toil[0] as u32]; (f, y, n) });
            // İlk kareyle video oynamaya hazır olur: betik bunu bilmezse kendiliğinden başlayan video başlamaz
            let first = std::mem::take(&mut s.blank);
            drop(s);
            if let Some((f, y, n)) = far { f(sh.node, Cast::Frame(&y, n)) }
            (sh.tell)(Note::Frame);
            if first { (sh.tell)(Note::State) }
            s = sh.lock();
            continue;
        }
        // Dururken ayar ya da boy değişti: ekrandaki kare yeniden boyanır
        if s.at.is_none() && s.show {
            if let (Some(y), Some(f)) = (s.cur.clone(), s.frame.clone()) {
                let (fine, want) = (s.fine(sh, &y), s.want);
                if f.fine != fine && (f.w, f.h) == want {
                    drop(s);
                    let f = Arc::new(lens.paint(&y, want, fine, false));
                    s = sh.lock();
                    let same = s.cur.as_ref().is_some_and(|c| Arc::ptr_eq(c, &y));
                    if same { s.frame = Some(f); drop(s); (sh.tell)(Note::Frame); s = sh.lock() }
                    continue;
                }
            }
        }
        let mut news = s.steer(now, sh);
        if s.at.is_some() && tick.elapsed() > Duration::from_millis(250) { news = true }
        if news { tick = Instant::now(); drop(s); (sh.tell)(Note::State); s = sh.lock(); if s.quit { return } }
        let t = if s.at.is_none() { Duration::from_millis(if s.play && s.wait.is_some() { 50 } else { 500 }) } else {
            let now = s.now(sh);
            let (a, _) = s.ahead(now);
            let d = next.as_ref().map_or(if early { 4000 } else { 20_000 }, |n| n.1.pts - now).min(a).clamp(500, 100_000);
            Duration::from_micros((d as f64 / s.rate.max(0.1)) as u64)
        };
        s = sh.cv.wait_timeout(s, t).unwrap_or_else(|e| e.into_inner()).0;
    }
}
/// Bir aralıkta gösterilecek anlar (0-1) ve aralığın başındaki karenin kalıp kalmayacağı.
/// `odd`: bir buçuk kata çıkarırken ikinci aralık
fn plan(dur: f64, goal: u32, odd: bool) -> (Vec<f32>, bool) {
    if dur <= 0.0 { return (vec![], true) }
    let fps = 1e6 / dur;
    // Film hızındaki video (24, 25) iki katına çıkınca hedefi biraz aşar
    let most = goal as f64 * if goal < 60 { 1.12 } else { 1.02 };
    match (most / fps) as u32 {
        _ if fps < SLOW => (vec![], true),
        0 | 1 if fps * 1.5 <= most => if odd { (vec![1.0 / 3.0], false) } else { (vec![2.0 / 3.0], true) },
        0 | 1 => (vec![], true),
        k => (even(k.min(MANY)), true),
    }
}
/// Aralığı `k` eşit parçaya bölen anlar
fn even(k: u32) -> Vec<f32> { (1..k).map(|i| i as f32 / k as f32).collect() }
/// Ara kareleri üreten iş parçacığı. Kareler gösterilmeden birkaç kare önce çözüldüğü için ses gecikmez.
/// Bilgisayar yetişemiyorsa kendini kapatır: videonun kendisi her zaman önce gelir
fn fill(sh: &Shared) {
    let (mut ara, mut closed): (Option<ara::Ara>, bool) = (None, false);
    // Kare başına süre (µs, yürüyen ortalama), ölçülen kare, bir önceki aralığın sonu, sırası
    let (mut cost, mut n, mut tail, mut odd) = (0f64, 0u32, 0u64, false);
    // Son aralıklarda kaç kez geç kalındı (eskidikçe unutulur), atlanan kare sayısı, aralıkların ortalama süresi
    let (mut late, mut lost, mut mean) = (0f64, 0u32, 0f64);
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let mut s = sh.lock();
    loop {
        if s.quit { return }
        let goal = sh.wish.fps.load(Relaxed);
        if goal == 0 && (s.tired, s.rest, s.fit) != (0, None, 0.0) { (s.tired, s.rest, s.fit) = (0, None, 0.0) }
        if s.rest.is_some_and(|t| t <= Instant::now()) { s.rest = None; (cost, n, late) = (0.0, 0, 0.0) }
        s.smooth = goal > 0 && s.play && s.show && s.rest.is_none() && s.tired < 3;
        let i = if s.smooth { (1..s.frames.len()).find(|i| s.frames[i - 1].id > 0 && !s.frames[i - 1].seen && s.frames[*i].id > 0) } else { None };
        let Some(i) = i else {
            if goal == 0 { ara = None }
            let t = Duration::from_millis(if s.smooth { 50 } else { 1000 });
            s = sh.cv.wait_timeout(s, t).unwrap_or_else(|e| e.into_inner()).0;
            continue;
        };
        let (a, b, turn) = (s.frames[i - 1].clone(), s.frames[i].clone(), s.turns[0]);
        let gap = b.pts - a.pts;
        odd = a.id == tail && odd;
        let (mut at, stay) = plan(gap as f64 / s.rate, goal, odd);
        // Aralıkların ortalama süresi; yavaş bilgisayarda aralığa sığdığı kadar kare üretilir
        let room = gap as f64 / s.rate;
        mean += (room - mean) / if mean == 0.0 { 1.0 } else { 12.0 };
        if s.fit > 0.0 { let k = (room * 0.8 / s.fit) as usize; if at.len() > k { at = even(k as u32 + 1) } }
        (tail, odd) = (b.id, !stay || at.len() == 1 && at[0] != 0.5);
        if !stay { odd = false }
        let mut got = vec![];
        if !at.is_empty() && (a.w, a.h) == (b.w, b.h) && (gap as f64) < 1e6 / SLOW {
            let mut l: Vec<Yuv> = at.iter().map(|_| s.spare.pop().unwrap_or_default()).collect();
            drop(s);
            // Kapalı model oynarken indiyse ona geçilir
            if ara.is_some() && closed != crate::model::get().is_some() { ara = None }
            let g = ara.get_or_insert_with(|| { closed = crate::model::get().is_some(); ara::Ara::with(crate::model::net()) });
            g.threads = cores.saturating_sub(1).clamp(1, 3);
            g.many = at.len() > 1;
            let t0 = Instant::now();
            for (t, mut o) in at.iter().zip(l.drain(..)) {
                let (p, q) = (a.pic(), b.pic());
                if !g.make(&p, &q, [a.id, b.id], *t, [&mut o.y, &mut o.u, &mut o.v]) { break }
                (o.w, o.h, o.sy, o.suv, o.hd) = (a.w, a.h, a.w, a.w.div_ceil(2), a.hd);
                (o.id, o.seen, o.skip, o.pts) = (0, true, false, a.pts + (gap as f64 * *t as f64) as i64);
                o.dur = b.pts - o.pts;
                got.push(o);
            }
            // Aralıklar eşit olmayabilir: süre kare başına tutulur
            let used = t0.elapsed().as_secs_f64() * 1e6 / at.len() as f64;
            if got.len() == at.len() { n += 1; cost += (used - cost) / n.min(12) as f64 }
            s = sh.lock();
            if s.turns[0] != turn { continue }
            s.toil[0] = cost;
            let need = cost * at.len() as f64;
            // Zamanı geçtikten sonra biten ya da videonun kendisini atlatan üretim işe yaramaz
            let now = s.now(sh);
            late = late * 0.95 + (s.lost > lost || got.last().is_some_and(|o| o.pts <= now)) as u8 as f64;
            lost = s.lost;
            // Yetişilemiyorsa ya da işlemcinin üçte birinden çoğu buna gidiyorsa önce hafif ağa geçilir, o da olmazsa üretim durur
            if !g.light && (n >= 6 && need > room * (cores as f64 / g.threads as f64 / 3.0).min(0.75) || late > 2.0) { (g.light, cost, n, late) = (true, 0.0, 0, 0.0) } else if n >= 6 && need > room || late > 5.0 {
                // Kalite yükseltme de açıksa önce o bırakılır: kare hızı görüntünün inceliğinden önemlidir
                if s.frame.as_ref().is_some_and(|f| f.fine) && s.nap.is_none() {
                    (cost, n, late) = (0.0, 0, 0.0);
                    if s.dim() { drop(s); (sh.tell)(Note::Tired(DIM)); s = sh.lock() }
                    continue;
                }
                // Yavaş videoda araya çok kare girer (15'ten 60'a üç, 8'den 60'a altı): bırakmadan önce yetişilebilecek kadarı üretilir
                let fit = cost.max(s.fit * 1.3);
                if mean * 0.8 >= fit {
                    (s.fit, cost, n, late) = (fit, 0.0, 0, 0.0);
                    continue;
                }
                s.fit = 0.0;
                s.tired += 1;
                s.rest = Some(Instant::now() + Duration::from_secs(20));
                (s.smooth, got) = (false, vec![]);
                if crate::noisy() { eprintln!("ara kare: yetişmedi, {:.1} ms / {:.1} ms", need / 1e3, room / 1e3) }
                if s.tired == 3 { drop(s); (sh.tell)(Note::Tired(TIRED)); s = sh.lock() }
            }
        }
        // Bu sırada `a` gösterilmiş olabilir
        let whole = !got.is_empty() && got.len() == at.len();
        let j = s.frames.iter().position(|f| f.id == a.id);
        if let Some(j) = j {
            drop(a);
            if let Some(f) = Arc::get_mut(&mut s.frames[j]) { (f.seen, f.skip) = (true, whole && !stay) }
        }
        let now = s.now(sh);
        if let Some(j) = j.map(|j| j + 1).or_else(|| s.frames.front().is_some_and(|f| f.id == b.id).then_some(0)) {
            for o in got.into_iter().rev() { if o.pts > now || j > 0 { s.frames.insert(j, Arc::new(o)) } }
        }
        sh.cv.notify_all();
    }
}
impl State {
    /// Saati başlatır, durdurur; durum değiştiyse `true`
    fn steer(&mut self, now: i64, sh: &Shared) -> bool {
        let mut news = false;
        let (ahead, whole) = self.ahead(now);
        let eye = self.row(0).is_none() || !self.show || !self.blank || whole && self.row(0).is_some_and(|r| now >= r.stop());
        if self.seeking && eye && (whole || ahead > 0) { self.seeking = false; news = true }
        if self.at.is_some() {
            if !self.play { self.halt(sh); news = true }
            else if ahead <= 0 {
                self.halt(sh);
                if whole { self.ended = true; self.base = self.finish(); self.told = self.base } else { self.stuck = true }
                news = true;
            }
        } else if self.play && !self.ended && !self.seeking {
            let ear = !self.loud && self.wait.is_none_or(|w| w.elapsed() > Duration::from_millis(900)) || self.row(1).is_none_or(|r| self.end && now >= r.stop() - GAP) || !sh.ring().q.is_empty();
            if whole && ahead <= 0 { self.ended = true; news = true }
            else if eye && ear && (whole || ahead >= START) {
                let mut r = sh.ring();
                (r.run, r.mark, self.at, self.stuck, news) = (true, None, Some(Instant::now()), false, true);
                self.arm = self.at.filter(|_| self.loud && !r.q.is_empty());
            }
            else if !self.stuck && !(whole || ahead >= START) { self.stuck = true; news = true }
        }
        news
    }
}

/// Betiğin gördüğü durum
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Look { pub ready: u8, pub time: f64, pub dur: f64, pub w: u32, pub h: u32, pub ended: bool, pub seeking: bool, pub stuck: bool, pub shown: u32, pub lost: u32, /** yapay zekânın ürettiği */ pub made: u32, pub video: bool, pub audio: bool, pub fail: Option<String> }

/// Bir `<video>` ya da `<audio>` öğesinin oynatıcısı
pub struct Film(Arc<Shared>);
/// Çizimin gördüğü yüzü: güncel kare
#[derive(Clone)]
pub struct Screen(Arc<Shared>);
impl PartialEq for Screen { fn eq(&self, o: &Self) -> bool { Arc::ptr_eq(&self.0, &o.0) } }
impl Screen {
    /// İstenen boyda güncel kare; hazır değilse şimdi boyanır, sonrakiler bu boyda hazırlanır
    pub fn shot(&self, w: u32, h: u32) -> Option<Arc<Frame>> {
        let mut s = self.0.lock();
        s.want = (w, h);
        if let Some(f) = s.frame.as_ref().filter(|f| (f.w, f.h) == (w, h)) { return Some(f.clone()) }
        let y = s.cur.clone()?;
        drop(s);
        let f = Arc::new(y.paint(w, h, None));
        let mut s = self.0.lock();
        if s.cur.as_ref().is_some_and(|c| Arc::ptr_eq(c, &y)) { s.frame = Some(f.clone()) }
        Some(f)
    }
}
/// Karenin borudan geçen hâli: eni, boyu, renkleri; ardından satır sonu boşlukları atılmış üç düzlem
impl Yuv {
    pub fn pack(&self, o: &mut Vec<u8>) {
        o.reserve(self.w * self.h * 3 / 2 + 16);
        for v in [self.w as u32, self.h as u32, self.hd as u32] { o.extend(v.to_le_bytes()) }
        let (cw, ch) = (self.w.div_ceil(2), self.h.div_ceil(2));
        for (d, s, w, h) in [(&self.y, self.sy, self.w, self.h), (&self.u, self.suv, cw, ch), (&self.v, self.suv, cw, ch)] { for r in d.chunks(s.max(1)).take(h) { o.extend_from_slice(&r[..w]) } }
    }
    /// Boyu tutmayan kare alınmaz
    pub fn unpack(b: &[u8]) -> Option<Yuv> {
        let n = |i: usize| Some(u32::from_le_bytes(b.get(i * 4..i * 4 + 4)?.try_into().ok()?) as usize);
        let (w, h, hd) = (n(0)?, n(1)?, n(2)? != 0);
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) { return None }
        let (cw, y, c) = (w.div_ceil(2), w * h, w.div_ceil(2) * h.div_ceil(2));
        let d = b.get(12..).filter(|d| d.len() == y + 2 * c)?;
        Some(Yuv { w, h, y: d[..y].into(), u: d[y..y + c].into(), v: d[y + c..].into(), sy: w, suv: cw, hd, ..Default::default() })
    }
}
/// Kutudaki oynatıcının penceredeki yüzü
pub struct Mirror { sh: Arc<Shared>, out: Option<Out>, coming: Option<Receiver<Option<Out>>>, tried: Option<Instant>, heard: Instant, rate: Rate, lens: Lens }
impl Mirror {
    pub fn new() -> Mirror {
        let sh = Arc::new(Shared { node: 0, wish: &WISH, m: Mutex::new(State::new()), cv: Condvar::new(), ring: Arc::default(), tell: Box::new(|_| {}) });
        { let mut r = sh.ring(); (r.vol, r.now) = (1.0, 1.0); }
        Mirror { sh, out: None, coming: None, tried: None, heard: Instant::now(), rate: Rate::new(HZ, HZ), lens: Lens::default() }
    }
    pub fn screen(&self) -> Screen { Screen(self.sh.clone()) }
    /// Gösterilen kare; kullanıcıya söylenecek söz döner
    pub fn frame(&mut self, y: Yuv, n: [u32; 5]) -> Option<&'static str> {
        // Uzun süredir ses gelmiyorsa aygıt bırakılır
        if self.heard.elapsed() > Duration::from_secs(20) { (self.out, self.coming) = (None, None) }
        let mut s = self.sh.lock();
        if !self.sh.wish.net.load(Relaxed) { (s.dull, s.nap) = (0, None); if self.lens.net.is_some() { self.lens = Lens::default() } }
        if s.nap.is_some_and(|t| t <= Instant::now()) { s.nap = None }
        let want = s.want;
        s.size = (y.w as u32, y.h as u32);
        let y = Arc::new(y);
        s.cur = Some(y.clone());
        (s.pace, s.shown, s.lost) = (n[0], n[1], n[2]);
        s.toil[0] = n[4] as f64;
        s.log.push_back((Instant::now(), n[3] > 0, 0));
        let (fine, room) = (s.fine(&self.sh, &y), 1e6 / s.log.len().max(8) as f64);
        while s.log.front().is_some_and(|l| l.0.elapsed() > Duration::from_secs(1)) { s.log.pop_front(); }
        drop(s);
        let f = (want.0 > 0).then(|| Arc::new(self.lens.paint(&y, want, fine, n[3] > 0)));
        let mut s = self.sh.lock();
        s.frame = f;
        if !fine || want.0 == 0 { return None }
        s.toil[1] = self.lens.cost;
        // Yetişemeyen bilgisayarda videonun kendisi gösterilir
        if !self.lens.behind(room, false) || s.nap.is_some() { return None }
        self.lens.clear();
        s.dim().then_some(DIM)
    }
    pub fn sound(&mut self, d: &[i16]) {
        self.heard = Instant::now();
        if self.out.as_ref().is_some_and(|o| o.bad.load(Relaxed)) { self.out = None }
        if let Some(r) = &self.coming { match r.try_recv() {
            Ok(o) => { if let Some(o) = &o { self.rate = Rate::new(HZ, o.rate); let mut r = self.sh.ring(); r.q.clear(); r.run = false } (self.out, self.coming) = (o, None) }
            Err(TryRecvError::Disconnected) => self.coming = None,
            Err(TryRecvError::Empty) => {}
        } }
        if self.out.is_none() && self.coming.is_none() && self.tried.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) { (self.tried, self.coming) = (Some(Instant::now()), Some(Out::start(0, self.sh.ring.clone()))) }
        let Some(o) = &self.out else { return };
        let l = self.rate.go(d.as_chunks::<2>().0.iter().map(|p| p.map(|v| v as f32 / 32768.0)).collect());
        let (ms, mut r) = ((o.rate / 1000) as usize, self.sh.ring());
        if r.q.is_empty() { r.run = false }
        r.q.extend(l);
        // Boru aksarsa ses kesilmesin diye önce biraz birikir; fazlası görüntünün gerisinde kalırdı
        if r.q.len() > 250 * ms { let n = r.q.len() - 50 * ms; r.q.drain(..n); r.cut = true }
        if r.q.len() >= 50 * ms { r.run = true }
    }
}
/// Videonun köşesindeki panonun satırları
pub fn board(l: &Meter) -> Vec<String> {
    let ms = |v: f64| format!("{} ms", format!("{:.1}", v / 1e3).replace('.', ","));
    let mut o = vec![
        format!("Ekranda: {} FPS (videonun kendisi {})", l.real + l.made, l.fps),
        format!("Atlanan kare: {} / {}", l.lost, l.all),
        format!("Gecikme: {}", ms(l.late)),
        format!("Hazır bekleyen: {} sn", format!("{:.1}", l.ahead).replace('.', ",")),
        format!("Boy: {}x{}, ekranda {}x{}", l.size.0, l.size.1, l.want.0, l.want.1),
    ];
    if l.lag > 0 { o.insert(3, format!("İnternet gecikmesi: {} ms", l.lag)) }
    if l.goal > 0 { o.push(if l.made > 0 { format!("YDKOS {} FPS: saniyede {} kare üretiyor, kare başına {}", l.goal, l.made, ms(l.toil[0])) } else { format!("YDKOS {} FPS: üretmiyor", l.goal) }) }
    if l.net { o.push(if l.fine { format!("Kalite yükseltme: açık, kare başına {}", ms(l.toil[1])) } else { if l.weary { "Kalite yükseltme: bilgisayar yetişemedi, durdu" } else { "Kalite yükseltme: gerek yok, video küçük duruyor" }.into() }) }
    o
}
/// Panodaki sayılar. Süreler mikrosaniye
pub struct Meter { /** son saniyede gösterilen asıl ve üretilen kare */ real: usize, made: usize, /** videonun kendi hızı */ fps: u32, lost: u32, all: u32, late: f64, /** son sunucu yanıtı (ms) */ lag: u32, ahead: f64, size: (u32, u32), want: (u32, u32), goal: u32, net: bool, fine: bool, /** kalite yükseltmeye yetişilemedi */ weary: bool, toil: [f64; 2] }
impl Screen {
    pub fn meter(&self) -> Meter {
        let mut s = self.0.lock();
        let (t, now) = (Instant::now(), s.now(&self.0));
        while s.log.front().is_some_and(|l| t - l.0 > Duration::from_secs(1)) { s.log.pop_front(); }
        let made = s.log.iter().filter(|l| l.1).count();
        let late = s.log.iter().map(|l| l.2).sum::<i64>() as f64 / s.log.len().max(1) as f64;
        let ahead = s.ahead(now).0.max(0) as f64 / 1e6;
        Meter { real: s.log.len() - made, made, fps: s.pace, lost: s.lost, all: s.shown, late, lag: crate::net::LAG.load(Relaxed), ahead, size: s.size, want: s.want, goal: self.0.wish.fps.load(Relaxed), net: self.0.wish.net.load(Relaxed), fine: s.frame.as_ref().is_some_and(|f| f.fine), weary: s.nap.is_some() || s.dull > 2, toil: s.toil }
    }
}
impl Drop for Film {
    fn drop(&mut self) { self.0.lock().quit = true; self.0.ring().run = false; self.0.cv.notify_all() }
}
fn us(t: f64) -> i64 { (t * 1e6).clamp(-9e15, 9e15).round() as i64 }
impl Film {
    pub fn new(node: u32, tell: impl Fn(Note) + Send + Sync + 'static) -> Film { Film::with(node, &WISH, tell) }
    fn with(node: u32, wish: &'static Wish, tell: impl Fn(Note) + Send + Sync + 'static) -> Film {
        let sh = Arc::new(Shared { node, wish, m: Mutex::new(State::new()), cv: Condvar::new(), ring: Arc::default(), tell: Box::new(tell) });
        for (name, f) in [("film", work as fn(&Shared)), ("perde", show), ("ara", fill)] {
            let sh = sh.clone();
            let _ = std::thread::Builder::new().name(name.into()).spawn(move || if catch_unwind(AssertUnwindSafe(|| f(&sh))).is_err() { sh.lock().fail = Some("oynatıcı durdu".into()); (sh.tell)(Note::State) });
        }
        Film(sh)
    }
    pub fn screen(&self) -> Screen { Screen(self.0.clone()) }
    /// Kaynağı bırakır, baştan başlar
    pub fn clear(&self) {
        let mut s = self.0.lock();
        s.halt(&self.0);
        let (turns, id, keep) = (s.turns, s.last_id, (s.play, s.rate, s.vol, s.mute, s.show, s.want, s.loud, s.wait));
        *s = State { turns, last_id: id, ..State::new() };
        (s.play, s.rate, s.vol, s.mute, s.show, s.want, s.loud, s.wait) = keep;
        s.start(0, 0, &self.0);
        s.start(1, 0, &self.0);
        drop(s);
        self.0.cv.notify_all();
    }
    pub fn buf(&self) -> u32 {
        let mut s = self.0.lock();
        s.last_id += 1;
        let id = s.last_id;
        s.bufs.push(Buf { id, ..Default::default() });
        id
    }
    /// Baştan sona gelen tek dosya
    pub fn file(&self) -> u32 { let id = self.buf(); if let Some(b) = self.0.lock().bufs.last_mut() { b.feed.whole = true } id }
    pub fn unbuf(&self, id: u32) { self.0.lock().bufs.retain(|b| b.id != id); self.0.cv.notify_all() }
    /// Parça ekler. `shift`: zaman kayması, `from..to`: kabul edilen aralık. "dolu": yer kalmadı
    pub fn append(&self, id: u32, d: &[u8], shift: f64, from: f64, to: f64) -> Result<(), String> {
        let mut s = self.0.lock();
        let now = s.now(&self.0).min(if s.seeking { s.from[0] } else { i64::MAX });
        s.end = false;
        let was = s.dur;
        let b = s.bufs.iter_mut().find(|b| b.id == id).ok_or("Tampon kaldırılmış")?;
        // Yer açmak için izlenmiş bölüm bırakılır
        for k in 0..2 {
            let r = &mut b.rows[k];
            if r.on && !b.feed.whole && r.bytes + d.len() > MOST[k] {
                let old = now - 3_000_000;
                let stop = if k == 0 { r.l.iter().filter(|s| s.key && s.pts <= old).map(|s| s.pts).max() } else { Some(old) };
                if let Some(t) = stop { r.l.retain(|s| s.pts >= t); r.count() }
                if r.bytes + d.len() > MOST[k] && !r.l.is_empty() { return Err("dolu".into()) }
            }
        }
        let (mut dur, mut size, shift, from, to) = (None, None, us(shift), us(from), us(to));
        if b.feed.whole && !b.feed.ready && b.hold.is_empty() && b.plain.is_none() {
            if Mp3::is(d) { b.plain = Some(Plain::Mp3(Mp3::new(b.size))) } else if Wav::is(d) { b.plain = Some(Plain::Wav(Wav::new(b.size))) }
        }
        let mut got = match &mut b.plain { Some(Plain::Mp3(m)) => m.push(d)?, Some(Plain::Wav(w)) => w.push(d)?, None => b.feed.push(d)? };
        if b.plain.is_some() { b.feed.ready |= got.iter().any(|g| matches!(g, Got::Head(..))) } else if b.feed.whole {
            let mut far = vec![];
            for g in &mut got { if let Got::Samples(l) = g { if matches!(l.first(), Some(Sample { data: Data::At(..), .. })) { far.append(l) } } }
            let at = |s: &Sample| if let Data::At(a, _) = s.data { a } else { 0 };
            if !far.is_empty() { far.sort_by_key(at); b.table = far.into() }
            let l = b.whole(d)?;
            got.push(Got::Samples(l));
        }
        for g in got {
            match g {
                Got::Head(l, secs) => {
                    for c in &l { let r = &mut b.rows[usize::from(!c.is_video())]; r.on = true; r.top = None; r.wait = c.is_video() }
                    if secs > 0.0 { dur = Some(us(secs)) }
                    if let Some(Conf::Video { w, h, .. }) = l.iter().map(|c| &**c).find(|c| c.is_video()) { size = Some((*w, *h)) }
                }
                Got::Samples(l) => for k in 0..2 {
                    let l: Vec<Sample> = l.iter().filter(|x| x.conf.is_video() == (k == 0)).map(|x| Sample { pts: x.pts + shift, dts: x.dts + shift, ..x.clone() }).filter(|x| x.pts >= from - x.dur && x.pts + x.dur <= to.saturating_add(x.dur)).collect();
                    if !l.is_empty() { b.rows[k].put(l, k == 0) }
                }
            }
        }
        if was.is_none() { s.dur = dur }
        if let Some(z) = size.filter(|_| s.size == (0, 0)) { s.size = z }
        // Tampon bilinen süreyi aşarsa süre uzar
        let f = s.finish();
        if s.dur.is_some_and(|d| f > d) { s.dur = Some(f) }
        if s.play && !s.loud && s.wait.is_none() && s.only_sound() { s.wait = Some(Instant::now()) }
        drop(s);
        self.0.cv.notify_all();
        Ok(())
    }
    pub fn remove(&self, id: u32, a: f64, b: f64) {
        let mut s = self.0.lock();
        if let Some(x) = s.bufs.iter_mut().find(|x| x.id == id) { for (k, r) in x.rows.iter_mut().enumerate() { r.cut(us(a), us(b), k == 0); r.count(); (r.top, r.wait) = (None, k == 0) } }
        drop(s);
        self.0.cv.notify_all();
    }
    pub fn abort(&self, id: u32) {
        if let Some(b) = self.0.lock().bufs.iter_mut().find(|b| b.id == id) { b.feed.reset(); for (k, r) in b.rows.iter_mut().enumerate() { (r.top, r.wait) = (None, k == 0) } }
    }
    /// Verisi olan aralıklar (saniye): bir tamponun ya da hepsinin ortağı
    pub fn ranges(&self, id: Option<u32>) -> Vec<f64> {
        let s = self.0.lock();
        let mut l: Option<Vec<(i64, i64)>> = None;
        let all = s.finish();
        for r in s.bufs.iter().filter(|b| id.is_none_or(|i| i == b.id)).flat_map(|b| b.rows.iter().filter(|r| r.on)) {
            let mut n = r.spans.clone();
            // Akış bittiyse kısa kalan parça da sona kadar uzanır
            if s.end { if let Some(x) = n.last_mut() { x.1 = x.1.max(all) } }
            l = Some(match l { None => n, Some(l) => l.iter().flat_map(|a| n.iter().map(|b| (a.0.max(b.0), a.1.min(b.1))).filter(|x| x.0 < x.1).collect::<Vec<_>>()).collect() });
        }
        l.unwrap_or_default().iter().flat_map(|x| [(x.0.max(0)) as f64 / 1e6, x.1 as f64 / 1e6]).collect()
    }
    pub fn seek(&self, t: f64) {
        let mut s = self.0.lock();
        let t = us(t).max(0).min(s.dur.unwrap_or(i64::MAX));
        s.halt(&self.0);
        (s.base, s.told, s.seeking, s.ended, s.blank, s.stuck) = (t, t, true, false, true, true);
        s.start(0, t, &self.0);
        s.start(1, t, &self.0);
        drop(s);
        self.0.cv.notify_all();
    }
    pub fn set(&self, k: &str, v: f64) {
        let mut s = self.0.lock();
        match k {
            "play" => {
                // Yalnız ses taşıyan dosyanın aygıtı oynatılınca açılır: başı kaçmasın diye beklenir
                if v != 0.0 && !s.play && !s.loud && s.only_sound() { s.wait = Some(Instant::now()) }
                s.play = v != 0.0;
                if !s.play { s.halt(&self.0) }
            }
            // İndirilen dosyanın boyu
            "size" => if let Some(b) = s.bufs.last_mut() { b.size = v.max(0.0) as usize },
            "rate" if v > 0.0 && v != s.rate => {
                let now = s.now(&self.0);
                s.base = now;
                if s.at.is_some() { s.at = Some(Instant::now()) }
                s.rate = v.clamp(0.1, 8.0);
                s.start(1, now, &self.0);
            }
            "vol" => s.vol = v.clamp(0.0, 1.0) as f32,
            "mute" => s.mute = v != 0.0,
            "show" => { let on = v != 0.0; if on != std::mem::replace(&mut s.show, on) && on && !s.seeking { let now = s.now(&self.0); s.start(0, now, &self.0); s.blank = true } }
            "dur" => s.dur = v.is_finite().then(|| us(v)),
            "end" => { s.end = v != 0.0; if s.end { let f = s.finish(); s.dur = Some(f) } }
            _ => {}
        }
        self.0.ring().vol = if s.mute { 0.0 } else { s.vol * s.vol };
        drop(s);
        self.0.cv.notify_all();
    }
    pub fn look(&self) -> Look {
        let mut s = self.0.lock();
        let now = s.now(&self.0);
        let (video, audio) = (s.row(0).is_some(), s.row(1).is_some());
        let head = !s.bufs.is_empty() && s.bufs.iter().all(|b| b.feed.ready);
        let (ahead, whole) = s.ahead(now);
        let ready = if !head { 0 } else if s.seeking || video && s.show && s.blank { 1 } else if ahead <= 0 && !whole { if s.shown > 0 || !video { 2 } else { 1 } } else if whole || ahead >= START { 4 } else { 3 };
        Look { ready, time: now as f64 / 1e6, dur: s.dur.map_or(if head { f64::INFINITY } else { f64::NAN }, |d| d as f64 / 1e6), w: s.size.0, h: s.size.1, ended: s.ended, seeking: s.seeking, stuck: s.stuck, shown: s.shown, lost: s.lost, made: s.made, video, audio, fail: s.fail.clone() }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};
    /// 160x120, saniyede 25 kare, 2 saniye: B kareli H.264 ve AAC; sol yarıda parlaklık kare sırasıyla artar
    pub const CLIP: &[u8] = include_bytes!("../assets/deneme/film.mp4");
    fn film() -> (Film, Receiver<bool>) { let (tx, rx) = channel(); let tx = Mutex::new(tx); (Film::new(0, move |n| { let _ = tx.lock().unwrap().send(matches!(n, Note::Frame)); }), rx) }
    fn until(f: &Film, ok: impl Fn(&Look) -> bool) -> Look {
        let t = Instant::now();
        loop { let l = f.look(); if ok(&l) { return l } assert!(t.elapsed() < Duration::from_secs(8), "beklenen olmadı: {l:?}"); std::thread::sleep(Duration::from_millis(4)) }
    }
    /// Sol yarının ortalama parlaklığından kare numarası
    fn number(f: &Film) -> i32 { let p = f.screen().shot(160, 120).expect("kare yok"); let v: u32 = (0..40).map(|i| p.px[60 * 160 + 10 + i] & 255).sum(); (v as f32 / 40.0 / 4.0).round() as i32 }
    /// Sesin bildirdiği an oynarken saat düzgün akar; gerçek fark yine kapanır
    #[test]
    fn clock_does_not_jitter() {
        let (mut d, mut off, mut z, mut worst) = (super::Drift(0.0), 30_000f64, 7u32, 0i64);
        for i in 0..1500 {
            z = z.wrapping_mul(1103515245).wrapping_add(12345);
            let noise = (z >> 16) as f64 % 16_000.0 - 8_000.0;
            let k = d.step((off + noise) as i64);
            off -= k as f64;
            if i > 600 { worst = worst.max(k.abs()); assert!(off.abs() < 3_000.0, "{i}: {off}") }
        }
        assert!(worst < 150, "{worst}");
        assert_eq!(d.step(200_000), 200_000);
    }
    #[test]
    fn plays_seeks_and_ends() {
        let (f, rx) = film();
        let id = f.buf();
        // Parça parça gelir
        for c in CLIP.chunks(5000) { f.append(id, c, 0.0, 0.0, f64::INFINITY).unwrap(); }
        let l = until(&f, |l| l.ready >= 3);
        assert_eq!((l.w, l.h, l.video, l.audio, l.time), (160, 120, true, true, 0.0));
        assert_eq!(number(&f), 0);
        let r = f.ranges(None);
        assert!(r.len() == 2 && r[0] < 0.05 && (r[1] - 2.0).abs() < 0.08, "{r:?}");
        f.set("end", 1.0);
        assert!((f.look().dur - 2.0).abs() < 0.08);
        // Atlama tam kareyi gösterir: anahtar kare olmayan yerler de
        for t in [1.22, 0.5, 0.02, 1.96, 0.98] {
            f.seek(t);
            until(&f, |l| !l.seeking);
            assert_eq!(number(&f), (t / 0.04 + 0.001) as i32, "{t}");
        }
        // Oynatma: saat gerçek hızında, kareler sırayla
        f.seek(0.0);
        until(&f, |l| !l.seeking);
        while rx.try_recv().is_ok() {}
        f.set("play", 1.0);
        until(&f, |l| l.time > 0.05);
        let (t, a) = (Instant::now(), f.look().time);
        let (mut seen, mut last) = (0, -1);
        while f.look().time < 1.5 { if rx.recv_timeout(Duration::from_secs(2)).unwrap() { let n = number(&f); assert!(n > last, "{n} {last}"); last = n; seen += 1 } }
        let k = (f.look().time - a) / t.elapsed().as_secs_f64();
        assert!((0.9..1.1).contains(&k) && seen > 25, "hız {k}, kare {seen}");
        let l = until(&f, |l| l.ended);
        assert!((l.time - l.dur).abs() < 0.01, "{l:?}");
        assert_eq!(number(&f), 49);
    }
    /// Akıcı video: hedefe göre gösterilecek anlar
    #[test]
    fn plans() {
        let n = |fps: f64, goal| plan(1e6 / fps, goal, false).0.len();
        assert_eq!([4.0, 5.0, 8.0, 15.0, 24.0, 25.0, 30.0, 50.0, 60.0].map(|f| n(f, 60)), [0, 7, 6, 3, 1, 1, 1, 0, 0]);
        assert_eq!([8.0, 15.0, 24.0, 25.0, 30.0, 50.0, 60.0].map(|f| n(f, 45)), [5, 2, 1, 1, 1, 0, 0]);
        assert_eq!([8.0, 10.0, 15.0, 20.0, 24.0, 30.0].map(|f| n(f, 30)), [3, 2, 1, 1, 0, 0]);
        // Bir buçuk kat: iki aralıkta üç eşit adım, ortadaki asıl kare gösterilmez
        assert_eq!((plan(33_333.0, 45, false), plan(33_333.0, 45, true)), ((vec![2.0 / 3.0], true), (vec![1.0 / 3.0], false)));
        assert_eq!(plan(33_333.0, 60, true), (vec![0.5], true));
    }
    /// Ara kareler sırasında gelir: asıl kareler eksilmez, görüntü geri gitmez, video aynı karede biter
    #[test]
    fn fills_between() {
        static GOAL: Wish = Wish::new(60, false);
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let f = Film::with(0, &GOAL, move |n| if matches!(n, Note::Frame) { let _ = tx.lock().unwrap().send(()); });
        f.append(f.buf(), CLIP, 0.0, 0.0, f64::INFINITY).unwrap();
        f.set("end", 1.0);
        until(&f, |l| l.ready >= 3);
        // Yarı hızda saniyede 12,5 kare düşer, araya üçer kare girer
        f.set("rate", 0.5);
        f.set("play", 1.0);
        let mut last = 0;
        while f.look().time < 1.5 { rx.recv_timeout(Duration::from_secs(3)).unwrap(); let n = number(&f); assert!(n >= last, "{n} {last}"); last = n }
        let l = f.look();
        assert!(l.shown > 36 && l.made > 60 && l.made <= 3 * l.shown, "{l:?}");
        // Kapatınca üretim durur
        GOAL.fps.store(0, Relaxed);
        std::thread::sleep(Duration::from_millis(300));
        let made = f.look().made;
        f.set("rate", 1.0);
        let l = until(&f, |l| l.ended);
        assert!(l.made == made, "{l:?}");
        assert_eq!(number(&f), 49);
    }
    /// Kalite yükseltme: video büyük gösterilince çalışır, küçükken ve ayar kapalıyken çalışmaz; dururken de uygulanır
    #[test]
    fn enlarges() {
        static WANT: Wish = Wish::new(0, true);
        let f = Film::with(0, &WANT, |_| {});
        f.append(f.buf(), CLIP, 0.0, 0.0, f64::INFINITY).unwrap();
        f.set("end", 1.0);
        until(&f, |l| l.ready >= 3);
        let wait = |w, h, fine: bool| { let t = Instant::now(); loop { let p = f.screen().shot(w, h).expect("kare yok"); if p.fine == fine { return p } assert!(t.elapsed() < Duration::from_secs(4), "{w} {fine}"); std::thread::sleep(Duration::from_millis(5)) } };
        let a = wait(320, 240, true);
        WANT.net.store(false, Relaxed);
        let b = wait(320, 240, false);
        // Aynı kare, yalnızca ayrıntısı değişik
        let d = a.px.iter().zip(&b.px).map(|(a, b)| (0..3).map(|k| ((a >> (8 * k) & 255) as i32 - (b >> (8 * k) & 255) as i32).unsigned_abs()).sum::<u32>()).sum::<u32>() as f32 / a.px.len() as f32 / 3.0;
        assert!(a.px != b.px && d < 3.0, "{d}");
        WANT.net.store(true, Relaxed);
        wait(170, 128, false);
        let _ = f.screen().shot(320, 240);
        f.set("play", 1.0);
        until(&f, |l| l.time > 1.0);
        let m = f.screen().meter();
        assert!(m.fine && m.real > 15 && m.made == 0 && m.fps == 25 && m.toil[1] > 0.0, "{:?}", board(&m));
        let l = until(&f, |l| l.ended);
        assert!(l.shown > 40, "{l:?}");
    }
    /// Gerçek bir videonun ne kadar akıcı oynadığını ölçer: KLIP=video.mp4 HEDEF=60 BOY=1280x720 KALITE=1
    #[test]
    #[ignore]
    fn measures() {
        static GOAL: Wish = Wish::new(0, false);
        let var = |k: &str| std::env::var(k).ok();
        GOAL.net.store(var("KALITE").is_some(), Relaxed);
        GOAL.fps.store(var("HEDEF").and_then(|v| v.parse().ok()).unwrap_or(0), Relaxed);
        let (w, h) = var("BOY").and_then(|v| v.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((1280, 720));
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let f = Film::with(0, &GOAL, move |n| { let _ = tx.lock().unwrap().send(match n { Note::Frame => Some(Instant::now()), Note::Tired(t) => { println!("{t}"); None } _ => None }); });
        f.append(f.file(), &std::fs::read(var("KLIP").expect("KLIP")).unwrap(), 0.0, 0.0, f64::INFINITY).unwrap();
        f.set("end", 1.0);
        until(&f, |l| l.ready >= 3);
        let _ = f.screen().shot(w, h);
        f.set("play", 1.0);
        let mut t: Vec<Instant> = vec![];
        while !f.look().ended { if let Ok(Some(x)) = rx.recv_timeout(Duration::from_secs(1)) { t.push(x); let _ = f.screen().shot(w, h); } }
        let mut d: Vec<f64> = t.windows(2).map(|w| (w[1] - w[0]).as_secs_f64() * 1e3).collect();
        let fps = 1e3 * d.len() as f64 / d.iter().sum::<f64>();
        d.sort_by(f64::total_cmp);
        let l = f.look();
        println!("{fps:.1} kare/sn; aralık ortanca {:.1} ms, yüzde 95 {:.1} ms, en uzun {:.1} ms; asıl {} (atlanan {}), üretilen {}", d[d.len() / 2], d[d.len() * 95 / 100], d[d.len() - 1], l.shown, l.lost, l.made);
    }
    /// Yinelenen kare küçük sıkıştırma farkıyla da tanınır, küçük bir yerdeki hareket ise yineleme sayılmaz
    #[test]
    fn knows_repeats() {
        let pic = |f: &dyn Fn(usize, usize) -> u8| { let (w, h) = (64, 48); let mut o = vec![]; sparse(&Yuv { w, h, sy: 70, y: (0..70 * h).map(|i| f(i % 70, i / 70)).collect(), ..Default::default() }, &mut o); assert_eq!(o.len(), 16 * 12); o };
        let a = pic(&|x, y| (x * 3 + y) as u8);
        assert!(same(&a, &pic(&|x, y| (x * 3 + y + x % 3) as u8), 16));
        assert!(!same(&a, &pic(&|x, y| if x > 40 && y > 36 { 255 } else { (x * 3 + y) as u8 }), 16));
        assert!(!same(&a, &[], 16));
    }
    /// Veri bitince bekler, gelince sürer; silinen yer yeniden istenir
    #[test]
    fn waits_for_data() {
        let (f, _rx) = film();
        let id = f.buf();
        let half = CLIP.len() / 2;
        f.append(id, &CLIP[..half], 0.0, 0.0, f64::INFINITY).unwrap();
        f.set("play", 1.0);
        f.set("rate", 4.0);
        let l = until(&f, |l| l.stuck && l.time > 0.3);
        assert!(l.ready == 2 && l.time < 1.9, "{l:?}");
        f.append(id, &CLIP[half..], 0.0, 0.0, f64::INFINITY).unwrap();
        f.set("end", 1.0);
        until(&f, |l| l.ended);
        f.remove(id, 0.0, 1.0);
        let r = f.ranges(Some(id));
        assert!(r[0] >= 0.99 && r.len() == 2, "{r:?}");
        f.seek(0.2);
        std::thread::sleep(Duration::from_millis(60));
        assert!(f.look().seeking && f.look().ready == 1);
        // Aynı veri 10 saniye kaydırılarak eklenebilir
        f.append(id, CLIP, 10.0, 0.0, f64::INFINITY).unwrap();
        f.seek(11.0);
        until(&f, |l| !l.seeking);
        assert_eq!(number(&f), 25);
    }
    /// Parçasız dosya: başı önde de olsa sonda da olsa oynar
    #[test]
    fn plain_files() {
        for (d, last) in [(&include_bytes!("../assets/deneme/duz.mp4")[..], 24), (&include_bytes!("../assets/deneme/sonda.mp4")[..], 24)] {
            let (f, _rx) = film();
            let id = f.file();
            for c in d.chunks(3000) { f.append(id, c, 0.0, 0.0, f64::INFINITY).unwrap(); }
            f.set("end", 1.0);
            let l = until(&f, |l| l.ready == 4);
            assert!((l.dur - 1.0).abs() < 0.08 && l.w == 160 && l.audio, "{l:?}");
            assert_eq!(number(&f), 0);
            f.seek(0.72);
            until(&f, |l| !l.seeking);
            assert_eq!(number(&f), 18);
            f.set("play", 1.0);
            until(&f, |l| l.ended);
            assert_eq!(number(&f), last);
            assert!(f.0.lock().bufs[0].hold.is_empty());
        }
    }
    /// Düz MP3: etiketi ve süre bilgisi olan da olmayan da, bayt bayt gelse de tam süresiyle çalar
    #[test]
    fn mp3_files() {
        for (d, exact) in [(&include_bytes!("../assets/deneme/ton.mp3")[..], true), (&include_bytes!("../assets/deneme/duz.mp3")[..], false)] {
            for step in [7, 3000] {
                let (f, _rx) = film();
                let id = f.file();
                f.set("size", d.len() as f64);
                for (i, c) in d.chunks(step).enumerate() {
                    f.append(id, c, 0.0, 0.0, f64::INFINITY).unwrap();
                    // Süre, dosyanın başı gelir gelmez bilinir
                    if i * step > 1000 && i * step < 2000 { let l = f.look(); assert!((l.dur - 1.5).abs() < 0.08, "{l:?}") }
                }
                f.set("end", 1.0);
                let l = until(&f, |l| l.ready == 4);
                assert!((l.dur - 1.5).abs() < if exact { 0.03 } else { 0.08 } && l.audio && !l.video && l.time == 0.0, "{l:?}");
                f.seek(1.0);
                until(&f, |l| !l.seeking);
                f.set("play", 1.0);
                let l = until(&f, |l| l.ended);
                assert!((l.time - l.dur).abs() < 0.01 && l.fail.is_none(), "{l:?}");
            }
        }
        // MP3 gibi başlayan başka bir dosya hata verir
        let (f, _rx) = film();
        let id = f.file();
        let junk: Vec<u8> = (0..300_000u32).map(|i| if i == 0 { 255 } else { (i.wrapping_mul(2654435761) >> 25) as u8 }).collect();
        assert!(junk.chunks(4096).any(|c| f.append(id, c, 0.0, 0.0, f64::INFINITY).is_err()));
    }
    /// Kutudan geçen kare bozulmaz; boyu tutmayan alınmaz
    #[test]
    fn frames_cross_the_pipe() {
        let y = Yuv { w: 3, h: 3, y: (0..12).collect(), u: vec![1, 2, 0, 3, 4, 0], v: vec![5, 6, 0, 7, 8, 0], sy: 4, suv: 3, hd: true, ..Default::default() };
        let mut o = vec![];
        y.pack(&mut o);
        let z = Yuv::unpack(&o).unwrap();
        assert_eq!((z.w, z.h, z.hd, &z.y[..], &z.u[..], &z.v[..]), (3, 3, true, &[0, 1, 2, 4, 5, 6, 8, 9, 10][..], &[1, 2, 3, 4][..], &[5, 6, 7, 8][..]));
        assert_eq!(z.paint(3, 3, None).px, y.paint(3, 3, None).px);
        assert!(Yuv::unpack(&o[..o.len() - 1]).is_none() && Yuv::unpack(&[255; 40]).is_none() && Yuv::unpack(&[]).is_none());
    }
    /// WAV dosyası da tam süresiyle çalar
    #[test]
    fn wav_files() {
        let mut d = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x00\x5d\0\0".to_vec();
        d.extend((0..11904i32).flat_map(|i| ((i * 400 % 16000 - 8000) as i16).to_le_bytes()));
        let (f, _rx) = film();
        let id = f.file();
        f.set("size", d.len() as f64);
        for c in d.chunks(777) { f.append(id, c, 0.0, 0.0, f64::INFINITY).unwrap() }
        f.set("end", 1.0);
        let l = until(&f, |l| l.ready == 4);
        assert!((l.dur - 1.488).abs() < 0.01 && l.audio && !l.video, "{l:?}");
        f.seek(1.0);
        until(&f, |l| !l.seeking);
        f.set("play", 1.0);
        let l = until(&f, |l| l.ended);
        assert!((l.time - l.dur).abs() < 0.01 && l.fail.is_none(), "{l:?}");
    }
    /// Çözülen MP3 doğru perdede ve yükseklikte
    #[test]
    fn mp3_sound() {
        let mut m = Mp3::new(0);
        let l: Vec<Sample> = m.push(include_bytes!("../assets/deneme/ton.mp3")).unwrap().into_iter().filter_map(|g| if let Got::Samples(l) = g { Some(l) } else { None }).flatten().collect();
        let mut d = MpaDecoder::try_new(&AudioCodecParameters { codec: CODEC_ID_MP3, ..Default::default() }, &AudioDecoderOptions::default()).unwrap();
        let (mut all, mut v) = (vec![], vec![]);
        for x in &l {
            let Data::Own(b) = &x.data else { panic!() };
            let b = d.decode_ref(&PacketRef::new(0, Timestamp::new(0), Len::new(0), b)).unwrap();
            let n = b.num_planes();
            b.copy_to_vec_interleaved::<f32>(&mut v);
            all.extend(v.chunks(n).map(|c| c[0]));
        }
        let mid = &all[11025..55125];
        let hz = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((438..=442).contains(&hz), "{hz}");
        // Baştaki sessizlik eksi zamandadır: ses sıfırda başlar
        let start = all.iter().position(|v| v.abs() > 0.02).unwrap() as i64 * 1_000_000 / 44100 + l[0].pts;
        assert!(start.abs() < 3000, "{start}");
    }
    #[test]
    fn keeps_pitch_and_level() {
        let tone = |hz: f32, rate: u32, n: usize| (0..n).map(|i| [(i as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.5; 2]).collect::<Vec<_>>();
        // Sıfır geçişlerinden frekans
        let pitch = |l: &[[f32; 2]], rate: u32| { let l = &l[l.len() / 4..l.len() * 3 / 4]; l.windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count() as f32 * rate as f32 / l.len() as f32 };
        let level = |l: &[[f32; 2]]| (l[l.len() / 4..l.len() * 3 / 4].iter().map(|v| v[0] * v[0]).sum::<f32>() / (l.len() / 2) as f32).sqrt();
        let mut r = Rate::new(44100, 48000);
        let out: Vec<_> = tone(440.0, 44100, 44100).chunks(1024).flat_map(|c| r.go(c.to_vec())).collect();
        assert!((out.len() as i32 - 48000).abs() < 40, "{}", out.len());
        assert!((pitch(&out, 48000) - 440.0).abs() < 3.0 && (level(&out) - 0.3535).abs() < 0.004, "{} {}", pitch(&out, 48000), level(&out));
        for k in [0.5, 1.5, 2.0] {
            let mut s = Speed { k, buf: vec![], pos: 0.0, next: None };
            let out: Vec<_> = tone(440.0, 48000, 96000).chunks(1024).flat_map(|c| s.go(c.to_vec())).collect();
            assert!((out.len() as f64 * k / 96000.0 - 1.0).abs() < 0.04, "{k} {}", out.len());
            assert!((pitch(&out, 48000) - 440.0).abs() < 6.0 && (level(&out) - 0.3535).abs() < 0.03, "{k}: {} {}", pitch(&out, 48000), level(&out));
        }
    }
    #[test]
    fn scales_and_colors() {
        // Üst yarı kırmızı, alt yarı mavi (BT.601)
        let (w, h) = (64, 32);
        let y = Yuv { w, h, sy: w, suv: w / 2, y: (0..w * h).map(|i| if i < w * h / 2 { 81 } else { 41 }).collect(), u: (0..w * h / 4).map(|i| if i < w * h / 8 { 90 } else { 240 }).collect(), v: (0..w * h / 4).map(|i| if i < w * h / 8 { 240 } else { 110 }).collect(), ..Default::default() };
        for (w, h) in [(64u32, 32u32), (13, 9), (200, 77), (1, 1), (640, 8)] {
            let f = y.paint(w, h, None);
            assert_eq!(f.px.len(), (w * h) as usize);
            if h < 4 { continue }
            let near = |p: u32, r: i32, g: i32, b: i32| ((p >> 16) as i32 - r).abs() < 4 && ((p >> 8 & 255) as i32 - g).abs() < 4 && ((p & 255) as i32 - b).abs() < 4;
            assert!(near(f.px[0], 254, 0, 0) && near(*f.px.last().unwrap(), 0, 0, 254), "{w}x{h}: {:x} {:x}", f.px[0], f.px.last().unwrap());
        }
    }
}
