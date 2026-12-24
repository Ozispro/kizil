// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kutunun kendi kendini sınaması: cargo run --example sinama
//! Program önce kaçış denemelerinin kutu dışında işlediğini gösterir, sonra kendini kutuda açar: orada hiçbiri
//! işlememeli, sayfa motorunun gerektirdikleri (yeni kod üretmek, iş parçacıkları, saat, yazı tipleri) ise işlemelidir.
use std::{io::{Read, Write}, path::PathBuf, time::{Duration, Instant}};

fn dirs() -> Vec<PathBuf> {
    ["HOME", "USERPROFILE", "LOCALAPPDATA", "TEMP"].iter().filter_map(std::env::var_os).map(PathBuf::from).chain([std::env::current_dir().unwrap(), std::env::temp_dir()]).collect()
}

/// Betik motorları kodu çalışırken üretir
fn jit() -> Result<u32, String> {
    #[cfg(target_arch = "x86_64")]
    let code = [0xb8u8, 42, 0, 0, 0, 0xc3]; // mov eax, 42; ret
    #[cfg(target_arch = "aarch64")]
    let code = [0x40u8, 0x05, 0x80, 0x52, 0xc0, 0x03, 0x5f, 0xd6]; // mov w0, #42; ret
    unsafe {
        #[cfg(unix)]
        let p = {
            #[cfg(target_os = "macos")]
            let more = libc::MAP_JIT;
            #[cfg(not(target_os = "macos"))]
            let more = 0;
            let p = libc::mmap(std::ptr::null_mut(), 16384, libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC, libc::MAP_PRIVATE | libc::MAP_ANON | more, -1, 0);
            if p == libc::MAP_FAILED { return Err(std::io::Error::last_os_error().to_string()) }
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            libc::pthread_jit_write_protect_np(0);
            p
        };
        #[cfg(windows)]
        let p = {
            use windows_sys::Win32::System::Memory::*;
            let p = VirtualAlloc(std::ptr::null(), 16384, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
            if p.is_null() { return Err(std::io::Error::last_os_error().to_string()) }
            p
        };
        std::ptr::copy_nonoverlapping(code.as_ptr(), p.cast(), code.len());
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            unsafe extern "C" { fn sys_icache_invalidate(p: *mut std::ffi::c_void, n: usize); }
            libc::pthread_jit_write_protect_np(1);
            sys_icache_invalidate(p, 16384);
        }
        Ok(std::mem::transmute::<_, extern "C" fn() -> u32>(p)())
    }
}

fn inside() -> ! {
    kutu::tidy();
    let (mut r, mut w) = kutu::pipes().expect("borular");
    let mut b = [0; 4];
    r.read_exact(&mut b).unwrap();
    let mut t = vec![0; u32::from_le_bytes(b) as usize];
    r.read_exact(&mut t).unwrap();
    let t = String::from_utf8(t).unwrap();
    let mut t = t.split('\n');
    let file = kutu::map(t.next().unwrap());
    let own: Vec<PathBuf> = t.map(PathBuf::from).collect();
    // Kutu kapanmadan önce açılmış bir iş parçacığı da kapanmalıdır
    let (go, wait) = std::sync::mpsc::channel::<Vec<PathBuf>>();
    let old = std::thread::spawn(move || kutu::leaks(&wait.recv().unwrap()));
    let lock = kutu::lock();
    let mut say = |k: &str, v: String| writeln!(w, "{k}: {v}").unwrap();
    say("kilit", format!("{lock:?}"));
    say("kaçış", format!("{:?}", kutu::leaks(&own)));
    go.send(own.clone()).unwrap();
    say("eski iş parçacığından kaçış", format!("{:?}", old.join().unwrap()));
    say("yeni iş parçacığından kaçış", format!("{:?}", std::thread::spawn(move || kutu::leaks(&own)).join().unwrap()));
    say("üretilen kod", format!("{:?}", jit()));
    say("dosya", format!("{:?}", file.map(|f| (*f).as_ref().iter().map(|b| *b as u64).sum::<u64>())));
    let at = Instant::now();
    std::thread::sleep(Duration::from_millis(20));
    say("saat", format!("{}", at.elapsed() >= Duration::from_millis(20) && std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() > 1_700_000_000));
    // Rastgele sayılar çekirdekten gelir
    say("rastgele", format!("{}", { let s = || std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), 1); s() != s() }));
    say("çekirdek", format!("{}", std::thread::available_parallelism().map_or(0, |n| n.get())));
    say("bitti", "true".into());
    kutu::quit(0)
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--kutu") { inside() }
    let own = dirs();
    println!("kutu dışında işleyenler: {:?}", kutu::leaks(&own));
    let file = std::env::current_exe().unwrap().with_extension("veri");
    std::fs::write(&file, [1u8, 2, 3, 250]).unwrap();
    let at = Instant::now();
    let (mut kid, mut w, mut r) = kutu::Kid::open(&["--kutu"], &[("KUTU", "1".into())], true).expect("kutu açılamadı");
    let t = std::iter::once(kid.lend(file.to_str().unwrap())).chain(own.iter().map(|p| p.display().to_string())).collect::<Vec<_>>().join("\n");
    let _ = w.write_all(&(t.len() as u32).to_le_bytes()).and_then(|()| w.write_all(t.as_bytes()));
    let mut out = String::new();
    let _ = r.read_to_string(&mut out);
    println!("{out}süre: {:?}", at.elapsed());
    #[cfg(windows)]
    println!("süreç neyle kapandı: {:x?}", kid.code());
    kid.end();
    let _ = std::fs::remove_file(file);
    let want = ["kilit: Ok(())", "kaçış: []", "eski iş parçacığından kaçış: []", "yeni iş parçacığından kaçış: []", "üretilen kod: Ok(42)", "dosya: Some(256)", "saat: true", "rastgele: true", "bitti: true"];
    let lost: Vec<_> = want.iter().filter(|w| !out.lines().any(|l| l == **w)).collect();
    if !lost.is_empty() { println!("BEKLENEN AMA OLMAYAN: {lost:?}"); std::process::exit(1) }
    println!("kutu sağlam");
}
