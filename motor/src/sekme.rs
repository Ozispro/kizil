// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sekme grupları, solda duran dikey sekmeler, sekmeyi sürükleyerek taşıma ve açık sekmelerde arama. `ui.rs`nin parçasıdır.
use super::*;
use std::sync::atomic::AtomicU32;

/// Soldaki sekme bölümünün eni; sekmeler üstteyse 0
static ASIDE: AtomicU32 = AtomicU32::new(0);
pub(super) fn side() -> f32 { ASIDE.load(Relaxed) as f32 }
/// Üstteki sekme çubuğunun boyu; sekmeler soldaysa çubuk yoktur
pub(super) fn tabs_h() -> f32 { if side() > 0.0 { 0.0 } else { 40.0 } }
/// Sayfaların başladığı yer
pub(super) fn top_h() -> f32 { under() + cubuk::marks_h() }

const WIDE: f32 = 216.0;
const SLIM: f32 = 52.0;
/// Dikey sekmelerde bir sekmenin ve grup başlığının boyu
const ROW: f32 = 36.0;
const HEAD: f32 = 32.0;
/// Fare bundan az oynadıysa sekmeye yalnızca tıklanmıştır
const PULL: f32 = 9.0;
pub(super) const NAMING: &str = "Grup adı";
/// Açık sekmeye götüren iç adres
const JUMP: &str = "kizil:sekme?i=";

pub(super) const COLORS: [(&str, Rgba); 8] = [
    ("Mavi", Rgba(74, 144, 255, 255)), ("Kırmızı", Rgba(240, 78, 98, 255)), ("Sarı", Rgba(226, 172, 32, 255)), ("Yeşil", Rgba(46, 184, 114, 255)),
    ("Pembe", Rgba(232, 98, 176, 255)), ("Mor", Rgba(158, 112, 255, 255)), ("Turkuaz", Rgba(34, 182, 198, 255)), ("Turuncu", Rgba(242, 134, 52, 255)),
];

pub(super) struct Group { pub id: u32, pub name: String, pub color: usize, pub shut: bool, /** başlığının çubuktaki eni */ pub w: f32 }
struct Drag { id: u64, from: (f32, f32), on: bool }
#[derive(Default)]
pub(super) struct Strip {
    pub groups: Vec<Group>,
    next: u32,
    drag: Option<Drag>,
    /// Adı yazılan grup
    pub naming: Option<(u32, Edit)>,
    /// Dikey sekmelerin kaydırma yeri; seçili sekme görünür yere getirilsin mi
    roll: f32,
    pub reveal: bool,
}
#[derive(Clone, PartialEq, Debug)]
pub(super) enum G { New(u64), Put(u64, u32), Out(u64), Fold(u32), Name(u32), Colors(u32), Paint(u32, usize), Free(u32), Close(u32), Copy(u64), Only(u64), Turn }

/// Sekmelerin yeni sırası: sabitler solda, aynı gruptakiler ilk üyenin yerinde yan yana. `(sabit mi, grup)`
fn order(l: &[(bool, u32)]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..l.len()).filter(|i| l[*i].0).collect();
    for i in 0..l.len() {
        if l[i].0 || o.contains(&i) { continue }
        if l[i].1 == 0 { o.push(i) } else { o.extend((i..l.len()).filter(|j| !l[*j].0 && l[*j].1 == l[i].1)) }
    }
    o
}
/// Taşınan sekmenin yeni yerinde alacağı grup: iki yanındaki aynı gruptansa onların, kendi grubunun kenarındaysa kendisinin
fn landed(own: u32, alone: bool, before: u32, after: u32) -> u32 {
    if before == after && before != 0 { before } else if alone || own == before || own == after { own } else { 0 }
}

