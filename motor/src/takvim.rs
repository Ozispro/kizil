// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Tarih, saat, ay, hafta ve renk seçme pencereleri. `ui.rs`nin parçasıdır; sıradan bir menü gibi açılıp kapanır.
//! Sayfa, seçenek listesi yerine `\u{1}tür|değer|en az|en çok` gönderir; seçilen değer `Cmd::Choose` ile döner.
use super::*;

const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
/// Koyudan açığa her sıra bir ton
const TINTS: [&str; 40] = [
    "#000000", "#444444", "#666666", "#999999", "#b7b7b7", "#cccccc", "#eeeeee", "#ffffff", "#980000", "#ff0000", "#ff9900", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff",
    "#e6b8af", "#f4cccc", "#fce5cd", "#fff2cc", "#d9ead3", "#d0e0e3", "#cfe2f3", "#d9d2e9", "#cc4125", "#e06666", "#f6b26b", "#ffd966", "#93c47d", "#76a5af", "#6fa8dc", "#8e7cc3",
    "#85200c", "#990000", "#b45f06", "#7f6000", "#274e13", "#0c343d", "#1c4587", "#741b47",
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Date, Month, Week, Time, Both, Color }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage { Days, Months, Years, Hours, Minutes, Colors }
/// Açık pencerenin durumu
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Cal { node: Id, at: (f32, f32), kind: Kind, stage: Stage, y: i32, m: i32, d: i32, hour: i32, min: i32, /** kutudaki değer */ now: String, lo: String, hi: String, today: (i32, i32, i32), typed: String }
/// Bir hücreye basınca olacak olan
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Go { Show(Box<Cal>), Set(Id, String) }

