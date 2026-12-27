// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Bilgisayardaki sayfalar (`index.html`). Kullanıcı bir sayfa dosyası açınca bulunduğu klasöre yalnızca bizim
//! bildiğimiz bir ad verilir (`http://….dosya.kizil/index.html`); sayfanın bağlantıları, stilleri, betikleri ve
//! kutusu internettekilerle aynı yoldan geçer. Arayüz ve kayıtlar her yerde `file://` adresini görür.
//!
//! Sınırlar: siteler bu adresleri açamaz. Sayfa yalnızca kendi klasöründeki sayfa, stil, betik, resim ve yazı
//! tiplerini gösterebilir, betikle okuyamaz (`net::Kind::Fetch` yazı tipi dışında geri çevrilir). Belgeler hiç verilmez.
use crate::net::{Kind, Req, Resp};
use std::{collections::HashMap, path::{Component, Path, PathBuf}, sync::Mutex};
use url::Url;

const END: &str = ".dosya.kizil";
static ROOTS: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

/// Verilen türler. Listede olmayan dosya, klasörde dursa da sayfaya verilmez
fn kind(p: &Path) -> Option<&'static str> {
    Some(match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html", "xhtml" | "xht" => "application/xhtml+xml", "css" => "text/css", "js" | "mjs" => "text/javascript",
        "png" => "image/png", "jpg" | "jpeg" | "jfif" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml", "bmp" => "image/bmp", "ico" => "image/x-icon", "avif" => "image/avif",
        "woff" => "font/woff", "woff2" => "font/woff2", "ttf" => "font/ttf", "otf" => "font/otf",
        _ => return None,
    })
}
fn page(p: &Path) -> bool { kind(p).is_some_and(|k| k.contains("html")) }

pub fn ours(u: &Url) -> bool { u.host_str().is_some_and(|h| h.ends_with(END)) }

/// Sayfanın erişebileceği en üst klasör: `../stil.css` çalışsın diye bir üstü, ama ev klasörü, Masaüstü ve İndirilenler gibi yerler değil
fn root(dir: &Path, home: Option<&Path>) -> PathBuf {
    let up = dir.parent().filter(|p| home.and_then(|h| p.strip_prefix(h).ok()).is_some_and(|r| r.components().count() >= 2));
    up.unwrap_or(dir).to_path_buf()
}
fn home() -> Option<PathBuf> { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).and_then(|p| p.canonicalize().ok()) }

/// Kullanıcının verdiği dosyanın sayfalara gösterilen adresi. Yalnızca arayüz çağırır
fn give(p: &Path) -> Option<Url> {
    let p = p.canonicalize().ok()?;
    let p = if p.is_dir() { ["index.html", "index.htm"].iter().map(|n| p.join(n)).find(|p| p.is_file())? } else { p };
    if !p.is_file() || !page(&p) { return None }
    let dir = root(p.parent()?, home().as_deref());
    let mut h: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for b in dir.to_string_lossy().bytes() { h = (h ^ b as u128).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b) }
    let name = format!("{h:032x}");
    let mut u = Url::parse(&format!("http://{name}{END}/")).ok()?;
    {
        let mut s = u.path_segments_mut().ok()?;
        s.clear();
        for c in p.strip_prefix(&dir).ok()?.components() { s.push(c.as_os_str().to_str()?); }
    }
    ROOTS.lock().unwrap().get_or_insert_default().insert(name, dir);
    Some(u)
}

