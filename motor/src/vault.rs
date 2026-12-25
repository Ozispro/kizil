// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kayıtlı şifreler. Dosya ChaCha20-Poly1305 ile şifrelidir; anahtarı işletim sisteminin kasasında durur
//! (Windows Kimlik Bilgileri, macOS Anahtar Zinciri, Linux'ta masaüstünün anahtarlığı).
//! Kasa yoksa şifre kaydedilmez. Şifre yalnızca kullanıcı düğmeye basınca doldurulur.
use ring::{aead, rand::SecureRandom};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};
use url::Url;

#[derive(Clone, PartialEq, Debug)]
pub struct Login {
    pub host: String,
    pub https: bool,
    pub user: String,
    pub pass: String,
}

pub struct Vault {
    file: PathBuf,
    key: Option<aead::LessSafeKey>,
    /// Bellekte alan adı ve kullanıcı adı tutulur, şifre tutulmaz
    pub names: BTreeMap<String, Vec<String>>,
    /// Kayıtlar açılamadıysa nedeni
    pub fault: Option<String>,
}

/// http(s) adresinin "www." olmadan alan adı
pub fn host(u: &str) -> Option<String> {
    let u = Url::parse(u).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let h = u.host_str()?;
    Some(h.strip_prefix("www.").unwrap_or(h).to_string())
}

const LOCKED: &str = "Kayıtlı şifreler açılamadı; bilgisayarının şifre kasası kapalı ya da anahtarı silinmiş";

impl Vault {
    pub fn new(file: PathBuf) -> Self {
        Self { file, key: None, names: BTreeMap::new(), fault: None }
    }
    /// Kayıt varsa adları okur
    pub fn load(&mut self) {
        match self.read() { Ok(l) => self.index(&l), Err(e) => self.fault = Some(e) }
    }
    fn index(&mut self, l: &[Login]) {
        self.fault = None;
        self.names.clear();
        for x in l { self.names.entry(x.host.clone()).or_default().push(x.user.clone()) }
    }
    /// `new`: anahtar yoksa oluştur. Var olan dosyanın anahtarı kaybolduysa yenisi oluşturulmaz, dosya bozulmasın
    fn key(&mut self, new: bool) -> Result<&aead::LessSafeKey, String> {
        if self.key.is_none() {
            let k = safe("sifreler", new)?;
            self.key = Some(aead::LessSafeKey::new(aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &k).map_err(|_| LOCKED)?));
        }
        self.key.as_ref().ok_or_else(|| LOCKED.into())
    }
    fn read(&mut self) -> Result<Vec<Login>, String> {
        let b = match fs::read(&self.file) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.to_string()),
        };
        let (n, d) = b.split_at_checked(aead::NONCE_LEN).ok_or(LOCKED)?;
        let mut d = d.to_vec();
        let n = aead::Nonce::try_assume_unique_for_key(n).map_err(|_| LOCKED)?;
        let t = self.key(false)?.open_in_place(n, aead::Aad::empty(), &mut d).map_err(|_| LOCKED)?;
        let v: Value = serde_json::from_slice(t).map_err(|_| LOCKED)?;
        let s = |x: &Value| x.as_str().unwrap_or("").to_string();
        Ok(v.as_array().into_iter().flatten().map(|x| Login { host: s(&x[0]), https: x[1] == true, user: s(&x[2]), pass: s(&x[3]) }).collect())
    }
    fn write(&mut self, l: &[Login]) -> Result<(), String> {
        let v: Vec<Value> = l.iter().map(|x| json!([x.host, x.https, x.user, x.pass])).collect();
        let mut d = json!(v).to_string().into_bytes();
        let mut n = [0u8; aead::NONCE_LEN];
        ring::rand::SystemRandom::new().fill(&mut n).map_err(|_| "Rastgele sayı üretilemedi")?;
        let new = !self.file.exists();
        self.key(new)?.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(n), aead::Aad::empty(), &mut d).map_err(|_| "Şifrelenemedi")?;
        let tmp = self.file.with_extension("yeni");
        fs::write(&tmp, [&n[..], &d].concat()).and_then(|_| fs::rename(&tmp, &self.file)).map_err(|e| e.to_string())?;
        self.index(l);
        Ok(())
    }
    /// (yeni, güncellenen)
    pub fn add(&mut self, new: Vec<Login>) -> Result<(usize, usize), String> {
        let mut all = self.read()?;
        let (mut added, mut changed) = (0, 0);
        for n in new {
            match all.iter_mut().find(|x| x.host == n.host && x.user == n.user) {
                Some(x) if x.pass == n.pass => {}
                Some(x) => { *x = n; changed += 1 }
                None => { all.push(n); added += 1 }
            }
        }
        if added + changed > 0 { self.write(&all)? }
        Ok((added, changed))
    }
    pub fn remove(&mut self, host: &str, user: &str) -> Result<(), String> {
        let mut all = self.read()?;
        all.retain(|x| x.host != host || x.user != user);
        self.write(&all)
    }
    pub fn clear(&mut self) -> Result<(), String> {
        match fs::remove_file(&self.file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()), _ => {} }
        (self.fault, self.key) = (None, None);
        self.names.clear();
        Ok(())
    }
    pub fn find(&mut self, host: &str, user: &str) -> Result<Option<Login>, String> {
        Ok(self.read()?.into_iter().find(|x| x.host == host && x.user == user))
    }
    /// Alan adı birebir tutmalı; https ile kaydedilmiş giriş şifresiz sayfaya verilmez
    pub fn get(&mut self, url: &str, user: &str) -> Result<Option<Login>, String> {
        let Some(h) = host(url) else { return Ok(None) };
        Ok(self.find(&h, user)?.filter(|l| url.starts_with("https://") || !l.https))
    }
}

