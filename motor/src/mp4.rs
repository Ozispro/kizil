// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! MP4 okuma: hem baştan sona indirilen dosyalar hem de parça parça gelenler (MediaSource). Zamanlar mikrosaniyedir.
use std::{collections::VecDeque, sync::Arc};

/// Bir kutunun en büyük boyu (`mdat` dışında) ve bir parçadaki en çok örnek
const BIG: u64 = 64 << 20;
const MANY: usize = 4_000_000;

#[derive(Debug, PartialEq)]
pub enum Conf {
    /// `head`: SPS ve PPS (Annex B), `nal`: uzunluk alanının boyu, `hd`: BT.709 renkleri
    Video { w: u32, h: u32, head: Vec<u8>, nal: usize, hd: bool, codec: String },
    Audio { asc: Vec<u8>, rate: u32, ch: u16 },
    /// Düz MP3 dosyası (mp3.rs)
    Mp3 { rate: u32, ch: u16 },
    /// WAV dosyası (wav.rs): 16 bitlik iki kanal
    Pcm { rate: u32 },
}
impl Conf {
    pub fn is_video(&self) -> bool { matches!(self, Conf::Video { .. }) }
}
#[derive(Debug, Clone)]
pub enum Data { Own(Arc<[u8]>), At(u64, u32) }
#[derive(Debug, Clone)]
pub struct Sample { pub pts: i64, pub dts: i64, pub dur: i64, pub key: bool, pub data: Data, pub conf: Arc<Conf> }

#[derive(Debug, Clone)]
struct Track { id: u32, scale: u32, conf: Option<Arc<Conf>>, /** edts: gösterim zamanından çıkarılan */ shift: i64, /** trex */ size: u32, dur: u32, flags: u32 }

struct Want { track: usize, at: u64, size: u32, pts: i64, dts: i64, dur: i64, key: bool }

/// Kutunun içi
#[derive(Clone, Copy)]
struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let (a, b) = (self.0.get(..n)?, self.0.get(n..)?); self.0 = b; Some(a) }
    fn n(&mut self, n: usize) -> Option<u64> { Some(self.take(n)?.iter().fold(0, |a, b| a << 8 | *b as u64)) }
    fn u32(&mut self) -> Option<u32> { self.n(4).map(|v| v as u32) }
    /// Sıradaki kutu: (tür, içi)
    fn next(&mut self) -> Option<([u8; 4], Rd<'a>)> {
        let (mut n, t) = (self.n(4)?, self.take(4)?);
        let mut head = 8;
        if n == 1 { n = self.n(8)?; head = 16 }
        let b = if n == 0 { self.take(self.0.len())? } else { self.take(usize::try_from(n.checked_sub(head)?).ok()?)? };
        Some((t.try_into().ok()?, Rd(b)))
    }
    fn find(mut self, name: &[u8; 4]) -> Option<Rd<'a>> {
        while let Some((t, b)) = self.next() { if t == *name { return Some(b) } }
        None
    }
    fn each(mut self, name: &[u8; 4], f: &mut dyn FnMut(Rd<'a>)) { while let Some((t, b)) = self.next() { if t == *name { f(b) } } }
}

fn micro(v: i64, scale: u32) -> i64 { (v as i128 * 1_000_000 / scale.max(1) as i128) as i64 }

/// (kutunun başı kadar, bütün boyu); boy 0: dosyanın sonuna kadar
fn header(b: &[u8]) -> Option<(usize, u64, [u8; 4])> {
    let mut r = Rd(b);
    let (n, t) = (r.n(4)?, r.take(4)?.try_into().ok()?);
    if n == 1 { Some((16, r.n(8)?.max(16), t)) } else { Some((8, if n == 0 { 0 } else { n.max(8) }, t)) }
}

/// esds: (nesne türü, AudioSpecificConfig)
fn esds(b: Rd) -> Option<(u8, Vec<u8>)> {
    fn tag<'a>(r: &mut Rd<'a>) -> Option<(u8, Rd<'a>)> {
        let t = r.n(1)? as u8;
        let mut n = 0usize;
        for _ in 0..4 { let c = r.n(1)? as usize; n = n << 7 | c & 127; if c & 128 == 0 { break } }
        Some((t, Rd(r.take(n.min(r.0.len()))?)))
    }
    let mut r = b;
    r.take(4)?;
    let (3, mut es) = tag(&mut r)? else { return None };
    es.take(2)?;
    let f = es.n(1)?;
    if f & 0x80 != 0 { es.take(2)?; }
    if f & 0x40 != 0 { let n = es.n(1)? as usize; es.take(n)?; }
    if f & 0x20 != 0 { es.take(2)?; }
    let (4, mut dc) = tag(&mut es)? else { return None };
    let kind = dc.n(1)? as u8;
    dc.take(12)?;
    let asc = match tag(&mut dc) { Some((5, r)) => r.0.to_vec(), _ => vec![] };
    Some((kind, asc))
}

