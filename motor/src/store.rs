// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ayarlar, yer imleri, geçmiş ve oturum (tek JSON dosyası). Çerez ve parola diske yazılmaz.
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

pub struct Store {
    dir: PathBuf,
    pub v: Value,
}
pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}
fn base() -> PathBuf {
    let b = if cfg!(windows) { std::env::var_os("LOCALAPPDATA").map(PathBuf::from) } else if cfg!(target_os = "macos") { Some(home().join("Library/Application Support")) } else { Some(home().join(".local/share")) };
    b.unwrap_or_else(std::env::temp_dir)
}
fn data() -> PathBuf {
    std::env::var_os("KIZIL_DATA").map_or_else(|| base().join("Kizil-Motor"), PathBuf::from)
}
/// Hata kaydı (`hata.txt`); 200 KB'ı geçince baştan başlar
pub fn log(m: &str) {
    use std::io::Write;
    let p = data().join("hata.txt");
    let big = fs::metadata(&p).is_ok_and(|m| m.len() > 200_000);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(!big).write(true).truncate(big).open(p) {
        let _ = writeln!(f, "{} {m}", crate::VERSION);
    }
}
impl Store {
    pub fn open() -> Self {
        let dir = data();
        let _ = fs::create_dir_all(&dir);
        let v = fs::read(dir.join("kizil.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        let mut s = Self { dir, v };
        // İlk açılışta öteki Kızıl'ın hızlı erişimi ve yer imleri alınır
        if s.v.get("marks").is_none() {
            let lib: Value = fs::read(base().join("Kizil").join("bookmarks.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            let mut out = vec![];
            fn walk(v: &Value, out: &mut Vec<Value>) {
                for n in v.as_array().into_iter().flatten() {
                    if let Some(u) = n["url"].as_str().filter(|u| u.starts_with("http")) {
                        if out.len() < 3000 && !out.iter().any(|o| o[0] == u) {
                            out.push(json!([u, n["name"].as_str().unwrap_or(u)]));
                        }
                    }
                    walk(&n["children"], out);
                }
            }
            walk(&lib["dial"], &mut out);
            walk(&lib["marks"], &mut out);
            if out.is_empty() {
                out = [["https://tr.wikipedia.org/wiki/Anasayfa", "Vikipedi"], ["https://html.duckduckgo.com/html/", "DuckDuckGo"], ["https://text.npr.org/", "NPR"], ["https://news.ycombinator.com/", "Hacker News"], ["https://lite.cnn.com/", "CNN Lite"], ["https://www.gutenberg.org/", "Gutenberg"], ["https://docs.python.org/tr/3/", "Python"], ["https://www.gnu.org/", "GNU"]].iter().map(|x| json!(x)).collect();
            }
            s.v["marks"] = json!(out);
        }
        s
    }
    pub fn save(&self) {
        let t = self.dir.join("kizil.json.yeni");
        // Önce yanına yaz, sonra değiştir: elektrik kesilse de eski dosya bozulmaz
        if fs::write(&t, self.v.to_string()).is_ok() {
            let _ = fs::rename(&t, self.dir.join("kizil.json"));
        }
    }
    pub fn str(&self, k: &str, d: &str) -> String {
        self.v[k].as_str().unwrap_or(d).to_string()
    }
    pub fn on(&self, k: &str, d: bool) -> bool {
        self.v[k].as_bool().unwrap_or(d)
    }
    /// (adres, ad)
    pub fn list(&self, k: &str) -> Vec<(String, String)> {
        self.v[k].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_str().unwrap_or("").to_string()))).collect()
    }
    pub fn marked(&self, u: &str) -> bool {
        self.v["marks"].as_array().is_some_and(|l| l.iter().any(|x| x[0] == u))
    }
    pub fn mark(&mut self, u: &str, name: &str) -> bool {
        let on = !self.marked(u);
        if let Some(l) = self.v["marks"].as_array_mut() {
            if on { l.push(json!([u, name])) } else { l.retain(|x| x[0] != u) }
        }
        self.save();
        on
    }
    pub fn visit(&mut self, u: &str, name: &str) {
        if !self.on("history", true) || !u.starts_with("http") {
            return;
        }
        if !self.v["visits"].is_array() {
            self.v["visits"] = json!([]);
        }
        if let Some(l) = self.v["visits"].as_array_mut() {
            l.retain(|x| x[0] != u);
            l.insert(0, json!([u, name]));
            l.truncate(1500);
        }
    }
}