/// 1970'ten beri geçen gün
fn number(y: i32, m: i32, d: i32) -> i64 {
    let (y, m) = (i64::from(y) - i64::from(m <= 2), i64::from(m));
    let e = y.div_euclid(400);
    let q = y - e * 400;
    let n = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d) - 1;
    e * 146_097 + q * 365 + q / 4 - q / 100 + n - 719_468
}
fn civil(n: i64) -> (i32, i32, i32) {
    let z = n + 719_468;
    let e = z.div_euclid(146_097);
    let o = z - e * 146_097;
    let q = (o - o / 1460 + o / 36_524 - o / 146_096) / 365;
    let g = o - (365 * q + q / 4 - q / 100);
    let p = (5 * g + 2) / 153;
    let m = if p < 10 { p + 3 } else { p - 9 };
    ((q + e * 400 + i64::from(m <= 2)) as i32, m as i32, (g - (153 * p + 2) / 5 + 1) as i32)
}
/// Pazartesi 0
fn weekday(n: i64) -> i64 { (n + 3).rem_euclid(7) }
fn length(y: i32, m: i32) -> i32 { let (a, b) = if m == 12 { (y + 1, 1) } else { (y, m + 1) }; (number(a, b, 1) - number(y, m, 1)) as i32 }
/// ISO haftası: (yıl, hafta)
fn week(n: i64) -> (i32, i64) {
    let y = civil(n - weekday(n) + 3).0;
    let one = number(y, 1, 4);
    (y, (n - weekday(n) - (one - weekday(one))) / 7 + 1)
}
fn valid(y: i32, m: i32, d: i32) -> bool { (1..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= length(y, m) }

/// `now`: 1970'ten beri geçen saniye (Türkiye saatiyle)
pub(super) fn open(node: Id, at: (f32, f32), ask: &str, now: i64) -> Option<Cal> {
    let mut p = ask.strip_prefix('\u{1}')?.split('|');
    let kind = match p.next()? { "date" => Kind::Date, "month" => Kind::Month, "week" => Kind::Week, "time" => Kind::Time, "datetime-local" => Kind::Both, "color" => Kind::Color, _ => return None };
    let mut g = || p.next().unwrap_or("").chars().take(40).collect::<String>();
    let (v, lo, hi) = (g(), g(), g());
    let today = civil(now.div_euclid(86_400));
    let clock = now.rem_euclid(86_400) / 60;
    let mut c = Cal { node, at, kind, stage: match kind { Kind::Month => Stage::Months, Kind::Time => Stage::Hours, Kind::Color => Stage::Colors, _ => Stage::Days }, y: today.0, m: today.1, d: today.2, hour: (clock / 60) as i32, min: (clock % 60) as i32, now: v.clone(), lo, hi, today, typed: String::new() };
    let n = |s: Option<&str>| s.and_then(|s| s.parse::<i32>().ok());
    let (date, time) = match kind { Kind::Time => ("", v.as_str()), _ => v.split_once('T').unwrap_or((&v, "")) };
    let mut q = date.split('-');
    match (kind, n(q.next()), q.next(), n(q.next())) {
        (Kind::Week, Some(y), Some(w), _) if (1..=9999).contains(&y) => if let Some(w) = n(w.strip_prefix('W')).filter(|w| (1..=53).contains(w)) { let one = number(y, 1, 4); (c.y, c.m, c.d) = civil(one - weekday(one) + i64::from(w - 1) * 7) },
        (_, Some(y), m, d) => if let Some(m) = n(m) { let d = d.unwrap_or(1); if valid(y, m, d) { (c.y, c.m, c.d) = (y, m, d) } },
        _ => {}
    }
    let mut q = time.split(':');
    if let (Some(h), Some(m)) = (n(q.next()), n(q.next())) { if (0..24).contains(&h) && (0..60).contains(&m) { (c.hour, c.min) = (h, m) } }
    // Sınırlar bugünü dışarıda bırakıyorsa en yakın ay açılır
    if v.is_empty() && kind == Kind::Date {
        let now = c.date();
        let to = if !c.lo.is_empty() && now < c.lo { c.lo.clone() } else if !c.hi.is_empty() && now > c.hi { c.hi.clone() } else { now };
        let l: Vec<i32> = to.split('-').filter_map(|x| x.parse().ok()).collect();
        if let [y, m, d] = l[..] { if valid(y, m, d) { (c.y, c.m, c.d) = (y, m, d) } }
    }
    Some(c)
}

impl Cal {
    fn date(&self) -> String { format!("{:04}-{:02}-{:02}", self.y, self.m, self.d) }
    fn clock(&self) -> String { format!("{:02}:{:02}", self.hour, self.min) }
    fn value(&self) -> String {
        match self.kind {
            Kind::Date => self.date(),
            Kind::Month => format!("{:04}-{:02}", self.y, self.m),
            Kind::Week => { let (y, w) = week(number(self.y, self.m, self.d)); format!("{y:04}-W{w:02}") }
            Kind::Time => self.clock(),
            Kind::Both => format!("{}T{}", self.date(), self.clock()),
            Kind::Color => self.now.clone(),
        }
    }
    /// Değer sitenin izin verdiği aralıkta mı? Bu yazılışlar harf sırasıyla karşılaştırılabilir
    fn fits(&self) -> bool {
        let v = if self.kind == Kind::Both { self.date() } else { self.value() };
        let cut = |s: &str| s.chars().take(v.len()).collect::<String>();
        (self.lo.is_empty() || v >= cut(&self.lo)) && (self.hi.is_empty() || v <= cut(&self.hi))
    }
    fn with(&self, f: impl FnOnce(&mut Cal)) -> Cal { let mut c = self.clone(); f(&mut c); c.d = c.d.clamp(1, length(c.y, c.m)); c }
    fn show(self) -> Do { Do::Cal(Go::Show(Box::new(self))) }
    fn set(&self) -> Do { Do::Cal(Go::Set(self.node, self.value())) }
    fn columns(&self) -> usize { match self.stage { Stage::Days => 7, Stage::Months => 3, Stage::Years => 4, Stage::Hours | Stage::Minutes => 6, Stage::Colors => 8 } }
    /// Geri, başlık, ileri; hücreler; altta iki düğme
    pub(super) fn menu(self) -> Menu {
        let go = |by: i32| match self.stage {
            Stage::Days => { let n = self.y * 12 + self.m - 1 + by; self.with(|c| (c.y, c.m) = (n.div_euclid(12), n.rem_euclid(12) + 1)) }
            Stage::Months => self.with(|c| c.y += by),
            Stage::Years => self.with(|c| c.y += by * 20),
            _ => self.clone(),
        };
        let turn = |by: i32, t: &str| { let c = go(by); (t.to_string(), if matches!(self.stage, Stage::Days | Stage::Months | Stage::Years) && (1..=9999).contains(&c.y) { c.show() } else { Do::None }) };
        let title = match self.stage {
            _ if !self.typed.is_empty() => self.draft(),
            Stage::Days => format!("{} {}", MONTHS[(self.m - 1) as usize], self.y),
            Stage::Months => self.y.to_string(),
            Stage::Years => { let a = self.y - self.y.rem_euclid(20); format!("{a} - {}", a + 19) }
            Stage::Hours => "Saat".into(),
            Stage::Minutes => format!("{:02}: dakika", self.hour),
            Stage::Colors => "Renk seç".into(),
        };
        let up = match self.stage { Stage::Days | Stage::Months => self.with(|c| c.stage = Stage::Years), Stage::Minutes => self.with(|c| c.stage = Stage::Hours), Stage::Hours if self.kind == Kind::Both => self.with(|c| c.stage = Stage::Days), _ => self.clone() };
        let mut l = vec![turn(-1, "‹"), (title, up.show()), turn(1, "›")];
        let mut pick = None;
        let cell = |l: &mut Vec<(String, Do)>, t: String, c: Cal, then: Option<Stage>| {
            let ok = c.fits();
            l.push((t, if !ok { Do::None } else if let Some(s) = then { c.with(|c| c.stage = s).show() } else { c.set() }));
        };
        match self.stage {
            Stage::Days => {
                l.extend(["Pt", "Sa", "Ça", "Pe", "Cu", "Ct", "Pz"].map(|d| (d.to_string(), Do::None)));
                let first = weekday(number(self.y, self.m, 1));
                l.extend((0..first).map(|_| (" ".to_string(), Do::None)));
                for d in 1..=length(self.y, self.m) {
                    let c = self.with(|c| c.d = d);
                    if !self.now.is_empty() && self.now.starts_with(&if self.kind == Kind::Week { c.value() } else { c.date() }) { pick.get_or_insert(l.len()); }
                    cell(&mut l, d.to_string(), c, (self.kind == Kind::Both).then_some(Stage::Hours));
                }
                while (l.len() - 3) % 7 > 0 { l.push((" ".into(), Do::None)) }
            }
            Stage::Months => for m in 1..=12 {
                let c = self.with(|c| c.m = m);
                if self.now.starts_with(&format!("{:04}-{m:02}", c.y)) { pick = Some(l.len()) }
                if self.kind == Kind::Month { cell(&mut l, MONTHS[(m - 1) as usize].into(), c, None) } else { l.push((MONTHS[(m - 1) as usize].into(), c.with(|c| c.stage = Stage::Days).show())) }
            },
            Stage::Years => { let a = self.y - self.y.rem_euclid(20); for y in a..a + 20 { l.push((y.to_string(), if (1..=9999).contains(&y) { self.with(|c| (c.y, c.stage) = (y, Stage::Months)).show() } else { Do::None })) } }
            Stage::Hours => for h in 0..24 {
                if !self.now.is_empty() && h == self.hour { pick = Some(l.len()) }
                l.push((format!("{h:02}"), self.with(|c| (c.hour, c.stage) = (h, Stage::Minutes)).show()));
            },
            Stage::Minutes => for m in (0..60).step_by(5) {
                if !self.now.is_empty() && m == self.min { pick = Some(l.len()) }
                cell(&mut l, format!("{m:02}"), self.with(|c| c.min = m), None);
            },
            Stage::Colors => for t in TINTS {
                if self.now.eq_ignore_ascii_case(t) { pick = Some(l.len()) }
                l.push((t.into(), Do::Cal(Go::Set(self.node, t.into()))));
            },
        }
        if self.kind == Kind::Color { l.push((if self.typed.is_empty() { self.now.clone() } else { self.draft() }, Do::None)) } else {
            let t = self.with(|c| { (c.y, c.m, c.d) = c.today; if matches!(c.kind, Kind::Time | Kind::Both) { c.stage = Stage::Hours } });
            let same = match self.kind { Kind::Month => "Bu ay", Kind::Week => "Bu hafta", Kind::Time => "Şimdi", _ => "Bugün" };
            l.push((same.into(), if !t.fits() { Do::None } else if self.kind == Kind::Both { t.show() } else { t.set() }));
            l.push(("Temizle".into(), Do::Cal(Go::Set(self.node, String::new()))));
        }
        let mut m = Menu::new(self.at, match self.stage { Stage::Days | Stage::Colors => 272.0, _ => 280.0 }, Look::Cal(self.columns() as u8), l);
        m.pick = pick;
        m.cal = Some(self);
        m
    }
    /// Klavyeyle yazılanın görünen hâli
    fn draft(&self) -> String {
        let form = match self.kind { Kind::Date | Kind::Week => "__.__.____", Kind::Month => "__.____", Kind::Time => "__:__", Kind::Both => "__.__.____ __:__", Kind::Color => "#______" };
        let mut t = self.typed.chars();
        form.chars().map(|c| if c == '_' { t.next().unwrap_or('_') } else { c }).collect()
    }
    /// Rakamlar `27122026` gibi art arda yazılır; tamamlanınca değer olur
    pub(super) fn key(&self, c: Option<char>) -> Option<Go> {
        let mut n = self.with(|n| match c { Some(c) => n.typed.push(c.to_ascii_lowercase()), None => drop(n.typed.pop()) });
        if c.is_some_and(|c| !if self.kind == Kind::Color { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }) { return None }
        let full = match self.kind { Kind::Date | Kind::Week => 8, Kind::Month | Kind::Color => 6, Kind::Time => 4, Kind::Both => 12 };
        if n.typed.len() < full { return Some(Go::Show(n.into())) }
        let t = std::mem::take(&mut n.typed);
        if self.kind == Kind::Color { return Some(Go::Set(self.node, format!("#{t}"))) }
        let g = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse::<i32>().ok()).unwrap_or(-1);
        match self.kind {
            Kind::Month => (n.m, n.y) = (g(0, 2), g(2, 6)),
            Kind::Time => (n.hour, n.min) = (g(0, 2), g(2, 4)),
            _ => { (n.d, n.m, n.y) = (g(0, 2), g(2, 4), g(4, 8)); if self.kind == Kind::Both { (n.hour, n.min) = (g(8, 10), g(10, 12)) } }
        }
        let ok = valid(n.y, n.m, if self.kind == Kind::Month { 1 } else { n.d }) && (0..24).contains(&n.hour) && (0..60).contains(&n.min) && n.fits();
        // Olmayan gün silinir, yeniden yazılır
        Some(if ok { Go::Set(self.node, n.value()) } else { Go::Show(self.with(|c| c.typed.clear()).into()) })
    }
}

