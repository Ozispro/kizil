// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kızıl 0.3: tarayıcı motoru da baştan sona kendi kodumuz.
//! HTML, CSS, yerleşim, çizim ve ağ katmanı Rust ile yazıldı; Chromium ya da WebView kullanılmaz.
#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod css;
mod dom;
mod html;
mod layout;
mod net;
mod own;
mod page;
mod paint;
mod store;
mod style;
mod text;
mod ui;

pub const VERSION: &str = concat!("Kizil V.", env!("CARGO_PKG_VERSION"));

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "cek")]
    if args.first().is_some_and(|a| a == "--cek") {
        return shot(&args[1..]);
    }
    // Beklenmeyen hatalar kayıt dosyasına yazılır; ekrana ya da internete bir şey gitmez
    std::panic::set_hook(Box::new(|i| store::log(&i.to_string())));
    ui::run(args.into_iter().next());
}

/// Pencere açmadan sayfanın görüntüsünü alır (Chrome ile karşılaştırma testleri için).
#[cfg(feature = "cek")]
fn shot(a: &[String]) {
    use std::{sync::{mpsc, Arc}, time::{Duration, Instant}};
    let (w, h): (f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let ctx = Arc::new(page::Ctx { net: net::Net::new("system"), fonts: text::Fonts::load(), rt: rt.handle().clone() });
    let (tx, rx) = mpsc::channel();
    let p = page::start(ctx.clone(), false, move |e| drop(tx.send(e)));
    let t = Instant::now();
    p.send(page::Cmd::Size(w, h, 1.0)).unwrap();
    p.send(page::Cmd::Go(net::Req { url: url::Url::parse(&a[0]).unwrap(), kind: net::Kind::Page, body: None, from: None })).unwrap();
    let (mut last, mut done) = (None, None);
    loop {
        match rx.recv_timeout(Duration::from_millis(if done.is_some() { 400 } else { 20_000 })) {
            Ok(page::Ev::Scene(s)) => { eprintln!("sahne {:?} öğe {} resim {} boy {}", t.elapsed(), s.list.items.len(), s.pics.len(), s.h); last = Some(s) }
            Ok(page::Ev::Progress(p)) if p >= 1.0 => done = Some(()),
            Ok(page::Ev::Title(t)) => eprintln!("başlık {t}"),
            Ok(page::Ev::Error(_, e)) => { eprintln!("hata {e}"); return }
            Ok(page::Ev::Crash) => { eprintln!("ÇÖKTÜ"); return }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let Some(s) = last else { eprintln!("sahne yok"); return };
    let mut c = paint::Canvas::new(w as usize, h as usize);
    let mut sh = text::Shaper::new(ctx.fonts.clone());
    c.rect(paint::R::new(0.0, 0.0, w, h), s.back, [0.0; 4]);
    let t = Instant::now();
    c.draw(&s.list.items, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    c.draw(&s.list.fixed, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    eprint!("çizim ilk {:?}", t.elapsed());
    let t = Instant::now();
    for i in 0..20 {
        c.rect(paint::R::new(0.0, 0.0, w, h), s.back, [0.0; 4]);
        c.draw(&s.list.items, &mut sh, &s.pics, 1.0, 0.0, -20.0 * i as f32);
        c.draw(&s.list.fixed, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    }
    eprintln!(" kaydırırken kare başına {:?}", t.elapsed() / 20);
    c.rect(paint::R::new(0.0, 0.0, w, h), s.back, [0.0; 4]);
    c.draw(&s.list.items, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    c.draw(&s.list.fixed, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let p = c.px[y as usize * c.w + x as usize]; image::Rgb([(p >> 16) as u8, (p >> 8) as u8, p as u8]) }).save(&a[1]).unwrap();
}
