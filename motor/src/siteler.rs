// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Hangi site hangi motorla açılır? Masaüstü ve iOS sürümleri aynı listeyi kullanır.
use crate::net;

/// Bizim motorun henüz kaldıramadığı bilinen uygulama siteleri; doğrudan sistem motorunda açılır.
/// Listede olmayanlar KızılFire'da açılır; sorun çıkınca öteki motor yalnızca önerilir.
pub fn heavy(u: &url::Url) -> bool {
    const SITES: &str = " youtube.com youtube-nocookie.com youtu.be google.com google.com.tr gmail.com instagram.com facebook.com messenger.com whatsapp.com threads.net x.com twitter.com t.co tiktok.com telegram.org discord.com discord.gg snapchat.com reddit.com linkedin.com twitch.tv kick.com netflix.com disneyplus.com primevideo.com blutv.com exxen.com gain.tv puhutv.com tabii.com hbomax.com max.com mubi.com spotify.com soundcloud.com deezer.com icloud.com live.com office.com outlook.com sharepoint.com teams.com skype.com zoom.us notion.so notion.com trello.com slack.com figma.com canva.com chatgpt.com openai.com claude.ai claude.com anthropic.com copilot.com perplexity.ai deepl.com amazon.com amazon.com.tr trendyol.com hepsiburada.com gittigidiyor.com sahibinden.com letgo.com dolap.com shein.com ebay.com ebay.co.uk etsy.com booking.com obilet.com biletix.com flypgs.com yemeksepeti.com getir.com sokmarket.com.tr mediamarkt.com.tr vatanbilgisayar.com turkiye.gov.tr eba.gov.tr ziraatbank.com.tr isbank.com.tr garantibbva.com.tr yapikredi.com.tr akbank.com vakifbank.com.tr halkbank.com.tr qnb.com.tr denizbank.com teb.com.tr enpara.com papara.com paypal.com binance.com tradingview.com ea.com riotgames.com chess.com duolingo.com kahoot.it quizlet.com khanacademy.org udemy.com coursera.org scratch.mit.edu replit.com codepen.io stackblitz.com dropbox.com mega.nz wetransfer.com box.com maps.me speedtest.net beinsports.com.tr ";
    // Tanıtım sayfaları bizim motorda düzgün açılanlar: yalnızca kök adresleri. Uygulamaları ve internet şubeleri
    // (`app.slack.com`, `web.telegram.org`, `isube.…`) sistem motorunda kalır
    const FRONT: &str = " discord.com slack.com zoom.us telegram.org notion.com isbank.com.tr akbank.com vakifbank.com.tr halkbank.com.tr ziraatbank.com.tr garantibbva.com.tr qnb.com.tr denizbank.com enpara.com ";
    let Some(h) = u.host_str() else { return false };
    let s = net::site(h);
    // Bu ikisi masaüstünde V8 ile denendi. iOS'ta betikleri Boa yorumlar: aynı siteler orada sistem motorunda kalır
    const V8: &str = " pinterest.com bing.com n11.com ciceksepeti.com aliexpress.com temu.com airbnb.com airbnb.com.tr skyscanner.com.tr trivago.com.tr enuygun.com passo.com.tr thy.com turkishairlines.com migros.com.tr a101.com.tr teknosa.com osym.gov.tr roblox.com minecraft.net epicgames.com steampowered.com steamcommunity.com lichess.org kahoot.com turkcell.com.tr vodafone.com.tr turktelekom.com.tr openstreetmap.org waze.com yandex.com yandex.com.tr trt.net.tr ";
    if cfg!(target_os = "ios") {
        if V8.contains(&format!(" {s} ")) { return true }
    } else if h.trim_start_matches("www.") == s && FRONT.contains(&format!(" {s} ")) { return false }
    // Uygulaması aynı adreste olanların yalnız kapısı bizdedir: `trello.com/`, `canva.com/tr_tr/`
    let door = u.path().trim_matches('/');
    if !cfg!(target_os = "ios") && matches!(&*s, "trello.com" | "canva.com") && h.trim_start_matches("www.") == s && (door.is_empty() || matches!(door.len(), 2 | 5) && door.bytes().enumerate().all(|(i, c)| if i == 2 { matches!(c, b'_' | b'-') } else { c.is_ascii_alphabetic() })) { return false }
    // iOS'un WebKit'i telefonla birlikte yaşlanır; YouTube orada da V8 ile bizim motorda açılır (Müzik ve Stüdyo değil)
    if cfg!(target_os = "ios") && matches!(h, "youtube.com" | "www.youtube.com" | "m.youtube.com" | "youtu.be") { return false }
    // Betiksiz de çalışan özel sürümler bizim motorda kalır
    if matches!(h, "old.reddit.com" | "lite.duckduckgo.com" | "html.duckduckgo.com") { return false }
    // PhET'in simülasyonları +Fire ile bizim motorda açılır; sitenin tanıtım sayfaları sistem motorunda.
    // 3B çizim (motor/gl) macOS'ta ve iOS'ta yok: oradaki 3B simülasyonlar da sistem motorunda
    if phet(h) { return sim(u).is_none() || cfg!(any(target_os = "macos", target_os = "ios")) && solid(u) }
    SITES.contains(&format!(" {s} ")) || SITES.contains(&format!(" {} ", h.trim_start_matches("www.")))
}