impl App {
    fn group_of(&self, id: u32) -> Option<&Group> { self.sek.groups.iter().find(|g| g.id == id) }
    fn folded(&self, id: u32) -> bool { id != 0 && self.group_of(id).is_some_and(|g| g.shut) }
    /// Sekme, kapalı duran bir grubun içinde mi
    pub(super) fn tucked(&self, i: usize) -> bool { self.folded(self.tabs[i].group) }
    fn hue(&self, id: u32) -> Rgba { self.group_of(id).map_or(dim(), |g| COLORS[g.color % COLORS.len()].1) }

    /// Grupların düzenini korur: üyeler yan yana durur, boşalan grup silinir
    pub(super) fn tidy(&mut self) {
        let cur = self.tabs.get(self.cur).map(|t| t.id);
        for t in &mut self.tabs { if t.pin || !self.sek.groups.iter().any(|g| g.id == t.group) { t.group = 0 } }
        let o = order(&self.tabs.iter().map(|t| (t.pin, t.group)).collect::<Vec<_>>());
        if o.iter().enumerate().any(|(a, b)| a != *b) {
            let mut l: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
            self.tabs = o.into_iter().filter_map(|i| l[i].take()).collect();
            self.ghosts.clear();
        }
        let tabs = &self.tabs;
        self.sek.groups.retain(|g| tabs.iter().any(|t| t.group == g.id));
        if self.sek.naming.as_ref().is_some_and(|n| self.group_of(n.0).is_none()) { self.sek.naming = None }
        if let Some(i) = cur.and_then(|c| self.index(c)) { self.cur = i }
    }
    /// Kayıtlı grupları okur; sekmeler daha önce okunmuş olmalıdır
    pub(super) fn read_groups(&mut self) {
        let l: Vec<Group> = self.s.v["groups"].as_array().into_iter().flatten().filter_map(|x| {
            Some(Group { id: x[0].as_u64().filter(|n| *n > 0)? as u32, name: x[1].as_str()?.chars().take(40).collect(), color: x[2].as_u64().unwrap_or(0) as usize % COLORS.len(), shut: x[3] == true, w: 0.0 })
        }).collect();
        self.sek.next = l.iter().map(|g| g.id).max().unwrap_or(0);
        self.sek.groups = l;
        self.tidy();
    }
    pub(super) fn note_groups(&mut self) {
        // Yalnız gizli sekmelerden oluşan grup yazılmaz
        self.s.v["groups"] = json!(self.sek.groups.iter().filter(|g| self.tabs.iter().any(|t| t.group == g.id && !t.quiet)).map(|g| json!([g.id, g.name, g.color, g.shut])).collect::<Vec<_>>());
    }

