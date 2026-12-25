// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Program 3B çizim sürerken kapanınca çökmemeli, asılı da kalmamalı. Kendini defalarca açar, her seferinde başka bir anda kapatır.
//! `kapanis 300`: 300 kapanış; `kapanis 300 acik`: kapanışta beklemeden (hatanın eski hâli)
use gl::{Gl, Want, TABLE};
use std::{process::{Command, Stdio}, time::{Duration, Instant}};

fn child(ms: u64, open: bool) {
    std::thread::spawn(|| {
        let mut g = { let _open = gl::gate(); Gl::new(Want { two: false, alpha: true, depth: true, stencil: false, smooth: true, premultiplied: true, keep: false }, 900, 700).expect("EGL yok") };
        let op = |n: &str| TABLE.split(';').position(|r| r.split(':').next() == Some(n)).unwrap() as u32;
        let one = 1f32.to_bits();
        let red: Vec<u8> = [op("ClearColor"), 4, one, 0, 0, one, op("Clear"), 1, 0x4100].iter().flat_map(|v| v.to_le_bytes()).collect();
        loop { let _open = gl::gate(); g.run(&red); g.show(true); }
    });
    std::thread::sleep(Duration::from_millis(ms));
    if !open { gl::close() }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (n, open) = (a[0].parse::<u64>().expect("sayı"), a.iter().any(|x| x == "acik"));
    if a.iter().any(|x| x == "cocuk") { return child(n, open) }
    let me = std::env::current_exe().unwrap();
    let (mut bad, mut hung) = (0, 0);
    for i in 0..n {
        let mut c = Command::new(&me);
        c.args([&(20 + i * 7 % 380).to_string(), "cocuk"]).args(open.then_some("acik")).stderr(Stdio::null());
        let (mut c, t) = (c.spawn().unwrap(), Instant::now());
        loop {
            if let Some(s) = c.try_wait().unwrap() { if !s.success() { bad += 1 } break }
            if t.elapsed() > Duration::from_secs(15) { hung += 1; let _ = c.kill(); let _ = c.wait(); break }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    println!("### {n} kapanış: {bad} çökme, {hung} asılı kalma");
    std::process::exit((bad + hung).min(1));
}
