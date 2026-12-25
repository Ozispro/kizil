// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Dosya seçme penceresi. Sayfa bilgisayardaki dosyaları göremez: yalnızca kullanıcının burada seçtiklerinin adı ve içeriği gönderilir.
use crate::{net, page::{Doc, HEFTY}};
use std::path::PathBuf;

/// `accept` özelliğindeki uzantılar ve türler ("image/*", "application/pdf")
fn wanted(accept: &str) -> (Vec<String>, Vec<String>) {
    let (mut e, mut t) = (vec![], vec![]);
    for x in accept.split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()).take(100) {
        match x.strip_prefix('.') {
            Some(x) if !x.is_empty() && x.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_')) => e.push(x.to_string()),
            None if x.split_once('/').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a != "*") => t.push(x),
            _ => {}
        }
    }
    (e, t)
}

/// Pencereyi açar; seçim yapılınca `done` çağrılır, vazgeçilirse çağrılmaz
#[cfg(target_os = "linux")]
pub fn pick(_win: &winit::window::Window, accept: &str, multi: bool, done: impl Fn(Vec<PathBuf>) + 'static) {
    use gtk::prelude::*;
    thread_local! { static OPEN: std::cell::RefCell<Option<gtk::FileChooserNative>> = const { std::cell::RefCell::new(None) }; }
    // Aynı anda tek pencere
    if OPEN.with(|o| o.borrow().is_some()) || !gtk::is_initialized() { return }
    let d = gtk::FileChooserNative::new(Some("Dosya seç"), None::<&gtk::Window>, gtk::FileChooserAction::Open, Some("Aç"), Some("Vazgeç"));
    d.set_select_multiple(multi);
    let (e, t) = wanted(accept);
    if e.len() + t.len() > 0 {
        let f = gtk::FileFilter::new();
        f.set_name(Some("Sayfanın istediği dosyalar"));
        for x in &e { f.add_pattern(&format!("*.{x}")); f.add_pattern(&format!("*.{}", x.to_uppercase())) }
        for x in &t { f.add_mime_type(x) }
        d.add_filter(f);
        let f = gtk::FileFilter::new();
        f.set_name(Some("Bütün dosyalar"));
        f.add_pattern("*");
        d.add_filter(f);
    }
    d.connect_response(move |d, r| {
        let l = d.filenames();
        d.hide();
        if r == gtk::ResponseType::Accept && !l.is_empty() { done(l) }
        // Pencere kendi olayının içinde silinmesin
        gtk::glib::idle_add_local_once(|| OPEN.with(|o| drop(o.borrow_mut().take())));
    });
    d.show();
    OPEN.with(|o| *o.borrow_mut() = Some(d));
}
/// GTK penceresi açık mı? Açıkken olayları sık sık işlenmelidir
#[cfg(target_os = "linux")]
pub fn open() -> bool { gtk::is_initialized() && gtk::Window::list_toplevels().iter().any(|w| gtk::prelude::WidgetExt::is_visible(w)) }
#[cfg(not(target_os = "linux"))]
pub fn open() -> bool { false }

#[cfg(not(target_os = "linux"))]
pub fn pick(win: &winit::window::Window, accept: &str, multi: bool, done: impl Fn(Vec<PathBuf>) + Send + 'static) {
    let (mut e, t) = wanted(accept);
    for x in &t { e.extend(EXTS.iter().filter(|e| fits(x, net::type_of(&format!("a.{e}")))).map(|e| e.to_string())) }
    let mut d = rfd::FileDialog::new().set_title("Dosya seç").set_parent(win);
    if !e.is_empty() { d = d.add_filter("Sayfanın istediği dosyalar", &e).add_filter("Bütün dosyalar", &["*"]) }
    let go = move || if let Some(l) = if multi { d.pick_files() } else { d.pick_file().map(|f| vec![f]) } { done(l) };
    // macOS pencereyi yalnızca ana iş parçacığında açar; Windows'ta sayfalar bu sırada çalışmayı sürdürür
    if cfg!(target_os = "macos") { go() } else { std::thread::spawn(go); }
}
#[cfg(any(test, not(target_os = "linux")))]
const EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "svg", "bmp", "avif", "heic", "ico", "tif", "tiff", "mp4", "m4v", "webm", "mov", "mkv", "avi", "mp3", "wav", "ogg", "m4a", "flac", "aac", "txt", "csv", "html", "htm", "css", "js", "json", "xml", "md", "rtf", "pdf", "zip", "rar", "7z", "gz", "epub", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp"];
#[cfg(any(test, not(target_os = "linux")))]
fn fits(want: &str, t: &str) -> bool { want == t || want.strip_suffix('*').is_some_and(|w| w.ends_with('/') && t.starts_with(w)) }

/// Seçilen dosyaları okur; ikinci değer: toplamı sınırı aşıyor
pub fn read(l: &[PathBuf]) -> (Vec<Doc>, bool) {
    use std::io::Read;
    let (mut o, mut left) = (vec![], HEFTY as u64);
    for p in l {
        let Ok(f) = std::fs::File::open(p) else { continue };
        let Ok(m) = f.metadata() else { continue };
        if !m.is_file() { continue }
        let mut data = vec![];
        if f.take(left + 1).read_to_end(&mut data).is_err() { continue }
        if data.len() as u64 > left { return (vec![], true) }
        left -= data.len() as u64;
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_millis() as f64);
        o.push(Doc { kind: net::type_of(&name).into(), name, time, data });
    }
    (o, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted() {
        assert_eq!(wanted(".PDF, image/*,application/pdf,*/*, .a/b"), (vec!["pdf".to_string()], vec!["image/*".to_string(), "application/pdf".into()]));
        let l: Vec<_> = EXTS.iter().filter(|e| fits("image/*", net::type_of(&format!("a.{e}")))).collect();
        assert!(l.contains(&&"png") && !l.contains(&&"pdf"));
        assert!(EXTS.iter().all(|e| !net::type_of(&format!("a.{e}")).is_empty()));
    }
    #[test]
    fn reads() {
        let d = std::env::temp_dir().join(format!("kizil-secici-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("ödev.txt"), "merhaba").unwrap();
        let (l, big) = read(&[d.join("ödev.txt"), d.join("yok"), d.clone()]);
        assert!(!big && l.len() == 1 && l[0].name == "ödev.txt" && l[0].kind == "text/plain" && l[0].data == b"merhaba" && l[0].time > 0.0);
        std::fs::File::create(d.join("dev")).unwrap().set_len(HEFTY as u64 + 1).unwrap();
        assert!(read(&[d.join("dev")]).1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