    pub(super) fn group(&mut self, g: G) {
        match g {
            G::New(id) => {
                let Some(i) = self.index(id) else { return };
                self.sek.next += 1;
                let n = self.sek.next;
                // Kullanılmayan ilk renk
                let color = (0..COLORS.len()).find(|c| !self.sek.groups.iter().any(|g| g.color == *c)).unwrap_or(n as usize % COLORS.len());
                self.sek.groups.push(Group { id: n, name: "Yeni grup".into(), color, shut: false, w: 0.0 });
                self.tabs[i].group = n;
                self.tidy();
                self.rename(n);
            }
            G::Put(id, g) => {
                let Some(i) = self.index(id) else { return };
                self.tabs[i].group = g;
                self.tidy();
                if self.tabs[self.cur].id == id { if let Some(g) = self.sek.groups.iter_mut().find(|x| x.id == g) { g.shut = false } }
            }
            G::Out(id) => {
                let Some(i) = self.index(id) else { return };
                // Grubun arkasına geçer, yoksa grup ikiye bölünürdü
                let (cur, g) = (self.tabs[self.cur].id, self.tabs[i].group);
                let mut t = self.tabs.remove(i);
                t.group = 0;
                let at = self.tabs.iter().rposition(|t| t.group == g).map_or(i, |p| p + 1);
                self.tabs.insert(at, t);
                self.cur = self.index(cur).unwrap_or(0);
                self.ghosts.clear();
                self.tidy();
            }
            G::Fold(id) => return self.fold(id),
            G::Name(id) => self.rename(id),
            G::Colors(id) => {
                let items = COLORS.iter().enumerate().map(|(i, c)| (c.0.to_string(), Do::Group(G::Paint(id, i)))).collect();
                self.menu = Some(Menu::new(self.mouse, 200.0, Look::Plain, items));
            }
            G::Paint(id, c) => if let Some(g) = self.sek.groups.iter_mut().find(|g| g.id == id) { g.color = c },
            G::Free(id) => { for t in &mut self.tabs { if t.group == id { t.group = 0 } } self.tidy() }
            G::Close(id) => {
                let l: Vec<u64> = self.tabs.iter().filter(|t| t.group == id).map(|t| t.id).collect();
                self.shut_all(&l);
            }
            G::Copy(id) => {
                let Some(i) = self.index(id) else { return };
                let (u, quiet, at) = (self.tabs[i].url.clone(), self.tabs[i].quiet, self.tabs[i].group);
                self.show(i);
                self.open_as(&u, false, None, quiet);
                if let Some(t) = self.tabs.last_mut().filter(|t| t.url == HOME) { t.group = at }
                self.tidy();
            }
            G::Only(id) => {
                let l: Vec<u64> = self.tabs.iter().filter(|t| t.id != id && !t.pin).map(|t| t.id).collect();
                if let Some(i) = self.index(id) { self.show(i) }
                self.shut_all(&l);
                if !l.is_empty() { self.tell(format!("{} sekme kapandı. Geri getirmek için Ctrl+Shift+T", l.len())) }
            }
            G::Turn => {
                self.s.v["dikey"] = json!(!self.s.on("dikey", false));
                self.ghosts.clear();
                self.sek.reveal = true;
                self.fit();
            }
        }
        self.later();
        self.paint();
    }
    pub(super) fn shut_all(&mut self, l: &[u64]) {
        for id in l { if let Some(i) = self.index(*id) { self.shut(i) } }
        self.ghosts.clear();
    }
    /// Grubu kapatır ya da açar. İçindeki seçili sekme, dışarıdaki en yakın sekmeye bırakır yerini
    fn fold(&mut self, id: u32) {
        let Some(g) = self.sek.groups.iter_mut().find(|g| g.id == id) else { return };
        g.shut = !g.shut;
        if g.shut {
            if self.mate().is_some_and(|m| self.tabs[m].group == id || self.tabs[self.cur].group == id) { self.join() }
            if self.tabs[self.cur].group == id {
                let free = |i: &usize| !self.tucked(*i);
                match (self.cur..self.tabs.len()).find(free).or_else(|| (0..self.cur).rev().find(free)) { Some(i) => self.show(i), None => self.open(HOME, true, None) }
            }
        }
        self.later();
        self.paint();
    }
    fn rename(&mut self, id: u32) {
        let Some(g) = self.group_of(id) else { return };
        let mut e = Edit::new(&g.name);
        e.from = 0;
        self.keys();
        (self.addr, self.find, self.menu) = (None, None, None);
        self.sek.naming = Some((id, e));
    }
    /// Yazılan grup adını yerine koyar
    pub(super) fn named(&mut self) {
        let Some((id, e)) = self.sek.naming.take() else { return };
        let n: String = e.text().trim().chars().take(40).collect();
        if let Some(g) = self.sek.groups.iter_mut().find(|g| g.id == id).filter(|_| !n.is_empty()) { g.name = n }
        self.later();
        self.paint();
    }
    /// Grup adı yazılırken basılan tuş
    pub(super) fn name_key(&mut self, e: &KeyEvent) {
        let k = match &e.logical_key {
            WKey::Named(NamedKey::Enter | NamedKey::Tab) => return self.named(),
            WKey::Named(NamedKey::Escape) => { self.sek.naming = None; return self.paint() }
            WKey::Named(NamedKey::Backspace) => Some(Key::Back), WKey::Named(NamedKey::Delete) => Some(Key::Del), WKey::Named(NamedKey::ArrowLeft) => Some(Key::Left), WKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
            WKey::Named(NamedKey::Home) => Some(Key::Home), WKey::Named(NamedKey::End) => Some(Key::End),
            _ => None,
        };
        let m = self.mods;
        let text = e.text.as_deref().filter(|t| !(m.control_key() && !m.alt_key()) && !t.chars().any(char::is_control));
        if let Some((_, e)) = &mut self.sek.naming { if let Some(k) = k { e.key(k, m); } else if let Some(t) = text { e.put(t) } }
        self.paint();
    }
    pub(super) fn group_menu(&mut self, id: u32, at: (f32, f32)) {
        let Some(shut) = self.group_of(id).map(|g| g.shut) else { return };
        let g = |t: &str, g: G| (t.to_string(), Do::Group(g));
        self.menu = Some(Menu::new(at, 240.0, Look::Plain, vec![
            g(if shut { "Grubu aç" } else { "Grubu daralt" }, G::Fold(id)), g("Adını değiştir", G::Name(id)), g("Rengini değiştir", G::Colors(id)), g("Grubu dağıt", G::Free(id)), g("Gruptaki sekmeleri kapat", G::Close(id)),
        ]));
    }
    /// Sekmenin sağ tık menüsündeki yeni satırlar
    pub(super) fn tab_items(&self, i: usize) -> Vec<(String, Do)> {
        let t = &self.tabs[i];
        let mut l = vec![];
        let mut add = |t: String, g: G| l.push((t, Do::Group(g)));
        if !t.pin {
            add("Yeni gruba ekle".into(), G::New(t.id));
            for g in self.sek.groups.iter().filter(|g| g.id != t.group).take(6) { add(format!("\"{}\" grubuna ekle", g.name), G::Put(t.id, g.id)) }
            if t.group != 0 { add("Gruptan çıkar".into(), G::Out(t.id)) }
        }
        add("Sekmeyi çoğalt".into(), G::Copy(t.id));
        if self.tabs.iter().any(|o| o.id != t.id && !o.pin) { add("Öteki sekmeleri kapat".into(), G::Only(t.id)) }
        add(if side() > 0.0 { "Sekmeleri üste al" } else { "Sekmeleri sola al" }.into(), G::Turn);
        l
    }