/// `stsd`nin ilk girdisi: çözülebilen bir tür değilse nedeni
fn entry(stsd: Rd) -> Result<Conf, String> {
    let bad = || "MP4 bozuk".to_string();
    let mut r = stsd;
    r.take(8).ok_or_else(bad)?;
    let (t, mut b) = r.next().ok_or_else(bad)?;
    match &t {
        b"avc1" | b"avc3" => {
            b.take(24).ok_or_else(bad)?;
            let (w, h) = (b.n(2).ok_or_else(bad)? as u32, b.n(2).ok_or_else(bad)? as u32);
            b.take(50).ok_or_else(bad)?;
            let mut c = b.find(b"avcC").ok_or_else(bad)?;
            let top = c.take(6).ok_or_else(bad)?;
            let codec = format!("avc1.{:02x}{:02x}{:02x}", top[1], top[2], top[3]);
            let nal = (top[4] & 3) as usize + 1;
            let mut head = vec![];
            let mut sets = |c: &mut Rd, n: u64| -> Option<()> { for _ in 0..n { let l = c.n(2)? as usize; head.extend_from_slice(&[0, 0, 0, 1]); head.extend_from_slice(c.take(l)?) } Some(()) };
            sets(&mut c, top[5] as u64 & 31).ok_or_else(bad)?;
            let n = c.n(1).unwrap_or(0);
            sets(&mut c, n).ok_or_else(bad)?;
            // nclx: renk tablosu yazılıysa o, yoksa boyuta göre
            let hd = b.find(b"colr").and_then(|mut c| { if c.take(4)? != b"nclx" { return None } c.n(4)?; c.n(2) }).filter(|m| *m != 2).map_or(h >= 720, |m| m == 1);
            Ok(Conf::Video { w, h, head, nal, hd, codec })
        }
        b"mp4a" => {
            b.take(16).ok_or_else(bad)?;
            let (ch, _, _, rate) = (b.n(2).ok_or_else(bad)? as u16, b.n(2), b.n(4), b.n(4).ok_or_else(bad)? >> 16);
            let (kind, asc) = b.find(b"esds").and_then(esds).ok_or_else(bad)?;
            if kind != 0x40 || asc.len() < 2 { return Err("Ses türü desteklenmiyor".into()) }
            // Hız ve kanal sayısının doğrusu AudioSpecificConfig'tedir
            let v = (asc[0] as u32) << 8 | asc[1] as u32;
            let (obj, i, c) = (v >> 11, v >> 7 & 15, v >> 3 & 15);
            if obj != 2 { return Err("Ses türü desteklenmiyor (yalnızca AAC-LC)".into()) }
            let rate = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350].get(i as usize).copied().unwrap_or(rate as u32);
            if rate == 0 { return Err(bad()) }
            Ok(Conf::Audio { asc, rate, ch: if c > 0 { c as u16 } else { ch.max(1) } })
        }
        t => Err(format!("Tür desteklenmiyor: {}", String::from_utf8_lossy(t))),
    }
}

