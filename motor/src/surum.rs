// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Özel sürümler: aynı program, başka ad ve görünüm. Farkı, program dosyasının sonuna eklenen küçük bir JSON bölümü taşır
//! (`dosya + JSON + JSON'un boyu + MARK`). Güncelleme yayındaki aynı dosyayı indirir, bölümü ona aktarır (`carry`);
//! özel sürümün kendisi hiçbir yerde yayınlanmaz. Bölümü olmayan program bildiğimiz Kızıl'dır.
use crate::page::html_escape as e;
use serde_json::Value;
use std::{fs, io::{self, Read, Seek, SeekFrom, Write}, path::Path, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, OnceLock}};

/// Yeni programın özel sürümleri tanıdığı da bu yazının içinde geçmesinden anlaşılır; derleyici onu parçalamasın diye `mark` ile okunur
static MARK: [u8; 16] = *b"KIZIL-OZEL-SURUM";
fn mark() -> &'static [u8; 16] { std::hint::black_box(&MARK) }
const MAX: u64 = 1 << 20;

/// Dosyanın sonundaki özel bölüm, olduğu gibi
fn tail(p: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut f = fs::File::open(p)?;
    let len = f.metadata()?.len();
    if len < 24 { return Ok(None) }
    f.seek(SeekFrom::End(-24))?;
    let mut end = [0; 24];
    f.read_exact(&mut end)?;
    let (n, end_mark) = end.split_at(8);
    let n = u64::from_le_bytes(n.try_into().unwrap_or_default());
    if end_mark != mark() || n > MAX || n + 24 > len { return Ok(None) }
    f.seek(SeekFrom::End(-24 - n as i64))?;
    let mut b = vec![0; n as usize + 24];
    f.read_exact(&mut b)?;
    Ok(Some(b))
}
/// `from` özel sürümse bölümünü `to` dosyasının sonuna ekler. Özel sürümleri tanımayan program kabul edilmez: güncellenince sıradan Kızıl'a dönerdi
pub fn carry(from: &Path, to: &Path) -> io::Result<()> {
    let Some(t) = tail(from)? else { return Ok(()) };
    if !fs::read(to)?.windows(MARK.len()).any(|w| w == mark()) { return Err(io::Error::other("yeni sürüm bu özel sürümü desteklemiyor")) }
    let mut f = fs::OpenOptions::new().append(true).open(to)?;
    f.write_all(&t)?;
    f.sync_all()
}

