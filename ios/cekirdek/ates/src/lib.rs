// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! `motor/ates` ile aynı arayüz, V8 olmadan. iOS uygulamaların çalışırken makine kodu üretmesine izin vermediği için
//! V8'in hız üstünlüğü orada yoktur; motorun ortak dosyaları değişmeden derlensin diye yalnızca türler tanımlanır.
#![forbid(unsafe_code)]
use std::time::Duration;

/// İki dil motorunun da anladığı değer
#[derive(Debug, Clone, PartialEq)]
pub enum V {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<V>),
    /// Betikte ArrayBuffer olur
    Bytes(Vec<u8>),
    /// İşçilerle değiş tokuş edilen paketlenmiş değer; Boa'da yok
    Packed(Vec<u8>),
}
impl From<bool> for V { fn from(v: bool) -> Self { V::Bool(v) } }
impl From<f64> for V { fn from(v: f64) -> Self { V::Num(v) } }
impl From<f32> for V { fn from(v: f32) -> Self { V::Num(v as f64) } }
impl From<i32> for V { fn from(v: i32) -> Self { V::Num(v as f64) } }
impl From<u32> for V { fn from(v: u32) -> Self { V::Num(v as f64) } }
impl From<&str> for V { fn from(v: &str) -> Self { V::Str(v.into()) } }
impl From<String> for V { fn from(v: String) -> Self { V::Str(v) } }

/// Yerel işlev neden yarıda kaldı
pub enum Halt {
    Stop,
    Range(String),
    Thrown,
}

/// Yerel işlevin gördüğü bağımsız değişkenler
pub trait Args {
    fn num(&self, i: usize) -> Option<f64>;
    fn yes(&self, i: usize) -> bool;
    fn none(&self, i: usize) -> bool;
    fn text(&mut self, i: usize) -> Result<String, Halt>;
    fn bytes(&mut self, i: usize) -> Option<Vec<u8>>;
    fn run(&mut self, src: &str, at: &str) -> Result<(), Halt>;
    fn load(&mut self, src: &str, at: &str) -> Result<(), Halt> { self.run(src, at) }
    fn pack(&mut self, _: usize) -> Result<Vec<u8>, Halt> { Ok(vec![]) }
    fn near(&mut self, _: usize) -> String { String::new() }
}
pub type Native = fn(&mut dyn Args) -> Result<V, Halt>;

#[derive(Clone, Copy)]
pub struct Hooks {
    pub locate: fn(&str, &str) -> Option<String>,
    pub complain: fn(&str),
    pub loose: fn(&str),
}

pub struct Dead;
pub enum Graph { Ready, Missing(Vec<String>), Bad(String) }

pub fn prepare() {}
/// Geliştirme anahtarı; burada yalnızca yeri var
pub static NOSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn waiting<T>(f: impl FnOnce() -> T) -> T { f() }
/// Masaüstündeki V8'in Chrome sürümü; siteler tarayıcının yaşını bundan anlar. `motor/ates` ile birlikte yükseltilir
pub fn chrome() -> String { "158".into() }

/// Hiç oluşturulamayan motor
pub enum Vm {}
impl Vm {
    pub fn leash(&mut self, _: std::sync::Arc<std::sync::atomic::AtomicBool>) {}
    pub fn new(_: &'static [(&'static str, Native)], _: &str, _: Hooks, _: usize, _: Duration) -> Result<Self, String> { Err("bu sürümde V8 yok".into()) }
    pub fn gate(&mut self, _: Vec<V>) -> Result<Option<V>, Dead> { match *self {} }
    pub fn eval(&mut self, _: &str, _: &str) -> Result<(), Dead> { match *self {} }
    pub fn admit(&mut self, _: &str, _: &str, _: &str, _: bool) -> Option<usize> { match *self {} }
    pub fn lost(&mut self, _: &str) { match *self {} }
    pub fn known(&self, _: &str) -> Option<Option<usize>> { match *self {} }
    pub fn graph(&self, _: usize) -> Graph { match *self {} }
    pub fn launch(&mut self, _: usize, _: Option<u32>) -> Result<(), Dead> { match *self {} }
    pub fn slim(&mut self) { match *self {} }
}
