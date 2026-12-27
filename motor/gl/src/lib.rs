// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! KızılFire'ın WebGL'i. Sayfa tarafı (assets/gl.js) çağrıları ikili bir komut listesine yazar; `Gl::run` listeyi çizer,
//! yanıt bekleyenler tek tek `Gl::ask`'tan geçer. Sayfadan gelen hiçbir sayıya güvenilmez: tampon, indis ve doku sınırları
//! burada denetlenir. Sürücüye giden `unsafe` satırlar yalnızca bu kitaplıktadır.
mod egl;
pub use egl::mark;
use serde_json::{json, Value};
use std::{collections::HashMap, ffi::{c_char, c_void, CString}, ptr::null, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, MutexGuard}, time::{Duration, Instant}};

type P = *const c_void;
pub enum Reply { Json(Value), Bytes(Vec<u8>) }

/// Adların türü
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum K { B, T, P, S, F, R, V, A, Q, X }

/// Komut listesinin okuyucusu: 32 bitlik sözcükler
struct Words<'a>(&'a [u8]);
impl Words<'_> {
    fn u(&mut self) -> u32 {
        let Some((a, b)) = self.0.split_first_chunk::<4>() else { return 0 };
        self.0 = b;
        u32::from_le_bytes(*a)
    }
    fn i(&mut self) -> i32 { self.u() as i32 }
    fn f(&mut self) -> f32 { f32::from_bits(self.u()) }
    /// Uzunluğu başta duran veri
    fn data(&mut self) -> &[u8] {
        let n = (self.u() as usize).min(self.0.len());
        let (a, b) = self.0.split_at(n);
        self.0 = b.get((4 - n % 4) % 4..).unwrap_or(&[]);
        a
    }
    fn word(&mut self) -> Option<CString> { CString::new(self.data().to_vec()).ok() }
}

macro_rules! ty { (f) => { f32 }; (b) => { u8 }; ($o:ident) => { u32 }; }
macro_rules! get { ($s:ident, $a:ident, i) => { $a.u() }; ($s:ident, $a:ident, f) => { $a.f() }; ($s:ident, $a:ident, b) => { u8::from($a.u() != 0) }; ($s:ident, $a:ident, $k:ident) => { $s.name(K::$k, $a.u())? }; }

/// Bağımsız değişkenleri yalnızca sayı ve ad olan çağrılar. Sıraları komut numarasıdır
macro_rules! simple { ($($n:ident $($k:ident)*;)*) => {
    #[allow(non_snake_case)]
    struct Plain { $($n: unsafe extern "system" fn($(ty!($k)),*),)* }
    impl Plain {
        fn load(get: &dyn Fn(&str) -> P) -> Option<Self> {
            Some(Self { $($n: { let p = get(concat!("gl", stringify!($n))); if p.is_null() { return None } unsafe { std::mem::transmute::<P, unsafe extern "system" fn($(ty!($k)),*)>(p) } },)* })
        }
    }
    /// Betik tarafının aynı sırayla okuduğu tablo: "ad:türler;"
    pub const TABLE: &str = concat!($(stringify!($n), ":", $(stringify!($k),)* ";",)*);
    #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
    enum No { $($n,)* }
    impl Gl {
        fn plain(&mut self, op: u32, a: &mut Words) -> Option<()> {
            $(if op == No::$n as u32 { let f = self.p.$n; unsafe { f($(get!(self, a, $k)),*) }; return Some(()) })*
            None
        }
    }
} }
simple! {
    ActiveTexture i; AttachShader P S; BindRenderbuffer i R; BindTexture i T; BlendColor f f f f; BlendEquation i; BlendEquationSeparate i i;
    BlendFunc i i; BlendFuncSeparate i i i i; Clear i; ClearColor f f f f; ClearDepthf f; ClearStencil i; ColorMask b b b b; CompileShader S;
    CopyTexImage2D i i i i i i i i; CopyTexSubImage2D i i i i i i i i; CullFace i; DepthFunc i; DepthMask b; DepthRangef f f; DetachShader P S;
    Disable i; Enable i; FramebufferRenderbuffer i i i R; FramebufferTexture2D i i i T i; FrontFace i; GenerateMipmap i; Hint i i; LineWidth f;
    PolygonOffset f f; RenderbufferStorage i i i i; SampleCoverage f b; Scissor i i i i; StencilFunc i i i; StencilFuncSeparate i i i i;
    StencilMask i; StencilMaskSeparate i i; StencilOp i i i; StencilOpSeparate i i i i; TexParameterf i i f; TexParameteri i i i; ValidateProgram P;
    VertexAttrib4f i f f f f; Viewport i i i i;
    Uniform1f i f; Uniform2f i f f; Uniform3f i f f f; Uniform4f i f f f f; Uniform1i i i; Uniform2i i i i; Uniform3i i i i i; Uniform4i i i i i i;
    Uniform1ui i i; Uniform2ui i i i; Uniform3ui i i i i; Uniform4ui i i i i i;
    BlitFramebuffer i i i i i i i i i i; RenderbufferStorageMultisample i i i i i; FramebufferTextureLayer i i T i i; TexStorage2D i i i i i;
    TexStorage3D i i i i i i; CopyTexSubImage3D i i i i i i i i i; UniformBlockBinding P i i; VertexAttribI4i i i i i i; VertexAttribI4ui i i i i i;
    BeginQuery i Q; EndQuery i; BindSampler i A; SamplerParameteri A i i; SamplerParameterf A i f; BeginTransformFeedback i; EndTransformFeedback;
    PauseTransformFeedback; ResumeTransformFeedback; BindTransformFeedback i X; ClearBufferfi i i f i;
}

macro_rules! other { ($($n:ident($($t:ty),*) $(-> $r:ty)?;)*) => {
    #[allow(non_snake_case)]
    struct Other { $($n: unsafe extern "system" fn($($t),*) $(-> $r)?,)* }
    impl Other {
        fn load(get: &dyn Fn(&str) -> P) -> Option<Self> {
            Some(Self { $($n: { let p = get(concat!("gl", stringify!($n))); if p.is_null() { return None } unsafe { std::mem::transmute::<P, unsafe extern "system" fn($($t),*) $(-> $r)?>(p) } },)* })
        }
    }
} }
other! {
    GenBuffers(i32, *mut u32); GenTextures(i32, *mut u32); GenFramebuffers(i32, *mut u32); GenRenderbuffers(i32, *mut u32); GenVertexArrays(i32, *mut u32);
    GenSamplers(i32, *mut u32); GenQueries(i32, *mut u32); GenTransformFeedbacks(i32, *mut u32); CreateProgram() -> u32; CreateShader(u32) -> u32;
    DeleteBuffers(i32, *const u32); DeleteTextures(i32, *const u32); DeleteFramebuffers(i32, *const u32); DeleteRenderbuffers(i32, *const u32); DeleteVertexArrays(i32, *const u32);
    DeleteSamplers(i32, *const u32); DeleteQueries(i32, *const u32); DeleteTransformFeedbacks(i32, *const u32); DeleteProgram(u32); DeleteShader(u32);
    BindBuffer(u32, u32); BindBufferBase(u32, u32, u32); BindBufferRange(u32, u32, u32, isize, isize); BindFramebuffer(u32, u32); BindVertexArray(u32); BufferData(u32, isize, P, u32); BufferSubData(u32, isize, isize, P);
    CopyBufferSubData(u32, u32, isize, isize, isize); MapBufferRange(u32, isize, isize, u32) -> *mut u8; UnmapBuffer(u32) -> u8;
    ShaderSource(u32, i32, *const *const c_char, *const i32); BindAttribLocation(u32, u32, *const c_char); LinkProgram(u32); UseProgram(u32); TransformFeedbackVaryings(u32, i32, *const *const c_char, u32);
    VertexAttribPointer(u32, i32, u32, u8, i32, P); VertexAttribIPointer(u32, i32, u32, i32, P); EnableVertexAttribArray(u32); DisableVertexAttribArray(u32); VertexAttribDivisor(u32, u32);
    DrawArrays(u32, i32, i32); DrawElements(u32, i32, u32, P); DrawArraysInstanced(u32, i32, i32, i32); DrawElementsInstanced(u32, i32, u32, P, i32);
    TexImage2D(u32, i32, i32, i32, i32, i32, u32, u32, P); TexSubImage2D(u32, i32, i32, i32, i32, i32, u32, u32, P);
    TexImage3D(u32, i32, i32, i32, i32, i32, i32, u32, u32, P); TexSubImage3D(u32, i32, i32, i32, i32, i32, i32, i32, u32, u32, P);
    CompressedTexImage2D(u32, i32, u32, i32, i32, i32, i32, P); CompressedTexSubImage2D(u32, i32, i32, i32, i32, i32, u32, i32, P);
    PixelStorei(u32, i32); ReadPixels(i32, i32, i32, i32, u32, u32, *mut u8); ReadBuffer(u32); DrawBuffers(i32, *const u32);
    ClearBufferfv(u32, i32, *const f32); ClearBufferiv(u32, i32, *const i32); ClearBufferuiv(u32, i32, *const u32);
    Uniform1fv(i32, i32, P); Uniform2fv(i32, i32, P); Uniform3fv(i32, i32, P); Uniform4fv(i32, i32, P); Uniform1iv(i32, i32, P); Uniform2iv(i32, i32, P); Uniform3iv(i32, i32, P); Uniform4iv(i32, i32, P);
    Uniform1uiv(i32, i32, P); Uniform2uiv(i32, i32, P); Uniform3uiv(i32, i32, P); Uniform4uiv(i32, i32, P);
    UniformMatrix2fv(i32, i32, u8, P); UniformMatrix3fv(i32, i32, u8, P); UniformMatrix4fv(i32, i32, u8, P); UniformMatrix2x3fv(i32, i32, u8, P); UniformMatrix3x2fv(i32, i32, u8, P);
    UniformMatrix2x4fv(i32, i32, u8, P); UniformMatrix4x2fv(i32, i32, u8, P); UniformMatrix3x4fv(i32, i32, u8, P); UniformMatrix4x3fv(i32, i32, u8, P);
    GetError() -> u32; GetString(u32) -> *const c_char; GetStringi(u32, u32) -> *const c_char; GetIntegerv(u32, *mut i32); GetFloatv(u32, *mut f32); GetBooleanv(u32, *mut u8); IsEnabled(u32) -> u8;
    GetShaderiv(u32, u32, *mut i32); GetShaderInfoLog(u32, i32, *mut i32, *mut c_char); GetProgramiv(u32, u32, *mut i32); GetProgramInfoLog(u32, i32, *mut i32, *mut c_char);
    GetActiveAttrib(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char); GetActiveUniform(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char); GetAttribLocation(u32, *const c_char) -> i32; GetUniformLocation(u32, *const c_char) -> i32;
    GetActiveUniformsiv(u32, i32, *const u32, u32, *mut i32); GetActiveUniformBlockiv(u32, u32, u32, *mut i32); GetActiveUniformBlockName(u32, u32, i32, *mut i32, *mut c_char); GetFragDataLocation(u32, *const c_char) -> i32;
    GetTransformFeedbackVarying(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char);
    CheckFramebufferStatus(u32) -> u32; GetShaderPrecisionFormat(u32, u32, *mut i32, *mut i32); GetTexParameterfv(u32, u32, *mut f32); GetRenderbufferParameteriv(u32, u32, *mut i32); GetFramebufferAttachmentParameteriv(u32, u32, u32, *mut i32);
    GetQueryObjectuiv(u32, u32, *mut u32); GetSamplerParameterfv(u32, u32, *mut f32); GetInternalformativ(u32, u32, u32, i32, *mut i32); GetUniformfv(u32, i32, *mut f32); GetUniformiv(u32, i32, *mut i32); GetUniformuiv(u32, i32, *mut u32);
    Finish();
}