fn track(trak: Rd, mv: u32) -> Option<Result<Track, String>> {
    let mut tk = trak.find(b"tkhd")?;
    let v = tk.n(1)?;
    tk.take(if v == 1 { 19 } else { 11 })?;
    let id = tk.u32()?;
    let mdia = trak.find(b"mdia")?;
    let mut md = mdia.find(b"mdhd")?;
    let v = md.n(1)?;
    md.take(if v == 1 { 19 } else { 11 })?;
    let scale = md.u32()?;
    let mut hd = mdia.find(b"hdlr")?;
    hd.take(8)?;
    let kind = hd.take(4)?;
    if kind != b"vide" && kind != b"soun" { return None }
    let conf = match entry(mdia.find(b"minf")?.find(b"stbl")?.find(b"stsd")?) { Ok(c) => c, Err(e) => return Some(Err(e)) };
    // Düzenleme listesi: baştaki boşluk ekler, `media_time` başlangıcı kaydırır
    let shift = trak.find(b"edts").and_then(|e| e.find(b"elst")).and_then(|mut e| {
        let v = e.n(1)?;
        e.take(3)?;
        let (mut s, mut empty) = (None, 0i64);
        for _ in 0..e.u32()?.min(64) {
            let (d, m) = if v == 1 { (e.n(8)? as i64, e.n(8)? as i64) } else { (e.n(4)? as i64, e.n(4)? as u32 as i32 as i64) };
            e.take(4)?;
            if m < 0 { empty += d } else if s.is_none() { s = Some(m) }
        }
        Some(s.unwrap_or(0) - micro(empty, mv) * scale as i64 / 1_000_000)
    }).unwrap_or(0);
    Some(Ok(Track { id, scale, conf: Some(Arc::new(conf)), shift, size: 0, dur: 0, flags: 0 }))
}

/// Parçasız dosyanın örnek tablosu
fn table(trak: Rd, t: &Track) -> Option<Vec<Sample>> {
    let s = trak.find(b"mdia")?.find(b"minf")?.find(b"stbl")?;
    let conf = t.conf.clone()?;
    let mut z = s.find(b"stsz")?;
    z.take(4)?;
    let (one, n) = (z.u32()?, z.u32()? as usize);
    if n == 0 || n > MANY { return None }
    let sizes: Vec<u32> = if one > 0 { vec![one; n] } else { z.0.chunks_exact(4).take(n).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect() };
    let mut dts = Vec::with_capacity(n);
    let mut r = s.find(b"stts")?;
    r.take(4)?;
    let mut now = 0i64;
    for _ in 0..r.u32()? { let (c, d) = (r.u32()?, r.u32()?); for _ in 0..c { if dts.len() >= n { break } dts.push((now, d as i64)); now += d as i64 } }
    let mut cts = vec![];
    if let Some(mut r) = s.find(b"ctts") { r.take(4)?; for _ in 0..r.u32()? { let (c, d) = (r.u32()?, r.u32()? as i32 as i64); for _ in 0..c { if cts.len() >= n { break } cts.push(d) } } }
    let keys: Option<Vec<u32>> = s.find(b"stss").and_then(|mut r| { r.take(4)?; let c = r.u32()? as usize; Some(r.0.chunks_exact(4).take(c).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect()) });
    let chunks: Vec<u64> = if let Some(mut r) = s.find(b"stco") { r.take(8)?; r.0.chunks_exact(4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as u64).collect() } else { let mut r = s.find(b"co64")?; r.take(8)?; r.0.chunks_exact(8).map(|c| c.iter().fold(0, |a, b| a << 8 | *b as u64)).collect() };
    let mut r = s.find(b"stsc")?;
    r.take(4)?;
    let runs: Vec<(u32, u32)> = (0..r.u32()?.min(MANY as u32)).map_while(|_| { let v = (r.u32()?, r.u32()?); r.u32()?; Some(v) }).collect();
    let mut out: Vec<Sample> = Vec::with_capacity(n);
    let mut run = 0;
    let key = |i: usize| keys.as_ref().is_none_or(|k| k.binary_search(&(i as u32 + 1)).is_ok());
    for (c, at) in chunks.iter().enumerate() {
        while run + 1 < runs.len() && runs[run + 1].0 as usize <= c + 1 { run += 1 }
        let mut at = *at;
        for _ in 0..runs.get(run)?.1 {
            let i = out.len();
            if i >= n { break }
            let ((d, l), size) = (*dts.get(i)?, *sizes.get(i)?);
            let p = d + cts.get(i).copied().unwrap_or(0) - t.shift;
            out.push(Sample { pts: micro(p, t.scale), dts: micro(d - t.shift, t.scale), dur: micro(l, t.scale), key: key(i), data: Data::At(at, size), conf: conf.clone() });
            at += size as u64;
        }
    }
    (!out.is_empty()).then_some(out)
}

