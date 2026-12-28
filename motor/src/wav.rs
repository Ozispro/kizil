// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Baştan sona indirilen WAV dosyasını ses paketlerine böler: her örnek 16 bitlik iki kanala çevrilir.
use crate::mp4::{Conf, Data, Got, Sample};
use std::sync::Arc;

/// Sesten önceki bölümlerin ve bütün sesin en çok kaplayacağı yer
const HEAD: usize = 1 << 20;
const MOST: usize = 128 << 20;
/// Bir paketteki örnek sayısı
const STEP: usize = 2048;

/// Örneklerin biçimi: kanal sayısı, bir örneğin bayt sayısı, ondalıklı mı
#[derive(Clone, Copy)]
struct Form { rate: u32, ch: usize, wide: usize, float: bool }

/// Akan WAV: veri geldikçe paketleri verir
#[derive(Default)]
pub struct Wav {
    buf: Vec<u8>,
    form: Option<Form>,
    conf: Option<Arc<Conf>>,
    /// Ses bölümünün gelmemiş baytları
    left: usize,
    begun: bool,
    at: i64,
    used: usize,
    size: usize,
    /// Sesten önceki baytlar
    before: usize,
}
impl Wav {
    pub fn new(size: usize) -> Wav { Wav { size, ..Default::default() } }
    pub fn is(b: &[u8]) -> bool { b.first() == Some(&b'R') }
    pub fn push(&mut self, d: &[u8]) -> Result<Vec<Got>, String> {
        self.buf.extend_from_slice(d);
        let mut out = vec![];
        if self.conf.is_none() && !self.head(&mut out)? { return Ok(out) }
        let (Some(f), Some(conf)) = (self.form, self.conf.clone()) else { return Ok(out) };
        let (one, have) = (f.ch * f.wide, self.buf.len().min(self.left));
        // Yarım paket ancak dosyanın sonunda verilir
        let n = if have == self.left { have / one } else { have / one / STEP * STEP };
        let us = |n: i64| n * 1_000_000 / f.rate as i64;
        let l: Vec<Sample> = self.buf[..n * one].chunks(STEP * one).map(|c| {
            let mut to = Vec::with_capacity(c.len() / one * 4);
            for x in c.chunks_exact(one) {
                let get = |i: usize| {
                    let b = &x[i * f.wide..][..f.wide];
                    match (f.wide, f.float) {
                        (1, _) => (b[0] as i16 - 128) << 8,
                        (4, true) => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]) * 32767.0) as i16,
                        (8, true) => (f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) * 32767.0) as i16,
                        // Tam sayılarda en değerli iki bayt sondadır
                        _ => i16::from_le_bytes([b[f.wide - 2], b[f.wide - 1]]),
                    }
                };
                to.extend(get(0).to_le_bytes());
                to.extend(get(usize::from(f.ch > 1)).to_le_bytes());
            }
            let t = us(self.at);
            self.at += (to.len() / 4) as i64;
            self.used += to.len();
            Sample { pts: t, dts: t, dur: us(self.at) - t, key: true, data: Data::Own(to.into()), conf: conf.clone() }
        }).collect();
        if self.used > MOST { return Err("Ses dosyası çok büyük".into()) }
        self.buf.drain(..n * one);
        self.left -= n * one;
        // Sesten sonraki bölümler (ad, sanatçı) kullanılmaz
        if self.left < one { self.left = 0; self.buf = vec![] }
        if !l.is_empty() { out.push(Got::Samples(l)) }
        Ok(out)
    }
    /// Ses bölümüne kadar okur; daha gelmediyse `false`
    fn head(&mut self, out: &mut Vec<Got>) -> Result<bool, String> {
        let bad = || "Dosya WAV değil".to_string();
        if self.buf.len() > HEAD { return Err(bad()) }
        if !self.begun {
            if self.buf.len() < 12 { return Ok(false) }
            if !self.buf.starts_with(b"RIFF") || &self.buf[8..12] != b"WAVE" { return Err(bad()) }
            self.buf.drain(..12);
            self.before = 12;
            self.begun = true;
        }
        loop {
            if self.buf.len() < 8 { return Ok(false) }
            let n = u32::from_le_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]]) as usize;
            if self.buf.starts_with(b"data") {
                let f = self.form.ok_or_else(bad)?;
                self.buf.drain(..8);
                // Kayıt sürerken yazılan başlıkta boy 0 ya da en büyük sayıdır; yarım kalmış dosyada da gerçekten uzundur
                let real = self.size.checked_sub(self.before + 8).unwrap_or(MOST);
                self.left = if n == 0 { real } else { n.min(real) };
                let conf = Arc::new(Conf::Pcm { rate: f.rate });
                self.conf = Some(conf.clone());
                out.push(Got::Head(vec![conf], (self.left / (f.ch * f.wide)) as f64 / f.rate as f64));
                return Ok(true);
            }
            // Bölümler çift sayıda bayta tamamlanır
            let end = 8 + n + (n & 1);
            if end > HEAD { return Err(bad()) }
            if self.buf.len() < end { return Ok(false) }
            if self.buf.starts_with(b"fmt ") && n >= 16 {
                let b = &self.buf[8..8 + n];
                let u = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
                let (kind, ch, rate, wide) = (if u(0) == 0xfffe && n >= 26 { u(24) } else { u(0) }, u(2), u32::from_le_bytes([b[4], b[5], b[6], b[7]]), u(14) / 8);
                let ok = matches!((kind, wide), (1, 1..=4) | (3, 4 | 8)) && u(14) % 8 == 0 && (1..=8).contains(&ch) && (4000..=192_000).contains(&rate);
                if !ok { return Err("Bu WAV türü desteklenmiyor".into()) }
                self.form = Some(Form { rate, ch, wide, float: kind == 3 });
            }
            self.buf.drain(..end);
            self.before += end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(kind: u16, ch: u16, bits: u16, data: &[u8]) -> Vec<u8> {
        let mut v = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0".to_vec();
        for x in [kind, ch] { v.extend(x.to_le_bytes()) }
        v.extend(8000u32.to_le_bytes());
        v.extend([0; 6]);
        v.extend(bits.to_le_bytes());
        v.extend(b"data");
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }
    /// (süre, örnekler); dosya `by` baytlık parçalarla verilir
    fn read(f: &[u8], by: usize) -> Result<(f64, Vec<i16>), String> {
        let (mut w, mut dur, mut l) = (Wav::new(f.len()), 0.0, vec![]);
        for c in f.chunks(by) {
            for g in w.push(c)? {
                match g {
                    Got::Head(_, d) => dur = d,
                    Got::Samples(s) => for s in s { if let Data::Own(d) = s.data { l.extend(d.chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]))) } },
                }
            }
        }
        Ok((dur, l))
    }
    #[test]
    fn reads_every_kind() {
        let tone: Vec<i16> = (0..8000).map(|i| (i * 7 % 3000) as i16).collect();
        let two: Vec<i16> = tone.iter().flat_map(|x| [*x, *x]).collect();
        let raw: Vec<u8> = tone.iter().flat_map(|x| x.to_le_bytes()).collect();
        for by in [1, 777, 1 << 20] { assert_eq!(read(&file(1, 1, 16, &raw), by).unwrap(), (1.0, two.clone())) }
        assert_eq!(read(&file(1, 2, 16, &raw), 999).unwrap(), (0.5, tone.clone()));
        assert_eq!(read(&file(1, 1, 24, &[0, 1, 2, 0, 255, 255]), 9).unwrap().1, [513, 513, -1, -1]);
        assert_eq!(read(&file(1, 1, 8, &[128, 255]), 9).unwrap().1, [0, 0, 127 << 8, 127 << 8]);
        let half = 0.5f32.to_le_bytes();
        assert_eq!(read(&file(3, 1, 32, &half), 9).unwrap().1, [16383, 16383]);
        // Sıkıştırılmış ve bozuk dosyalar
        assert!(read(&file(2, 1, 4, &raw), 999).is_err());
        assert!(read(&file(1, 0, 16, &raw), 999).is_err());
        assert!(read(b"RIFX1234WAVE", 99).is_err());
        assert_eq!(read(&file(1, 1, 16, &raw)[..300], 7).unwrap().1.len(), 244);
    }
}