const ARRAY: u32 = 0x8892;
const ELEMENT: u32 = 0x8893;
const READ: u32 = 0x8CA8;
const DRAW: u32 = 0x8CA9;
const BOTH: u32 = 0x8D40;
const INVALID_ENUM: u32 = 0x500;
const INVALID_VALUE: u32 = 0x501;
const INVALID_OPERATION: u32 = 0x502;
const INVALID_FRAMEBUFFER: u32 = 0x506;
const SCISSOR: u32 = 0xC11;
const DISCARD: u32 = 0x8C89;
/// Betiğin tek seferde isteyebileceği tampon
const MOST: usize = 512 << 20;

struct Buf { size: usize, /** İndis tamponlarının kopyası: en büyük indis buradan bulunur */ index: Option<Vec<u8>>, /** Ekran kartı da yazabiliyor (transform feedback) */ out: bool }
#[derive(Clone, Copy, Default)]
struct Attr { on: bool, buf: u32, bytes: usize, stride: usize, off: usize, div: u32 }
#[derive(Default)]
struct Vao { index: u32, at: [Attr; 16] }
/// Görünür alan: çizim çerçevesi, kenar yumuşatma varsa onun düzleştirildiği ikinci çerçeve
#[derive(Default)]
struct Face { w: i32, h: i32, draw: u32, flat: u32, /** Çizim yüzeyleri: ad, biçim, örnek sayısı */ parts: Vec<(u32, u32, i32)>, soft: bool, /** Uzun süredir çizilmiyor: yüzeyler küçültüldü */ rest: bool }
/// Kenar yumuşatma bu bilgisayarın işlemcisine ağır geldi: açık kalan ve yeni çizimlerde kapalıdır
static ROUGH: AtomicBool = AtomicBool::new(false);
/// İşlemciyle çizerken bundan uzun süren kare yavaş sayılır; yavaşlar hızlıları bu kadar geçince yumuşatma bırakılır
const SLOW: Duration = Duration::from_millis(16);
const PATIENCE: u32 = 20;
/// Yumuşatma bırakılınca da yetişilemiyorsa bundan büyük alanlar yarı çözünürlükte çizilir
const LARGE: i32 = 3_000_000;
/// Bu kadar süre çizilmeyen alanın yüzeyleri bırakılır
const IDLE: Duration = Duration::from_secs(3);

/// getContext'in istekleri
#[derive(Clone, Copy)]
pub struct Want { pub two: bool, pub alpha: bool, pub depth: bool, pub stencil: bool, pub smooth: bool, pub premultiplied: bool, pub keep: bool }

pub struct Gl {
    p: Plain,
    o: Other,
    want: Want,
    face: Face,
    /// Betiğin gördüğü boyut; `thin` ise yüzeylerin boyu bunun yarısıdır
    side: (i32, i32),
    thin: bool,
    /// Sonucu çözünürlüğe bağlı bir iş yapıldı: alan hep tam boyda kalır
    exact: bool,
    /// Betiğin istediği görünüm ve makas kutuları
    view: [i32; 4],
    cut: [i32; 4],
    names: HashMap<(K, u32), u32>,
    bufs: HashMap<u32, Buf>,
    vaos: HashMap<u32, Vao>,
    vao: u32,
    array: u32,
    /// Öteki tampon hedefleri: betikteki ad
    bound: HashMap<u32, u32>,
    /// Bağlı çerçeveler: (çizim, okuma); 0 görünür alan
    frames: (u32, u32),
    /// Programların kullandığı köşe girdileri
    uses: HashMap<u32, u32>,
    program: u32,
    error: u32,
    /// Son kullanım ve yavaş kare sayacı
    used: Instant,
    slow: u32,
    /// Sürücüden okunan son kare
    pixels: Vec<u8>,
    context: egl::Context,
}

/// Bir noktanın bayt sayısı: (biçim, tür)
fn unit(format: u32, kind: u32) -> Option<usize> {
    let n = match format {
        0x1903 | 0x8D94 | 0x1902 | 0x1906 | 0x1909 => 1,
        0x8227 | 0x8228 | 0x190A => 2,
        0x1907 | 0x8D98 | 0x8C40 => 3,
        0x1908 | 0x8D99 | 0x8C42 => 4,
        0x84F9 => return match kind { 0x84FA => Some(4), 0x8DAD => Some(8), _ => None },
        _ => return None,
    };
    Some(match kind {
        0x1400 | 0x1401 => n,
        0x1402 | 0x1403 | 0x140B | 0x8D61 => n * 2,
        0x1404..=0x1406 => n * 4,
        0x8033 | 0x8034 | 0x8363 => 2,
        0x8368 | 0x8C3B | 0x8C3E => 4,
        _ => return None,
    })
}
/// WebGL 1'in kayan noktalı dokuları ES 3'te boyutu belli iç biçim ister
fn inner(internal: u32, format: u32, kind: u32) -> (u32, u32) {
    let kind = if kind == 0x8D61 { 0x140B } else { kind };
    let i = match (internal, kind) {
        (0x1908, 0x1406) => 0x8814, (0x1907, 0x1406) => 0x8815, (0x1908, 0x140B) => 0x881A, (0x1907, 0x140B) => 0x881B,
        (0x1902, 0x1403) => 0x81A5, (0x1902, 0x1405) => 0x81A6, (0x84F9, 0x84FA) => 0x88F0,
        (0x8C40, _) if format == 0x8C40 => 0x8C41, (0x8C42, _) if format == 0x8C42 => 0x8C43,
        _ => internal,
    };
    (i, kind)
}
fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let (s, e, m) = ((b >> 16 & 0x8000) as u16, (b >> 23 & 255) as i32 - 112, b & 0x7F_FFFF);
    if e <= 0 { return s }
    s | (e as u16) << 10 | (m >> 13) as u16
}
/// Resimden gelen RGBA noktalarını istenen biçime çevirir
fn convert(p: &[u8], format: u32, kind: u32) -> Option<Vec<u8>> {
    let pick: &[usize] = match format { 0x1908 | 0x8C42 | 0x8D99 => &[0, 1, 2, 3], 0x1907 | 0x8C40 | 0x8D98 => &[0, 1, 2], 0x1909 | 0x1903 | 0x8D94 => &[0], 0x1906 => &[3], 0x190A => &[0, 3], 0x8227 | 0x8228 => &[0, 1], _ => return None };
    let mut o = Vec::with_capacity(p.len() / 4 * unit(format, kind)?);
    for c in p.as_chunks::<4>().0 {
        let v = |i: usize, bits: u32| c[i] as u16 >> (8 - bits);
        match kind {
            0x1401 => for i in pick { o.push(c[*i]) },
            0x8363 => o.extend((v(0, 5) << 11 | v(1, 6) << 5 | v(2, 5)).to_le_bytes()),
            0x8033 => o.extend((v(0, 4) << 12 | v(1, 4) << 8 | v(2, 4) << 4 | v(3, 4)).to_le_bytes()),
            0x8034 => o.extend((v(0, 5) << 11 | v(1, 5) << 6 | v(2, 5) << 1 | v(3, 1)).to_le_bytes()),
            0x1406 => for i in pick { o.extend((c[*i] as f32 / 255.0).to_le_bytes()) },
            0x140B | 0x8D61 => for i in pick { o.extend(half(c[*i] as f32 / 255.0).to_le_bytes()) },
            _ => return None,
        }
    }
    Some(o)
}
/// Gölgelendirici, noktanın alandaki yerine göre mi çalışıyor? Derinliği okumak ve three.js'in renk serpiştirmesi sayılmaz
fn placed(t: &[u8]) -> bool {
    let t = String::from_utf8_lossy(t);
    t.match_indices("gl_FragCoord").any(|(i, w)| {
        let next = t[i + w.len()..].trim_start();
        !next.starts_with(".z") && !next.starts_with(".w") && !(next.starts_with(".xy") && t[..i].trim_end().ends_with("rand("))
    })
}
/// Bir girdinin bayt sayısı
fn wide(size: i32, kind: u32) -> Option<usize> {
    let n = match kind { 0x1400 | 0x1401 => 1, 0x1402 | 0x1403 | 0x140B => 2, 0x1404..=0x1406 => 4, 0x8368 | 0x8D9F => return Some(4), _ => return None };
    (1..=4).contains(&size).then_some(n * size as usize)
}

impl Gl {
    pub fn new(want: Want, w: u32, h: u32) -> Option<Self> {
        let context = egl::Context::new()?;
        let get = |n: &str| egl::Context::proc(n);
        let mut g = Self {
            p: Plain::load(&get)?, o: Other::load(&get)?, want, face: Face::default(), side: (0, 0), thin: false, exact: false, view: [0; 4], cut: [0; 4], names: HashMap::new(), bufs: HashMap::new(), vaos: HashMap::from([(0, Vao::default())]), vao: 0, array: 0,
            bound: HashMap::new(), frames: (0, 0), uses: HashMap::new(), program: 0, error: 0, used: Instant::now(), slow: 0, pixels: vec![], context,
        };
        // Sürücüye hep sıkışık satırlar verilir
        unsafe { (g.o.PixelStorei)(0xCF5, 1); (g.o.PixelStorei)(0xD05, 1); if want.two { (g.p.Enable)(0x8D69) } }
        for i in 0..4 { let v = [0, 0, w as i32, h as i32][i]; (g.view[i], g.cut[i]) = (v, v) }
        g.size(w, h).then_some(g)
    }
    pub fn sides(&self) -> (u32, u32) { (self.side.0 as u32, self.side.1 as u32) }
    /// Yarı çözünürlükte mi çiziliyor
    pub fn thin(&self) -> bool { self.thin }
    /// Görünüm ve makas kutuları; yarı boydaki görünür alana çizilirken onlar da yarıya iner
    fn frame_box(&self) {
        let f = |b: [i32; 4]| {
            if !self.thin || self.frames.0 != 0 { return b }
            let (x, y) = (b[0].div_euclid(2), b[1].div_euclid(2));
            [x, y, (b[0].saturating_add(b[2]).saturating_add(1)).div_euclid(2) - x, (b[1].saturating_add(b[3]).saturating_add(1)).div_euclid(2) - y]
        };
        let (v, c) = (f(self.view), f(self.cut));
        unsafe { (self.p.Viewport)(v[0] as _, v[1] as _, v[2] as _, v[3] as _); (self.p.Scissor)(c[0] as _, c[1] as _, c[2] as _, c[3] as _) }
    }
    /// Bundan sonra alan tam boydadır
    fn exact(&mut self) {
        self.exact = true;
        if self.thin { let (w, h) = self.sides(); self.size(w, h); }
    }
    /// Çizimi işlemci mi yapıyor
    pub fn soft() -> bool { egl::Context::soft() }

