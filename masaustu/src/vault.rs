// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kayıtlı girişler. Tarayıcının kendi "dışa aktar" düğmesinin verdiği CSV'den okunur, diskte
//! Windows hesabına bağlı şifrelemeyle (DPAPI) durur ve yalnızca kullanıcı düğmeye basınca doldurulur.
use crate::store::host;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::PathBuf};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Login {
    pub host: String,
    pub https: bool,
    pub user: String,
    pub pass: String,
}

pub struct Vault {
    file: PathBuf,
    /// Bellekte yalnızca alan adı ve kullanıcı adı tutulur, şifre tutulmaz
    pub names: HashMap<String, Vec<String>>,
}

impl Vault {
    pub fn open(file: PathBuf) -> Self {
        let mut v = Self { file, names: HashMap::new() };
        v.index(&v.read().unwrap_or_default());
        v
    }
    fn index(&mut self, l: &[Login]) {
        self.names.clear();
        for x in l {
            self.names.entry(x.host.clone()).or_default().push(x.user.clone());
        }
    }
    fn read(&self) -> Option<Vec<Login>> {
        let Ok(b) = fs::read(&self.file) else { return Some(vec![]) };
        serde_json::from_slice(&open(&b)?).ok()
    }
    fn write(&mut self, l: &[Login]) -> Result<(), String> {
        let b = seal(&serde_json::to_vec(l).map_err(|e| e.to_string())?).ok_or("Windows şifreleyemedi")?;
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, b).and_then(|_| fs::rename(&tmp, &self.file)).map_err(|e| e.to_string())?;
        self.index(l);
        Ok(())
    }
    /// (yeni, güncellenen)
    pub fn import(&mut self, csv: &str) -> Result<(usize, usize), String> {
        let new = parse(csv)?;
        let mut all = self.read().ok_or("Kayıtlı şifreler okunamadı")?;
        let (mut added, mut changed) = (0, 0);
        for n in new {
            match all.iter_mut().find(|x| x.host == n.host && x.user == n.user) {
                Some(x) if x.pass == n.pass => {}
                Some(x) => {
                    *x = n;
                    changed += 1;
                }
                None => {
                    all.push(n);
                    added += 1;
                }
            }
        }
        self.write(&all)?;
        Ok((added, changed))
    }
    pub fn remove(&mut self, host: &str, user: &str) -> Result<(), String> {
        let mut all = self.read().ok_or("Kayıtlı şifreler okunamadı")?;
        all.retain(|x| x.host != host || x.user != user);
        self.write(&all)
    }
    pub fn clear(&mut self) {
        let _ = fs::remove_file(&self.file);
        self.names.clear();
    }
    /// Adresin alan adı birebir tutmalı; https ile kaydedilmiş giriş http sayfaya verilmez.
    pub fn get(&self, url: &str, i: usize) -> Option<Login> {
        let h = host(url);
        let l = self.read()?.into_iter().filter(|x| x.host == h).nth(i)?;
        (url.starts_with("https://") || !l.https).then_some(l)
    }
}

/// Tırnaklı alanları ve alan içindeki satır sonlarını destekleyen CSV okuyucu.
fn rows(s: &str) -> Vec<Vec<String>> {
    let (mut out, mut row, mut f, mut q) = (vec![], vec![], String::new(), false);
    let mut it = s.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => {
                f.push('"');
                it.next();
            }
            '"' => q = !q,
            ',' if !q => row.push(std::mem::take(&mut f)),
            '\r' if !q => {}
            '\n' if !q => {
                row.push(std::mem::take(&mut f));
                out.push(std::mem::take(&mut row));
            }
            c => f.push(c),
        }
    }
    if !f.is_empty() || !row.is_empty() {
        row.push(f);
        out.push(row);
    }
    out
}

pub fn parse(csv: &str) -> Result<Vec<Login>, String> {
    let mut r = rows(csv).into_iter();
    let head: Vec<String> = r.next().unwrap_or_default().iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |n: &str| head.iter().position(|h| h == n);
    let (Some(u), Some(n), Some(p)) = (col("url"), col("username"), col("password")) else {
        return Err("Bu bir şifre dosyası değil (url, username, password sütunları yok)".into());
    };
    Ok(r.filter_map(|x| {
        let (url, pass) = (x.get(u)?, x.get(p)?);
        let h = host(url);
        (!h.is_empty() && !pass.is_empty()).then(|| Login { host: h, https: url.starts_with("https://"), user: x.get(n).cloned().unwrap_or_default(), pass: pass.clone() })
    })
    .collect())
}