const PHET: &str = "phet.colorado.edu";
fn phet(h: &str) -> bool {
    h == PHET || cfg!(feature = "cek") && std::env::var("PHET").is_ok_and(|x| x == h)
}
/// Bilinen 3B simülasyonlar
pub fn solid(u: &url::Url) -> bool {
    sim(u).is_some_and(|s| matches!(s, "molecule-shapes" | "molecule-shapes-basics" | "build-a-molecule" | "density" | "buoyancy" | "buoyancy-basics"))
}
/// Adres bir PhET simülasyonuysa adı
pub fn sim(u: &url::Url) -> Option<&str> {
    let mut p = u.path_segments().filter(|_| u.host_str().is_some_and(phet))?;
    if (p.next(), p.next()) != (Some("sims"), Some("html")) { return None }
    p.next().filter(|s| !s.is_empty())
}
/// Motor seçiminin hatırlandığı ad: site. Simülasyonlar tek tek hatırlanır, birinin geçişi ötekileri etkilemez
pub fn key(u: &url::Url) -> String {
    sim(u).map_or_else(|| net::site(u.host_str().unwrap_or("")), |s| format!("{PHET}/{s}"))
}

/// "+Fire": betiklerini V8'in çalıştırdığı siteler. V8 makine kodu ürettiği için çok hızlıdır; KızılFire'ın sayfaları ayrı
/// süreçte olmadığından yalnızca güvenilen sitelerde ve şifreli bağlantıda kullanılır.
pub fn fire(u: &url::Url) -> bool {
    if cfg!(feature = "cek") && std::env::var_os("ATES").is_some() { return true }
    let Some(h) = u.host_str().filter(|_| u.scheme() == "https" && u.port().is_none()) else { return false };
    matches!(net::site(h).as_str(), "youtube.com" | "youtube-nocookie.com") || matches!(h, "youtube.googleapis.com" | PHET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        for s in ["https://www.youtube.com/watch?v=1", "https://trello.com/b/abc/pano", "https://www.canva.com/design/x/edit", "https://www.canva.com/tr_tr/ai", "https://mail.google.com/", "https://www.booking.com/x", "https://web.whatsapp.com", "https://giris.turkiye.gov.tr/", "https://phet.colorado.edu/tr/", "https://sube.akbank.com/", "https://app.slack.com/", "https://web.telegram.org/k/"] { assert!(heavy(&u(s)), "{s}") }
        assert_eq!(heavy(&u("https://phet.colorado.edu/sims/html/density/latest/density_tr.html")), cfg!(any(target_os = "macos", target_os = "ios")));
        for s in ["https://www.akbank.com/", "https://trello.com/", "https://www.canva.com/tr_tr/", "https://www.notion.com/", "https://telegram.org/", "https://store.steampowered.com/", "https://www.n11.com/", "https://tr.wikipedia.org/", "https://old.reddit.com/", "https://youtube.com.kotu.net/", "https://sozluk.gov.tr/", "https://phet.colorado.edu/sims/html/ph-scale/latest/ph-scale_tr.html"] { assert!(!heavy(&u(s)), "{s}") }
        assert_eq!(key(&u("https://phet.colorado.edu/sims/html/ph-scale/latest/ph-scale_tr.html")), "phet.colorado.edu/ph-scale");
        assert_eq!(key(&u("https://phet.colorado.edu/tr/simulations/ph-scale")), "colorado.edu");
    }
}
