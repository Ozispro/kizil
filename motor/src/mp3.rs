// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Baştan sona indirilen MP3 dosyasını ses paketlerine böler. Zamanlar mikrosaniyedir.
use crate::mp4::{Conf, Data, Got, Sample};
use std::sync::Arc;

/// Başta bu kadar bayt içinde ses bulunamazsa dosya MP3 değildir
const LOST: usize = 1 << 17;

/// Paket başlığı: boyu, içindeki örnek sayısı, hızı, tek kanal mı, bit hızı, `tag`: Xing bilgisinin yeri
#[derive(Clone, Copy)]
struct Head { size: usize, n: u32, rate: u32, mono: bool, bits: u32, tag: usize }
impl Head {
    fn read(b: &[u8]) -> Option<Head> {
        let b: [u8; 4] = b.get(..4)?.try_into().ok()?;
        let (v, i, r) = (b[1] >> 3 & 3, (b[2] >> 4) as usize, (b[2] >> 2 & 3) as usize);
        // Yalnızca 3. katman; 1 numaralı sürüm ve 3 numaralı hız yoktur
        if b[0] != 0xff || b[1] >> 5 != 7 || v == 1 || b[1] >> 1 & 3 != 1 || !(1..15).contains(&i) || r == 3 { return None }
        let one = v == 3;
        let kbps = if one { [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320] } else { [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160] }[i - 1];
        let rate = [44100, 48000, 32000][r] >> match v { 3 => 0, 2 => 1, _ => 2 };
        let mono = b[3] >> 6 == 3;
        Some(Head { size: (if one { 144_000 } else { 72_000 } * kbps / rate) as usize + (b[2] >> 1 & 1) as usize, n: if one { 1152 } else { 576 }, rate, mono, bits: kbps * 1000, tag: 4 + match (one, mono) { (true, false) => 32, (false, true) => 9, _ => 17 } })
    }
    fn like(&self, o: &Head) -> bool { (self.rate, self.n) == (o.rate, o.n) }
}

/// Akan MP3: veri geldikçe paketleri verir
#[derive(Default)]
pub struct Mp3 {
    buf: Vec<u8>,
    /// Baştaki etiketin (kapak resmi, ad) henüz gelmemiş baytları
    skip: usize,
    begun: bool,
    /// Bulunan ilk paket: ötekiler buna benzemeli
    first: Option<Head>,
    conf: Option<Arc<Conf>>,
    /// Son bulunan paketin ardından aranıyor: benzer başlık yeter
    sure: bool,
    /// Verilen örnek sayısı; kodlayıcının başa eklediği sessizlik için eksiden başlar
    at: i64,
    lost: usize,
    /// Dosyanın boyu (biliniyorsa) ve sesten önceki baytlar
    size: usize,
    before: usize,
}
impl Mp3 {
    pub fn new(size: usize) -> Mp3 { Mp3 { size, ..Default::default() } }
    /// Dosyanın ilk baytı MP3'e mi benziyor? (MP4, ilk kutunun boyuyla, yani sıfırla başlar)
    pub fn is(b: &[u8]) -> bool { matches!(b.first(), Some(0xff | b'I')) }
    pub fn push(&mut self, d: &[u8]) -> Result<Vec<Got>, String> {
        self.buf.extend_from_slice(d);
        let (mut p, mut l, mut out) = (0, vec![], vec![]);
        loop {
            let k = self.skip.min(self.buf.len() - p);
            p += k;
            self.skip -= k;
            let b = &self.buf[p..];
            if self.skip > 0 || b.len() < 10 { break }
            if !self.begun {
                if b.starts_with(b"ID3") {
                    // 7 bitlik dört bayt; 0x10: etiketin bir de sonu var
                    self.skip = b[6..10].iter().fold(0, |a, x| a << 7 | (x & 127) as usize) + if b[5] & 0x10 == 0 { 10 } else { 20 };
                    self.before += self.skip;
                    continue;
                }
                self.begun = true;
            }
            let h = Head::read(b).filter(|h| self.first.is_none_or(|f| f.like(h)));
            let Some(h) = h else { (p, self.sure) = (p + 1, false); self.lost += 1; if self.first.is_none() && self.lost > LOST { return Err("Dosya MP3 değil".into()) } continue };
            if b.len() < h.size { break }
            // Rastgele baytlar başlığa benzeyebilir: emin olunmadıkça ardından gelen de paket olmalı
            if !self.sure {
                if b.len() < h.size + 4 { break }
                if !Head::read(&b[h.size..]).is_some_and(|x| x.like(&h)) { p += 1; self.lost += 1; continue }
                self.sure = true;
            }
            let body = &b[..h.size];
            p += h.size;
            let us = |n: i64| n * 1_000_000 / h.rate as i64;
            if self.first.is_none() {
                self.first = Some(h);
                let conf = Arc::new(Conf::Mp3 { rate: h.rate, ch: if h.mono { 1 } else { 2 } });
                self.conf = Some(conf.clone());
                // Xing/Info: ses taşımayan ilk paket; paket sayısı ve kodlayıcının eklediği sessizlik yazılıdır
                let tag = body.get(h.tag..).filter(|t| t.starts_with(b"Xing") || t.starts_with(b"Info"));
                let n = |t: &[u8], i: usize| t.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
                let count = tag.filter(|t| n(t, 4) & 1 == 1).map_or(0, |t| n(t, 8) as i64);
                let pad = tag.filter(|t| n(t, 4) & 15 == 15).and_then(|t| t.get(141..144)).map(|b| ((b[0] as i64) << 4 | b[1] as i64 >> 4, (b[1] as i64 & 15) << 8 | b[2] as i64)).filter(|p| p.0 > 0);
                // Çözücünün kendi gecikmesi 529 örnektir
                if let Some((a, _)) = pad { self.at = -(a + 529) }
                let dur = if count > 0 { us(count * h.n as i64 - pad.map_or(0, |p| p.0 + p.1)) as f64 / 1e6 } else { self.size.saturating_sub(self.before + self.lost) as f64 * 8.0 / h.bits as f64 };
                out.push(Got::Head(vec![conf], dur));
                if tag.is_some() { continue }
            }
            let Some(conf) = self.conf.clone() else { continue };
            let (t, end) = (us(self.at), us(self.at + h.n as i64));
            l.push(Sample { pts: t, dts: t, dur: end - t, key: true, data: Data::Own(body.into()), conf });
            self.at += h.n as i64;
        }
        self.buf.drain(..p);
        if !l.is_empty() { out.push(Got::Samples(l)) }
        Ok(out)
    }
}