    fn fault(&mut self, e: u32) -> Option<()> {
        if self.error == 0 { self.error = e }
        None
    }
    fn name(&self, k: K, id: u32) -> Option<u32> {
        if id == 0 { return Some(0) }
        self.names.get(&(k, id)).copied()
    }
    fn int(&self, e: u32) -> i32 {
        let mut v = [0; 4];
        unsafe { (self.o.GetIntegerv)(e, v.as_mut_ptr()) };
        v[0]
    }
    fn one(f: unsafe extern "system" fn(i32, *mut u32)) -> u32 {
        let mut n = 0;
        unsafe { f(1, &mut n) };
        n
    }
    /// Betikteki çerçeve adının sürücüdeki karşılığı
    fn frame(&self, id: u32) -> u32 {
        if id == 0 { self.face.draw } else { self.name(K::F, id).unwrap_or(self.face.draw) }
    }

    /// Görünür alanı (yeniden) kurar; içi saydam siyahtır
    pub fn size(&mut self, w: u32, h: u32) -> bool {
        if !self.context.enter() { return false }
        let most = self.int(0x84E8).min(self.int(0xD33)).clamp(1, 8192);
        let (w, h) = ((w as i32).clamp(1, most), (h as i32).clamp(1, most));
        self.drop_face();
        self.side = (w, h);
        self.thin &= !self.exact && w.saturating_mul(h) >= LARGE;
        let (w, h) = if self.thin { ((w + 1) / 2, (h + 1) / 2) } else { (w, h) };
        let o = &self.o;
        unsafe {
            let keep = self.int(0x8CA7) as u32;
            let samples = if self.want.smooth && !ROUGH.load(Relaxed) { self.int(0x8D57).clamp(0, 4) } else { 0 };
            let mut f = Face { w, h, soft: samples > 1, ..Face::default() };
            let part = |f: &mut Face, kind: u32, n: i32, at: u32| {
                let r = Self::one(o.GenRenderbuffers);
                f.parts.push((r, kind, n));
                self.surface(r, kind, n, w, h);
                (self.p.FramebufferRenderbuffer)(BOTH, at, 0x8D41, r);
            };
            f.draw = Self::one(o.GenFramebuffers);
            (o.BindFramebuffer)(BOTH, f.draw);
            part(&mut f, 0x8058, samples, 0x8CE0);
            match (self.want.depth, self.want.stencil) {
                (_, true) => part(&mut f, 0x88F0, samples, 0x821A),
                (true, false) => part(&mut f, 0x81A6, samples, 0x8D00),
                _ => {}
            }
            let mut ok = (o.CheckFramebufferStatus)(BOTH) == 0x8CD5;
            if f.soft {
                f.flat = Self::one(o.GenFramebuffers);
                (o.BindFramebuffer)(BOTH, f.flat);
                part(&mut f, 0x8058, 0, 0x8CE0);
                ok &= (o.CheckFramebufferStatus)(BOTH) == 0x8CD5;
            }
            (self.p.BindRenderbuffer)(0x8D41, keep);
            self.face = f;
            (o.BindFramebuffer)(DRAW, self.face.draw);
            self.wipe();
            (o.BindFramebuffer)(DRAW, self.frame(self.frames.0));
            (o.BindFramebuffer)(READ, self.frame(self.frames.1));
            self.frame_box();
            ok
        }
    }
    /// Yüzeye yer ayırır; `RENDERBUFFER` bağını o yüzeyde bırakır
    fn surface(&self, r: u32, kind: u32, n: i32, w: i32, h: i32) {
        unsafe {
            (self.p.BindRenderbuffer)(0x8D41, r);
            if n > 1 { (self.p.RenderbufferStorageMultisample)(0x8D41, n as u32, kind, w as u32, h as u32) } else { (self.p.RenderbufferStorage)(0x8D41, kind, w as u32, h as u32) }
        }
    }
    /// Yüzeyleri tek noktaya indirir ya da eski boyuna getirir
    fn stretch(&mut self, rest: bool) {
        let keep = self.int(0x8CA7) as u32;
        let (w, h) = if rest { (1, 1) } else { (self.face.w, self.face.h) };
        for &(r, kind, n) in &self.face.parts { self.surface(r, kind, n, w, h) }
        unsafe { (self.p.BindRenderbuffer)(0x8D41, keep) };
        self.face.rest = rest;
        // Sürücü eski yüzeyi, bağlam yenisine çizip boşalana kadar elinde tutar
        for f in [self.face.flat, self.face.draw].into_iter().filter(|f| *f != 0) {
            unsafe { (self.o.BindFramebuffer)(DRAW, f) };
            self.wipe();
        }
        unsafe {
            (self.o.BindFramebuffer)(DRAW, self.frame(self.frames.0));
            if rest { (self.o.Finish)() }
        }
    }
    /// Bağlamı kullanıma hazırlar
    fn enter(&mut self) -> bool {
        if !self.context.enter() { return false }
        self.used = Instant::now();
        if self.face.rest { self.stretch(false) }
        true
    }
    /// Bir süredir çizilmeyen alanın yüzeylerini bırakır; içi zaten ekrana verilmiştir ve ölçün gereği silinmiş sayılır.
    /// Hâlâ bırakılacak yüzey varsa true
    pub fn rest(&mut self) -> bool {
        if self.want.keep || self.face.rest { return false }
        if self.used.elapsed() < IDLE || !self.context.enter() { return true }
        self.stretch(true);
        self.pixels = vec![];
        false
    }
    fn drop_face(&mut self) {
        let f = std::mem::take(&mut self.face);
        unsafe {
            (self.o.DeleteFramebuffers)(2, [f.draw, f.flat].as_ptr());
            for (r, ..) in &f.parts { (self.o.DeleteRenderbuffers)(1, r) }
        }
    }
    /// Bağlı çizim çerçevesini, betiğin ayarlarını bozmadan temizler
    fn wipe(&self) {
        let (o, p) = (&self.o, &self.p);
        unsafe {
            let (mut mask, mut depth) = ([0u8; 4], 0u8);
            (o.GetBooleanv)(0xC23, mask.as_mut_ptr());
            (o.GetBooleanv)(0xB72, &mut depth);
            let (front, back) = (self.int(0xB98), self.int(0x8CA5));
            let (cut, off) = ((o.IsEnabled)(SCISSOR), (o.IsEnabled)(DISCARD));
            (p.Disable)(SCISSOR); (p.Disable)(DISCARD); (p.ColorMask)(1, 1, 1, 1); (p.DepthMask)(1); (p.StencilMask)(!0);
            (o.ClearBufferfv)(0x1800, 0, [0.0f32; 4].as_ptr());
            if self.want.stencil { (p.ClearBufferfi)(0x84F9, 0, 1.0, 0) } else if self.want.depth { (o.ClearBufferfv)(0x1801, 0, [1.0f32].as_ptr()) }
            (p.ColorMask)(mask[0], mask[1], mask[2], mask[3]); (p.DepthMask)(depth);
            (p.StencilMaskSeparate)(0x404, front as u32); (p.StencilMaskSeparate)(0x405, back as u32);
            if cut != 0 { (p.Enable)(SCISSOR) }
            if off != 0 { (p.Enable)(DISCARD) }
        }
    }
    /// Kenar yumuşatmalı görünür alan okunmadan önce düzleştirilir. Okunacak çerçeveyi bağlar
    fn flatten(&self) {
        let o = &self.o;
        unsafe {
            if !self.face.soft { (o.BindFramebuffer)(READ, self.face.draw); return }
            let (cut, off) = ((o.IsEnabled)(SCISSOR), (o.IsEnabled)(DISCARD));
            (self.p.Disable)(SCISSOR); (self.p.Disable)(DISCARD);
            (o.BindFramebuffer)(READ, self.face.draw);
            (o.BindFramebuffer)(DRAW, self.face.flat);
            let (w, h) = (self.face.w as u32, self.face.h as u32);
            (self.p.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, 0x4000, 0x2600);
            (o.BindFramebuffer)(READ, self.face.flat);
            (o.BindFramebuffer)(DRAW, self.frame(self.frames.0));
            if cut != 0 { (self.p.Enable)(SCISSOR) }
            if off != 0 { (self.p.Enable)(DISCARD) }
        }
    }
    /// Okuma çerçevesi görünür alansa düzleştirilmişi üzerinden çalışır
    fn reading<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let mine = self.frames.1 == 0;
        if mine { self.flatten() }
        let r = f(self);
        if mine { unsafe { (self.o.BindFramebuffer)(READ, self.face.draw) } }
        r
    }

    /// Bitmiş görüntü: önçarpımlı RGBA, üst satır başta. `keep` yoksa ve betik istemediyse alan sonra temizlenir
    pub fn show(&mut self, keep: bool) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h) = (self.face.w as u32, self.face.h as u32);
        let mut b = vec![0; w as usize * h as usize * 4];
        self.paint(keep, &mut b, w as usize).then_some((w, h, b))
    }
    /// Görünür alanı, satırları `wide` nokta olan önçarpımlı RGBA alanına yazar
    pub fn paint(&mut self, keep: bool, out: &mut [u8], wide: usize) -> bool {
        if !self.enter() || wide == 0 { return false }
        let (w, h) = (self.face.w as usize, self.face.h as usize);
        let mut b = std::mem::take(&mut self.pixels);
        b.resize(w * h * 4, 0);
        unsafe {
            let pack = self.int(0x88ED) as u32;
            (self.o.BindBuffer)(0x88EB, 0);
            self.flatten();
            (self.o.ReadPixels)(0, 0, w as i32, h as i32, 0x1908, 0x1401, b.as_mut_ptr());
            if !keep && !self.want.keep { (self.o.BindFramebuffer)(DRAW, self.face.draw); self.wipe(); }
            (self.o.BindFramebuffer)(READ, self.frame(self.frames.1));
            (self.o.BindFramebuffer)(DRAW, self.frame(self.frames.0));
            (self.o.BindBuffer)(0x88EB, pack);
        }
        let large = !self.thin && !self.exact && self.side.0.saturating_mul(self.side.1) >= LARGE;
        if Self::soft() && (self.face.soft || large) && !self.want.keep {
            self.slow = if self.used.elapsed() > if large { SLOW / 2 } else { SLOW } { self.slow + 1 } else { self.slow.saturating_sub(1) };
            // Yüzeyler yeniden kurulunca içleri silinir: betik sonraki kareye zaten boş alanla başlar
            let late = self.slow > PATIENCE;
            if late { self.slow = 0; if self.face.soft { ROUGH.store(true, Relaxed) } else { self.thin = true } }
            if late || self.face.soft && ROUGH.load(Relaxed) { let (w, h) = self.sides(); self.size(w, h); }
        }
        // Sürücünün ilk satırı en alttakidir
        let n = w.min(wide) * 4;
        for (to, from) in out.chunks_exact_mut(wide * 4).zip(b.chunks_exact(w * 4).rev()) {
            let to = &mut to[..n];
            to.copy_from_slice(&from[..n]);
            let to = to.as_chunks_mut::<4>().0;
            if !self.want.alpha { for c in to { c[3] = 255 } continue }
            if to.iter().fold(255, |a, c| a & c[3]) == 255 { continue }
            for c in to {
                // Önçarpımlı sayılan ama rengi saydamlığını aşan noktalar kırpılır
                for i in 0..3 { c[i] = if self.want.premultiplied { c[i].min(c[3]) } else { (c[i] as u32 * c[3] as u32 / 255) as u8 } }
            }
        }
        self.pixels = b;
        egl::calm();
        true
    }

    /// Komut listesi: [numara, sözcük sayısı, sözcükler…]…
    pub fn run(&mut self, list: &[u8]) {
        if !self.enter() { return }
        let mut l = Words(list);
        while l.0.len() >= 8 {
            let (op, n) = (l.u(), l.u() as usize);
            let (a, b) = l.0.split_at(n.saturating_mul(4).min(l.0.len()));
            l.0 = b;
            self.step(op, &mut Words(a));
        }
    }
    fn step(&mut self, op: u32, a: &mut Words) -> Option<()> {
        if op == No::Viewport as u32 || op == No::Scissor as u32 {
            let b = [a.i(), a.i(), a.i(), a.i()];
            if b[2] < 0 || b[3] < 0 { return self.fault(INVALID_VALUE) }
            *(if op == No::Viewport as u32 { &mut self.view } else { &mut self.cut }) = b;
            self.frame_box();
            return Some(());
        }
        if self.frames.0 == 0 && op == No::BlitFramebuffer as u32 || self.frames.1 == 0 && (op == No::CopyTexImage2D as u32 || op == No::CopyTexSubImage2D as u32 || op == No::CopyTexSubImage3D as u32 || op == No::BlitFramebuffer as u32) { self.exact() }
        // Okuma çerçevesinden kopyalayanlar
        if op == No::CopyTexImage2D as u32 || op == No::CopyTexSubImage2D as u32 || op == No::CopyTexSubImage3D as u32 || op == No::BlitFramebuffer as u32 { return self.reading(|g| g.plain(op, a)) }
        // WebGL 1'in birleşik derinlik biçimi
        if op == No::RenderbufferStorage as u32 {
            let (t, k, w, h) = (a.u(), a.u(), a.u(), a.u());
            unsafe { (self.p.RenderbufferStorage)(t, if k == 0x84F9 { 0x88F0 } else { k }, w, h) };
            return Some(());
        }
        // Görünür alanın parçaları değiştirilemez
        if op == No::FramebufferRenderbuffer as u32 || op == No::FramebufferTexture2D as u32 || op == No::FramebufferTextureLayer as u32 {
            let frame = if Words(a.0).u() == READ { self.frames.1 } else { self.frames.0 };
            if frame == 0 { return self.fault(INVALID_OPERATION) }
        }
        // En büyük indisin şekli bölmesi sınır denetiminin parçasıdır, betik kapatamaz
        if (op == No::Enable as u32 || op == No::Disable as u32) && Words(a.0).u() == 0x8D69 { return self.fault(INVALID_ENUM) }
        if op < 200 { return self.plain(op, a) }
        let o = &self.o;
        match op {
            // Yeni ad: tür, ad, gölgelendirici türü
            200 => {
                let (k, id, x) = (kind(a.u())?, a.u(), a.u());
                if id == 0 || self.names.contains_key(&(k, id)) { return None }
                let n = match k {
                    K::B => Self::one(o.GenBuffers), K::T => Self::one(o.GenTextures), K::F => Self::one(o.GenFramebuffers), K::R => Self::one(o.GenRenderbuffers), K::V => Self::one(o.GenVertexArrays),
                    K::A => Self::one(o.GenSamplers), K::Q => Self::one(o.GenQueries), K::X => Self::one(o.GenTransformFeedbacks), K::P => unsafe { (o.CreateProgram)() }, K::S => unsafe { (o.CreateShader)(x) },
                };
                self.names.insert((k, id), n);
                match k { K::B => { self.bufs.insert(id, Buf { size: 0, index: None, out: false }); } K::V => { self.vaos.insert(id, Vao::default()); } _ => {} }
            }
            201 => {
                let (k, id) = (kind(a.u())?, a.u());
                let n = self.names.remove(&(k, id))?;
                match k {
                    K::B => {
                        self.bufs.remove(&id);
                        if self.array == id { self.array = 0 }
                        self.bound.retain(|_, b| *b != id);
                        for v in self.vaos.values_mut() { if v.index == id { v.index = 0 } for x in &mut v.at { if x.buf == id { x.buf = 0 } } }
                        unsafe { (o.DeleteBuffers)(1, &n) }
                    }
                    K::V => { self.vaos.remove(&id); if self.vao == id { self.vao = 0 } unsafe { (o.DeleteVertexArrays)(1, &n) } }
                    K::F => {
                        unsafe { (o.DeleteFramebuffers)(1, &n) }
                        if self.frames.0 == id { self.frames.0 = 0; unsafe { (o.BindFramebuffer)(DRAW, self.face.draw) } self.frame_box(); }
                        if self.frames.1 == id { self.frames.1 = 0; unsafe { (o.BindFramebuffer)(READ, self.face.draw) } }
                    }
                    K::P => unsafe { (o.DeleteProgram)(n) }, K::S => unsafe { (o.DeleteShader)(n) }, K::T => unsafe { (o.DeleteTextures)(1, &n) }, K::R => unsafe { (o.DeleteRenderbuffers)(1, &n) },
                    K::A => unsafe { (o.DeleteSamplers)(1, &n) }, K::Q => unsafe { (o.DeleteQueries)(1, &n) }, K::X => unsafe { (o.DeleteTransformFeedbacks)(1, &n) },
                }
            }
            202 => {
                let (t, id) = (a.u(), a.u());
                let n = self.name(K::B, id)?;
                self.role(t, id)?;
                match t {
                    ARRAY => self.array = id,
                    ELEMENT => {
                        self.vaos.get_mut(&self.vao)?.index = id;
                        unsafe { (self.o.BindBuffer)(t, n) }
                        // İndis olarak ilk kez bağlanan tamponun içeriği okunur
                        if let Some(size) = self.bufs.get(&id).filter(|b| b.index.is_none()).map(|b| b.size) {
                            let d = if size > 0 { self.fetch(t, 0, size) } else { None };
                            self.bufs.get_mut(&id)?.index = Some(d.unwrap_or_default());
                        }
                        return Some(());
                    }
                    0x8F36 | 0x8F37 | 0x88EB | 0x88EC | 0x8C8E | 0x8A11 => { self.bound.insert(t, id); }
                    _ => return self.fault(INVALID_ENUM),
                }
                unsafe { (self.o.BindBuffer)(t, n) }
            }
            203 => {
                let (t, id) = (a.u(), a.u());
                if id != 0 { self.name(K::F, id)?; }
                match t { BOTH => self.frames = (id, id), DRAW => self.frames.0 = id, READ => self.frames.1 = id, _ => return self.fault(INVALID_ENUM) }
                unsafe { (self.o.BindFramebuffer)(t, self.frame(id)) }
                if self.thin { self.frame_box() }
            }
            204 => { let id = a.u(); let n = self.name(K::V, id)?; self.vao = id; unsafe { (o.BindVertexArray)(n) } }
            // Tampon içeriği: hedef, kullanım, boyut, veri var mı, veri
            205 => {
                let (t, usage, size, full) = (a.u(), a.u(), a.u() as usize, a.u() != 0);
                if size > MOST { return self.fault(0x505) }
                let id = self.target(t)?;
                // Boş istenen tamponun içi sıfırdır; başka programların belleği görünmez
                let zero;
                let d = if full { a.data() } else { zero = vec![0; size]; &zero };
                unsafe { (self.o.BufferData)(t, d.len() as isize, d.as_ptr().cast(), usage) };
                let b = self.bufs.get_mut(&id)?;
                b.size = d.len();
                if b.index.is_some() { b.index = Some(d.to_vec()) }
            }
            206 => {
                let (t, off) = (a.u(), a.u() as usize);
                let id = self.target(t)?;
                let d = a.data();
                let b = self.bufs.get_mut(&id)?;
                if off + d.len() > b.size { return self.fault(INVALID_VALUE) }
                if let Some(x) = b.index.as_mut().and_then(|x| x.get_mut(off..off + d.len())) { x.copy_from_slice(d) }
                unsafe { (self.o.BufferSubData)(t, off as isize, d.len() as isize, d.as_ptr().cast()) }
            }
            207 => {
                let (n, t) = (self.name(K::S, a.u())?, a.data());
                let bound = !self.exact && placed(t);
                let (p, l) = (t.as_ptr().cast::<c_char>(), t.len() as i32);
                unsafe { (o.ShaderSource)(n, 1, &p, &l) }
                if bound { self.exact() }
            }
            208 => { let (n, i, t) = (self.name(K::P, a.u())?, a.u(), a.word()?); unsafe { (o.BindAttribLocation)(n, i, t.as_ptr()) } }
            // Köşe girdisi: sıra, boyut, tür, ölçekli mi, adım, başlangıç, tamsayı mı
            209 => {
                let (i, size, k, norm, stride, off, int) = (a.u(), a.i(), a.u(), a.u() != 0, a.i(), a.u() as usize, a.u() != 0);
                let bytes = wide(size, k);
                if i >= 16 || !(0..=255).contains(&stride) || bytes.is_none() { return self.fault(INVALID_VALUE) }
                if self.array == 0 { return self.fault(INVALID_OPERATION) }
                let (bytes, buf) = (bytes?, self.array);
                let at = &mut self.vaos.get_mut(&self.vao)?.at[i as usize];
                (at.buf, at.bytes, at.off, at.stride) = (buf, bytes, off, if stride == 0 { bytes } else { stride as usize });
                unsafe { if int { (o.VertexAttribIPointer)(i, size, k, stride, off as P) } else { (o.VertexAttribPointer)(i, size, k, norm.into(), stride, off as P) } }
            }
            210 => {
                let (i, on) = (a.u(), a.u() != 0);
                if i >= 16 { return self.fault(INVALID_VALUE) }
                self.vaos.get_mut(&self.vao)?.at[i as usize].on = on;
                unsafe { if on { (o.EnableVertexAttribArray)(i) } else { (o.DisableVertexAttribArray)(i) } }
            }
            211 => {
                let (i, d) = (a.u(), a.u());
                if i >= 16 { return self.fault(INVALID_VALUE) }
                self.vaos.get_mut(&self.vao)?.at[i as usize].div = d;
                unsafe { (o.VertexAttribDivisor)(i, d) }
            }
            // Çiz: biçim, ilk, sayı, kaç kez (0: örneksiz)
            212 => {
                let (m, first, n, many) = (a.u(), a.i(), a.i(), a.i());
                if first < 0 || n < 0 || many < 0 { return self.fault(INVALID_VALUE) }
                if n == 0 { return None }
                let off = self.ready(first as usize + n as usize - 1, many.max(1) as usize)?;
                // Noktaların boyu çözünürlüğe bağlıdır
                if m == 0 && self.frames.0 == 0 && !self.exact { self.exact() }
                unsafe { if many == 0 { (self.o.DrawArrays)(m, first, n) } else { (self.o.DrawArraysInstanced)(m, first, n, many) } }
                self.back(off);
            }
            // İndisle çiz: biçim, sayı, tür, başlangıç, kaç kez
            213 => {
                let (m, n, k, off, many) = (a.u(), a.i(), a.u(), a.u() as usize, a.i());
                if n < 0 || many < 0 { return self.fault(INVALID_VALUE) }
                if n == 0 { return None }
                let id = self.vaos.get(&self.vao)?.index;
                let most = self.bufs.get(&id).and_then(|b| most(b.index.as_ref()?, k, off, n as usize, self.want.two));
                let Some(most) = most else { return self.fault(INVALID_OPERATION) };
                let cut = self.ready(most, many.max(1) as usize)?;
                // Noktaların boyu çözünürlüğe bağlıdır
                if m == 0 && self.frames.0 == 0 && !self.exact { self.exact() }
                unsafe { if many == 0 { (self.o.DrawElements)(m, n, k, off as P) } else { (self.o.DrawElementsInstanced)(m, n, k, off as P, many) } }
                self.back(cut);
            }
            // Uniform dizisi: tür, yer, devrik mi, veri
            214 => {
                let (k, at, turn, d) = (a.u(), a.i(), a.u() != 0, a.data());
                let list: [(unsafe extern "system" fn(i32, i32, P), usize); 12] = [(o.Uniform1fv, 1), (o.Uniform2fv, 2), (o.Uniform3fv, 3), (o.Uniform4fv, 4), (o.Uniform1iv, 1), (o.Uniform2iv, 2), (o.Uniform3iv, 3), (o.Uniform4iv, 4), (o.Uniform1uiv, 1), (o.Uniform2uiv, 2), (o.Uniform3uiv, 3), (o.Uniform4uiv, 4)];
                let grid: [(unsafe extern "system" fn(i32, i32, u8, P), usize); 9] = [(o.UniformMatrix2fv, 4), (o.UniformMatrix3fv, 9), (o.UniformMatrix4fv, 16), (o.UniformMatrix2x3fv, 6), (o.UniformMatrix3x2fv, 6), (o.UniformMatrix2x4fv, 8), (o.UniformMatrix4x2fv, 8), (o.UniformMatrix3x4fv, 12), (o.UniformMatrix4x3fv, 12)];
                let n = |k: usize| (d.len() / 4 / k) as i32;
                if let Some((f, k)) = list.get(k as usize) { unsafe { f(at, n(*k), d.as_ptr().cast()) } }
                else if let Some((f, k)) = grid.get((k as usize).wrapping_sub(12)) { unsafe { f(at, n(*k), turn.into(), d.as_ptr().cast()) } }
            }
            215 => return self.tex(a),
            // Sıkıştırılmış doku: hedef, düzey, biçim, en, boy, parça mı, x, y, veri
            216 => {
                let (t, l, f, w, h, sub, x, y, d) = (a.u(), a.i(), a.u(), a.i(), a.i(), a.u() != 0, a.i(), a.i(), a.data());
                // Boyutu tutmayan veriyi sürücü reddeder
                unsafe { if sub { (o.CompressedTexSubImage2D)(t, l, x, y, w, h, f, d.len() as i32, d.as_ptr().cast()) } else { (o.CompressedTexImage2D)(t, l, f, w, h, 0, d.len() as i32, d.as_ptr().cast()) } }
            }
            217 => {
                let n = (a.u() as usize).min(16);
                let l: Vec<u32> = (0..n).map(|_| a.u()).map(|b| if b == 0x405 && self.frames.0 == 0 { 0x8CE0 } else { b }).collect();
                unsafe { (o.DrawBuffers)(l.len() as i32, l.as_ptr()) }
            }
            218 => {
                let (k, b, i, mut d) = (a.u(), a.u(), a.i(), a.data().to_vec());
                d.resize(16, 0);
                let v: [u32; 4] = std::array::from_fn(|i| u32::from_le_bytes([d[i * 4], d[i * 4 + 1], d[i * 4 + 2], d[i * 4 + 3]]));
                unsafe { match k { 0 => (o.ClearBufferfv)(b, i, v.as_ptr().cast()), 1 => (o.ClearBufferiv)(b, i, v.as_ptr().cast()), _ => (o.ClearBufferuiv)(b, i, v.as_ptr()) } }
            }
            219 => { let b = a.u(); unsafe { (o.ReadBuffer)(if b == 0x405 && self.frames.1 == 0 { 0x8CE0 } else { b }) } }
            220 => {
                let (t, i, id, off, size) = (a.u(), a.u(), a.u(), a.u() as usize, a.i());
                let n = self.name(K::B, id)?;
                if size >= 0 && self.bufs.get(&id).is_some_and(|b| off + size as usize > b.size) { return self.fault(INVALID_VALUE) }
                self.role(t, id)?;
                self.bound.insert(t, id);
                unsafe { if size < 0 { (self.o.BindBufferBase)(t, i, n) } else { (self.o.BindBufferRange)(t, i, n, off as isize, size as isize) } }
            }
            221 => {
                let (r, w, x, y, n) = (a.u(), a.u(), a.u() as usize, a.u() as usize, a.u() as usize);
                let (from, to) = (self.target(r)?, self.target(w)?);
                if x + n > self.bufs.get(&from)?.size || y + n > self.bufs.get(&to)?.size { return self.fault(INVALID_VALUE) }
                // İndislerin kopyası da güncel kalmalı
                let part = self.bufs.get(&from)?.index.as_ref().and_then(|b| b.get(x..x + n)).map(<[u8]>::to_vec);
                if let Some(i) = self.bufs.get_mut(&to)?.index.as_mut() {
                    match (part, i.get_mut(y..y + n)) { (Some(p), Some(i)) => i.copy_from_slice(&p), _ => return self.fault(INVALID_OPERATION) }
                }
                unsafe { (self.o.CopyBufferSubData)(r, w, x as isize, y as isize, n as isize) }
            }
            222 => {
                let (n, m, k) = (self.name(K::P, a.u())?, a.u(), a.u().min(64));
                let l: Vec<CString> = (0..k).filter_map(|_| a.word()).collect();
                let q: Vec<*const c_char> = l.iter().map(|s| s.as_ptr()).collect();
                unsafe { (o.TransformFeedbackVaryings)(n, q.len() as i32, q.as_ptr(), m) }
            }
            223 => {
                let id = a.u();
                let n = self.name(K::P, id)?;
                unsafe { (o.LinkProgram)(n) };
                // Hangi girdileri okuduğu, çizimden önceki sınır denetimi için
                let mut used = 0;
                for (name, _, t, _) in self.actives(n, 0x8B89, o.GetActiveAttrib) {
                    let at = CString::new(name).map_or(-1, |c| unsafe { (self.o.GetAttribLocation)(n, c.as_ptr()) });
                    let rows = match t { 0x8B5A | 0x8B65 | 0x8B66 => 2, 0x8B5B | 0x8B67 | 0x8B68 => 3, 0x8B5C | 0x8B69 | 0x8B6A => 4, _ => 1 };
                    if (0..16).contains(&at) { for i in at..(at + rows).min(16) { used |= 1 << i } }
                }
                self.uses.insert(id, used);
            }
            224 => { let id = a.u(); let n = self.name(K::P, id)?; self.program = id; unsafe { (o.UseProgram)(n) } }
            // Gösterilen alan, sonraki kareden önce temizlenir
            225 => unsafe {
                (o.BindFramebuffer)(DRAW, self.face.draw);
                self.wipe();
                (o.BindFramebuffer)(DRAW, self.frame(self.frames.0));
            },
            _ => {}
        }
        Some(())
    }
    /// İndislerin kopyası bizde durur: ekran kartının yazdığı tampon indis olamaz, indis tamponuna da ekran kartı yazamaz
    fn role(&mut self, t: u32, id: u32) -> Option<()> {
        let Some(b) = self.bufs.get_mut(&id) else { return Some(()) };
        if t == ELEMENT && b.out || t == 0x8C8E && b.index.is_some() { return self.fault(INVALID_OPERATION) }
        b.out |= t == 0x8C8E;
        Some(())
    }
    /// Tamponun içeriği; sınırı çağıran denetler
    fn fetch(&self, t: u32, off: usize, n: usize) -> Option<Vec<u8>> {
        unsafe {
            let p = (self.o.MapBufferRange)(t, off as isize, n as isize, 1);
            if p.is_null() { return None }
            let v = std::slice::from_raw_parts(p, n).to_vec();
            (self.o.UnmapBuffer)(t);
            Some(v)
        }
    }
    /// Hedefe bağlı tamponun betikteki adı
    fn target(&mut self, t: u32) -> Option<u32> {
        let id = match t { ARRAY => self.array, ELEMENT => self.vaos.get(&self.vao)?.index, t => self.bound.get(&t).copied().unwrap_or(0) };
        if id == 0 { self.fault(INVALID_OPERATION)?; }
        Some(id)
    }
    /// Çizimin okuyacağı bütün köşe girdileri tamponların içinde mi? Kullanılmayan bozuk girdiler çizim boyunca kapatılır
    fn ready(&mut self, last: usize, many: usize) -> Option<u32> {
        if unsafe { (self.o.CheckFramebufferStatus)(DRAW) } != 0x8CD5 { self.fault(INVALID_FRAMEBUFFER)?; }
        let used = self.uses.get(&self.program).copied().unwrap_or(0);
        let mut off = 0;
        for (i, x) in self.vaos.get(&self.vao)?.at.iter().enumerate().filter(|x| x.1.on) {
            let row = if x.div == 0 { last } else { (many - 1) / x.div as usize };
            let ok = self.bufs.get(&x.buf).is_some_and(|b| x.off + x.stride * row + x.bytes <= b.size);
            if ok { continue }
            if used & 1 << i != 0 { self.fault(INVALID_OPERATION)?; return None }
            off |= 1 << i;
        }
        for i in (0..16).filter(|i| off & 1 << i != 0) { unsafe { (self.o.DisableVertexAttribArray)(i) } }
        Some(off)
    }
    fn back(&self, off: u32) {
        for i in (0..16).filter(|i| off & 1 << i != 0) { unsafe { (self.o.EnableVertexAttribArray)(i) } }
    }
    /// Doku: iş (0 yeni, 1 parça), boyut sayısı, hedef, düzey, iç biçim, en, boy, derinlik, biçim, tür, x, y, z,
    /// bayrak (1 ters çevir, 2 önçarp, 4 RGBA resim, 8 veri yok), hizalama, satır uzunluğu, resim boyu, atlanan nokta, satır, resim, veri
    fn tex(&mut self, a: &mut Words) -> Option<()> {
        let (sub, dim, t, level, internal) = (a.u() != 0, a.u(), a.u(), a.i(), a.u());
        let (w, h, d, format, kind) = (a.i(), a.i(), a.i(), a.u(), a.u());
        let (x, y, z, flags, align) = (a.i(), a.i(), a.i(), a.u(), (a.u() as usize).clamp(1, 8));
        let [row, tall, sx, sy, sz] = std::array::from_fn(|_| a.u() as usize);
        let most = self.int(0xD33);
        if w < 0 || h < 0 || d < 0 || w > most || h > most || d > most { return self.fault(INVALID_VALUE) }
        let (w1, h1, d1) = (w as usize, h as usize, d as usize);
        let Some(px) = unit(format, kind) else { return self.fault(INVALID_ENUM) };
        let line = w1 * px;
        let total = line.saturating_mul(h1).saturating_mul(d1);
        if total > MOST { return self.fault(0x505) }
        let src = a.data();
        let mut out;
        if flags & 8 != 0 { out = vec![0; total] } else if flags & 4 != 0 {
            if src.len() < w1 * h1 * d1 * 4 { return self.fault(INVALID_OPERATION) }
            let mut p = src[..w1 * h1 * d1 * 4].to_vec();
            if flags & 2 != 0 { for c in p.as_chunks_mut::<4>().0 { for i in 0..3 { c[i] = ((c[i] as u32 * c[3] as u32 + 127) / 255) as u8 } } }
            let Some(c) = convert(&p, format, kind) else { return self.fault(INVALID_OPERATION) };
            out = c;
        } else {
            // Satırlar sıkıştırılır: hizalama, atlanan nokta ve satırlar burada biter
            let step = (if row > 0 { row } else { w1 } * px).next_multiple_of(align);
            let slab = step.saturating_mul(if tall > 0 { tall } else { h1 });
            let start = sz.saturating_mul(slab).saturating_add(sy.saturating_mul(step)).saturating_add(sx.saturating_mul(px));
            out = Vec::with_capacity(total);
            for k in 0..d1 { for j in 0..h1 {
                let at = start.saturating_add(k * slab + j * step);
                let Some(r) = at.checked_add(line).and_then(|e| src.get(at..e)) else { return self.fault(INVALID_OPERATION) };
                out.extend_from_slice(r);
            } }
            if flags & 2 != 0 && format == 0x1908 && kind == 0x1401 { for c in out.as_chunks_mut::<4>().0 { for i in 0..3 { c[i] = ((c[i] as u32 * c[3] as u32 + 127) / 255) as u8 } } }
        }
        if flags & 1 != 0 && line > 0 {
            for s in out.chunks_exact_mut(line * h1.max(1)) { for j in 0..h1 / 2 { let (p, q) = s.split_at_mut((h1 - 1 - j) * line); p[j * line..][..line].swap_with_slice(&mut q[..line]) } }
        }
        let (internal, kind) = inner(internal, format, kind);
        let format = match format { 0x8C40 => 0x1907, 0x8C42 => 0x1908, f => f };
        let p: P = if out.is_empty() { null() } else { out.as_ptr().cast() };
        let o = &self.o;
        unsafe {
            // Sürücü veriyi bizden okur, bağlı bir tampondan değil
            let pack = self.bound.get(&0x88EC).and_then(|b| self.name(K::B, *b)).unwrap_or(0);
            if pack != 0 { (o.BindBuffer)(0x88EC, 0) }
            match (dim, sub) {
                (2, false) => (o.TexImage2D)(t, level, internal as i32, w, h, 0, format, kind, p),
                (2, true) => (o.TexSubImage2D)(t, level, x, y, w, h, format, kind, p),
                (_, false) => (o.TexImage3D)(t, level, internal as i32, w, h, d, 0, format, kind, p),
                (_, true) => (o.TexSubImage3D)(t, level, x, y, z, w, h, d, format, kind, p),
            }
            if pack != 0 { (o.BindBuffer)(0x88EC, pack) }
        }
        Some(())
    }

    /// Programın etkin girdileri ya da değişkenleri: (ad, boyut, tür, sıra)
    fn actives(&self, n: u32, count: u32, f: unsafe extern "system" fn(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char)) -> Vec<(String, i32, u32, u32)> {
        let mut k = 0;
        unsafe { (self.o.GetProgramiv)(n, count, &mut k) };
        (0..k.clamp(0, 4096) as u32).map(|i| {
            let (mut len, mut size, mut kind, mut b) = (0, 0, 0, vec![0u8; 1100]);
            unsafe { f(n, i, 1100, &mut len, &mut size, &mut kind, b.as_mut_ptr().cast()) };
            (String::from_utf8_lossy(&b[..len.clamp(0, 1099) as usize]).into_owned(), size, kind, i)
        }).collect()
    }
    fn log(&self, n: u32, get: unsafe extern "system" fn(u32, u32, *mut i32), read: unsafe extern "system" fn(u32, i32, *mut i32, *mut c_char)) -> String {
        let mut k = 0;
        unsafe { get(n, 0x8B84, &mut k) };
        let mut b = vec![0u8; k.clamp(1, 1 << 16) as usize];
        let mut len = 0;
        unsafe { read(n, b.len() as i32, &mut len, b.as_mut_ptr().cast()) };
        String::from_utf8_lossy(&b[..(len.max(0) as usize).min(b.len())]).into_owned()
    }

    /// Yanıt bekleyen tek çağrı: [numara, sözcükler…]
    pub fn ask(&mut self, q: &[u8]) -> Reply {
        if !self.enter() { return Reply::Json(Value::Null) }
        let a = &mut Words(q);
        let op = a.u();
        self.answer(op, a).unwrap_or(Reply::Json(Value::Null))
    }
    fn answer(&mut self, op: u32, a: &mut Words) -> Option<Reply> {
        let o = &self.o;
        let j = |v: Value| Some(Reply::Json(v));
        match op {
            0 => { let e = unsafe { (o.GetError)() }; let m = std::mem::take(&mut self.error); j(json!(if m != 0 { m } else { e })) }
            1 => {
                let n = self.name(K::S, a.u())?;
                let mut ok = 0;
                unsafe { (o.GetShaderiv)(n, 0x8B81, &mut ok) };
                j(json!({"ok": ok != 0, "log": self.log(n, o.GetShaderiv, o.GetShaderInfoLog)}))
            }
            2 => {
                let n = self.name(K::P, a.u())?;
                let mut ok = [0; 2];
                unsafe { (o.GetProgramiv)(n, 0x8B82, &mut ok[0]); (o.GetProgramiv)(n, 0x8B83, &mut ok[1]) };
                let log = self.log(n, o.GetProgramiv, o.GetProgramInfoLog);
                if ok[0] == 0 { return j(json!({"ok": false, "valid": false, "log": log, "a": [], "u": [], "b": [], "x": []})) }
                let at = |s: &str, f: unsafe extern "system" fn(u32, *const c_char) -> i32| CString::new(s).map_or(-1, |c| unsafe { f(n, c.as_ptr()) });
                let attrs: Vec<Value> = self.actives(n, 0x8B89, o.GetActiveAttrib).into_iter().map(|(s, z, t, _)| json!([s, z, t, at(&s, o.GetAttribLocation)])).collect();
                let uniforms: Vec<Value> = self.actives(n, 0x8B86, o.GetActiveUniform).into_iter().map(|(s, z, t, i)| {
                    let base = s.strip_suffix("[0]").unwrap_or(&s);
                    let l: Vec<i32> = if s.ends_with("[0]") { (0..z.clamp(1, 4096)).map(|i| at(&format!("{base}[{i}]"), o.GetUniformLocation)).collect() } else { vec![at(&s, o.GetUniformLocation)] };
                    // Blok, blok içindeki yeri, dizi adımı, dizey adımı, satır öncelikli mi
                    let more: Vec<i32> = [0x8A3A, 0x8A3B, 0x8A3C, 0x8A3D, 0x8A3E].iter().map(|k| { let mut v = -1; unsafe { (o.GetActiveUniformsiv)(n, 1, &i, *k, &mut v) }; v }).collect();
                    json!([s, z, t, l, more])
                }).collect();
                let mut k = 0;
                unsafe { (o.GetProgramiv)(n, 0x8A36, &mut k) };
                let blocks: Vec<Value> = (0..k.clamp(0, 256) as u32).map(|i| {
                    let (mut len, mut b) = (0, vec![0u8; 512]);
                    unsafe { (o.GetActiveUniformBlockName)(n, i, 512, &mut len, b.as_mut_ptr().cast()) };
                    let g = |k: u32| { let mut v = 0; unsafe { (o.GetActiveUniformBlockiv)(n, i, k, &mut v) }; v };
                    let mut l = vec![0; g(0x8A42).max(0) as usize];
                    if !l.is_empty() { unsafe { (o.GetActiveUniformBlockiv)(n, i, 0x8A43, l.as_mut_ptr()) } }
                    json!([String::from_utf8_lossy(&b[..len.clamp(0, 511) as usize]), g(0x8A3F), g(0x8A40), l, g(0x8A44) != 0, g(0x8A46) != 0])
                }).collect();
                let out: Vec<Value> = self.actives(n, 0x8C83, tf_order(o)).into_iter().map(|(s, z, t, _)| json!([s, z, t])).collect();
                j(json!({"ok": true, "valid": ok[1] != 0, "log": log, "a": attrs, "u": uniforms, "b": blocks, "x": out}))
            }
            // Ayar: ad, tür (0 tamsayı, 1 kesirli, 2 evet/hayır, 3 yazı), sayı
            3 => {
                let (e, k, n) = (a.u(), a.u(), (a.u() as usize).clamp(1, 32));
                // Uzunluğu bilinmeyen liste isteklerine karşı geniş yer
                if k == 0 && (e == 0xBA2 || e == 0xC10) { return j(json!(if e == 0xBA2 { self.view } else { self.cut }[..n.min(4)])) }
                let (mut i, mut f, mut b) = ([0i32; 1024], [0f32; 1024], [0u8; 1024]);
                unsafe { match k {
                    0 => { (o.GetIntegerv)(e, i.as_mut_ptr()); j(json!(i[..n])) }
                    1 => { (o.GetFloatv)(e, f.as_mut_ptr()); j(json!(f[..n])) }
                    2 => { (o.GetBooleanv)(e, b.as_mut_ptr()); j(json!(b[..n].iter().map(|b| *b != 0).collect::<Vec<_>>())) }
                    _ => { let p = (o.GetString)(e); j(json!(if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned() })) }
                } }
            }
            4 => { let t = a.u(); j(json!(unsafe { (o.CheckFramebufferStatus)(t) })) }
            // readPixels: x, y, en, boy, biçim, tür. Sonuç sıkışık satırlardır; alanın dışında kalan noktalar sıfırdır
            5 => {
                let (x, y, w, h, f, k) = (a.i(), a.i(), a.i(), a.i(), a.u(), a.u());
                let (Some(px), true) = (unit(f, k), w >= 0 && h >= 0) else { self.fault(INVALID_ENUM); return None };
                let n = (w as usize * h as usize).saturating_mul(px);
                if n > MOST { self.fault(INVALID_VALUE); return None }
                let mut b = vec![0u8; n];
                if self.frames.1 == 0 { self.exact() }
                self.reading(|g| unsafe {
                    let pack = g.bound.get(&0x88EB).and_then(|b| g.name(K::B, *b)).unwrap_or(0);
                    if pack != 0 { (g.o.BindBuffer)(0x88EB, 0) }
                    if n > 0 { (g.o.ReadPixels)(x, y, w, h, f, k, b.as_mut_ptr()) }
                    if pack != 0 { (g.o.BindBuffer)(0x88EB, pack) }
                });
                Some(Reply::Bytes(b))
            }
            6 => {
                let (t, off, n) = (a.u(), a.u() as usize, a.u() as usize);
                let id = self.target(t)?;
                if n == 0 || off + n > self.bufs.get(&id)?.size { self.fault(INVALID_VALUE); return None }
                self.fetch(t, off, n).map(Reply::Bytes)
            }
            7 => { let (s, p) = (a.u(), a.u()); let (mut r, mut v) = ([0; 2], 0); unsafe { (o.GetShaderPrecisionFormat)(s, p, r.as_mut_ptr(), &mut v) }; j(json!([r[0], r[1], v])) }
            8 => { let (n, k) = (self.name(K::Q, a.u())?, a.u()); let mut v = 0; unsafe { (o.GetQueryObjectuiv)(n, k, &mut v) }; j(json!(v)) }
            9 => { let (t, k) = (a.u(), a.u()); let mut v = [0f32; 4]; unsafe { (o.GetTexParameterfv)(t, k, v.as_mut_ptr()) }; j(json!(v[0])) }
            10 => { let (t, k) = (a.u(), a.u()); let mut v = [0; 4]; unsafe { (o.GetRenderbufferParameteriv)(t, k, v.as_mut_ptr()) }; j(json!(v[0])) }
            11 => { let (t, at, k) = (a.u(), a.u(), a.u()); let mut v = [0; 4]; unsafe { (o.GetFramebufferAttachmentParameteriv)(t, at, k, v.as_mut_ptr()) }; j(json!(v[0])) }
            // Uniform değeri: program, yer, tür
            12 => {
                let (n, at, k) = (self.name(K::P, a.u())?, a.i(), a.u());
                let (mut f, mut i, mut u) = ([0f32; 16], [0i32; 16], [0u32; 16]);
                unsafe { match k { 0 => { (o.GetUniformfv)(n, at, f.as_mut_ptr()); j(json!(f)) } 1 => { (o.GetUniformiv)(n, at, i.as_mut_ptr()); j(json!(i)) } _ => { (o.GetUniformuiv)(n, at, u.as_mut_ptr()); j(json!(u)) } } }
            }
            13 => { let (n, k) = (self.name(K::A, a.u())?, a.u()); let mut v = [0f32; 4]; unsafe { (o.GetSamplerParameterfv)(n, k, v.as_mut_ptr()) }; j(json!(v[0])) }
            14 => { let (t, f) = (a.u(), a.u()); let (mut n, mut v) = (0, [0; 32]); unsafe { (o.GetInternalformativ)(t, f, 0x9380, 1, &mut n); (o.GetInternalformativ)(t, f, 0x80A9, n.clamp(0, 32), v.as_mut_ptr()) }; j(json!(v[..n.clamp(0, 32) as usize])) }
            15 => { let n = self.int(0x821D).clamp(0, 1024) as u32; j(json!((0..n).map(|i| { let p = unsafe { (o.GetStringi)(0x1F03, i) }; if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned() } }).collect::<Vec<_>>())) }
            16 => { let (n, t) = (self.name(K::P, a.u())?, a.word()?); j(json!(unsafe { (o.GetFragDataLocation)(n, t.as_ptr()) })) }
            17 => { let e = a.u(); j(json!(unsafe { (o.IsEnabled)(e) } != 0)) }
            _ => None,
        }
    }
}
impl Drop for Gl {
    fn drop(&mut self) {
        // Çalışan çizim bitmeden bağlam bırakılmaz
        if self.context.enter() { unsafe { (self.o.Finish)() } }
    }
}