#[cfg(windows)]
use crate::win::{open, seal};
/// macOS: anahtar Anahtar Zinciri'nde, dosya ChaCha20-Poly1305 ile şifreli.
#[cfg(target_os = "macos")]
fn key() -> Option<ring::aead::LessSafeKey> {
    use ring::{aead, rand::SecureRandom};
    let k = security_framework::passwords::get_generic_password("Kizil", "logins").ok().filter(|k| k.len() == 32).or_else(|| {
        let mut k = [0u8; 32];
        ring::rand::SystemRandom::new().fill(&mut k).ok()?;
        security_framework::passwords::set_generic_password("Kizil", "logins", &k).ok()?;
        Some(k.to_vec())
    })?;
    Some(aead::LessSafeKey::new(aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &k).ok()?))
}
#[cfg(target_os = "macos")]
fn seal(b: &[u8]) -> Option<Vec<u8>> {
    use ring::{aead, rand::SecureRandom};
    let mut n = [0u8; 12];
    ring::rand::SystemRandom::new().fill(&mut n).ok()?;
    let mut d = b.to_vec();
    key()?.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(n), aead::Aad::empty(), &mut d).ok()?;
    Some([&n[..], &d].concat())
}
#[cfg(target_os = "macos")]
fn open(b: &[u8]) -> Option<Vec<u8>> {
    use ring::aead;
    let (n, d) = b.split_at_checked(12)?;
    let mut d = d.to_vec();
    Some(key()?.open_in_place(aead::Nonce::try_assume_unique_for_key(n).ok()?, aead::Aad::empty(), &mut d).ok()?.to_vec())
}
// Linux yalnızca geliştirme içindir; orada şifre kaydetmeyi testler dışında kapalı tut
#[cfg(target_os = "linux")]
fn seal(b: &[u8]) -> Option<Vec<u8>> {
    std::env::var_os("KIZIL_DATA").map(|_| b.to_vec())
}
#[cfg(target_os = "linux")]
fn open(b: &[u8]) -> Option<Vec<u8>> {
    Some(b.to_vec())
}

/// Sayfadaki giriş alanlarını dolduran betik. Değerler JSON olarak kaçışlanır.
pub fn script(l: &Login) -> String {
    include_str!("../assets/fill.js").replace("__LOGIN__", &serde_json::json!([l.user, l.pass]).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_and_match() {
        std::env::set_var("KIZIL_DATA", "x");
        let csv = "\u{feff}name,url,username,password,note\r\nGitHub,https://github.com/login,ali,\"a,\"\"b\",\r\nx,https://www.site.com/,veli,\"iki\nsatır\",\r\nboş,https://b.com/,u,,\r\nandroid,android://x@com.a/,u,p,\r\n";
        let l = parse(csv).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].pass.as_str(), l[1].pass.as_str(), l[1].host.as_str()), ("a,\"b", "iki\nsatır", "site.com"));
        assert!(parse("a,b\n1,2").is_err());
        let f = std::env::temp_dir().join("kizil-vault-test");
        let _ = fs::remove_file(&f);
        let mut v = Vault::open(f.clone());
        assert_eq!(v.import(csv).unwrap(), (2, 0));
        assert_eq!(v.import(&csv.replace("iki", "üç")).unwrap(), (0, 1));
        assert_eq!(v.get("https://github.com/x", 0).unwrap().user, "ali");
        assert!(v.get("http://github.com/", 0).is_none() && v.get("https://kotu.github.com/", 0).is_none() && v.get("https://github.com.kotu.com/", 0).is_none());
        let mut v = Vault::open(f);
        assert_eq!(v.names["github.com"], ["ali"]);
        v.remove("github.com", "ali").unwrap();
        assert!(v.get("https://github.com/", 0).is_none());
        v.clear();
    }
}