/// Sistem kasasındaki 32 baytlık anahtar
#[cfg(not(test))]
fn safe(name: &str, new: bool) -> Result<Vec<u8>, String> {
    let say = |e: keyring::Error| format!("Bilgisayarının şifre kasasına ulaşılamadı ({e})");
    let e = keyring::Entry::new(crate::surum::data(), name).map_err(say)?;
    match e.get_secret() {
        Ok(k) if k.len() == 32 => Ok(k),
        Ok(_) | Err(keyring::Error::NoEntry) if new => {
            let mut k = vec![0u8; 32];
            ring::rand::SystemRandom::new().fill(&mut k).map_err(|_| "Rastgele sayı üretilemedi")?;
            e.set_secret(&k).map_err(say)?;
            Ok(k)
        }
        Ok(_) | Err(keyring::Error::NoEntry) => Err(LOCKED.into()),
        Err(x) => Err(say(x)),
    }
}
#[cfg(test)]
fn safe(_: &str, _: bool) -> Result<Vec<u8>, String> {
    Ok(vec![7; 32])
}

/// Kasadaki `name` anahtarıyla kapatır: tek kullanımlık sayı, sonra şifreli veri
#[cfg(windows)]
pub fn seal(name: &str, mut d: Vec<u8>) -> Result<Vec<u8>, String> {
    let k = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &safe(name, true)?).map_err(|_| LOCKED)?);
    let mut n = [0u8; aead::NONCE_LEN];
    ring::rand::SystemRandom::new().fill(&mut n).map_err(|_| "Rastgele sayı üretilemedi")?;
    k.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(n), aead::Aad::empty(), &mut d).map_err(|_| "Şifrelenemedi")?;
    Ok([&n[..], &d].concat())
}
#[cfg(windows)]
pub fn open(name: &str, b: Vec<u8>) -> Option<Vec<u8>> {
    let k = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &safe(name, false).ok()?).ok()?);
    let (n, d) = b.split_at_checked(aead::NONCE_LEN)?;
    let mut d = d.to_vec();
    Some(k.open_in_place(aead::Nonce::try_assume_unique_for_key(n).ok()?, aead::Aad::empty(), &mut d).ok()?.to_vec())
}

/// Tırnaklı alanları ve alan içindeki satır sonlarını destekleyen CSV okuyucu
fn rows(s: &str) -> Vec<Vec<String>> {
    let (mut out, mut row, mut f, mut q) = (vec![], vec![], String::new(), false);
    let mut it = s.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => { f.push('"'); it.next(); }
            '"' => q = !q,
            ',' if !q => row.push(std::mem::take(&mut f)),
            '\r' if !q => {}
            '\n' if !q => { row.push(std::mem::take(&mut f)); out.push(std::mem::take(&mut row)) }
            c => f.push(c),
        }
    }
    if !f.is_empty() || !row.is_empty() { row.push(f); out.push(row) }
    out
}
/// Tarayıcıların "şifreleri dışa aktar" düğmesinin verdiği dosya
pub fn parse(csv: &str) -> Result<Vec<Login>, String> {
    let mut r = rows(csv).into_iter();
    let head: Vec<String> = r.next().unwrap_or_default().iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |n: &str| head.iter().position(|h| h == n);
    let (Some(u), Some(n), Some(p)) = (col("url"), col("username"), col("password")) else {
        return Err("Bu bir şifre dosyası değil (url, username, password sütunları yok)".into());
    };
    Ok(r.filter_map(|x| {
        let (url, pass) = (x.get(u)?, x.get(p)?);
        let h = host(url)?;
        (!pass.is_empty()).then(|| Login { host: h, https: url.starts_with("https://"), user: x.get(n).cloned().unwrap_or_default(), pass: pass.clone() })
    }).collect())
}
pub fn read_csv(p: &Path) -> Result<Vec<Login>, String> {
    if fs::metadata(p).map_err(|_| "Dosya bulunamadı")?.len() > 20 << 20 { return Err("Dosya çok büyük".into()) }
    parse(&String::from_utf8_lossy(&fs::read(p).map_err(|e| e.to_string())?))
}
/// Verilen klasörlerde duran şifre dosyaları (yalnızca ilk satırlarına bakılır)
pub fn csv_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    use std::io::Read;
    let mut out: Vec<PathBuf> = vec![];
    for d in dirs {
        for f in fs::read_dir(d).into_iter().flatten().flatten().take(5000) {
            let p = f.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")) || !p.is_file() || out.contains(&p) { continue }
            let mut b = vec![];
            if fs::File::open(&p).and_then(|f| f.take(400).read_to_end(&mut b)).is_ok() && parse(String::from_utf8_lossy(&b).lines().next().unwrap_or("")).is_ok() { out.push(p) }
        }
    }
    out.truncate(20);
    out
}