type Active = unsafe extern "system" fn(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char);
fn tf_order(o: &Other) -> Active { o.GetTransformFeedbackVarying }
fn kind(n: u32) -> Option<K> {
    [K::B, K::T, K::P, K::S, K::F, K::R, K::V, K::A, K::Q, K::X].get(n as usize).copied()
}
/// Listenin en büyük indisi; tamponun dışına taşıyorsa ya da hizasızsa yok
fn most(b: &[u8], kind: u32, off: usize, n: usize, restart: bool) -> Option<usize> {
    let size = match kind { 0x1401 => 1, 0x1403 => 2, 0x1405 => 4, _ => return None };
    if off % size != 0 { return None }
    let b = b.get(off..off.checked_add(n.checked_mul(size)?)?)?;
    // WebGL 2'de en büyük değer şekli bölen işarettir, köşe değil
    Some(match size {
        1 => b.iter().filter(|v| !restart || **v != 255).max().copied().unwrap_or(0) as usize,
        2 => b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).filter(|v| !restart || *v != u16::MAX).max().unwrap_or(0) as usize,
        _ => b.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).filter(|v| !restart || *v != u32::MAX).max().unwrap_or(0) as usize,
    })
}

/// Sürücü gerçekten çiziyor mu: küçük bir üçgenin rengi okunur
pub(crate) fn trial(get: &dyn Fn(&str) -> P) -> bool {
    let (Some(p), Some(o)) = (Plain::load(get), Other::load(get)) else { return false };
    unsafe {
        let (f, r) = (Gl::one(o.GenFramebuffers), Gl::one(o.GenRenderbuffers));
        (o.BindFramebuffer)(BOTH, f);
        (p.BindRenderbuffer)(0x8D41, r);
        (p.RenderbufferStorage)(0x8D41, 0x8058, 16, 16);
        (p.FramebufferRenderbuffer)(BOTH, 0x8CE0, 0x8D41, r);
        let program = (o.CreateProgram)();
        for (k, t) in [(0x8B31, "attribute vec2 a;varying vec2 v;void main(){v=a;gl_Position=vec4(a*4.0-1.0,0.0,1.0);}"), (0x8B30, "precision mediump float;varying vec2 v;uniform float k;void main(){gl_FragColor=vec4(k,v.x<0.25?1.0:0.0,0.0,1.0);}")] {
            let s = (o.CreateShader)(k);
            let (q, n) = (t.as_ptr().cast::<c_char>(), t.len() as i32);
            (o.ShaderSource)(s, 1, &q, &n);
            (p.CompileShader)(s);
            (p.AttachShader)(program, s);
            (o.DeleteShader)(s);
        }
        (o.LinkProgram)(program);
        (o.UseProgram)(program);
        (p.Uniform1f)((o.GetUniformLocation)(program, c"k".as_ptr()) as u32, 1.0);
        let b = Gl::one(o.GenBuffers);
        (o.BindBuffer)(ARRAY, b);
        let v = [0f32, 0.0, 1.0, 0.0, 0.0, 1.0];
        (o.BufferData)(ARRAY, 24, v.as_ptr().cast(), 0x88E4);
        let at = (o.GetAttribLocation)(program, c"a".as_ptr()).max(0) as u32;
        (o.EnableVertexAttribArray)(at);
        (o.VertexAttribPointer)(at, 2, 0x1406, 0, 0, null());
        (p.Viewport)(0, 0, 16, 16);
        (o.DrawArrays)(4, 0, 3);
        let mut c = [0u8; 16 * 16 * 4];
        (o.ReadPixels)(0, 0, 16, 16, 0x1908, 0x1401, c.as_mut_ptr());
        (o.DeleteProgram)(program);
        c[8 * 64 + 8..][..4] == [255, 255, 0, 255] && c[8 * 64 + 48..][..4] == [255, 0, 0, 255]
    }
}