    // ---- sürükleme ----

    pub(super) fn grab_tab(&mut self, i: usize) {
        if let Some(t) = self.tabs.get(i) { self.sek.drag = Some(Drag { id: t.id, from: self.mouse, on: false }) }
    }
    pub(super) fn drop_tab(&mut self) {
        if self.sek.drag.take().is_some_and(|d| d.on) { self.later(); self.paint() }
    }
    /// Basılı sekmeyi farenin altındaki yere taşır; true: fare sekme sürüklüyor
    pub(super) fn drag_tab(&mut self) -> bool {
        let (x, y) = self.mouse;
        let Some(d) = &mut self.sek.drag else { return false };
        d.on |= (x - d.from.0).hypot(y - d.from.1) > PULL;
        if !d.on { return false }
        let id = d.id;
        let Some(i) = self.index(id) else { return false };
        let tall = side() > 0.0;
        let over = self.hot.iter().find_map(|(r, a)| match a { Act::Tab(j) if if tall { y >= r.y && y < r.y + r.h } else { x >= r.x && x < r.x + r.w } => Some(*j), _ => None });
        if let Some(j) = over.filter(|j| *j != i && *j < self.tabs.len() && self.tabs[*j].pin == self.tabs[i].pin) {
            let cur = self.tabs[self.cur].id;
            let t = self.tabs.remove(i);
            self.tabs.insert(j, t);
            let g = |i: Option<usize>| i.and_then(|i| self.tabs.get(i)).map_or(0, |t| t.group);
            let own = self.tabs[j].group;
            let alone = own != 0 && self.tabs.iter().filter(|t| t.group == own).count() == 1;
            self.tabs[j].group = landed(own, alone, g(j.checked_sub(1)), g(Some(j + 1)));
            self.cur = self.index(cur).unwrap_or(0);
            self.ghosts.clear();
            self.tidy();
        }
        if let Some(w) = &self.win { w.set_cursor(CursorIcon::Grabbing) }
        self.paint();
        true
    }