/// Sistem motorundaki sayfanın giriş alanlarını dolduran betik. Değerler JSON olarak kaçışlanır.
pub fn script(l: &Login) -> String {
    let j = |s: &str| json!(s).to_string();
    // Sırayla değil tek geçişte yerleştirilir: şifrenin içindeki "__PASS__" gibi bir yazı karışıklık çıkarmaz
    let mut out = String::new();
    let mut rest = include_str!("../assets/fill.js");
    for (k, v) in [("__HOST__", j(&l.host)), ("__TLS__", l.https.to_string()), ("__USER__", j(&l.user)), ("__PASS__", j(&l.pass))] {
        let (a, b) = rest.split_once(k).unwrap_or((rest, ""));
        out += a;
        out += &v;
        rest = b;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logins() {
        let csv = "\u{feff}name,url,username,password,note\r\nGitHub,https://github.com/login,ali,\"a,\"\"b\",\r\nx,https://www.site.com/,veli,\"iki\nsatır\",\r\nboş,https://b.com/,u,,\r\nandroid,android://x@com.a/,u,p,\r\n";
        let l = parse(csv).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].pass.as_str(), l[1].pass.as_str(), l[1].host.as_str()), ("a,\"b", "iki\nsatır", "site.com"));
        assert!(parse("a,b\n1,2").is_err());
        let d = std::env::temp_dir().join(format!("kizil-sifre-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("Sifreler.CSV"), csv).unwrap();
        fs::write(d.join("tablo.csv"), "ad,yaş\nx,1").unwrap();
        assert_eq!(csv_files(&[d.clone(), d.clone()]), [d.join("Sifreler.CSV")]);

        let f = d.join("sifreler.bin");
        let mut v = Vault::new(f.clone());
        assert_eq!(v.add(read_csv(&d.join("Sifreler.CSV")).unwrap()).unwrap(), (2, 0));
        assert_eq!(v.add(parse(&csv.replace("iki", "üç")).unwrap()).unwrap(), (0, 1));
        // Diskte açık yazı yok
        let raw = String::from_utf8_lossy(&fs::read(&f).unwrap()).into_owned();
        assert!(!raw.contains("github") && !raw.contains("ali"));
        let mut v = Vault::new(f.clone());
        v.load();
        assert_eq!(v.names["github.com"], ["ali"]);
        assert_eq!(v.get("https://www.github.com/x", "ali").unwrap().unwrap().pass, "a,\"b");
        for u in ["http://github.com/", "https://kotu.github.com/", "https://github.com.kotu.com/", "https://github.com@kotu.com/", "kizil:sifreler"] { assert!(v.get(u, "ali").unwrap().is_none(), "{u}") }
        v.remove("github.com", "ali").unwrap();
        assert!(v.get("https://github.com/", "ali").unwrap().is_none());
        // Bozulan dosyanın üstüne yazılmaz
        fs::write(&f, b"bozuk dosya, on iki bayttan uzun").unwrap();
        assert!(v.add(l).is_err() && fs::read(&f).unwrap().starts_with(b"bozuk"));
        v.clear().unwrap();
        assert!(!f.exists());
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn filler() {
        let s = script(&Login { host: "a.com".into(), https: true, user: "__PASS__".into(), pass: "x\"</script>\n__HOST__".into() });
        assert!(s.contains("h = \"a.com\"") && s.contains("user = \"__PASS__\"") && s.contains("pass = \"x\\\"</script>\\n__HOST__\""), "{s}");
        // Adres denetimi parolanın geçtiği yerden önce
        assert!(s.find("return;").unwrap() < s.find("pass =").unwrap());
    }
}