static GATE: Mutex<()> = Mutex::new(());
/// Çizim yapacak her iş bunu elinde tutar: ANGLE'nin Direct3D aygıtı bütün sayfalar için tektir ve aynı anda tek iş
/// parçacığından kullanılabilir. Program kapanırken verilmez, iş parçacığı burada kalır
pub fn gate() -> MutexGuard<'static, ()> { GATE.lock().unwrap_or_else(|e| e.into_inner()) }
/// Program kapanıyor: süren çizimin bitmesi beklenir, yenisi başlatılmaz. Yoksa sürücü kendini toplarken başka iş
/// parçacığı çizmeyi sürdürür ve program çökerek kapanır. Takılan bir sürücü kapanışı uzun süre tutamaz
pub fn close() {
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        if let Ok(g) = GATE.try_lock() { std::mem::forget(g); return }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Boşalan belleği sisteme geri verir: sürücünün derleyicisi ve büyük yüzeyler ardında boş yer bırakır
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" { fn malloc_trim(keep: usize) -> i32; }
        unsafe { malloc_trim(0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct List(Vec<u8>);
    impl List {
        fn op(&mut self, n: u32, a: &[u32]) { self.0.extend([n, a.len() as u32].iter().chain(a).flat_map(|v| v.to_le_bytes())) }
        fn data(&mut self, n: u32, a: &[u32], d: &[u8]) {
            let mut d = d.to_vec();
            let len = d.len() as u32;
            d.resize(d.len().next_multiple_of(4), 0);
            let mut a = a.to_vec();
            a.push(len);
            a.extend(d.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)));
            self.op(n, &a)
        }
    }
    fn ask(g: &mut Gl, q: &[u32]) -> Value { match g.ask(&q.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()) { Reply::Json(v) => v, Reply::Bytes(b) => json!(b) } }

    #[test]
    fn draws_and_refuses() {
        let _open = gate();
        let mut g = Gl::new(Want { two: false, alpha: true, depth: true, stencil: false, smooth: true, premultiplied: true, keep: false }, 8, 8).expect("EGL yok");
        eprintln!("### WebGL açıldı, işlemciyle mi: {}, sürücü {}", Gl::soft(), ask(&mut g, &[3, 0x1F01, 3, 1]));
        let mut l = List::default();
        l.op(No::Viewport as u32, &[0, 0, 8, 8]);
        l.op(200, &[2, 1, 0]);
        for (id, k, t) in [(1, 0x8B31, "attribute vec2 a;void main(){gl_Position=vec4(a,0.0,1.0);}"), (2, 0x8B30, "precision mediump float;uniform vec4 c;void main(){gl_FragColor=c;}")] {
            l.op(200, &[3, id, k]);
            l.data(207, &[id], t.as_bytes());
            l.op(No::CompileShader as u32, &[id]);
            l.op(No::AttachShader as u32, &[1, id]);
        }
        l.op(223, &[1]);
        l.op(224, &[1]);
        g.run(&l.0);
        let info = ask(&mut g, &[2, 1]);
        assert_eq!(info["ok"], true, "{info}");
        let (at, c) = (info["a"][0][3].as_u64().unwrap() as u32, info["u"][0][3][0].as_u64().unwrap() as u32);
        // Alt yarı: iki üçgen, indisli
        let mut l = List::default();
        let v: Vec<u8> = [-1f32, -1., 1., -1., -1., 0., 1., 0.].iter().flat_map(|f| f.to_le_bytes()).collect();
        l.op(200, &[0, 1, 0]);
        l.op(202, &[ARRAY, 1]);
        l.data(205, &[ARRAY, 0x88E4, v.len() as u32, 1], &v);
        l.op(209, &[at, 2, 0x1406, 0, 0, 0, 0]);
        l.op(210, &[at, 1]);
        l.op(200, &[0, 2, 0]);
        l.op(202, &[ELEMENT, 2]);
        l.data(205, &[ELEMENT, 0x88E4, 12, 1], &[0, 0, 1, 0, 2, 0, 2, 0, 1, 0, 3, 0]);
        l.op(No::Uniform4f as u32, &[c, 1f32.to_bits(), 0, 0, 1f32.to_bits()]);
        l.op(213, &[4, 6, 0x1403, 0, 0]);
        g.run(&l.0);
        assert_eq!(ask(&mut g, &[0]), 0);
        assert_eq!(ask(&mut g, &[5, 1, 1, 1, 1, 0x1908, 0x1401]), json!([255, 0, 0, 255]));
        let (w, h, p) = g.show(false).unwrap();
        assert_eq!((w, h, &p[..4], &p[7 * 32..][..4]), (8, 8, &[0u8, 0, 0, 0][..], &[255u8, 0, 0, 255][..]));
        // Gösterilen alan temizlenmiştir
        assert_eq!(g.show(true).unwrap().2[7 * 32], 0);
        // Tamponun dışına çıkan indis, sayı ve parça çizilmez
        for (n, a) in [(212, vec![4, 2, 3, 0]), (213, vec![4, 7, 0x1403, 0, 0])] {
            let mut l = List::default();
            l.op(n, &a);
            g.run(&l.0);
            assert_eq!(ask(&mut g, &[0]), INVALID_OPERATION);
        }
        let mut l = List::default();
        l.data(206, &[ELEMENT, 0], &[4]);
        l.op(213, &[4, 3, 0x1403, 0, 0]);
        g.run(&l.0);
        assert_eq!(ask(&mut g, &[0]), INVALID_OPERATION);
        // Bozuk ve yarım listeler çökertmez
        g.run(&[1, 2, 3]);
        for op in 0..230 { let mut l = List::default(); l.op(op, &[]); l.op(op, &[7; 6]); g.run(&l.0) }
        assert!(g.size(20, 10));
        assert_eq!(g.show(true).unwrap().2.len(), 800);
    }
    /// Çizilmeyen alan küçülür, yeniden çizilince eski boyunda ve boş açılır; yumuşatma bırakılınca da çizim sürer
    /// İki sayfa kendi iş parçacığında sırayla çizer; ikisi de öbürünün rengini ve ayarını görmemeli
    #[test]
    fn two_pages() {
        let op = |n: &str| TABLE.split(';').position(|r| r.split(':').next() == Some(n)).unwrap() as u32;
        let (clear, fill, one) = (op("ClearColor"), op("Clear"), 1f32.to_bits());
        let page = move |blue: bool| {
            let want = Want { two: false, alpha: true, depth: true, stencil: false, smooth: true, premultiplied: true, keep: false };
            let mut g = { let _open = gate(); Gl::new(want, 8, 8).expect("EGL yok") };
            let (r, b, px) = if blue { (0, one, [0, 0, 255, 255]) } else { (one, 0, [255, 0, 0, 255]) };
            // Renk bir kez verilir: sonraki karelerde bağlamın kendi ayarı geçerli kalmalı
            let set: Vec<u8> = [clear, 4, r, 0, b, one].iter().flat_map(|v| v.to_le_bytes()).collect();
            let draw: Vec<u8> = [fill, 1, 0x4100].iter().flat_map(|v| v.to_le_bytes()).collect();
            { let _open = gate(); g.run(&set); }
            for _ in 0..200 {
                { let _open = gate(); g.run(&draw); }
                std::thread::yield_now();
                let _open = gate();
                assert_eq!(g.show(true), Some((8, 8, px.repeat(64))));
            }
            let _open = gate();
            drop(g);
        };
        let two = std::thread::spawn(move || page(true));
        page(false);
        two.join().unwrap();
    }
    #[test]
    fn rests_and_wakes() {
        let _open = gate();
        let mut g = Gl::new(Want { two: false, alpha: true, depth: true, stencil: false, smooth: true, premultiplied: true, keep: false }, 8, 8).expect("EGL yok");
        let op = |n: &str| TABLE.split(';').position(|r| r.split(':').next() == Some(n)).unwrap() as u32;
        let one = 1f32.to_bits();
        let list: Vec<u8> = [op("ClearColor"), 4, one, 0, 0, one, op("Clear"), 1, 0x4100].iter().flat_map(|v| v.to_le_bytes()).collect();
        let red = |g: &mut Gl| { g.run(&list); g.show(true).unwrap() };
        let full = (8, 8, [255, 0, 0, 255].repeat(64));
        assert_eq!(red(&mut g), full);
        assert!(g.rest(), "az önce çizildi, daha bırakılmaz");
        g.used -= IDLE;
        assert!(!g.rest() && g.face.rest);
        assert_eq!(g.sides(), (8, 8));
        assert_eq!(g.show(true), Some((8, 8, vec![0; 256])));
        assert_eq!(red(&mut g), full);
        ROUGH.store(true, Relaxed);
        assert!(g.size(8, 8) && !g.face.soft);
        assert_eq!(red(&mut g), full);
        ROUGH.store(false, Relaxed);
        assert_eq!(unsafe { (g.o.GetError)() }, 0);
    }
    /// Yarı boydaki alan: betiğin kutuları yerini bulur, okuma isteyen betik tam boyu geri alır
    #[test]
    fn thin_face() {
        let _open = gate();
        let mut g = Gl::new(Want { two: false, alpha: true, depth: true, stencil: false, smooth: false, premultiplied: true, keep: false }, 2101, 1500).expect("EGL yok");
        g.thin = true;
        assert!(g.size(2101, 1500) && g.thin() && g.sides() == (2101, 1500));
        let op = |n: &str| TABLE.split(';').position(|r| r.split(':').next() == Some(n)).unwrap() as u32;
        let one = 1f32.to_bits();
        // Alttan 300, soldan 1000 noktalık köşe kırmızı
        let list: Vec<u8> = [op("Enable"), 1, SCISSOR, op("Scissor"), 4, 0, 0, 1000, 300, op("ClearColor"), 4, one, 0, 0, one, op("Clear"), 1, 0x4000].iter().flat_map(|v| v.to_le_bytes()).collect();
        g.run(&list);
        let (w, h, b) = g.show(true).unwrap();
        assert_eq!((w, h), (1051, 750));
        let at = |x: usize, y: usize| b[(y * 1051 + x) * 4];
        assert_eq!([at(499, 749), at(500, 749), at(499, 600), at(499, 599)], [255, 0, 255, 0]);
        let ask: Vec<u8> = [3, 0xC10, 0, 4].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
        assert!(matches!(g.ask(&ask), Reply::Json(v) if v == json!([0, 0, 1000, 300])));
        let ask: Vec<u8> = [5, 0, 0, 1, 1, 0x1908, 0x1401].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
        g.ask(&ask);
        assert!(!g.thin() && g.show(true).unwrap().0 == 2101);
        assert_eq!(unsafe { (g.o.GetError)() }, 0);
    }
    #[test]
    fn placed_shaders() {
        for (t, want) in [("float d = gl_FragCoord.z / gl_FragCoord.w;", false), ("rand( gl_FragCoord.xy )", false), ("vec2 p = gl_FragCoord.xy / size;", true), ("ivec2(gl_FragCoord)", true), ("", false)] { assert_eq!(placed(t.as_bytes()), want, "{t}") }
    }
    #[test]
    fn largest_index() {
        assert_eq!(most(&[1, 0, 9, 0, 255, 255], 0x1403, 0, 3, true), Some(9));
        assert_eq!(most(&[1, 0, 9, 0, 255, 255], 0x1403, 0, 3, false), Some(65535));
        assert_eq!(most(&[1, 0, 9, 0], 0x1403, 2, 2, false), None);
        assert_eq!(most(&[1, 0, 9, 0], 0x1403, 1, 1, false), None);
    }
}