    // ---- açık sekmelerde arama ----

    /// Adres kutusunu yalnızca açık sekmelerde arayacak biçimde açar
    pub(super) fn seek_tab(&mut self) {
        self.keys();
        (self.menu, self.find) = (None, None);
        self.addr = Some(Edit { tabs: true, ..Edit::default() });
        self.suggest();
        self.paint();
    }
    /// Aranan sözcüklere uyan açık sekmeler; en son bakılan önce gelir
    pub(super) fn tabs_like(&self, words: &[&str], most: usize) -> Vec<(String, String)> {
        let quiet = self.tabs[self.cur].quiet;
        let mut l: Vec<&Tab> = self.tabs.iter().enumerate().filter(|(i, t)| *i != self.cur && t.url != HOME && (quiet || !t.quiet)).map(|x| x.1).filter(|t| {
            let hay = format!("{} {}", t.url.to_lowercase(), t.title.to_lowercase());
            words.iter().all(|w| hay.contains(w))
        }).collect();
        l.sort_by_key(|t| std::cmp::Reverse(t.used));
        l.into_iter().take(most).map(|t| (format!("{JUMP}{}", t.id), t.title.clone())).collect()
    }
    /// İç adres bir sekmeyi gösteriyorsa ona geçer
    pub(super) fn jump(&mut self, u: &str) -> bool {
        let Some(id) = u.strip_prefix(JUMP) else { return false };
        self.addr = None;
        match id.parse().ok().and_then(|id| self.index(id)) { Some(i) => self.show(i), None => self.tell("Bu sekme kapanmış") }
        true
    }
    /// Öneri listesinde adresin yerinde yazan
    pub(super) fn where_to(&self, u: &str) -> String {
        let Some(id) = u.strip_prefix(JUMP) else { return u.into() };
        let host = id.parse().ok().and_then(|id| self.index(id)).and_then(|i| Url::parse(&self.tabs[i].url).ok()).and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()));
        host.map_or("Açık sekmeye geç".into(), |h| format!("Açık sekmeye geç · {h}"))
    }

    // ---- çizim ----

    /// Sekmelerin yerini ayara ve pencerenin enine göre kurar
    pub(super) fn lean(&self) {
        let w = self.size().0;
        let v = if !self.s.on("dikey", false) { 0.0 } else if self.s.on("dar", false) || w < 720.0 { SLIM } else { WIDE };
        ASIDE.store(v as u32, Relaxed);
        self.shelve();
    }
    /// Başlıkların enini ölçer; toplamını döndürür
    pub(super) fn heads(&mut self) -> f32 {
        let f = self.sh.pick(&"system-ui".into(), 600, false);
        let mut all = 0.0;
        for g in &mut self.sek.groups {
            g.w = if self.sek.naming.as_ref().is_some_and(|n| n.0 == g.id) { 150.0 } else { self.sh.width(f, 12.5, 0.0, &if g.shut { format!("{} ({})", g.name, self.tabs.iter().filter(|t| t.group == g.id).count()) } else { g.name.clone() }).min(140.0) + 27.0 };
            all += g.w;
        }
        all
    }
    /// `i` sırasındaki sekme bir grubun ilkiyse grubun numarası
    fn starts(&self, i: usize) -> Option<u32> {
        let g = self.tabs[i].group;
        (g != 0 && (i == 0 || self.tabs[i - 1].group != g)).then_some(g)
    }
    /// Üstteki çubukta grubun başlığı ve renk çizgisi; sonraki sekmenin yerini döndürür
    pub(super) fn draw_head(&mut self, i: usize, x: f32) -> f32 {
        let Some(id) = self.starts(i) else { return x };
        let Some(gw) = self.group_of(id).map(|g| g.w) else { return x };
        let long: f32 = self.tabs.iter().filter(|t| t.group == id).map(|t| t.w).sum();
        let c = self.hue(id);
        self.rect(R::new(x + 2.0, 2.0, gw + long - 8.0, 2.5), c, 1.0);
        self.draw_name(id, R::new(x + 2.0, 10.0, gw - 6.0, 24.0));
        x + gw
    }
    fn draw_name(&mut self, id: u32, r: R) {
        let c = self.hue(id);
        if let Some((_, e)) = self.sek.naming.clone().filter(|n| n.0 == id) {
            self.rect(R::new(r.x - 1.5, r.y - 1.5, r.w + 3.0, r.h + 3.0), c, 8.0);
            self.rect(r, shade(Rgba(20, 20, 28, 255)), 7.0);
            return self.field(&e, R::new(r.x + 7.0, r.y, r.w - 14.0, r.h), NAMING);
        }
        let Some((name, shut)) = self.group_of(id).map(|g| (g.name.clone(), g.shut)) else { return };
        let over = r.has(self.mouse.0, self.mouse.1) && self.menu.is_none();
        self.rect(r, if over { Rgba(c.0.saturating_add(22), c.1.saturating_add(22), c.2.saturating_add(22), 255) } else { c }, 7.0);
        // Kapalı grupta kaç sekme olduğu yazar
        let n = self.tabs.iter().filter(|t| t.group == id).count();
        let dark = Rgba(16, 16, 22, 255);
        if r.w < 40.0 { self.label(r, &if shut { n.to_string() } else { name.chars().next().unwrap_or('?').to_uppercase().collect() }, 12.5, 600, dark, true) } else { self.label(R::new(r.x + 10.0, r.y, r.w - 14.0, r.h), &if shut { format!("{name} ({n})") } else { name }, 12.5, 600, dark, false) };
        self.hot.push((r, Act::Group(id)));
    }
    /// Sekmenin simgesi: yükleniyorsa dönen noktalar, gizliyse gözlük
    pub(super) fn draw_mark(&mut self, i: usize, x: f32, cy: f32) {
        let t = &self.tabs[i];
        let asleep = t.tx.is_none() && t.web.is_none();
        let (busy, icon, own, title, quiet) = (t.load < 1.0, if t.icon.is_empty() && !t.quiet { self.icon_for(&t.url) } else { t.icon.clone() }, t.own, t.title.clone(), t.quiet);
        if busy {
            // Dönen nokta
            let a = self.last.elapsed().as_secs_f32() + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 1000.0);
            let c = red();
            for q in 0..3 { let g = a * 6.0 - q as f32 * 0.7; self.rect(R::new(x + 8.0 + g.cos() * 6.0 - 1.8, cy + g.sin() * 6.0 - 1.8, 3.6, 3.6), Rgba(c.0, c.1, c.2, 255 - q * 80), 1.8) }
            self.strip = true;
        } else if quiet {
            self.icon("gizli", x + 8.0, cy, 19.0, VIOLET, false);
        } else {
            let p = if icon.is_empty() && own { self.logo.clone() } else { icon };
            let src = if p.len() == 64 * 64 { 64 } else { page::ICON };
            if p.is_empty() {
                self.rect(R::new(x, cy - 8.0, 16.0, 16.0), shade(Rgba(70, 70, 86, 255)), 4.0);
                let c: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
                self.label(R::new(x, cy - 8.0, 16.0, 16.0), &c, 11.0, 600, ink(), true);
            } else {
                let d = (16.0 * self.k).round() as u32;
                let mut small = shrink(&p, src, d);
                // Uyuyan sekmenin simgesi soluktur
                if asleep { small.iter_mut().for_each(|p| p[3] = (p[3] as f32 * 0.5) as u8) }
                self.stamp(&small, d, x * self.k, (cy - 8.0) * self.k);
            }
        }
    }
    /// Soldaki sekmeler
    pub(super) fn draw_side(&mut self, h: f32) {
        let (s, top, k) = (side(), top_h(), self.k);
        let slim = s < 100.0;
        let foot = if slim { 80.0 } else { 44.0 };
        let view = R::new(0.0, top, s - 1.0, (h - top - foot).max(1.0));
        self.ground(R::new(0.0, top, s, h - top), true, bg());
        self.rect(R::new(s - 1.0, top, 1.0, h - top), line(), 0.0);
        // Yerler: önce hepsi hesaplanır, sonra yalnızca görünenler çizilir
        let mut y = 6.0;
        let mut rows = vec![];
        for i in 0..self.tabs.len() {
            if let Some(g) = self.starts(i) { rows.push((y, HEAD, Err(g))); y += HEAD }
            if self.tucked(i) { continue }
            if i == self.cur && std::mem::take(&mut self.sek.reveal) { self.sek.roll = self.sek.roll.clamp((y + ROW - view.h).max(0.0), y.max(0.0)) }
            rows.push((y, ROW, Ok(i)));
            y += ROW;
        }
        self.sek.roll = self.sek.roll.clamp(0.0, (y + 6.0 - view.h).max(0.0));
        let (roll, (mx, my)) = (self.sek.roll, self.mouse);
        self.cv.push(R::new(0.0, view.y * k, view.w * k, view.h * k), [0.0; 4]);
        for (y, rh, what) in rows {
            let r = R::new(6.0, view.y + y - roll, s - 13.0, rh - 3.0);
            if r.y + r.h < view.y || r.y > view.y + view.h { continue }
            let first = self.hot.len();
            match what {
                Err(g) => self.draw_name(g, R::new(r.x, r.y + 3.0, r.w, r.h - 5.0)),
                Ok(i) => {
                    let (on, near, g) = (i == self.cur, i != self.cur && self.seen(i), self.tabs[i].group);
                    let over = r.has(mx, my) && view.has(mx, my) && self.menu.is_none();
                    if on || over || near { self.rect(r, if on { field() } else { hush(Rgba(24, 24, 32, 255)) }, 8.0); if on { self.rim(R::new(r.x, r.y, r.w, r.h), 8.0) } }
                    if g != 0 { let c = self.hue(g); self.rect(R::new(0.0, r.y - 2.0, 3.0, r.h + 4.0), c, 0.0) }
                    if on || near { let c = if on { self.tint(i) } else { dim() }; self.rect(R::new(r.x + r.w - 3.0, r.y + 8.0, 3.0, r.h - 16.0), c, 1.5) }
                    self.hot.push((r, Act::Tab(i)));
                    let cy = r.y + r.h / 2.0;
                    self.draw_mark(i, if slim { r.x + r.w / 2.0 - 8.0 } else { r.x + 9.0 }, cy);
                    if !slim {
                        let (title, pin) = (self.tabs[i].title.clone(), self.tabs[i].pin);
                        self.label(R::new(r.x + 34.0, r.y, r.w - 66.0, r.h), &title, 13.0, 400, if on { ink() } else { dim() }, false);
                        let q = R::new(r.x + r.w - 28.0, cy - 10.0, 20.0, 20.0);
                        if pin { self.icon("igne", q.x + 10.0, q.y + 10.0, 14.0, dim(), false) } else if on || over {
                            if q.has(mx, my) { self.rect(q, line(), 6.0) }
                            self.icon("kapat", q.x + 10.0, q.y + 10.0, 15.0, dim(), false);
                            self.hot.push((q, Act::Shut(i)));
                        }
                    }
                }
            }
            // Görünmeyen parçaya tıklanamaz
            for h in &mut self.hot[first..] { h.0 = h.0.and(&view) }
        }
        self.cv.pop();
        if y + 6.0 > view.h {
            let l = (view.h * view.h / (y + 6.0)).max(24.0);
            self.rect(R::new(s - 4.0, view.y + (view.h - l) * roll / (y + 6.0 - view.h).max(1.0), 2.0, l), Rgba(130, 130, 150, 150), 1.0);
        }
        let y = h - foot;
        self.rect(R::new(0.0, y, s - 1.0, 1.0), line(), 0.0);
        let turn = if slim { "ileri" } else { "geri" };
        if slim {
            self.button(R::new(9.0, y + 6.0, 32.0, 32.0), "arti", Act::New, true);
            self.button(R::new(9.0, y + 42.0, 32.0, 32.0), turn, Act::Slim, true);
        } else {
            let q = R::new(6.0, y + 6.0, s - 50.0, 32.0);
            if q.has(mx, my) && self.menu.is_none() { self.rect(q, field(), 8.0) }
            self.icon("arti", q.x + 17.0, q.y + 16.0, 20.0, ink(), false);
            self.label(R::new(q.x + 34.0, q.y, q.w - 36.0, q.h), "Yeni sekme", 13.0, 400, ink(), false);
            self.hot.push((q, Act::New));
            self.button(R::new(s - 40.0, y + 6.0, 32.0, 32.0), turn, Act::Slim, true);
        }
    }
    /// Dikey sekmeleri yalnızca simgelere daraltır ya da yazılarıyla açar
    pub(super) fn slim(&mut self) {
        let now = side() < 100.0;
        if now && self.size().0 < 720.0 { return self.tell("Pencere dar olduğu için yalnızca simgeler sığıyor") }
        self.s.v["dar"] = json!(!now);
        self.fit();
        self.later();
    }
    /// Fare dikey sekmelerin üstünde mi
    pub(super) fn on_side(&self, x: f32, y: f32) -> bool { self.film().is_none() && x >= 0.0 && x < side() && y >= top_h() }
    pub(super) fn roll_side(&mut self, d: f32) {
        self.sek.roll = (self.sek.roll - d).max(0.0);
        self.paint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_stay_together() {
        let n = |l: &[u32]| l.iter().map(|g| (false, *g)).collect::<Vec<_>>();
        assert_eq!(order(&n(&[0, 1, 0, 1, 2, 0, 2])), [0, 1, 3, 2, 4, 6, 5]);
        assert_eq!(order(&n(&[1, 1, 0])), [0, 1, 2]);
        // Sabitler hep solda; gruptaki sıraya karışmaz
        assert_eq!(order(&[(false, 1), (true, 0), (false, 0), (false, 1), (true, 0)]), [1, 4, 0, 3, 2]);
        assert!(order(&[]).is_empty());
    }
    #[test]
    fn dragging_changes_group() {
        // İki grup üyesinin arasına giren sekme gruba katılır
        assert_eq!(landed(0, false, 3, 3), 3);
        assert_eq!(landed(5, false, 3, 3), 3);
        // Kendi grubunun kenarında kalır, uzağa gidince ayrılır
        assert_eq!([landed(3, false, 3, 0), landed(3, false, 0, 3), landed(3, false, 0, 0), landed(3, false, 4, 0)], [3, 3, 0, 0]);
        // Tek sekmelik grup sekmesiyle birlikte taşınır
        assert_eq!(landed(3, true, 0, 0), 3);
        assert_eq!(landed(0, false, 3, 0), 0);
    }
}