/// Menü içindeki yerler; `n`: sütun sayısı
pub(super) fn cells(n: usize, count: usize, w: f32) -> Vec<R> {
    let foot = if n == 8 { 1 } else { 2 };
    let (cw, ch) = (w / n as f32, match n { 7 => 32.0, 8 => 30.0, _ => 38.0 });
    let rows = (count - 3 - foot).div_ceil(n) as f32;
    (0..count).map(|i| match i {
        0 => R::new(0.0, 0.0, 40.0, 36.0),
        1 => R::new(40.0, 0.0, w - 80.0, 36.0),
        2 => R::new(w - 40.0, 0.0, 40.0, 36.0),
        i if i >= count - foot => R::new((i + foot - count) as f32 * w / foot as f32, 40.0 + rows * ch, w / foot as f32, 36.0),
        i => R::new(((i - 3) % n) as f32 * cw, 38.0 + ((i - 3) / n) as f32 * ch, cw, ch),
    }).collect()
}

impl App {
    pub(super) fn calendar(&mut self, g: Go) {
        match g {
            Go::Show(c) => { self.menu = Some(c.menu()); self.paint() }
            Go::Set(n, v) => { self.menu = None; self.send(self.cur, Cmd::Choose(n, v)); self.paint() }
        }
    }
    pub(super) fn draw_day(&mut self, q: R, i: usize, t: &str, d: &Do, n: usize, pick: bool) {
        let live = !matches!(d, Do::None);
        let over = live && q.has(self.mouse.0, self.mouse.1);
        if live { self.hot.push((q, Act::Pick(i))) }
        let b = R::new(q.x + 2.0, q.y + 2.0, q.w - 4.0, q.h - 4.0);
        if n == 8 && t.starts_with('#') && live {
            let c = crate::css::color(t).unwrap_or(ink());
            self.rect(b, if pick || over { ink() } else { line() }, 7.0);
            return self.rect(R::new(b.x + 2.0, b.y + 2.0, b.w - 4.0, b.h - 4.0), c, 5.0);
        }
        if pick { self.rect(b, red(), 8.0) } else if over { self.rect(b, field(), 8.0) }
        let (size, weight) = if i == 1 { (14.0, 700) } else if i < 3 { (20.0, 500) } else { (13.5, 500) };
        self.label(q, t, size, weight, if pick { Rgba(255, 255, 255, 255) } else if live { ink() } else { shade(Rgba(96, 96, 112, 255)) }, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_counts() {
        for (y, m, d, n, w) in [(1970, 1, 1, 0, 3), (2026, 12, 27, 20814, 6), (2024, 2, 29, 19782, 3), (1900, 3, 1, -25508, 3)] {
            assert_eq!((number(y, m, d), weekday(n)), (n, w), "{y}-{m}-{d}");
            assert_eq!(civil(n), (y, m, d));
        }
        assert_eq!([length(2024, 2), length(2025, 2), length(2026, 12)], [29, 28, 31]);
        assert_eq!([week(number(2027, 1, 1)), week(number(2024, 12, 30)), week(number(2026, 12, 27))], [(2026, 53), (2025, 1), (2026, 52)]);
    }
    #[test]
    fn picks_dates() {
        let now = 20814 * 86_400 + 13 * 3600 + 7 * 60;
        let ask = |a: &str| open(5, (0.0, 0.0), a, now).unwrap();
        let of = |m: &Menu, t: &str| m.items.iter().skip(3).find(|x| x.0 == t).unwrap().1.clone();
        let set = |v: &str| format!("={v}");
        let say = |d: Do| match d { Do::Cal(Go::Set(5, v)) => format!("={v}"), Do::None => "yok".into(), _ => "başka".into() };
        let m = ask("\u{1}date|2026-02-14|2026-02-10|").menu();
        assert_eq!((m.items[1].0.as_str(), say(of(&m, "15")), say(of(&m, "9")), say(of(&m, "Temizle"))), ("Şubat 2026", set("2026-02-15"), "yok".into(), set("")));
        assert_eq!(m.pick.map(|i| m.items[i].0.clone()), Some("14".into()));
        let Do::Cal(Go::Show(c)) = m.items[0].1.clone() else { panic!() };
        assert_eq!(c.menu().items[1].0, "Ocak 2026");
        assert_eq!(say(of(&ask("\u{1}date|||").menu(), "Bugün")), set("2026-12-27"));
        assert_eq!(say(of(&ask("\u{1}week|2026-W53||").menu(), "28")), set("2026-W53"));
        assert_eq!(say(of(&ask("\u{1}month|||").menu(), "Mart")), set("2026-03"));
        let Do::Cal(Go::Show(c)) = of(&ask("\u{1}datetime-local|||").menu(), "3") else { panic!() };
        let Do::Cal(Go::Show(c)) = of(&c.menu(), "08") else { panic!() };
        assert_eq!(say(of(&c.menu(), "35")), set("2026-12-03T08:35"));
        // Klavyeyle
        let typed = |a: &str, k: &str| { let mut c = ask(a); for k in k.chars() { match c.key(Some(k)) { Some(Go::Show(n)) => c = *n, Some(Go::Set(_, v)) => return v, None => {} } } c.menu().items[1].0.clone() };
        assert_eq!([typed("\u{1}date|||", "29.02.2024"), typed("\u{1}date|||", "2912"), typed("\u{1}date|||", "30022024"), typed("\u{1}time|||", "0915"), typed("\u{1}color|||", "FF8800")], ["2024-02-29", "29.12.____", "Aralık 2026", "09:15", "#ff8800"]);
        assert!(open(5, (0.0, 0.0), "\u{1}date|9999999999-99-99|x|y", now).is_some() && open(5, (0.0, 0.0), "a", now).is_none());
        for (k, n) in [("date", 7), ("month", 3), ("time", 6), ("color", 8)] {
            let m = ask(&format!("\u{1}{k}|||")).menu();
            let l = m.cells();
            assert_eq!((l.len(), m.look), (m.items.len(), Look::Cal(n)));
            for (i, a) in l.iter().enumerate() { assert!(l[..i].iter().all(|b| a.x + 0.1 > b.x + b.w || b.x + 0.1 > a.x + a.w || a.y + 0.1 > b.y + b.h || b.y + 0.1 > a.y + a.h), "{k} {i}") }
        }
    }
}