/// Sayfa adresinin gösterdiği dosya; klasörünün dışına çıkamaz
fn place(u: &Url) -> Option<PathBuf> {
    let name = u.host_str()?.strip_suffix(END)?;
    let dir = ROOTS.lock().unwrap().as_ref()?.get(name)?.clone();
    let rel = PathBuf::from(crate::net::unpercent(u.path().trim_start_matches('/')));
    // Gizli dosyalar da verilmez
    if rel.components().any(|c| !matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.') && !n.to_string_lossy().contains(':'))) { return None }
    Some(dir.join(rel))
}

/// Kullanıcının yazdığı ya da işletim sisteminin verdiği yol: `file:///…`, `/home/…/index.html`, `C:\…\index.html`
pub fn typed(t: &str) -> Option<String> {
    let t = t.trim().trim_matches('"');
    // Windows'un uzun yol yazılışı
    let t = t.strip_prefix(r"\\?\").unwrap_or(t);
    let b = t.as_bytes();
    let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    if t.get(..5).is_some_and(|x| x.eq_ignore_ascii_case("file:")) { return Url::parse(t).ok().filter(|u| u.host_str().is_none()).map(|u| u.to_string()) }
    let p = Path::new(t);
    (p.is_absolute() && (drive || t.starts_with('/')) && p.exists()).then(|| Url::from_file_path(p).ok())?.map(|u| u.to_string())
}
/// Arayüzdeki `file://` adresinin sayfalara verilen karşılığı. Açılamayan dosya için boş klasörün adresi: sayfa nedenini söyler
pub fn live(u: &str) -> String {
    if !u.starts_with("file:") { return u.into() }
    let Ok(f) = Url::parse(u) else { return u.into() };
    // Ağdaki bilgisayarın dosyası istenmez: istek, Windows oturumunun bilgisini oraya gönderirdi
    let Some(mut x) = f.to_file_path().ok().filter(|_| f.host_str().is_none()).and_then(|p| give(&p)) else { return format!("http://yok{END}/?{}", f.path()) };
    x.set_query(f.query());
    x.set_fragment(f.fragment());
    x.to_string()
}
/// Sayfa adresinin arayüzde ve kayıtlarda görünen hâli
pub fn shown(u: &str) -> String {
    let Some(x) = Url::parse(u).ok().filter(ours) else { return u.into() };
    if x.host_str().is_some_and(|h| h.strip_suffix(END) == Some("yok")) { return format!("file://{}", x.query().unwrap_or("/")) }
    let Some(mut f) = place(&x).and_then(|p| Url::from_file_path(p).ok()) else { return u.into() };
    f.set_query(x.query());
    f.set_fragment(x.fragment());
    f.to_string()
}

pub fn serve(r: &Req) -> Result<Resp, String> {
    let no = |s: &str| Err(s.to_string());
    // Bu adresleri yalnızca kullanıcı ve aynı klasörün sayfaları ister
    if r.from.as_ref().is_some_and(|f| f.host_str() != r.url.host_str()) { return no("Siteler bilgisayardaki dosyaları açamaz.") }
    const GONE: &str = "Dosya bulunamadı ya da Kızıl bu türü açmıyor.";
    let Some(p) = place(&r.url) else { return no(GONE) };
    let p = if p.is_dir() { p.join("index.html") } else { p };
    // Kısayol klasörün dışını gösteriyorsa izlenmez
    let real = p.canonicalize().ok().filter(|p| r.url.host_str().and_then(|h| h.strip_suffix(END)).is_some_and(|n| ROOTS.lock().unwrap().as_ref().and_then(|l| l.get(n)).is_some_and(|d| p.starts_with(d))));
    let Some((p, t)) = real.and_then(|p| { let t = kind(&p)?; Some((p, t)) }) else { return no(GONE) };
    let fits = match r.kind { Kind::Page => t.contains("html") || t.starts_with("image/"), Kind::Fetch => t.starts_with("font/"), _ => true };
    if !fits { return no("Bilgisayardaki dosya betikle okunamaz.") }
    if std::fs::metadata(&p).map_or(true, |m| m.len() > 64 << 20) { return no("Dosya çok büyük.") }
    let Ok(body) = std::fs::read(&p) else { return no("Dosya okunamadı.") };
    Ok(Resp { url: r.url.clone(), status: 200, head: [("content-type".to_string(), t.to_string())].into(), body, file: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_pages() {
        // Windows'ta geçici klasör ev klasörünün derinindedir; orada bir üst klasör de verilir
        let base = if cfg!(windows) { Path::new(env!("CARGO_MANIFEST_DIR")).join("target") } else { std::env::temp_dir() };
        let d = base.join(format!("kizil-dosya-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("ödev 1/alt")).unwrap();
        for (n, b) in [("ödev 1/index.html", "<p>Ana"), ("ödev 1/stil.css", "p{}"), ("ödev 1/not.txt", "gizli"), ("ödev 1/.gizli.html", "x"), ("ödev 1/alt/index.html", "<p>Alt"), ("dis.html", "dış"), ("ödev 1/a.woff2", "y")] { std::fs::write(d.join(n), b).unwrap() }
        let path = |n: &str| d.canonicalize().unwrap().join(n);
        let f = typed(path("ödev 1/index.html").to_str().unwrap()).unwrap();
        assert!(f.starts_with("file:///"), "{f}");
        let u = Url::parse(&live(&format!("{f}?a=1#b"))).unwrap();
        assert!(ours(&u) && u.path() == "/index.html", "{u}");
        assert_eq!(shown(u.as_str()), format!("{f}?a=1#b"));
        let ask = |a: &str, kind: Kind, from: Option<&str>| serve(&Req { from: from.map(|f| Url::parse(f).unwrap()), ..Req::new(u.join(a).unwrap(), kind, None) }).map(|r| String::from_utf8(r.body).unwrap());
        let me = Some(u.as_str());
        assert_eq!(ask("", Kind::Page, None).unwrap(), "<p>Ana");
        assert_eq!(ask("stil.css", Kind::Style, me).unwrap(), "p{}");
        assert_eq!(ask("alt/", Kind::Page, me).unwrap(), "<p>Alt");
        assert_eq!(ask("a.woff2", Kind::Fetch, me).unwrap(), "y");
        for (a, k, from) in [("stil.css", Kind::Fetch, me), ("not.txt", Kind::Page, me), (".gizli.html", Kind::Page, me), ("../dis.html", Kind::Page, me), ("%2e%2e/dis.html", Kind::Page, me), ("%2E%2E%2Fdis.html", Kind::Page, me), ("index.html", Kind::Page, Some("https://kotu.com/")), ("stil.css", Kind::Image, Some("http://a.dosya.kizil/"))] { assert!(ask(a, k, from).is_err(), "{a}") }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(path("dis.html"), path("ödev 1/kisayol.html")).unwrap();
            assert!(ask("kisayol.html", Kind::Page, me).is_err());
        }
        assert!(Url::parse(&live("file:///yok/index.html")).is_ok_and(|u| ours(&u) && serve(&Req::new(u, Kind::Page, None)).is_err()));
        assert_eq!(shown(&live("file:///yok/a%20b.html")), "file:///yok/a%20b.html");
        assert!(typed("file://sunucu/pay/index.html").is_none() && live("file://sunucu/pay/index.html").starts_with("http://yok"));
        assert!(typed("ornek.com").is_none() && typed("/yok/yok.html").is_none() && typed("kedi").is_none());
        let h = Path::new("/home/a");
        for (d, r) in [("/home/a/Masaüstü", "/home/a/Masaüstü"), ("/home/a/Masaüstü/ders", "/home/a/Masaüstü/ders"), ("/home/a/Masaüstü/ders/alt", "/home/a/Masaüstü/ders"), ("/tmp/x/y", "/tmp/x/y")] { assert_eq!(root(Path::new(d), Some(h)), Path::new(r), "{d}") }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
