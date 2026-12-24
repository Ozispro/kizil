// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Reklam engelleyici: uBlock Origin / EasyList / AdGuard listelerini Chromium'un kendi engelleme
//! motorunun (declarativeNetRequest) kurallarına çevirir. İstekler Rust'a hiç uğramadan, tarayıcı
//! sürecinde elenir; çalışan bir uzantı süreci de olmaz. Öğe gizleme kuralları SQLite'ta durur ve
//! yalnızca açılan sitenin satırı okunur.
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    io::Read,
    path::Path,
};

const RAW: &str = "https://raw.githubusercontent.com/";
/// (adres, dosya adı). Aynı dosyalar `assets/filters.gz` içinde de gelir.
pub const LISTS: [&str; 17] = [
    "uBlockOrigin/uAssets/master/filters/filters.txt",
    "uBlockOrigin/uAssets/master/filters/filters-general.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2020.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2021.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2022.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2023.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2024.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2025.txt",
    "uBlockOrigin/uAssets/master/filters/filters-2026.txt",
    "uBlockOrigin/uAssets/master/filters/privacy.txt",
    "uBlockOrigin/uAssets/master/filters/privacy-removeparam.txt",
    "uBlockOrigin/uAssets/master/filters/unbreak.txt",
    "uBlockOrigin/uAssets/master/filters/quick-fixes.txt",
    "uBlockOrigin/uAssets/master/filters/badware.txt",
    "uBlockOrigin/uAssets/master/thirdparties/easylist/easylist.txt",
    "uBlockOrigin/uAssets/master/thirdparties/easylist/easyprivacy.txt",
    "AdguardTeam/FiltersRegistry/master/filters/filter_13_Turkish/filter.txt",
];
pub const MALWARE: &str = "uBlockOrigin/uAssets/master/thirdparties/urlhaus-filter/urlhaus-filter-online.txt";

pub fn url(l: &str) -> String {
    format!("{RAW}{l}")
}

/// Programla gelen listeler.
pub fn bundled() -> String {
    let mut s = String::new();
    let _ = flate2::read::GzDecoder::new(&include_bytes!("../assets/filters.gz")[..]).read_to_string(&mut s);
    s
}

const TYPES: [(&str, &str); 24] = [
    ("script", "script"), ("image", "image"), ("stylesheet", "stylesheet"), ("css", "stylesheet"), ("xmlhttprequest", "xmlhttprequest"), ("xhr", "xmlhttprequest"),
    ("subdocument", "sub_frame"), ("frame", "sub_frame"), ("font", "font"), ("media", "media"), ("object", "object"), ("object-subrequest", "object"),
    ("ping", "ping"), ("beacon", "ping"), ("websocket", "websocket"), ("other", "other"), ("document", "main_frame"), ("doc", "main_frame"),
    ("app", ""), ("popup", ""), ("popunder", ""), ("webrtc", ""), ("genericblock", ""), ("elemhide", ""),
];
const ALL: [&str; 13] = ["main_frame", "sub_frame", "stylesheet", "script", "image", "font", "object", "xmlhttprequest", "ping", "media", "websocket", "webtransport", "other"];
/// `google.*` gibi kalıplar için denenecek uzantılar
const TLDS: [&str; 14] = ["com", "com.tr", "net", "org", "co.uk", "de", "fr", "es", "it", "nl", "pl", "ru", "io", "co"];

#[derive(Default)]
pub struct Rules {
    /// Alan adından ibaret kurallar: koşul → alan adları (tek kuralda toplanır)
    hosts: BTreeMap<(u32, bool, String), BTreeSet<String>>,
    other: BTreeMap<(u32, bool, String), ()>,
    params: BTreeSet<String>,
    bad: HashSet<String>,
    /// site → seçiciler ("" = her yerde)
    pub hide: HashMap<String, BTreeSet<String>>,
    unhide: HashMap<String, HashSet<String>>,
    pub nogeneric: BTreeSet<String>,
    pub skipped: usize,
}