pub enum Got {
    /// Yeni başlangıç bölümü: parçaların türleri ve bilinen süre (saniye, bilinmiyorsa 0)
    Head(Vec<Arc<Conf>>, f64),
    Samples(Vec<Sample>),
}
/// Akan MP4: veri geldikçe çözülmüş örnekleri verir
#[derive(Default)]
pub struct Feed {
    buf: Vec<u8>,
    /// `buf`ın başının dosyadaki yeri ve kutu sırası gelen yer
    base: u64,
    pos: u64,
    tracks: Vec<Track>,
    want: VecDeque<Want>,
    /// İçinden geçilen `mdat`ın sonu
    data: Option<u64>,
    /// Dosyanın baştan indirildiği biliniyor: örnekler yeriyle verilir, veri tutulmaz
    pub whole: bool,
    pub ready: bool,
}
impl Feed {
    /// Yarım kalan veriyi bırakır (`abort`, atlama); başlangıç bölümü kalır
    pub fn reset(&mut self) {
        self.buf.clear();
        self.want.clear();
        self.data = None;
        self.base = self.pos;
    }
    fn at(&self, p: u64) -> usize { (p - self.base) as usize }
    pub fn push(&mut self, d: &[u8]) -> Result<Vec<Got>, String> {
        self.buf.extend_from_slice(d);
        let mut out = vec![];
        loop {
            let end = self.base + self.buf.len() as u64;
            if let Some(stop) = self.data {
                self.pick(end, &mut out);
                if end < stop { self.pos = end } else { self.pos = stop; self.data = None; self.want.retain(|w| w.at + w.size as u64 > stop) }
                self.trim();
                if self.data.is_some() { break }
                continue;
            }
            if self.pos > end { break }
            let Some((head, size, t)) = header(&self.buf[self.at(self.pos)..]) else { break };
            let next = if size == 0 { u64::MAX } else { self.pos.saturating_add(size) };
            if &t == b"mdat" {
                self.pos += head as u64;
                self.data = Some(next.max(self.pos));
                continue;
            }
            if !t.iter().all(|c| c.is_ascii_graphic() || *c == b' ' || *c == 0xa9) { return Err("Dosya MP4 değil".into()) }
            if size > BIG || size == 0 { return Err("MP4 kutusu çok büyük".into()) }
            if next > end { break }
            let b = self.buf[self.at(self.pos) + head..self.at(next)].to_vec();
            match &t {
                b"moov" => { let g = self.head(Rd(&b))?; out.extend(g) }
                b"moof" => self.frag(Rd(&b), self.pos),
                _ => {}
            }
            self.pos = next;
            self.trim();
        }
        Ok(out)
    }
    fn trim(&mut self) {
        // Beklenen ilk örnek `pos`un gerisinde kalmışsa verisi tutulur
        let keep = self.want.iter().map(|w| w.at).min().unwrap_or(u64::MAX).min(self.pos).max(self.base);
        let n = self.at(keep).min(self.buf.len());
        if n > 0 && (n == self.buf.len() || n > 1 << 16) { self.buf.drain(..n); self.base += n as u64 }
    }
    /// Verisi tamamlanan örnekler
    fn pick(&mut self, end: u64, out: &mut Vec<Got>) {
        let mut l = vec![];
        while let Some(w) = self.want.front().filter(|w| w.at + w.size as u64 <= end) {
            let from = w.at.checked_sub(self.base).map(|v| v as usize);
            let conf = self.tracks[w.track].conf.clone();
            if let (Some(d), Some(conf)) = (from.and_then(|f| self.buf.get(f..f + w.size as usize)), conf) {
                l.push(Sample { pts: w.pts, dts: w.dts, dur: w.dur, key: w.key, data: Data::Own(d.into()), conf });
            }
            self.want.pop_front();
        }
        if !l.is_empty() { out.push(Got::Samples(l)) }
    }
    fn head(&mut self, b: Rd) -> Result<Vec<Got>, String> {
        let mut mv = b.find(b"mvhd").ok_or("MP4 bozuk")?;
        let v = mv.n(1).unwrap_or(0);
        mv.take(if v == 1 { 19 } else { 11 });
        let scale = mv.u32().unwrap_or(1000);
        let d = if v == 1 { mv.n(8).filter(|d| *d != u64::MAX) } else { mv.n(4).filter(|d| *d != u32::MAX as u64) }.unwrap_or(0);
        let (mut all, mut why, mut samples, mut confs) = (vec![], String::new(), vec![], vec![]);
        b.each(b"trak", &mut |t| match track(t, scale) {
            Some(Ok(k)) => { if let Some(l) = table(t, &k) { samples.push(l) } confs.extend(k.conf.clone()); all.push(k) }
            Some(Err(e)) => why = e,
            None => {}
        });
        let mut dur = d as f64 / scale.max(1) as f64;
        if let Some(x) = b.find(b"mvex") {
            if let Some(mut h) = x.find(b"mehd") { let v = h.n(1).unwrap_or(0); h.take(3); if let Some(d) = h.n(if v == 1 { 8 } else { 4 }) { dur = dur.max(d as f64 / scale.max(1) as f64) } }
            x.each(b"trex", &mut |mut t| {
                let mut go = || { t.take(4)?; let id = t.u32()?; t.u32()?; let v = (t.u32()?, t.u32()?, t.u32()?); if let Some(k) = all.iter_mut().find(|k: &&mut Track| k.id == id) { (k.dur, k.size, k.flags) = v } Some(()) };
                go();
            });
        }
        if all.is_empty() { return Err(if why.is_empty() { "Dosyada video ya da ses yok".into() } else { why }) }
        self.tracks = all;
        self.want.clear();
        self.ready = true;
        let mut out = vec![Got::Head(confs, dur)];
        out.extend(samples.into_iter().map(Got::Samples));
        Ok(out)
    }
    fn frag(&mut self, b: Rd, start: u64) {
        let mut new = vec![];
        b.each(b"traf", &mut |t| {
            let mut go = || {
                let mut h = t.find(b"tfhd")?;
                let f = h.u32()? & 0xff_ffff;
                let id = h.u32()?;
                let i = self.tracks.iter().position(|k| k.id == id)?;
                let k = &self.tracks[i];
                let base = if f & 1 != 0 { h.n(8)? } else { start };
                if f & 2 != 0 { h.take(4)?; }
                let dur = if f & 8 != 0 { h.u32()? } else { k.dur };
                let size = if f & 16 != 0 { h.u32()? } else { k.size };
                let flags = if f & 32 != 0 { h.u32()? } else { k.flags };
                let mut now = t.find(b"tfdt").and_then(|mut d| { let v = d.n(1)?; d.take(3)?; d.n(if v == 1 { 8 } else { 4 }) }).unwrap_or(0) as i64;
                let mut at = base;
                t.each(b"trun", &mut |mut r| {
                    let mut run = || {
                        let v = r.n(1)?;
                        let f = r.n(3)?;
                        let n = r.u32()? as usize;
                        if f & 1 != 0 { at = base.checked_add_signed(r.u32()? as i32 as i64)? }
                        let first = if f & 4 != 0 { Some(r.u32()?) } else { None };
                        for j in 0..n.min(MANY) {
                            let d = if f & 0x100 != 0 { r.u32()? } else { dur };
                            let s = if f & 0x200 != 0 { r.u32()? } else { size };
                            let g = if f & 0x400 != 0 { r.u32()? } else { first.filter(|_| j == 0).unwrap_or(flags) };
                            let c = if f & 0x800 != 0 { let c = r.u32()?; if v == 0 { c as i64 } else { c as i32 as i64 } } else { 0 };
                            new.push(Want { track: i, at, size: s, pts: micro(now + c - k.shift, k.scale), dts: micro(now - k.shift, k.scale), dur: micro(d as i64, k.scale), key: g & 0x1_0000 == 0 });
                            at += s as u64;
                            now += d as i64;
                        }
                        Some(())
                    };
                    run();
                });
                Some(())
            };
            go();
        });
        new.sort_by_key(|w| w.at);
        self.want.extend(new);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn bx(t: &[u8; 4], l: &[&[u8]]) -> Vec<u8> { let b = l.concat(); [&(b.len() as u32 + 8).to_be_bytes()[..], t, &b].concat() }
    fn be(v: &[u32]) -> Vec<u8> { v.iter().flat_map(|v| v.to_be_bytes()).collect() }
    /// Tek parçalı küçük bir ses dosyası: 1000 birim/sn, her biri 100 birimlik örnekler
    pub fn small(sizes: &[u32], start: u32) -> (Vec<u8>, Vec<u8>) {
        let esds = [&[0u8, 0, 0, 0, 3, 22, 0, 0, 0, 4, 17, 0x40, 0x15][..], &[0; 11], &[5, 2, 0x12, 0x10]].concat();
        let mp4a = bx(b"mp4a", &[&[0; 16], &[0, 2, 0, 16, 0, 0, 0, 0], &(44100u32 << 16).to_be_bytes(), &bx(b"esds", &[&esds])]);
        let stbl = bx(b"stbl", &[&bx(b"stsd", &[&be(&[0, 1]), &mp4a])]);
        let mdia = bx(b"mdia", &[&bx(b"mdhd", &[&be(&[0, 0, 0, 1000, 0, 0])]), &bx(b"hdlr", &[&be(&[0, 0]), b"soun", &[0; 12]]), &bx(b"minf", &[&stbl])]);
        let trak = bx(b"trak", &[&bx(b"tkhd", &[&be(&[7, 0, 0, 5, 0, 0])]), &mdia]);
        let moov = bx(b"moov", &[&bx(b"mvhd", &[&be(&[0, 0, 0, 1000, 0])]), &trak, &bx(b"mvex", &[&bx(b"trex", &[&be(&[0, 5, 1, 100, 0, 0])])])]);
        let total: u32 = sizes.iter().sum();
        let traf = |off: u32| bx(b"traf", &[&bx(b"tfhd", &[&be(&[0x20000, 5])]), &bx(b"tfdt", &[&be(&[0, start])]), &bx(b"trun", &[&be(&[0x201, sizes.len() as u32, off]), &be(sizes)])]);
        let n = bx(b"moof", &[&traf(0)]).len() as u32 + 8;
        let body: Vec<u8> = (0..total).map(|i| i as u8).collect();
        ([bx(b"ftyp", &[b"isom"]), moov].concat(), [bx(b"moof", &[&traf(n)]), bx(b"mdat", &[&body])].concat())
    }
    /// Veri kaç parçaya bölünürse bölünsün aynı örnekler çıkar
    #[test]
    fn fragments() {
        let (head, one) = small(&[3, 5, 7], 200);
        let all = [head, one.clone(), one].concat();
        for step in [1, 2, 7, 64, 10_000] {
            let mut f = Feed::default();
            let (mut l, mut heads) = (vec![], 0);
            for c in all.chunks(step) {
                for g in f.push(c).expect("okunamadı") { match g { Got::Head(c, _) => { heads += 1; assert_eq!(*c[0], Conf::Audio { asc: vec![0x12, 0x10], rate: 44100, ch: 2 }) } Got::Samples(s) => l.extend(s) } }
            }
            let v: Vec<_> = l.iter().map(|s| (s.pts, s.dur, s.key, match &s.data { Data::Own(d) => d.to_vec(), _ => vec![] })).collect();
            assert_eq!((heads, v.len()), (1, 6), "{step}");
            assert_eq!(v[..3], [(200_000, 100_000, true, vec![0, 1, 2]), (300_000, 100_000, true, vec![3, 4, 5, 6, 7]), (400_000, 100_000, true, (8..15).collect())]);
            assert!(f.buf.len() < 1 << 16 && f.want.is_empty());
        }
    }
    /// Bozuk veri hata verir, çökmez
    #[test]
    fn broken() {
        let (head, one) = small(&[3, 5, 7], 0);
        let all = [head, one].concat();
        for i in 0..all.len() {
            for v in [0u8, 1, 127, 255] {
                let mut b = all.clone();
                b[i] = v;
                let mut f = Feed::default();
                let _ = f.push(&b);
                f.reset();
                let _ = f.push(&all);
            }
        }
        assert!(Feed::default().push(b"<!doctype html><html>....").is_err());
    }
}
