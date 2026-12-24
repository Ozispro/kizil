// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! KızılFire'daki oturumlar program kapanınca da kalır: süreli çerezler ve sitelerin localStorage alanı tek dosyada durur.
//! Oturumluk çerezler, gizli sekmeler ve başka sitenin içine gömülü sayfalar yazılmaz. Windows'ta dosya, anahtarı sistemin
//! kasasında duran ChaCha20-Poly1305 ile şifrelidir; ötekilerde yalnızca kullanıcının kendisi okuyabilir (sistem motorununki gibi).
use crate::{net, page::Ctx};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::Write, path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::Duration};
use url::Url;

/// Bundan büyüğü yazılmaz
const MOST: usize = 40 << 20;

pub struct Keep {
    file: PathBuf,
    ctx: Arc<Ctx>,
    /// Kullanıcı istemezse hiçbir şey yazılmaz, eski dosya da silinir
    on: AtomicBool,
    /// Son yazılanın sayacı; kilit, iki yazmanın birbirine karışmasını da önler
    done: Mutex<u64>,
}
impl Keep {
    /// Yazılmış oturumları geri yükler, sonra değişiklikleri ara ara yazar
    pub fn start(file: PathBuf, ctx: Arc<Ctx>, on: bool) -> Arc<Self> {
        let k = Arc::new(Self { file, ctx, on: on.into(), done: Mutex::new(0) });
        if on { k.load() } else { k.forget() }
        *k.done.lock().unwrap() = net::KEPT.load(Relaxed);
        let w = Arc::downgrade(&k);
        k.ctx.rt.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(20)).await;
                let Some(k) = w.upgrade() else { return };
                let _ = tokio::task::spawn_blocking(move || k.save()).await;
            }
        });
        k
    }
    pub fn turn(&self, on: bool) {
        if self.on.swap(on, Relaxed) == on { return }
        if on { net::KEPT.fetch_add(1, Relaxed); self.save() } else { self.forget() }
    }
    fn forget(&self) {
        let _l = self.done.lock();
        for p in [self.file.clone(), self.file.with_extension("yeni")] { let _ = fs::remove_file(p); }
    }
    fn load(&self) {
        let Some(v) = fs::read(&self.file).ok().and_then(open).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return };
        let now = net::unix();
        let mut j = self.ctx.net.jar.lock().unwrap();
        for c in v["cookies"].as_array().into_iter().flatten() {
            let (Some(u), Some(l), Some(end)) = (c[0].as_str().and_then(|u| Url::parse(u).ok()), c[1].as_str(), c[2].as_i64()) else { continue };
            if end > now { j.set(&u, &format!("{l}; Max-Age={}", end - now)) }
        }
        let mut m = self.ctx.shelf.lock().unwrap();
        for (o, l) in v["stores"].as_object().into_iter().flatten() {
            let l: HashMap<String, String> = l.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
            if o.starts_with("http") && !l.is_empty() { m.insert(o.clone(), l); }
        }
    }
    /// Son yazmadan beri bir şey değiştiyse yazar
    pub fn save(&self) {
        let mut done = self.done.lock().unwrap();
        let now = net::KEPT.load(Relaxed);
        if *done == now || !self.on.load(Relaxed) { return }
        let cookies: Vec<Value> = self.ctx.net.jar.lock().unwrap().dump().into_iter().map(|(u, l, end)| json!([u, l, end])).collect();
        let mut left = MOST;
        // Sekmeye özel ve gömülü sayfaya ait alanların adı "http" ile başlamaz
        let stores: HashMap<String, HashMap<String, String>> = self.ctx.shelf.lock().unwrap().iter().filter(|(o, m)| {
            let n = m.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>();
            o.starts_with("http") && n > 0 && left.checked_sub(n).map(|l| left = l).is_some()
        }).map(|(o, m)| (o.clone(), m.clone())).collect();
        let b = json!({ "cookies": cookies, "stores": stores }).to_string().into_bytes();
        let done_now = seal(b).and_then(|b| {
            let t = self.file.with_extension("yeni");
            let _ = fs::remove_file(&t);
            let mut o = fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            o.open(&t).and_then(|mut f| f.write_all(&b)).and_then(|()| fs::rename(&t, &self.file)).map_err(|e| e.to_string())
        });
        match done_now { Ok(()) => *done = now, Err(e) => crate::store::log(&format!("oturumlar yazılamadı: {e}")) }
    }
}

#[cfg(not(windows))]
fn seal(b: Vec<u8>) -> Result<Vec<u8>, String> { Ok(b) }
#[cfg(not(windows))]
fn open(b: Vec<u8>) -> Option<Vec<u8>> { Some(b) }
/// Okurken anahtar yoksa dosya zaten açılamaz; yazarken yenisi oluşturulur
#[cfg(windows)]
fn seal(b: Vec<u8>) -> Result<Vec<u8>, String> { crate::vault::seal("oturumlar", b) }
#[cfg(windows)]
fn open(b: Vec<u8>) -> Option<Vec<u8>> { crate::vault::open("oturumlar", b) }

#[cfg(test)]
mod tests {
    use super::*;

    /// Süreli çerez ve localStorage geri gelir; oturumluk çerez, gizli bilgi kuralları ve gömülü sayfanın alanı bozulmaz
    #[test]
    fn logins_stay() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let ctx = || Arc::new(Ctx { net: net::Net::new("system"), fonts: crate::text::Fonts::load(), rt: rt.handle().clone(), js: true.into(), shelf: Default::default(), kutu: false });
        let f = std::env::temp_dir().join(format!("kizil-hatir-{}", std::process::id()));
        let _ = fs::remove_file(&f);
        let (u, sub) = (Url::parse("https://www.ornek.com.tr/a").unwrap(), Url::parse("https://alt.ornek.com.tr/").unwrap());
        let a = ctx();
        let k = Keep::start(f.clone(), a.clone(), true);
        for l in ["giris=1; Max-Age=9999; HttpOnly; Secure; Path=/", "dil=tr; Expires=Fri, 01 Jan 2055 00:00:00 GMT; Domain=ornek.com.tr; Path=/", "gecici=1", "eski=1; Expires=Thu, 01-Jan-2015 00:00:00 GMT"] { a.net.jar.lock().unwrap().set(&u, l) }
        a.keep(&("sekme ".into(), None), false, &u, "k".into(), Some("v".into()));
        a.keep(&("sekme ".into(), None), true, &u, "o".into(), Some("v".into()));
        a.keep(&("sekme ".into(), Some("baska.com".into())), false, &u, "g".into(), Some("v".into()));
        k.save();
        let b = ctx();
        let l = Keep::start(f.clone(), b.clone(), true);
        assert_eq!(b.net.jar.lock().unwrap().count(), 2);
        assert_eq!(b.net.jar.lock().unwrap().get(&sub, false, false), "dil=tr");
        assert_eq!(b.net.jar.lock().unwrap().script(&u), "dil=tr");
        assert_eq!(b.net.jar.lock().unwrap().get(&u, false, false), "giris=1; dil=tr");
        assert_eq!(b.seed(&("öteki ".into(), None), false, &u), [("k".to_string(), "v".to_string())]);
        assert_eq!(b.shelf.lock().unwrap().values().filter(|m| !m.is_empty()).count(), 1);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&f).unwrap().permissions()) & 0o777, 0o600);
        l.turn(false);
        assert!(!f.exists());
    }
}
