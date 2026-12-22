// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! macOS: reklam engelleme WebKit'in kendi içerik engelleyicisiyle (Safari'dekiyle aynı) yapılır.
use crate::{Ev, Proxy};
use block2::RcBlock;
use objc2::{rc::Retained, MainThreadMarker};
use objc2_foundation::{NSError, NSString};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
use std::{cell::RefCell, path::Path};
use wry::{WebView, WebViewExtMacOS};

thread_local!(static LIST: RefCell<Option<Retained<WKContentRuleList>>> = const { RefCell::new(None) });

/// Kuralları derler. Aynı sürüm daha önce derlendiyse WebKit diskteki hâlini kullanır.
pub fn compile(file: &Path, ver: &str, px: &Proxy) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm) }) else { return };
    let id = NSString::from_str(&format!("kizil-{ver}"));
    let (file, px, id2, store2) = (file.to_path_buf(), px.clone(), id.clone(), store.clone());
    let done = move |l: *mut WKContentRuleList, e: *mut NSError, px: &Proxy| {
        let list = unsafe { Retained::retain(l) };
        let err = unsafe { Retained::retain(e) }.map(|e| e.localizedDescription().to_string());
        let ok = list.is_some();
        LIST.with(|x| *x.borrow_mut() = list);
        let _ = px.send_event(Ev::Ext(crate::filters::NAME.into(), if ok { None } else { Some(err.unwrap_or_default()) }));
    };
    let look = RcBlock::new(move |l: *mut WKContentRuleList, _: *mut NSError| {
        if !l.is_null() {
            return done(l, std::ptr::null_mut(), &px);
        }
        let Ok(json) = std::fs::read_to_string(&file) else { return };
        let px = px.clone();
        let made = RcBlock::new(move |l: *mut WKContentRuleList, e: *mut NSError| done(l, e, &px));
        unsafe { store2.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&id2), Some(&NSString::from_str(&json)), Some(&made)) };
    });
    unsafe { store.lookUpContentRuleListForIdentifier_completionHandler(Some(&id), Some(&look)) };
}

/// Yeni sekmeye engelleyiciyi bağlar.
pub fn block(v: &WebView, on: bool) {
    if on {
        LIST.with(|l| {
            if let Some(l) = &*l.borrow() {
                unsafe { v.manager().addContentRuleList(l) };
            }
        });
    }
}