fn domain(d: &str) -> Option<String> {
    let d = d.trim().trim_end_matches('.').to_ascii_lowercase();
    let ok = d.contains('.') && d.len() < 254 && d.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && !d.starts_with(['.', '-']) && !d.contains("..");
    ok.then_some(d)
}
fn expand(d: &str) -> Vec<String> {
    match d.strip_suffix(".*") {
        Some(b) => TLDS.iter().filter_map(|t| domain(&format!("{b}.{t}"))).collect(),
        None => domain(d).into_iter().collect(),
    }
}

/// `!#if` koşulları: yalnızca Chromium ve kural tabanlı engelleme için geçerli bölümler alınır.
fn holds(e: &str) -> bool {
    e.split("||").any(|o| {
        o.split("&&").all(|t| {
            let t = t.trim().trim_matches(['(', ')', ' ']);
            let (neg, t) = t.strip_prefix('!').map_or((false, t), |x| (true, x));
            matches!(t, "env_chromium" | "env_mv3" | "ext_ubol" | "ext_ublock" | "true") != neg
        })
    })
}

impl Rules {
    pub fn add(&mut self, text: &str, malware: bool) {
        let mut skip: Vec<bool> = vec![];
        for l in text.lines() {
            let l = l.trim();
            if let Some(c) = l.strip_prefix("!#") {
                if let Some(e) = c.strip_prefix("if ") {
                    skip.push(!holds(e));
                } else if c.starts_with("else") {
                    if let Some(x) = skip.last_mut() {
                        *x = !*x;
                    }
                } else if c.starts_with("endif") {
                    skip.pop();
                }
                continue;
            }
            if l.is_empty() || l.starts_with(['!', '[']) || skip.contains(&true) || l.starts_with("# ") {
                continue;
            }
            if !self.cosmetic(l) && self.network(l, malware).is_none() {
                self.skipped += 1;
            }
        }
    }

    /// true: satır bir gizleme kuralıydı (desteklenmese bile)
    fn cosmetic(&mut self, l: &str) -> bool {
        let Some(i) = l.find('#') else { return false };
        let (dom, r) = l.split_at(i);
        let (sel, un) = if let Some(s) = r.strip_prefix("##") {
            (s, false)
        } else if let Some(s) = r.strip_prefix("#@#") {
            (s, true)
        } else {
            // #?#, #$#, #%# ve benzerleri
            return r.len() > 2 && r[1..].starts_with(['?', '$', '%', '@']) && r[1..].contains('#');
        };
        const PROC: [&str; 20] = [
            ":has-text(", ":upward(", ":matches-", ":xpath(", ":remove", ":style(", ":-abp-", ":others(", ":watch-attr", ":min-text", ":contains(", ":nth-ancestor(", ":if", ":spath(", ":shadow(", ":properties(", "{", ":before", ":after", "[-ext-",
        ];
        if sel.starts_with(['+', '^']) || PROC.iter().any(|p| sel.contains(p)) || sel.len() > 600 {
            self.skipped += 1;
            return true;
        }
        let (yes, no): (Vec<&str>, Vec<&str>) = dom.split(',').map(str::trim).filter(|d| !d.is_empty()).partition(|d| !d.starts_with('~'));
        let key = |d: &str| (!d.starts_with('/') && !d.contains([' ', '>'])).then(|| d.to_lowercase());
        if yes.is_empty() {
            // Basit sınıf/kimlik kuralları binlercedir ve her sayfayı yavaşlatır; ağ kuralları zaten çoğunu boşaltır
            let simple = sel.starts_with(['.', '#']) && !sel.contains([' ', '[', '>', ':', '*']);
            if !un && (!simple || sel == ".adsbygoogle") && no.is_empty() {
                self.hide.entry(String::new()).or_default().insert(sel.into());
            }
        }
        for d in yes.iter().filter_map(|d| key(d)) {
            if un {
                self.unhide.entry(d).or_default().insert(sel.into());
            } else {
                self.hide.entry(d).or_default().insert(sel.into());
            }
        }
        true
    }

