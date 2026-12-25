// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Güncelleme sol üstte kısaca anlatılır: taranıyor, iniyor (yüzde), kuruluyor. Neyin ne kadar duracağı burada, çizimi src/ui.rs'te.
use crate::update::News;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Look,
    Fresh,
    Missed,
    Load(String, u64),
    Set(String),
}
pub struct Note {
    pub kind: Kind,
    pub at: Instant,
    /// Kullanıcı tıklayıp kapattı; indirme bitene kadar çizilmez
    pub hush: bool,
}
impl Note {
    /// Yeni haberden sonra ekranda duracak ileti
    pub fn next(old: Option<Note>, n: &News) -> Option<Note> {
        let new = |kind| Some(Note { kind, at: Instant::now(), hush: false });
        match n {
            News::Look => new(Kind::Look),
            // Yalnızca başladığı görülen işin sonu söylenir: arka plandaki yinelemeler ses çıkarmaz
            News::Latest => old.and_then(|_| new(Kind::Fresh)),
            News::Failed(_) => old.and_then(|o| if o.hush { None } else { new(Kind::Missed) }),
            News::Load(..) | News::Set(_) => {
                let kind = if let News::Load(v, p) = n { Kind::Load(v.clone(), *p) } else if let News::Set(v) = n { Kind::Set(v.clone()) } else { return None };
                let o = old.filter(|o| matches!(o.kind, Kind::Load(..) | Kind::Set(_)));
                Some(Note { kind, at: o.as_ref().map_or_else(Instant::now, |o| o.at), hush: o.is_some_and(|o| o.hush) })
            }
            // Bunları güncelleme kartı anlatır
            News::Offer(_) | News::Ready(_) | News::Manual(_) => None,
        }
    }
    pub fn text(&self) -> String {
        let me = crate::surum::name();
        match &self.kind {
            Kind::Look => "Güncellemeler taranıyor".into(),
            Kind::Fresh => format!("{me} güncel"),
            Kind::Missed => "Güncellemeye ulaşılamadı".into(),
            Kind::Load(v, p) => format!("{me} {v} iniyor: %{p}"),
            Kind::Set(v) => format!("{me} {v} kuruluyor"),
        }
    }
    /// Çubuğun dolu bölümü (baş, son); çubuksuz iletide yok
    pub fn bar(&self) -> Option<(f32, f32)> {
        match self.kind {
            Kind::Load(_, p) => Some((0.0, p.min(100) as f32 / 100.0)),
            // Kurulumun ne kadar süreceği bilinmez: parça gidip gelir
            Kind::Set(_) => { let a = 0.35 + 0.35 * (self.at.elapsed().as_secs_f32() * 3.0).sin(); Some((a, a + 0.3)) }
            _ => None,
        }
    }
    /// Çubuk ya da dönen noktalar hareket ediyor mu
    pub fn moves(&self) -> bool { matches!(self.kind, Kind::Look | Kind::Set(_)) }
    pub fn over(&self) -> bool {
        let most = match self.kind { Kind::Look => 30.0, Kind::Fresh => 2.0, Kind::Missed => 4.0, _ => return false };
        self.at.elapsed() >= Duration::from_secs_f32(most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows() {
        let go = |o, n: News| Note::next(o, &n);
        let kind = |n: &Option<Note>| n.as_ref().map(|n| n.kind.clone());
        let n = go(None, News::Look);
        assert_eq!(kind(&n), Some(Kind::Look));
        assert_eq!(kind(&go(n, News::Latest)), Some(Kind::Fresh));
        assert!(go(None, News::Latest).is_none() && go(None, News::Failed("x".into())).is_none(), "arka plandaki yineleme sessizdir");
        assert_eq!(kind(&go(go(None, News::Look), News::Failed("x".into()))), Some(Kind::Missed));
        let mut n = go(go(None, News::Look), News::Load("9.0.1".into(), 40));
        assert_eq!(n.as_ref().unwrap().bar(), Some((0.0, 0.4)));
        assert!(n.as_ref().unwrap().text().ends_with("9.0.1 iniyor: %40") && !n.as_ref().unwrap().over());
        n.as_mut().unwrap().hush = true;
        let n = go(go(n, News::Load("9.0.1".into(), 100)), News::Set("9.0.1".into()));
        assert!(n.as_ref().unwrap().hush, "kapatılan ileti geri gelmez");
        assert!(go(n, News::Ready("9.0.1".into())).is_none());
    }
}
