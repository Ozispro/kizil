// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Reklam kutuları: resmi engellenen ya da "Reklam" etiketli bağlantı, boş ama tıklanabilir bir yer bırakmadan sayfadan kalkar.
//! Sistem motorundaki karşılığı `assets/web.js` içindedir; ikisi aynı kuralı uygular.
use crate::dom::{Data, Dom, Id};
use std::{collections::HashSet, sync::Arc};

pub struct Ads<'a> {
    /// Engelleyicinin durdurduğu resimler
    pub blocked: &'a HashSet<Arc<str>>,
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Has {
    /// Boşluk, betik, yalnızca reklam etiketi
    Nothing,
    Ad,
    Content,
}

fn label(t: &str) -> bool {
    matches!(t.trim().to_lowercase().as_str(), "reklam" | "sponsorlu" | "ad" | "ads" | "advertisement" | "sponsored" | "anzeige" | "publicidad" | "publicité")
}

impl Ads<'_> {
    /// Bu öğe ve içindekiler reklamdan ibaret mi? `src`: resmin adres anahtarı
    pub fn gone(&self, d: &Dom, n: Id, src: &dyn Fn(Id) -> Option<Arc<str>>) -> bool {
        d.is_elem(n) && self.look(d, n, src, 0) == Has::Ad
    }

    fn look(&self, d: &Dom, n: Id, src: &dyn Fn(Id) -> Option<Arc<str>>, depth: u32) -> Has {
        let tag = match &d.nodes[n].data {
            Data::Text(t) => return if t.trim().is_empty() || label(t) { Has::Nothing } else { Has::Content },
            Data::Elem { tag, .. } => tag.as_str(),
            Data::Comment(_) => return Has::Nothing,
            Data::Doc => return Has::Content,
        };
        match tag {
            "script" | "style" | "noscript" | "template" | "br" | "source" => Has::Nothing,
            "img" => if !self.blocked.is_empty() && src(n).is_some_and(|k| self.blocked.contains(&k)) { Has::Ad } else { Has::Content },
            "a" if self.sponsored(d, n) => Has::Ad,
            "a" | "div" | "section" | "aside" | "center" | "figure" | "picture" | "p" | "span" | "li" | "ins" if depth < 10 => {
                let mut most = Has::Nothing;
                for k in &d.nodes[n].kids {
                    let h = self.look(d, *k, src, depth + 1);
                    if h == Has::Content { return h }
                    if h > most { most = h }
                }
                most
            }
            _ => Has::Content,
        }
    }

    /// Hem `rel=sponsored` hem de görünür reklam etiketi gerekir: ortaklık bağlantıları (ör. yazı içindeki ürünler) kalır
    fn sponsored(&self, d: &Dom, n: Id) -> bool {
        if d.attr(n, "href").is_none() || !d.attr(n, "rel").is_some_and(|r| r.split_ascii_whitespace().any(|r| r.eq_ignore_ascii_case("sponsored"))) {
            return false;
        }
        let mut found = false;
        d.walk(n, &mut |d, x| {
            found |= matches!(&d.nodes[x].data, Data::Text(t) if label(t));
            !found
        });
        found
    }
}