    fn network(&mut self, line: &str, malware: bool) -> Option<()> {
        // hosts biçimi
        if let Some(h) = line.strip_prefix("0.0.0.0 ").or_else(|| line.strip_prefix("127.0.0.1 ")) {
            return self.network(&format!("||{}^", domain(h)?), malware);
        }
        let (allow, l) = line.strip_prefix("@@").map_or((false, line), |x| (true, x));
        if l.starts_with('/') && (l.ends_with('/') || l.contains("/$")) && l.len() > 2 {
            return None; // düzenli ifade
        }
        // Seçenekler `$` ile başlar; adresin içindeki `$` ile karışmasın diye ilk seçeneğin adına bakılır
        let named = |o: &str| {
            let k = o.trim_start_matches('~').split([',', '=']).next().unwrap_or("");
            !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        };
        let cut = l.match_indices('$').map(|x| x.0).find(|i| named(&l[i + 1..]));
        let (mut pat, opts) = cut.map_or((l, ""), |i| (&l[..i], &l[i + 1..]));
        let mut c = Map::new();
        let (mut types, mut not): (BTreeSet<&str>, BTreeSet<&str>) = Default::default();
        let mut prio = if allow { 20 } else { 10 };
        let mut bad = false;
        let (mut dead, mut page) = (false, false);
        let list = |v: &str, f: &dyn Fn(&str) -> bool| -> Vec<String> { v.split('|').filter(|d| f(d)).flat_map(|d| expand(d.trim_start_matches('~'))).collect() };
        for o in opts.split(',').filter(|o| !o.is_empty()) {
            let (neg, o) = o.strip_prefix('~').map_or((false, o), |x| (true, x));
            let (k, v) = o.split_once('=').unwrap_or((o, ""));
            match k {
                "third-party" | "3p" | "strict3p" => drop(c.insert("domainType".into(), json!(if neg { "firstParty" } else { "thirdParty" }))),
                "first-party" | "1p" | "strict1p" => drop(c.insert("domainType".into(), json!(if neg { "thirdParty" } else { "firstParty" }))),
                "domain" | "from" | "to" => {
                    if v.contains('/') {
                        return None;
                    }
                    let (inc, exc) = if k == "to" { ("requestDomains", "excludedRequestDomains") } else { ("initiatorDomains", "excludedInitiatorDomains") };
                    let (a, b) = (list(v, &|d| !d.starts_with('~')), list(v, &|d| d.starts_with('~')));
                    if a.is_empty() && v.split('|').any(|d| !d.starts_with('~')) {
                        return None;
                    }
                    if !a.is_empty() {
                        c.insert(inc.into(), json!(a));
                    }
                    if !b.is_empty() {
                        c.insert(exc.into(), json!(b));
                    }
                }
                "denyallow" => drop(c.insert("excludedRequestDomains".into(), json!(list(v, &|_| true)))),
                "method" => {
                    let m: Vec<_> = v.split('|').filter(|m| !m.starts_with('~')).map(str::to_lowercase).collect();
                    if m.is_empty() {
                        return None;
                    }
                    c.insert("requestMethods".into(), json!(m));
                }
                "important" => prio += 20,
                "match-case" => drop(c.insert("isUrlFilterCaseSensitive".into(), json!(true))),
                "badfilter" => bad = true,
                "all" => types.extend(ALL),
                "generichide" | "ghide" if allow => {
                    let h = pat.trim_start_matches('|').split(['^', '/', '*']).next()?;
                    self.nogeneric.insert(domain(h)?);
                    return Some(());
                }
                "removeparam" if !allow => {
                    // Yalnızca her sitede geçerli, düz adlı parametreler
                    let plain = !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
                    if !plain || !pat.trim_matches('*').is_empty() || opts.contains(',') {
                        return None;
                    }
                    self.params.insert(v.into());
                    return Some(());
                }
                "redirect" if !allow => {}
                _ => match TYPES.iter().find(|t| t.0 == k).map(|t| t.1) {
                    Some("") => dead = true,
                    Some("main_frame") if allow => page = true,
                    Some(t) => drop(if neg { not.insert(t) } else { types.insert(t) }),
                    None => return None,
                },
            }
        }
        if dead && types.is_empty() && !page {
            return None;
        }
        if bad {
            self.bad.insert(line.replace(",badfilter", "").replace("$badfilter", ""));
            return Some(());
        }
        if page {
            // @@||site^$document: site bütünüyle serbest
            c.insert("resourceTypes".into(), json!(["main_frame", "sub_frame"]));
            prio += 30;
        } else if !types.is_empty() {
            c.insert("resourceTypes".into(), json!(types));
        } else if !not.is_empty() {
            not.insert("main_frame");
            c.insert("excludedResourceTypes".into(), json!(not));
        } else if malware {
            c.insert("resourceTypes".into(), json!(ALL));
            prio = 60;
        }
        pat = pat.trim_matches('*');
        // ||alan.adı^ → requestDomains
        let host = pat.strip_prefix("||").and_then(|p| p.strip_suffix('^').or_else(|| p.strip_suffix("^|"))).and_then(domain);
        if let Some(h) = host.filter(|_| !c.contains_key("requestDomains") && !page) {
            self.hosts.entry((prio, allow, Value::Object(c).to_string())).or_default().insert(h);
            return Some(());
        }
        if !pat.is_ascii() || pat.contains(' ') || pat.starts_with("||*") || pat.starts_with("|||") {
            return None;
        }
        if !pat.is_empty() {
            if pat.trim_matches(['|', '^']).len() < 3 && !c.contains_key("initiatorDomains") {
                return None;
            }
            c.insert("urlFilter".into(), json!(pat));
        } else if !["initiatorDomains", "requestDomains"].iter().any(|k| c.contains_key(*k)) {
            return None; // her şeyi engelleyen kural
        }
        // Tür de alan da vermeyen kural ana sayfayı engellemesin (DNR'ın varsayılanı da budur)
        self.other.insert((prio, allow, Value::Object(c).to_string()), ());
        Some(())
    }