fn skin() -> Option<&'static Value> {
    static V: OnceLock<Option<Value>> = OnceLock::new();
    V.get_or_init(|| {
        let b = tail(&std::env::current_exe().ok()?).ok()??;
        serde_json::from_slice(&b[..b.len() - 24]).ok().filter(Value::is_object)
    }).as_ref()
}
pub fn special() -> bool { skin().is_some() }
fn text(key: &str, plain: &'static str) -> &'static str {
    skin().and_then(|v| v[key].as_str()).unwrap_or(plain)
}
pub fn name() -> &'static str { text("ad", "Kızıl") }
/// Ekranda ve yayın başlığında görünen ad. Güncelleyici yalnızca üç sayılı sürüm kabul ettiği için dosyalarda sürüm numarası yazar
pub const SHOWN: &str = "0.5.0 Hotfix #1";
/// Ekranda görünen sürüm. Dosyalara yazılan ve karşılaştırılan sürüm her zaman `crate::VERSION`
pub fn version() -> &'static str {
    static V: OnceLock<String> = OnceLock::new();
    V.get_or_init(|| match text("sade", "") { "" => format!("Kizil V.{SHOWN}"), n => format!("{n} V.{}", env!("CARGO_PKG_VERSION")) })
}
/// Veri klasörünün ve anahtarlıktaki kaydın adı: özel sürüm sıradan Kızıl'la aynı bilgisayarda durabilir
pub fn data() -> &'static str { text("veri", "Kizil-Motor") }
/// Pencere sınıfı; .desktop dosyasındaki StartupWMClass ile aynı olmalı
#[cfg(target_os = "linux")]
pub fn class() -> &'static str { text("sinif", "kizil") }
/// Özel sürümün logosu da programla gelir: kurulu olanlar güncellenince görür. Satırları logo.svg ile aynı sırada (bkz. intro.rs)
pub fn logo() -> &'static str { if special() { BLUE } else { include_str!("../assets/logo.svg") } }
const BLUE: &str = include_str!("../assets/logo-ozel.svg");
/// Boş arama kutusunda yazan
pub fn hint() -> &'static str { text("kutu", "Ara ya da adres yaz") }
/// Başlangıç sayfasının üst rengi
pub fn sky() -> &'static str { text("gok", "#26101a") }
/// Kendi motorumuzun ekranda görünen adı
pub fn own() -> &'static str { text("motor", crate::web::OWN) }
/// Motorun adı ve sürümü birlikte
pub fn engine() -> String {
    match text("motor_uzun", "") { "" => format!("{} {}", crate::web::OWN, crate::ENGINE), t => t.into() }
}
/// Seçilebilen vurgu renkleri. Mor yok: o gizli sekmenin rengi
pub const COLORS: [(&str, &str, [u8; 3]); 7] = [
    ("", "Kızıl", [255, 51, 85]), ("mavi", "Mavi", [47, 116, 240]), ("yesil", "Yeşil", [22, 146, 92]), ("turuncu", "Turuncu", [214, 92, 24]), ("pembe", "Pembe", [214, 56, 142]), ("turkuaz", "Turkuaz", [12, 138, 158]), ("gri", "Gri", [104, 108, 128]),
];
static ACCENT: AtomicUsize = AtomicUsize::new(0);
pub fn set_accent(k: &str) { ACCENT.store(COLORS.iter().position(|c| c.0 == k).unwrap_or(0), Relaxed) }
pub fn accent() -> [u8; 3] { COLORS[ACCENT.load(Relaxed) % COLORS.len()].2 }
pub fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
/// Kendi sayfalarımızdaki kızıl tonları seçilen renge çevirir
fn paint(html: String, c: [u8; 3]) -> String {
    let mix = |to: f32, p: f32| hex(c.map(|v| (v as f32 * p + to * (1.0 - p)) as u8));
    html.replace("#ff3355", &hex(c)).replace("#ff6b84", &mix(255.0, 0.62)).replace("#2a1119", &mix(14.0, 0.17)).replace("#26101a", &mix(15.0, 0.13))
}
/// Kendi sayfalarımızda motorun adı ve vurgu rengi
pub fn dress(html: String) -> String {
    let html = if ACCENT.load(Relaxed) == 0 { html } else { paint(html, accent()) };
    if own() == crate::web::OWN { html } else { html.replace(own(), crate::web::OWN).replace(crate::web::OWN, own()) }
}

