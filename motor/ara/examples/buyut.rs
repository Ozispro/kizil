// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Geliştirme: ham gri kareleri iki kat büyütür, süreyi yazar. buyut EN BOY [İŞ PARÇACIĞI] [AĞ DOSYASI] < giriş > çıkış
use std::io::{Read, Write};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: usize| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h) = (n(1, 0), n(2, 0));
    let mut g = match a.get(4) { Some(p) => ara::Net::with(&std::fs::read(p).expect("ağ okunamadı")), None => ara::Net::new() };
    g.threads = n(3, 1);
    let (mut d, mut o, mut times) = (vec![0; w * h], vec![], vec![]);
    while std::io::stdin().read_exact(&mut d).is_ok() {
        let t = std::time::Instant::now();
        g.make(&d, w, h, w, &mut o);
        times.push(t.elapsed().as_secs_f64() * 1e3);
        std::io::stdout().write_all(&o).unwrap();
    }
    times.sort_by(f64::total_cmp);
    if let Some(m) = times.get(times.len() / 2) { eprintln!("{} kare, ortanca {m:.2} ms, en uzun {:.2} ms", times.len(), times.last().unwrap()) }
}