    /// Kural kimlikleri 1'den başlar. `cap` Chromium'un kurallı üst sınırıdır.
    pub fn to_dnr(&self, cap: usize) -> Vec<Value> {
        let mut out = vec![];
        let mut push = |prio: u32, allow: bool, c: Map<String, Value>| {
            let page = allow && c.get("resourceTypes").is_some_and(|t| t[0] == "main_frame" && t.as_array().is_some_and(|t| t.len() == 2));
            let act = if page { "allowAllRequests" } else if allow { "allow" } else { "block" };
            out.push(json!({"id": out.len() + 1, "priority": prio, "action": {"type": act}, "condition": c}));
        };
        for ((p, a, c), hosts) in &self.hosts {
            let Ok(Value::Object(mut c)) = serde_json::from_str(c) else { continue };
            c.insert("requestDomains".into(), json!(hosts));
            push(*p, *a, c);
        }
        for (p, a, c) in self.other.keys() {
            if let Ok(Value::Object(c)) = serde_json::from_str(c) {
                push(*p, *a, c);
            }
        }
        // Sınır aşılırsa en genel kurallar (öndekiler) korunur
        out.truncate(cap);
        out
    }

    /// Safari/WebKit içerik engelleyici biçimi (macOS ve iOS). WebKit liste başına kural sayısını
    /// sınırladığından alan adları 1000'lik kümelerde tek kurala indirilir.
    pub fn to_webkit(&self, cap: usize) -> Vec<Value> {
        fn types(c: &Map<String, Value>) -> Option<Vec<&'static str>> {
            let one = |t: &str| match t {
                "main_frame" | "sub_frame" => "document",
                "script" => "script",
                "image" => "image",
                "stylesheet" => "style-sheet",
                "font" => "font",
                "media" => "media",
                _ => "raw",
            };
            let v: BTreeSet<&str> = c.get("resourceTypes")?.as_array()?.iter().filter_map(|t| t.as_str()).map(one).collect();
            Some(v.into_iter().collect())
        }
        // urlFilter → WebKit'in kısıtlı düzenli ifadesi
        fn regex(p: &str) -> String {
            let (mut p, mut out, mut end) = (p, String::new(), "");
            if let Some(r) = p.strip_prefix("||") {
                (p, out) = (r, "^[^:]+://+([^:/]+\\.)?".into());
            } else if let Some(r) = p.strip_prefix('|') {
                (p, out) = (r, "^".into());
            }
            if let Some(r) = p.strip_suffix('|') {
                (p, end) = (r, "$");
            }
            let last = p.len();
            for (i, c) in p.char_indices() {
                match c {
                    '*' => out += ".*",
                    '^' if i + 1 == last => {} // WebKit'te seçenek (|) yok; sondaki ayırıcı atlanır
                    '^' => out += "[/:?&=]",
                    c if c.is_ascii_alphanumeric() || "/:_-%=&~,;!@#\"'<>".contains(c) => out.push(c),
                    c => {
                        out.push('\\');
                        out.push(c);
                    }
                }
            }
            out + end
        }
        let mut out: Vec<(u32, bool, Value)> = vec![];
        let mut push = |p: u32, allow: bool, c: &Map<String, Value>, url: String| {
            // WebKit'te karşılığı olmayan koşul: kural yarım uygulanmasın, atlansın
            if ["requestDomains", "excludedRequestDomains", "requestMethods", "excludedResourceTypes"].iter().any(|k| c.contains_key(*k)) {
                return;
            }
            let mut t = Map::new();
            t.insert("url-filter".into(), json!(url));
            if let Some(v) = types(c) {
                t.insert("resource-type".into(), json!(v));
            } else if !allow && !url.ends_with("[:/]") {
                // Tür verilmemişse açılan sayfanın kendisi engellenmesin
                t.insert("resource-type".into(), json!(["image", "style-sheet", "script", "font", "raw", "media", "svg-document"]));
            } else if !allow && !c.contains_key("domainType") {
                t.insert("load-type".into(), json!(["third-party"]));
            }
            if let Some(d) = c.get("domainType") {
                t.insert("load-type".into(), json!([if d == "thirdParty" { "third-party" } else { "first-party" }]));
            }
            let star = |k: &str| c.get(k).and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|d| d.as_str()).map(|d| format!("*{d}")).collect::<Vec<_>>());
            if let Some(d) = star("initiatorDomains") {
                t.insert("if-domain".into(), json!(d));
            } else if let Some(d) = star("excludedInitiatorDomains") {
                t.insert("unless-domain".into(), json!(d));
            }
            out.push((p, allow, json!({"trigger": t, "action": {"type": if allow { "ignore-previous-rules" } else { "block" }}})));
        };
        for ((p, a, c), hosts) in &self.hosts {
            let Ok(Value::Object(c)) = serde_json::from_str(c) else { continue };
            for h in hosts {
                push(*p, *a, &c, format!("^[^:]+://+([^:/]+\\.)?{}[:/]", h.replace('.', "\\.")));
            }
        }
        for (p, a, c) in self.other.keys() {
            let Ok(Value::Object(mut c)) = serde_json::from_str(c) else { continue };
            let page = *a && *p >= 50;
            let f = c.remove("urlFilter").and_then(|v| v.as_str().map(String::from));
            if page {
                // Site bütünüyle serbest: üst sayfanın alan adına göre
                if let Some(d) = f.as_deref().and_then(|f| f.trim_start_matches('|').split(['^', '/']).next()).and_then(domain) {
                    out_page(&mut push, *p, &d);
                }
                continue;
            }
            push(*p, *a, &c, f.map_or(".*".into(), |f| regex(&f)));
        }
        fn out_page(push: &mut dyn FnMut(u32, bool, &Map<String, Value>, String), p: u32, d: &str) {
            let mut c = Map::new();
            c.insert("initiatorDomains".into(), json!([d]));
            push(p, true, &c, ".*".into());
        }
        // Sonraki kural öncekini ezer: düşük öncelik önce, engeller izinlerden önce
        out.sort_by_key(|x| (x.0, x.1));
        // Yer kalmazsa en uzun adresli engeller düşer (büyük reklam ağlarının adı kısadır); izinler hep kalır
        let extra = out.len().saturating_sub(cap);
        if extra > 0 {
            // Yalnızca alan adından ibaret kurallar uzun kuyruktur; ötekiler en sona kalır
            let tail = |v: &Value| v["resource-type"].is_null() && v["if-domain"].is_null() && v["url-filter"].as_str().is_some_and(|f| f.ends_with("[:/]"));
            let mut len: Vec<(usize, usize)> =
                out.iter().enumerate().filter(|x| !x.1 .1).map(|(i, x)| (x.2["trigger"]["url-filter"].as_str().map_or(0, str::len) + if tail(&x.2["trigger"]) { 10_000 } else { 0 }, i)).collect();
            len.sort_by(|a, b| b.cmp(a));
            let cut: HashSet<usize> = len.into_iter().take(extra).map(|x| x.1).collect();
            let mut i = 0;
            out.retain(|_| {
                i += 1;
                !cut.contains(&(i - 1))
            });
        }
        out.into_iter().map(|x| x.2).collect()
    }

    pub fn drop_bad(&mut self) {
        // badfilter ile iptal edilen satırların karşılığını çıkar
        let mut r = Rules::default();
        for l in std::mem::take(&mut self.bad) {
            r.network(&l, false);
        }
        for (k, v) in r.hosts {
            if let Some(s) = self.hosts.get_mut(&k) {
                s.retain(|h| !v.contains(h));
            }
        }
        self.hosts.retain(|_, v| !v.is_empty());
        self.other.retain(|k, _| !r.other.contains_key(k));
        for (d, s) in &self.unhide {
            if let Some(h) = self.hide.get_mut(d) {
                h.retain(|x| !s.contains(x));
            }
        }
    }

    /// Site başına gizleme seçicilerini veritabanına yazar.
    fn save_hide(&self, db: &Connection) -> rusqlite::Result<()> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS cosmetic(host TEXT PRIMARY KEY, sel TEXT, off INTEGER) WITHOUT ROWID; BEGIN IMMEDIATE; DELETE FROM cosmetic;")?;
        {
            let mut st = db.prepare("INSERT OR REPLACE INTO cosmetic VALUES(?1,?2,?3)")?;
            for (h, s) in self.hide.iter().filter(|x| !x.1.is_empty()) {
                st.execute(params![h, s.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"), self.nogeneric.contains(h)])?;
            }
            for h in self.nogeneric.iter().filter(|h| !self.hide.contains_key(*h)) {
                st.execute(params![h, "", true])?;
            }
        }
        db.execute_batch("COMMIT")
    }
}

