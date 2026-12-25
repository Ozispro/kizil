// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! assets/gl.js ile çizen kitaplık (motor/gl) arasındaki kapı: `N.gl(iş, çizim alanı, …)`. Şimdilik yalnızca PhET
//! simülasyonlarına açıktır; yabancı sitelerin gölgelendiricileri denetlenmeden ekran kartına verilmez.
use super::*;
use ::gl::{Gl, Reply, Want};

thread_local! { static ALL: RefCell<HashMap<Id, Gl>> = RefCell::default(); }
/// Bir sayfanın açabileceği çizim sayısı
const MANY: usize = 16;

/// Sayfa bitti: çizimleri de biter
pub fn clear() {
    let _ = ALL.try_with(|a| {
        if a.borrow().is_empty() { return }
        let _open = ::gl::gate();
        a.borrow_mut().clear();
    });
}
fn with<R>(i: Id, f: impl FnOnce(&mut Gl) -> R) -> Option<R> {
    ALL.with(|a| a.borrow_mut().get_mut(&i).map(f))
}

pub fn call(a: &mut dyn Args) -> Result<V, Halt> {
    let (op, i) = (text(a, 0)?, id(a, 1));
    let _open = ::gl::gate();
    let side = |v: f64| v.clamp(1.0, 16384.0) as u32;
    match op.as_str() {
        "can" => Ok(V::Bool(page(|p| p.rich() && p.sim() || cfg!(feature = "cek") && std::env::var_os("ATES").is_some())?)),
        "solid" => Ok(V::Bool(page(|p| crate::web::solid(&p.addr))?)),
        "table" => Ok(s(::gl::TABLE)),
        // Açılan alanın eni, boyu ve işlemciyle mi çizildiği; açılamazsa null
        "new" => {
            let (b, w, h) = (num(a, 2) as u32, side(num(a, 3)), side(num(a, 4)));
            if !page(|p| p.has(i) && p.rich() && (p.sim() || cfg!(feature = "cek")))? || ALL.with(|a| a.borrow().len()) >= MANY { return Ok(V::Null) }
            ::gl::mark(crate::store::data().join("webgl-deneniyor"));
            let on = |n: u32| b & 1 << n != 0;
            let Some(g) = Gl::new(Want { two: on(0), alpha: on(1), depth: on(2), stencil: on(3), smooth: on(4), premultiplied: on(5), keep: on(6) }, w, h) else { return Ok(V::Null) };
            let (w, h) = g.sides();
            ALL.with(|a| a.borrow_mut().insert(i, g));
            list([w as f64, h as f64, f64::from(Gl::soft())].map(V::Num))
        }
        "size" => {
            let (w, h) = (side(num(a, 2)), side(num(a, 3)));
            match with(i, |g| g.size(w, h).then(|| g.sides())).flatten() { Some((w, h)) => list([w, h].map(|v| V::Num(v as f64))), None => Ok(V::Null) }
        }
        "run" => { let b = a.bytes(2).unwrap_or_default(); Ok(V::Bool(with(i, |g| g.run(&b)).is_some())) }
        "ask" => {
            let b = a.bytes(2).unwrap_or_default();
            Ok(match with(i, |g| g.ask(&b)) { Some(Reply::Json(v)) => V::Str(v.to_string()), Some(Reply::Bytes(b)) => V::Bytes(b), None => V::Null })
        }
        // Bir süredir çizilmeyen alanlar küçültülür. Sırada bekleyen varsa true
        "rest" => {
            let more = ALL.with(|a| a.borrow_mut().values_mut().fold(false, |m, g| g.rest() | m));
            ::gl::trim();
            Ok(V::Bool(more))
        }
        "show" => {
            let done = page(|p| {
                let done = p.board(i).is_some_and(|d| {
                    d.fit(with(i, |g| g.thin()).unwrap_or(false));
                    d.dirty = true;
                    let w = d.pix.width() as usize;
                    with(i, |g| g.paint(true, Arc::make_mut(&mut d.pix).data_mut(), w)).unwrap_or(false)
                });
                if done && p.frame.is_none() { p.frame = Some(Instant::now() + Duration::from_millis(15)) }
                done
            })?;
            Ok(V::Bool(done))
        }
        // Doku olacak resim: en, boy, RGBA. Hazır değilse null, başka sitedense false
        "pic" => Ok(match page(|p| p.source(i, usize::MAX))? {
            None => V::Null,
            Some((_, true)) => V::Bool(false),
            Some((p, _)) => {
                let mut o = Vec::with_capacity(8 + p.data().len());
                o.extend(p.width().to_le_bytes());
                o.extend(p.height().to_le_bytes());
                o.extend(p.pixels().iter().flat_map(|c| { let c = c.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }));
                V::Bytes(o)
            }
        }),
        _ => Ok(V::Undef),
    }
}