fn notes(v: &Value) -> impl Iterator<Item = &Value> {
    v["konular"].as_array().into_iter().flatten()
}
fn note(id: &str) -> Option<(&'static Value, &'static Value)> {
    let v = skin()?;
    notes(v).find(|n| n["id"] == id).map(|n| (v, n))
}
const CSS: &str = "<style>.kose{display:flex;flex-wrap:wrap;gap:14px;max-width:900px;margin:18px auto 30px}.kose div{flex:1;min-width:250px;background:#10222b;border:1px solid #1d4250;border-radius:14px;padding:14px 18px;text-align:left}.kose h2{font-size:14px;margin:0 0 6px;color:#5fd6e6}.kose p{color:#d5e3e8;margin:4px 0;font-size:14px}</style>";
fn corners(v: &Value, n: &Value) -> String {
    let s = |v: &Value, k: &str| e(v[k].as_str().unwrap_or_default());
    let q: String = url::form_urlencoded::byte_serialize(n["ara"].as_str().unwrap_or_default().as_bytes()).collect();
    format!("{CSS}<div class=\"kose\"><div><h2>{}</h2><p><b>{}</b></p><p>{}</p><p><a href=\"kizil:ara?q={q}\">\"{}\" ara</a></p></div><div><h2>{}</h2><p><b>{}</b>: {}</p><p>{}</p></div></div>",
        s(v, "kose1"), s(n, "baslik"), s(n, "bilgi"), s(n, "ara"), s(v, "kose2"), s(n, "en"), s(n, "tr"), s(n, "cumle"))
}
/// Kılavuz konusunun kutusundaki kısa başlık
pub fn small(id: &str) -> String {
    note(id).and_then(|(_, n)| n["baslik"].as_str()).map_or(String::new(), |t| format!("<small style=\"display:block;color:#5fd6e6\">{}</small>", e(t)))
}
/// Kılavuz konusunun altındaki köşeler
pub fn lesson(id: &str) -> String {
    note(id).map_or(String::new(), |(v, n)| corners(v, n))
}
/// Başlangıç sayfasındaki köşe; `n` her açılışta bir artar, köşeler sırayla döner
pub fn turn(n: u64) -> String {
    let Some(v) = skin() else { return String::new() };
    // Bu sürümde olmayan bir özelliğin köşesi çıkmaz
    let l: Vec<&Value> = notes(v).filter(|n| crate::guide::TOPICS.iter().any(|t| n["id"] == t.id)).collect();
    if l.is_empty() { String::new() } else { format!("<div style=\"padding:0 24px\">{}</div>", corners(v, l[(n % l.len() as u64) as usize])) }
}
/// Kısayolların altındaki ek köşeler. İçerik programla gelir, başlıkların önündeki ad özel bölümden: eski bölümlü kurulum da güncellenince görür
pub fn more(n: u64) -> String {
    let Some(v) = skin() else { return String::new() };
    // Türkiye saati
    let days = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| (t.as_secs() + 3 * 3600) / 86400);
    let s = |k: &str| e(v[k].as_str().unwrap_or_default());
    format!("<div style=\"padding:0 24px\">{}</div>", invite(n) + &extra(&s("kose1"), &s("kose2"), n, days))
}
/// İki kapılı uzun bir araba, yandan
const CAR: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"60\" viewBox=\"0 0 200 60\" style=\"float:right;margin:4px 0 0 14px\"><path d=\"M6 43C4 36 7 31 14 29L62 24C76 13 92 8 112 8C132 8 148 14 162 23L188 27C194 29 196 34 195 43L190 46H10Z\" fill=\"#2f7fd6\"/><path d=\"M72 24C83 16 94 12 109 12V25ZM114 12C129 12 141 16 152 24L114 25Z\" fill=\"#0d1a22\"/><path d=\"M111 26V44M20 36H180\" fill=\"none\" stroke=\"#1d5596\" stroke-width=\"1.4\"/><path d=\"M9 33L20 31V35L8 36ZM186 30H194V34H187Z\" fill=\"#ffe9a8\"/><circle cx=\"42\" cy=\"45\" r=\"12\" fill=\"#0b0b10\"/><circle cx=\"42\" cy=\"45\" r=\"7\" fill=\"#aeb8c4\"/><circle cx=\"158\" cy=\"45\" r=\"12\" fill=\"#0b0b10\"/><circle cx=\"158\" cy=\"45\" r=\"7\" fill=\"#aeb8c4\"/></svg>";
const POOL: &str = include_str!("../assets/koseler.txt");
fn pool(kind: &str) -> Vec<Vec<&'static str>> {
    POOL.lines().filter_map(|l| l.split_once('|')).filter(|(k, _)| *k == kind).map(|(_, r)| r.split('|').collect()).collect()
}
/// 1 Ocak 1970'ten bu yana geçen günün ayı ve günü
fn month_day(days: u64) -> (u64, u64) {
    let doe = (days + 719_468) % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let m = (5 * doy + 2) / 153;
    (if m < 10 { m + 3 } else { m - 9 }, doy - (153 * m + 2) / 5 + 1)
}
fn extra(left: &str, right: &str, n: u64, days: u64) -> String {
    const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    let pick = |k: &str| { let l = pool(k); l[(n % l.len() as u64) as usize].iter().map(|t| e(t)).collect::<Vec<_>>() };
    let (m, d) = month_day(days);
    let today = format!("{m:02}-{d:02}");
    // Bugünün olayı yoksa en son geçen; yılın başında aralığa döner
    let l = pool("T");
    let t = l.iter().filter(|t| t[0] <= &today[..]).max_by_key(|t| t[0]).or(l.iter().max_by_key(|t| t[0])).unwrap();
    let month = t[0][..2].parse::<usize>().map_or("", |m| MONTHS[m - 1]);
    let (q, idiom, say, car) = (pick("S"), pick("D"), pick("C"), pick("A"));
    format!("{CSS}<div class=\"kose\"><div><h2>{left}: {}</h2><p><b>{} {month} {}, {}</b></p><p>{}</p>{}</div><div><h2>{right}: deyim</h2><p><b>{}</b>: {}</p><p>{}</p>{}</div></div><div class=\"kose\"><div>{CAR}<h2>{right}: 8'li BMW'ler</h2><p><b>{}</b></p><p><b>{}</b>: {}</p>{}</div></div>",
        if t[0] == today { "tarihte bugün" } else { "tarihte bu günlerde" }, t[0][3..].trim_start_matches('0'), t[1], e(t[2]), e(t[3]), open(&format!("Bil bakalım: {}", q[0]), &q[1]),
        idiom[0], idiom[1], idiom[2], open(&format!("İngilizcesi ne: {}", say[0]), &say[1]),
        car[0], car[2], car[3], open("Türkçesi ne?", &car[1])) + &pair(left, right, n)
}
/// Tarihte hangisi önce, İngilizcede sık yapılan yanlış ve düzensiz fiil
fn pair(left: &str, right: &str, n: u64) -> String {
    let pick = |k: &str| { let l = pool(k); l[(n % l.len() as u64) as usize].iter().map(|t| e(t)).collect::<Vec<_>>() };
    let (o, y, f) = (pick("O"), pick("Y"), pick("F"));
    let year = |i: usize| o[i].parse::<u16>().unwrap_or(0);
    let (a, b) = if year(1) < year(3) { (0, 2) } else { (2, 0) };
    format!("<div class=\"kose\"><div><h2>{left}: hangisi önce?</h2><p><b>{}</b></p><p><b>{}</b></p>{}</div><div><h2>{right}: sık yapılan yanlış</h2><p><s style=\"color:#8fa3ab\">{}</s></p>{}{}</div></div>",
        o[0], o[2], open("Yanıtı gör", &format!("Önce {} ({}), sonra {} ({})", o[a], o[a + 1], o[b], o[b + 1])),
        y[0], open("Doğrusu ne?", &format!("{}</b></p><p><b>{}", y[1], y[2])), open(&format!("2. ve 3. hâli ne: {} ({})", f[0], f[3]), &format!("{}, {}, {}", f[0], f[1], f[2])))
}
/// Dokununca yanıtı açılan soru
fn open(ask: &str, a: &str) -> String {
    format!("<details><summary style=\"color:#ff7a90;font-size:14px;cursor:pointer\">{ask}</summary><p><b>{a}</b></p></details>")
}
/// Yarışmada kaç soru sorulur
const ROUNDS: u64 = 10;
/// Yarışmanın soruları: (soru, yanıt)
fn questions(history: bool) -> Vec<(String, String)> {
    if history { return pool("S").iter().map(|l| (e(l[0]), e(l[1]))).collect() }
    let mut l: Vec<_> = pool("D").iter().map(|l| (format!("\"{}\" ne demek?", e(l[0])), e(l[1]))).collect();
    l.extend(pool("C").iter().map(|l| (format!("İngilizcesi ne? {}", e(l[0])), e(l[1]))));
    l.extend(pool("Y").iter().map(|l| (format!("Yanlışı düzelt: {}", e(l[0])), e(l[1]))));
    l.extend(pool("F").iter().map(|l| (format!("\"{}\" fiilinin 2. ve 3. hâli ne?", e(l[0])), format!("{}, {}", e(l[1]), e(l[2])))));
    l
}
/// Başlangıç sayfasındaki yarışma kutusu; `n` her açılışta başka sorularla başlatır
fn invite(n: u64) -> String {
    let go = |d: &str, t: &str, c: &str| format!("<a class=\"btn\" style=\"background:{c};margin:8px 8px 0 0\" href=\"kizil:yarisma?ders={d}&amp;tohum={n}\">{t}</a>");
    format!("{CSS}<div class=\"kose\"><div><h2>Sınıf yarışması</h2><p>İki takım, {ROUNDS} soru. Tahtada dokunarak oynanır.</p><p>{}{}</p></div></div>", go("tarih", "Tarih yarışması", "#d92648"), go("ingilizce", "İngilizce yarışması", "#1478ad"))
}
/// İki takımlı sınıf yarışması. Betik yok: sıra ve puanlar adreste durur, geri düğmesi yanlış basılan puanı da geri alır
pub fn contest(q: &std::collections::HashMap<String, String>) -> Option<String> {
    let v = skin()?;
    let s = |k: &str| e(v[k].as_str().unwrap_or_default());
    Some(board(&[s("kose1"), s("kose2")], q))
}
fn board(names: &[String; 2], q: &std::collections::HashMap<String, String>) -> String {
    let num = |k: &str, max: u64| q.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0).min(max);
    let history = q.get("ders").is_none_or(|d| d != "ingilizce");
    let (seed, at, red, blue) = (num("tohum", 1 << 40), num("soru", ROUNDS), num("kirmizi", ROUNDS), num("mavi", ROUNDS));
    let to = |seed: u64, at: u64, red: u64, blue: u64, show: &str| format!("kizil:yarisma?ders={}&amp;tohum={seed}&amp;soru={at}&amp;kirmizi={red}&amp;mavi={blue}{show}", if history { "tarih" } else { "ingilizce" });
    let link = |u: String, t: &str, c: &str| format!("<a class=\"btn\" style=\"background:{c}\" href=\"{u}\">{t}</a>");
    let l = questions(history);
    let len = l.len() as u64;
    // Adım uzunlukla aralarında asalsa bir yarışmada soru yinelenmez
    let gcd = |mut a: u64, mut b: u64| { while b > 0 { (a, b) = (b, a % b) } a };
    let step = (len * 3 / 8..).find(|n| gcd(*n, len) == 1).unwrap_or(1);
    let body = if at >= ROUNDS {
        let end = match red.cmp(&blue) { std::cmp::Ordering::Greater => "Kırmızı takım kazandı!", std::cmp::Ordering::Less => "Mavi takım kazandı!", _ => "Berabere!" };
        format!("<p class=\"s\">{end}</p><div class=\"b\">{}<a class=\"btn g\" href=\"kizil:baslat\">Bitir</a></div>", link(to(seed + ROUNDS, 0, 0, 0, ""), "Yeniden oyna", "#17866b"))
    } else {
        let (ask, answer) = &l[((seed * ROUNDS + at) % len * step % len) as usize];
        let rest = if q.contains_key("yanit") {
            let next = |r: u64, b: u64| to(seed, at + 1, red + r, blue + b, "");
            format!("<p class=\"y\">{answer}</p><p>Kim bildi?</p><div class=\"b\">{}{}{}</div>", link(next(1, 0), "Kırmızı takım", "#d92648"), link(next(0, 1), "Mavi takım", "#1478ad"), link(next(0, 0), "Kimse bilemedi", "#3a3a48"))
        } else { format!("<p class=\"y\">&nbsp;</p><p>Önce takımlar yanıtlasın.</p><div class=\"b\">{}</div>", link(to(seed, at, red, blue, "&amp;yanit=1"), "Yanıtı göster", "#17866b")) };
        format!("<p>Soru {} / {ROUNDS}</p><p class=\"s\">{ask}</p>{rest}", at + 1)
    };
    format!("<style>.wrap{{text-align:center}}.p{{display:flex;gap:16px;margin:18px 0 26px}}.p div{{flex:1;border-radius:16px;padding:12px;color:#fff;font-size:18px}}.p b{{display:block;font-size:52px;line-height:1.15}}.s{{font-size:32px;line-height:1.35;color:#fff;margin:14px 0}}.y{{font-size:28px;color:#6fe0b8;font-weight:600;margin:18px 0;min-height:42px}}.b{{display:flex;flex-wrap:wrap;gap:14px;justify-content:center;margin:20px 0}}.b .btn{{font-size:20px;padding:16px 28px;border-radius:14px}}</style>
<div class=\"wrap\"><span class=\"tag\">{}</span><h1>{} yarışması</h1><div class=\"p\"><div style=\"background:#a81c38\">Kırmızı takım<b>{red}</b></div><div style=\"background:#125f8c\">Mavi takım<b>{blue}</b></div></div>{body}</div>",
        names[!history as usize], if history { "Tarih" } else { "İngilizce" })
}
/// Özel sürüm hazırlama aracı: `--ozel bolum.json program cikti`
pub fn make(a: &[String]) -> io::Result<()> {
    let [json, from, to] = a else { return Err(io::Error::other("--ozel bolum.json program cikti")) };
    let v = serde_json::from_slice::<Value>(&fs::read(json)?)?;
    // Eksik köşe ekranda boş kutu bırakır
    for t in crate::guide::TOPICS {
        let n = notes(&v).find(|n| n["id"] == t.id).ok_or_else(|| io::Error::other(format!("konu yok: {}", t.id)))?;
        for k in ["baslik", "bilgi", "ara", "en", "tr", "cumle"] {
            if n[k].as_str().is_none_or(str::is_empty) { return Err(io::Error::other(format!("{}: {k} boş", t.id))) }
        }
    }
    if tail(Path::new(from))?.is_some() { return Err(io::Error::other("bu program zaten özel sürüm")) }
    let mut b = serde_json::to_vec(&v)?;
    let n = b.len() as u64;
    if n > MAX { return Err(io::Error::other("bölüm çok büyük")) }
    b.extend(n.to_le_bytes());
    b.extend(mark());
    fs::copy(from, to)?;
    fs::OpenOptions::new().append(true).open(to)?.write_all(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries() {
        let d = std::env::temp_dir().join(format!("kizil-ozel-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (json, plain, mine, new) = (d.join("b.json"), d.join("sade"), d.join("ozel"), d.join("yeni"));
        let body = [b"program ".as_slice(), &MARK, b" kod"].concat();
        fs::write(&plain, &body).unwrap();
        let topics: Vec<Value> = crate::guide::TOPICS.iter().map(|t| serde_json::json!({"id": t.id, "baslik": "a", "bilgi": "b", "ara": "c", "en": "d", "tr": "e", "cumle": "f"})).collect();
        let args = |f: &Path, t: &Path| [&json, f, t].map(|p: &Path| p.to_string_lossy().into_owned()).to_vec();
        fs::write(&json, serde_json::json!({"ad": "Kızıl DENEME", "konular": topics[1..]}).to_string()).unwrap();
        assert!(make(&args(&plain, &mine)).is_err(), "eksik konu");
        fs::write(&json, serde_json::json!({"ad": "Kızıl DENEME", "konular": topics}).to_string()).unwrap();
        make(&args(&plain, &mine)).unwrap();
        assert!(make(&args(&mine, &new)).is_err(), "iki bölüm eklenmez");
        assert!(tail(&plain).unwrap().is_none());
        // Bölüm yeni sürüme bir kez geçer, program baytları değişmez
        let t = tail(&mine).unwrap().unwrap();
        fs::write(&new, &body).unwrap();
        carry(&mine, &new).unwrap();
        assert_eq!(tail(&new).unwrap().unwrap(), t);
        assert_eq!(fs::read(&new).unwrap(), [body.clone(), t].concat());
        // Sıradan sürümün dosyasına dokunulmaz, bölümü tanımayan sürüm kurulmaz
        fs::write(&new, "eski program, bölümü tanımaz").unwrap();
        carry(&plain, &new).unwrap();
        assert!(carry(&mine, &new).is_err());
        assert_eq!(fs::read(&new).unwrap(), "eski program, bölümü tanımaz".as_bytes());
        // Bozuk uzunluk
        fs::write(&new, [b"x".as_slice(), &u64::MAX.to_le_bytes(), &MARK].concat()).unwrap();
        assert!(tail(&new).unwrap().is_none());
        assert!(!special() && turn(0).is_empty());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn corner_pool() {
        assert_eq!([0, 59, 20_812, 11_016].map(month_day), [(1, 1), (3, 1), (12, 25), (2, 29)]);
        for (k, n) in [("T", 4), ("S", 2), ("D", 3), ("C", 2), ("A", 4), ("O", 4), ("Y", 3), ("F", 4)] {
            assert!(pool(k).len() > 9 && pool(k).iter().all(|l| l.len() == n && l.iter().all(|t| !t.is_empty())), "{k}");
        }
        assert!(pool("T").windows(2).all(|w| w[0][0] < w[1][0]) && pool("T").iter().all(|t| t[0].len() == 5));
        assert!(POOL.lines().all(|l| l.starts_with('#') || ["T|", "S|", "D|", "C|", "A|", "O|", "Y|", "F|"].iter().any(|k| l.starts_with(k))));
        let h = extra("Sol", "Sağ", 0, 20_812);
        assert!(h.contains("Sol: tarihte bugün") && h.contains("25 Aralık 1921"));
        assert!(extra("", "", 0, 20_813).contains("tarihte bu günlerde"));
        // Her gün ve her açılışta bir köşe çıkar
        for n in 0..400 { extra("", "", n, 20_812 + n); }
        assert!(more(0).is_empty() && contest(&Default::default()).is_none());
        for o in pool("O") { assert!(o[1].parse::<u16>().unwrap() != o[3].parse::<u16>().unwrap(), "{}", o[0]) }
        assert!(pair("", "", 1).contains("Önce İstanbul&#39;un fethi (1453), sonra") || pair("", "", 1).contains("Önce İstanbul'un fethi (1453), sonra"));
    }

    #[test]
    fn plays() {
        let names = ["Sol".to_string(), "Sağ".to_string()];
        let q = |s: String| url::Url::parse(&format!("kizil:yarisma?{s}")).unwrap().query_pairs().into_owned().collect();
        for d in ["tarih", "ingilizce"] {
            let l = questions(d == "tarih");
            for seed in 0..60 {
                // Bir yarışmada on ayrı soru çıkar
                let mut seen: Vec<_> = (0..ROUNDS).map(|n| {
                    let h = board(&names, &q(format!("ders={d}&tohum={seed}&soru={n}")));
                    l.iter().position(|(a, _)| h.contains(&format!("<p class=\"s\">{a}</p>"))).unwrap()
                }).collect();
                seen.sort(); seen.dedup();
                assert_eq!(seen.len(), ROUNDS as usize, "{d} {seed}");
            }
        }
        let h = board(&names, &q("ders=tarih&soru=3&kirmizi=2&mavi=1&yanit=1".into()));
        assert!(h.contains("soru=4&amp;kirmizi=3&amp;mavi=1\"") && h.contains("soru=4&amp;kirmizi=2&amp;mavi=2\"") && h.contains("soru=4&amp;kirmizi=2&amp;mavi=1\""));
        assert!(!board(&names, &q("soru=3".into())).contains("Kim bildi"), "yanıt önce gizli");
        assert!(board(&names, &q("soru=10&mavi=4&kirmizi=3".into())).contains("Mavi takım kazandı!"));
        // Elle yazılmış bozuk adres
        assert!(board(&names, &q("ders=<b>&soru=99999999999999999999&tohum=-1&mavi=<b>".into())).contains("Soru 1 / 10"));
    }

    #[test]
    fn blue_logo_fits() {
        let l: Vec<&str> = BLUE.lines().collect();
        assert_eq!(l.len(), include_str!("../assets/logo.svg").lines().count(), "logonun satırları açılış animasyonuna uymuyor");
        for p in [&l[1..2], &l[2..3], &l[3..5]] {
            let p = crate::paint::decode(format!("{}{}</svg>", l[0], p.concat()).as_bytes(), 64, 64, &Default::default()).unwrap();
            assert!(p.iter().any(|c| c[3] > 0));
        }
    }
}