/// Bir sayfaya uygulanacak seçiciler: genel + site ve üst alan adları.
pub fn selectors(db: &Connection, host: &str) -> Vec<String> {
    let get = |h: &str| -> Option<(String, bool)> { db.prepare_cached("SELECT sel,off FROM cosmetic WHERE host=?1").ok()?.query_row([h], |r| Ok((r.get(0)?, r.get(1)?))).ok() };
    let (mut out, mut generic) = (vec![], true);
    let parts: Vec<&str> = host.split('.').collect();
    let mut seen = HashSet::new();
    for i in 0..parts.len().saturating_sub(1) {
        let full = parts[i..].join(".");
        let mut keys = vec![full];
        // site.com.tr → site.*
        for n in 1..=2 {
            if parts.len() - i > n && (n == 1 || parts[parts.len() - 2].len() <= 3) {
                keys.push(format!("{}.*", parts[i..parts.len() - n].join(".")));
            }
        }
        for k in keys {
            if let Some((s, off)) = seen.insert(k.clone()).then(|| get(&k)).flatten() {
                generic &= !off;
                out.extend(s.lines().map(String::from));
            }
        }
    }
    if generic {
        out.extend(get("").into_iter().flat_map(|x| x.0.lines().map(String::from).collect::<Vec<_>>()));
    }
    out
}

/// Öğe gizleme betiği. adoptedStyleSheets sayfanın güvenlik politikasına takılmaz; `:is()` tek bir
/// geçersiz seçicinin bütün listeyi bozmasını önler.
pub fn hide_script(sel: &[String]) -> String {
    format!(
        "(()=>{{const c=new CSSStyleSheet(),s={};for(let i=0;i<s.length;i+=60)try{{c.insertRule(':is('+s.slice(i,i+60).join(',')+'){{display:none!important}}')}}catch{{}}document.adoptedStyleSheets=[...document.adoptedStyleSheets,c]}})()",
        json!(sel)
    )
}

pub const NAME: &str = "Kızıl Engelleyici";

/// Uzantı klasörünü yazar. `off`: engellemenin kapatıldığı siteler, `clean`: takip parametreleri silinsin mi.
pub fn write_extension(dir: &Path, version: &str, off: &[String], clean: bool) -> std::io::Result<()> {
    let params: BTreeSet<String> = crate::store::TRACKERS.iter().map(|s| s.to_string()).chain(fs::read_to_string(dir.join("params.txt")).unwrap_or_default().lines().map(String::from)).collect();
    let strip = if clean {
        json!([{"id": 1, "priority": 5, "action": {"type": "redirect", "redirect": {"transform": {"queryTransform": {"removeParams": params}}}},
            "condition": {"resourceTypes": ["main_frame", "sub_frame"], "requestMethods": ["get"], "urlFilter": "?"}}])
    } else {
        json!([])
    };
    fs::write(dir.join("clean.json"), strip.to_string())?;
    let sites: Vec<_> = off.iter().filter_map(|h| domain(h)).collect();
    let mut site = vec![];
    if !sites.is_empty() {
        site.push(json!({"id": 1, "priority": 1000, "action": {"type": "allowAllRequests"}, "condition": {"requestDomains": sites, "resourceTypes": ["main_frame", "sub_frame"]}}));
        site.push(json!({"id": 2, "priority": 1000, "action": {"type": "allow"}, "condition": {"initiatorDomains": sites}}));
    }
    fs::write(dir.join("site.json"), json!(site).to_string())?;
    fs::write(
        dir.join("manifest.json"),
        json!({"manifest_version": 3, "name": format!("{NAME} {version}"), "version": "1.0", "description": "Kızıl tarayıcının yerleşik reklam engelleyicisi",
            "permissions": ["declarativeNetRequest"], "host_permissions": ["<all_urls>"],
            "declarative_net_request": {"rule_resources": [{"id": "ana", "enabled": true, "path": "rules.json"}, {"id": "site", "enabled": true, "path": "site.json"}, {"id": "temizle", "enabled": true, "path": "clean.json"}]}})
        .to_string(),
    )
}

#[derive(Debug, Clone, Default)]
pub struct Built {
    pub rules: usize,
    pub hides: usize,
}

/// Listeleri derler: `dir` içine uzantı kuralları, `db` içine gizleme kuralları.
pub fn build(text: &str, malware: &str, dir: &Path, db: &Connection) -> Result<Built, String> {
    let mut r = Rules::default();
    r.add(text, false);
    r.add(malware, true);
    r.drop_bad();
    let dnr = r.to_dnr(200_000);
    if dnr.len() < 1000 {
        return Err("Listeler eksik görünüyor".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("rules.json"), serde_json::to_vec(&dnr).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let params: Vec<_> = r.params.iter().map(String::as_str).collect();
    fs::write(dir.join("params.txt"), params.join("\n")).map_err(|e| e.to_string())?;
    if cfg!(any(target_os = "macos", test)) {
        fs::write(dir.join("webkit.json"), serde_json::to_vec(&r.to_webkit(if cfg!(test) { 45_000 } else { 150_000 })).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    r.save_hide(db).map_err(|e| e.to_string())?;
    Ok(Built { rules: dnr.len(), hides: r.hide.values().map(|v| v.len()).sum() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syntax() {
        let mut r = Rules::default();
        r.add(
            "! yorum\n||ads.com^\n||ads2.com^\n||x.com^$third-party,script\n@@||iyi.com^$document\n||cdn.com/ad/*$image,domain=a.com|~b.a.com\n/banner-[0-9]+/\n$removeparam=utm_x\n@@||g.com^$ghide\n\
             a.com,b.com##.reklam\na.com#@#.reklam\n##.basit\n##div[id^=\"ad-\"]\nx.com##div:has-text(Ad)\nx.com##+js(aopr, x)\ngoogle.*##.g-ad\n||eski.com^\n||eski.com^$badfilter\n!#if env_firefox\n||ff.com^\n!#else\n||cr.com^\n!#endif\n||r.com/a.js$script,redirect=x.com/a.js:5\n||e.com/a$b/c.js\n*$popup\n||p.com^$popup\n||y.com^$csp=x",
            false,
        );
        r.add("||kotu.com^", true);
        r.drop_bad();
        let v = json!(r.to_dnr(1000)).to_string();
        assert!(v.contains(r#""requestDomains":["ads.com","ads2.com","cr.com"]"#), "{v}");
        for no in ["ff.com", "eski.com", "p.com", "y.com", "banner"] {
            assert!(!v.contains(&format!("\"{no}")), "{no}");
        }
        assert!(v.contains(r#""urlFilter":"||r.com/a.js""#) && v.contains(r#""urlFilter":"||e.com/a$b/c.js""#), "{v}");
        assert!(v.contains("allowAllRequests") && r.params.contains("utm_x") && v.contains(r#""excludedInitiatorDomains":["b.a.com"]"#));
        assert!(r.hide["b.com"].contains(".reklam") && !r.hide["a.com"].contains(".reklam") && !r.hide.contains_key("x.com"));
        assert_eq!(r.hide[""].len(), 1);

        let w = json!(r.to_webkit(100)).to_string();
        assert!(w.contains(r#"{"action":{"type":"block"},"trigger":{"load-type":["third-party"],"url-filter":"^[^:]+://+([^:/]+\\.)?ads\\.com[:/]"}}"#), "{w}");
        assert!(w.contains(r#""if-domain":["*iyi.com"]"#) && r.to_webkit(3).len() <= 3);
        let db = Connection::open_in_memory().unwrap();
        r.save_hide(&db).unwrap();
        assert_eq!(selectors(&db, "www.google.com.tr"), [".g-ad", "div[id^=\"ad-\"]"]);
        assert_eq!(selectors(&db, "alt.b.com").len(), 2);
        assert!(selectors(&db, "g.com").is_empty());
    }

    /// Programla gelen gerçek listeler; çıktı Chrome ile de sınanır.
    #[test]
    fn real_lists() {
        let dir = std::env::temp_dir().join("kizil-blocker");
        let db = Connection::open_in_memory().unwrap();
        let t = std::time::Instant::now();
        let all = bundled();
        let (text, mal) = all.split_once("!#kotu\n").unwrap();
        let b = build(text, mal, &dir, &db).unwrap();
        write_extension(&dir, "deneme", &["serbest.com".into()], true).unwrap();
        eprintln!("{b:?} {:?}", t.elapsed());
        assert!(b.rules > 15_000 && b.hides > 10_000);
        assert!(!selectors(&db, "youtube.com").is_empty());
    }
}
