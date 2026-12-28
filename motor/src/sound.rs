// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sayfanın kurduğu ses düğümleri (Web Audio). Sesi `web-audio-api` kitaplığı hesaplar; burası betikteki nesnelerin
//! numaralarını onun düğümleriyle eşler. Ses aygıtı ancak sayfa gerçekten ses çıkarınca açılır.
use ates::{Args, V};
use std::{collections::HashMap, io::Cursor, panic::{catch_unwind, AssertUnwindSafe}, sync::{mpsc::channel, Arc}, time::{Duration, Instant}};
use web_audio_api::{
    context::{AudioContext, AudioContextOptions, AudioContextState, BaseAudioContext, OfflineAudioContext},
    node::*,
    AudioBuffer, AudioParam, PeriodicWaveOptions,
};

enum Node {
    Out(AudioDestinationNode),
    Gain(GainNode),
    Clip(AudioBufferSourceNode),
    Osc(OscillatorNode),
    Const(ConstantSourceNode),
    Filter(BiquadFilterNode),
    Delay(DelayNode),
    Press(DynamicsCompressorNode),
    Room(ConvolverNode),
    Pan(StereoPannerNode),
    Place(PannerNode),
    Look(AnalyserNode),
    Shape(WaveShaperNode),
    Split(ChannelSplitterNode),
    Join(ChannelMergerNode),
}
impl Node {
    fn node(&self) -> &dyn AudioNode {
        match self {
            Node::Out(n) => n, Node::Gain(n) => n, Node::Clip(n) => n, Node::Osc(n) => n, Node::Const(n) => n, Node::Filter(n) => n, Node::Delay(n) => n, Node::Press(n) => n,
            Node::Room(n) => n, Node::Pan(n) => n, Node::Place(n) => n, Node::Look(n) => n, Node::Shape(n) => n, Node::Split(n) => n, Node::Join(n) => n,
        }
    }
    fn param(&self, k: &str) -> Option<&AudioParam> {
        Some(match (self, k) {
            (Node::Gain(n), "gain") => n.gain(),
            (Node::Clip(n), "playbackRate") => n.playback_rate(),
            (Node::Clip(n), "detune") => n.detune(),
            (Node::Osc(n), "frequency") => n.frequency(),
            (Node::Osc(n), "detune") => n.detune(),
            (Node::Const(n), "offset") => n.offset(),
            (Node::Filter(n), "frequency") => n.frequency(),
            (Node::Filter(n), "detune") => n.detune(),
            (Node::Filter(n), "Q") => n.q(),
            (Node::Filter(n), "gain") => n.gain(),
            (Node::Delay(n), "delayTime") => n.delay_time(),
            (Node::Press(n), "threshold") => n.threshold(),
            (Node::Press(n), "knee") => n.knee(),
            (Node::Press(n), "ratio") => n.ratio(),
            (Node::Press(n), "attack") => n.attack(),
            (Node::Press(n), "release") => n.release(),
            (Node::Pan(n), "pan") => n.pan(),
            (Node::Place(n), "positionX") => n.position_x(),
            (Node::Place(n), "positionY") => n.position_y(),
            (Node::Place(n), "positionZ") => n.position_z(),
            (Node::Place(n), "orientationX") => n.orientation_x(),
            (Node::Place(n), "orientationY") => n.orientation_y(),
            (Node::Place(n), "orientationZ") => n.orientation_z(),
            _ => return None,
        })
    }
}

/// Örnekleme hızı: aygıtınkiyle aynıysa ses yeniden örneklenmez. Linux'ta ses sunucusu kendisi çevirir
const RATE: f32 = 48_000.0;
/// Bir sayfanın açabileceği ses bağlamı ve tutabileceği düğüm, ses parçası sayısı
const MOST: (usize, usize, usize) = (6, 20_000, 4_000);

/// `dead`: ses aygıtı takıldı; bağlam bir daha kullanılmaz, zamanı bilgisayarın saatiyle sürer
struct Desk { c: Arc<AudioContext>, dead: Option<(Instant, f64)> }
impl Desk {
    /// Kitaplığın bekleten işleri ayrı iş parçacığında yapılır: aygıt yanıt vermezse sayfa donmaz
    fn calmly(&mut self, f: impl FnOnce(&AudioContext) -> bool + Send + 'static) -> bool {
        if self.dead.is_some() { return false }
        let ((tx, rx), c) = (channel(), self.c.clone());
        let on = std::thread::Builder::new().name("ses".into()).spawn(move || { let r = catch_unwind(AssertUnwindSafe(|| f(&c))).unwrap_or(false); let _ = tx.send(r); }).is_ok();
        let ok = on && rx.recv_timeout(Duration::from_secs(3)).unwrap_or(false);
        if !ok { crate::store::log("ses aygıtı yanıt vermedi; bu sayfa sessiz sürüyor"); self.dead = Some((Instant::now(), self.c.current_time())) }
        ok
    }
    fn time(&self) -> f64 { self.dead.map_or_else(|| self.c.current_time(), |(t, n)| n + t.elapsed().as_secs_f64()) }
}
/// Aygıtı bırakıp durur. Önce aygıttan ayrılınır: bazı aygıtlar (ALSA üzerinden PulseAudio) duraklatılamaz ve kitaplık
/// bu durumda çizelgesini kaybeder
fn hush(c: &AudioContext) -> bool {
    if c.state() != AudioContextState::Running { return true }
    if c.sink_id() != "none" && c.set_sink_id_sync("none".into()).is_err() { return false }
    c.suspend_sync();
    true
}
#[derive(Default)]
pub struct Sound { desks: HashMap<u32, Desk>, nodes: HashMap<u32, (u32, Node)>, clips: HashMap<u32, AudioBuffer>, last: u32 }
impl Drop for Sound {
    fn drop(&mut self) {
        // Bağlam bırakılınca susmaz, kapatılması gerekir
        for (_, d) in self.desks.drain().filter(|d| d.1.dead.is_none()) { let _ = std::thread::Builder::new().name("ses".into()).spawn(move || catch_unwind(AssertUnwindSafe(|| d.c.close_sync()))); }
    }
}

/// Bilgisayarda gerçekten açılabilen bir ses çıkışı var mı
fn ready() -> bool {
    use cpal::traits::{DeviceTrait, HostTrait};
    // Kutuda ses kitaplığı yüklenemez, denemek süreci düşürür
    if crate::film::FAR.get().is_some() { return false }
    kutu::hold_sound();
    cpal::default_host().default_output_device().is_some_and(|d| d.default_output_config().is_ok_and(|c| d.build_output_stream_raw(c.config(), c.sample_format(), |_, _| {}, |_| {}, None).is_ok()))
}
fn floats(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}
/// Ses dosyasını açar (başka iş parçacığında çağrılır)
pub fn open(b: Vec<u8>, rate: f32) -> Option<AudioBuffer> {
    let ok = rate.is_finite() && (3000.0..=384_000.0).contains(&rate);
    catch_unwind(AssertUnwindSafe(|| OfflineAudioContext::new(1, 1, if ok { rate } else { RATE }).decode_audio_data_sync(Cursor::new(b)).ok())).ok().flatten().filter(|b| b.length() > 0)
}

impl Sound {
    /// Açılmış sesi saklar: (numarası, kanal, uzunluk, hız)
    pub fn keep(&mut self, b: AudioBuffer) -> Vec<V> {
        self.last += 1;
        let l = vec![V::from(self.last), V::from(b.number_of_channels() as u32), V::from(b.length() as u32), V::from(b.sample_rate())];
        if self.clips.len() < MOST.2 { self.clips.insert(self.last, b); }
        l
    }
    /// Betikten gelen iş. `ended`: çalması biten kaynağın numarasını sayfaya iletir
    pub fn call(&mut self, op: &str, a: &mut dyn Args, ended: impl FnOnce(u32) + Send + 'static) -> Result<V, String> {
        catch_unwind(AssertUnwindSafe(|| self.act(op, a, ended))).unwrap_or_else(|_| Err("Ses işlemi yapılamadı".into()))
    }
    fn act(&mut self, op: &str, a: &mut dyn Args, ended: impl FnOnce(u32) + Send + 'static) -> Result<V, String> {
        let text = |a: &mut dyn Args, i: usize| a.text(i).unwrap_or_default();
        let n = |a: &dyn Args, i: usize| a.num(i).filter(|v| v.is_finite()).unwrap_or(0.0);
        let i = n(a, 1) as u32;
        match op {
            "open" => {
                if self.desks.len() >= MOST.0 { return Err("Çok fazla ses bağlamı".into()) }
                let c = AudioContext::try_new(AudioContextOptions { sink_id: "none".into(), sample_rate: Some(RATE), ..Default::default() }).map_err(|e| e.to_string())?;
                c.suspend_sync();
                self.last += 2;
                let k = self.last;
                self.nodes.insert(k - 1, (k, Node::Out(c.destination())));
                self.desks.insert(k, Desk { c: Arc::new(c), dead: None });
                Ok(V::List(vec![k.into(), RATE.into(), (k - 1).into()]))
            }
            "time" => Ok(self.desks.get(&i).map_or(0.0, Desk::time).into()),
            "run" => {
                let Some(d) = self.desks.get_mut(&i) else { return Ok(false.into()) };
                if d.dead.is_some() { return Ok(true.into()) }
                if d.c.state() == AudioContextState::Closed { return Ok(false.into()) }
                // Önce sessiz başlar, sonra aygıta geçer: duran bağlam aygıta geçirilirken kitaplık aygıtı duraklatmaya
                // kalkar, bu da her aygıtta olmaz. Aygıt yoksa sessiz sürer; sayfanın zamanı yine işler
                d.calmly(|c| { c.resume_sync(); c.sink_id() != "none" || !ready() || c.set_sink_id_sync(String::new()).map_err(|e| crate::store::log(&format!("ses aygıtı: {e}"))).is_ok() });
                Ok(true.into())
            }
            "hush" => { if let Some(d) = self.desks.get_mut(&i) { d.calmly(hush); } Ok(V::Undef) }
            "close" => { self.nodes.retain(|_, x| x.0 != i); if let Some(mut d) = self.desks.remove(&i) { d.calmly(|c| { c.close_sync(); true }); } Ok(V::Undef) }
            "make" => {
                let Some(d) = self.desks.get(&i) else { return Err("Ses bağlamı kapalı".into()) };
                if self.nodes.len() >= MOST.1 { return Err("Çok fazla ses düğümü".into()) }
                let (c, v) = (&d.c, n(a, 3));
                let x = match &*text(a, 2) {
                    "gain" => Node::Gain(c.create_gain()),
                    "clip" => Node::Clip(c.create_buffer_source()),
                    "osc" => Node::Osc(c.create_oscillator()),
                    "const" => Node::Const(c.create_constant_source()),
                    "filter" => Node::Filter(c.create_biquad_filter()),
                    "delay" => Node::Delay(c.create_delay(if v > 0.0 { v.min(179.0) } else { 1.0 })),
                    "press" => Node::Press(c.create_dynamics_compressor()),
                    "room" => Node::Room(c.create_convolver()),
                    "pan" => Node::Pan(c.create_stereo_panner()),
                    "place" => Node::Place(c.create_panner()),
                    "look" => Node::Look(c.create_analyser()),
                    "shape" => Node::Shape(c.create_wave_shaper()),
                    "split" => Node::Split(c.create_channel_splitter((v as usize).clamp(1, 32))),
                    "join" => Node::Join(c.create_channel_merger((v as usize).clamp(1, 32))),
                    _ => return Err("Bilinmeyen ses düğümü".into()),
                };
                self.last += 1;
                self.nodes.insert(self.last, (i, x));
                Ok(self.last.into())
            }
            "free" => { self.nodes.remove(&i); Ok(V::Undef) }
            "wire" => {
                let (Some((c, x)), Some((d, y))) = (self.nodes.get(&i), self.nodes.get(&(n(a, 2) as u32))) else { return Ok(V::Undef) };
                if c != d { return Err("Düğümler ayrı ses bağlamlarında".into()) }
                let (k, out, into) = (text(a, 3), n(a, 4) as usize, n(a, 5) as usize);
                let to: &dyn AudioNode = if k.is_empty() { y.node() } else { y.param(&k).ok_or("Bilinmeyen değer")? };
                if out >= x.node().number_of_outputs() || into >= to.number_of_inputs() { return Err("Bağlantı sırası sınır dışında".into()) }
                x.node().connect_from_output_to_input(to, out, into);
                Ok(V::Undef)
            }
            "cut" => {
                let Some((_, x)) = self.nodes.get(&i) else { return Ok(V::Undef) };
                let x = x.node();
                match a.num(2).map(|v| v as u32) {
                    Some(t) => if let Some((_, y)) = self.nodes.get(&t) { let k = text(a, 3); let y: &dyn AudioNode = match y.param(&k) { Some(p) => p, None => y.node() }; let _ = catch_unwind(AssertUnwindSafe(|| x.disconnect_dest(y))); },
                    None => x.disconnect(),
                }
                Ok(V::Undef)
            }
            "param" => {
                let k = text(a, 2);
                let Some(p) = self.nodes.get(&i).and_then(|x| x.1.param(&k)) else { return Ok(V::Num(0.0)) };
                let (v, t, x) = (n(a, 4) as f32, n(a, 5).max(0.0), n(a, 6));
                match &*text(a, 3) {
                    "get" => return Ok(p.value().into()),
                    "set" => p.set_value(v),
                    "at" => p.set_value_at_time(v, t),
                    "line" => p.linear_ramp_to_value_at_time(v, t),
                    "exp" => if v == 0.0 { return Err("Üstel geçişin hedefi 0 olamaz".into()) } else { p.exponential_ramp_to_value_at_time(v, t) },
                    "near" => p.set_target_at_time(v, t, x.max(0.0)),
                    "drop" => p.cancel_scheduled_values(t),
                    "hold" => p.cancel_and_hold_at_time(t),
                    "curve" => { let l = floats(&a.bytes(4).unwrap_or_default()); if l.len() < 2 || x <= 0.0 { return Err("Eğri en az iki nokta ister".into()) } p.set_value_curve_at_time(&l, t, x) }
                    "range" => return Ok(V::List(vec![p.default_value().into(), p.min_value().into(), p.max_value().into()])),
                    _ => return Ok(V::Undef),
                };
                Ok(V::Undef)
            }
            "start" | "stop" => {
                let Some((_, x)) = self.nodes.get_mut(&i) else { return Ok(V::Undef) };
                let (t, at, long) = (n(a, 2).max(0.0), n(a, 3).max(0.0), a.num(4).filter(|v| v.is_finite()).map_or(f64::MAX, |v| v.max(0.0)));
                let go = op == "start";
                match x {
                    Node::Clip(s) => if go { s.set_onended(move |_| ended(i)); s.start_at_with_offset_and_duration(t, at, long) } else { s.stop_at(t) },
                    Node::Osc(s) => if go { s.set_onended(move |_| ended(i)); s.start_at(t) } else { s.stop_at(t) },
                    Node::Const(s) => if go { s.set_onended(move |_| ended(i)); s.start_at(t) } else { s.stop_at(t) },
                    _ => {}
                }
                Ok(V::Undef)
            }
            "set" => {
                let (k, v) = (text(a, 2), n(a, 3));
                let clip = self.clips.get(&(v as u32)).cloned();
                let Some((c, x)) = self.nodes.get_mut(&i) else { return Ok(V::Undef) };
                match (x, &*k) {
                    (Node::Clip(s), "buffer") => { if s.buffer().is_some() { s.clear_buffer() } if let Some(b) = clip { s.set_buffer(b) } }
                    (Node::Clip(s), "loop") => s.set_loop(v != 0.0),
                    (Node::Clip(s), "loopStart") => s.set_loop_start(v),
                    (Node::Clip(s), "loopEnd") => s.set_loop_end(v),
                    (Node::Room(s), "buffer") => { if s.buffer().is_some() { s.clear_buffer() } if let Some(b) = clip { s.set_buffer(b) } }
                    (Node::Room(s), "normalize") => s.set_normalize(v != 0.0),
                    (Node::Osc(s), "type") => s.set_type(match &*text(a, 3) { "square" => OscillatorType::Square, "sawtooth" => OscillatorType::Sawtooth, "triangle" => OscillatorType::Triangle, _ => OscillatorType::Sine }),
                    (Node::Osc(s), "wave") => {
                        let (re, im) = (floats(&a.bytes(3).unwrap_or_default()), floats(&a.bytes(4).unwrap_or_default()));
                        if re.len() < 2 || re.len() != im.len() { return Err("Dalga katsayıları geçersiz".into()) }
                        if let Some(d) = self.desks.get(c) { s.set_periodic_wave(d.c.create_periodic_wave(PeriodicWaveOptions { real: Some(re), imag: Some(im), disable_normalization: a.yes(5) })) }
                    }
                    (Node::Filter(s), "type") => s.set_type(match &*text(a, 3) { "highpass" => BiquadFilterType::Highpass, "bandpass" => BiquadFilterType::Bandpass, "notch" => BiquadFilterType::Notch, "allpass" => BiquadFilterType::Allpass, "peaking" => BiquadFilterType::Peaking, "lowshelf" => BiquadFilterType::Lowshelf, "highshelf" => BiquadFilterType::Highshelf, _ => BiquadFilterType::Lowpass }),
                    (Node::Shape(s), "curve") => { let l = floats(&a.bytes(3).unwrap_or_default()); if l.len() > 1 && s.curve().is_none() { s.set_curve(l) } }
                    (Node::Look(s), "fftSize") => { let v = v as usize; if v.is_power_of_two() && (32..=32768).contains(&v) { s.set_fft_size(v) } }
                    (Node::Look(s), "smoothing") => s.set_smoothing_time_constant(v.clamp(0.0, 1.0)),
                    _ => {}
                }
                Ok(V::Undef)
            }
            "look" => {
                let k = text(a, 2);
                let Some((_, Node::Look(s))) = self.nodes.get_mut(&i) else { return Ok(V::Bytes(vec![])) };
                let (size, bins) = (s.fft_size(), s.frequency_bin_count());
                Ok(V::Bytes(match &*k {
                    "bt" => { let mut b = vec![0; size]; s.get_byte_time_domain_data(&mut b); b }
                    "bf" => { let mut b = vec![0; bins]; s.get_byte_frequency_data(&mut b); b }
                    _ => { let mut b = vec![0.0; if k == "ft" { size } else { bins }]; if k == "ft" { s.get_float_time_domain_data(&mut b) } else { s.get_float_frequency_data(&mut b) } b.iter().flat_map(|v| v.to_le_bytes()).collect() }
                }))
            }
            "clip" => {
                // clip, hız, kanal 1, kanal 2…
                let mut l = vec![];
                while l.len() < 32 { let Some(b) = a.bytes(2 + l.len()) else { break }; l.push(floats(&b)) }
                let (rate, len) = (n(a, 1) as f32, l.iter().map(Vec::len).max().unwrap_or(0));
                if len == 0 || !(3000.0..=384_000.0).contains(&rate) { return Err("Ses parçası geçersiz".into()) }
                l.iter_mut().for_each(|c| c.resize(len, 0.0));
                Ok(self.keep(AudioBuffer::from(l, rate)).swap_remove(0))
            }
            "data" => Ok(self.clips.get(&i).filter(|b| (n(a, 2) as usize) < b.number_of_channels()).map_or(V::Null, |b| V::Bytes(b.get_channel_data(n(a, 2) as usize).iter().flat_map(|v| v.to_le_bytes()).collect()))),
            "drop" => { self.clips.remove(&i); Ok(V::Undef) }
            _ => Ok(V::Undef),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Betik yerine değer listesi
    struct Say(Vec<V>);
    impl Args for Say {
        fn num(&self, i: usize) -> Option<f64> { if let Some(V::Num(n)) = self.0.get(i) { Some(*n) } else { None } }
        fn yes(&self, i: usize) -> bool { self.0.get(i) == Some(&V::Bool(true)) }
        fn none(&self, i: usize) -> bool { matches!(self.0.get(i), None | Some(V::Null | V::Undef)) }
        fn text(&mut self, i: usize) -> Result<String, ates::Halt> { Ok(if let Some(V::Str(s)) = self.0.get(i) { s.clone() } else { String::new() }) }
        fn bytes(&mut self, i: usize) -> Option<Vec<u8>> { if let Some(V::Bytes(b)) = self.0.get(i) { Some(b.clone()) } else { None } }
        fn run(&mut self, _: &str, _: &str) -> Result<(), ates::Halt> { Ok(()) }
    }
    #[test]
    fn plays_and_ends() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut s = Sound::default();
        let mut go = |l: Vec<V>| { let V::Str(op) = l[0].clone() else { panic!() }; let tx = tx.clone(); s.call(&op, &mut Say(l), move |i| { let _ = tx.send(i); }) };
        let V::List(o) = go(vec!["open".into()]).unwrap() else { panic!() };
        let (desk, out) = (o[0].clone(), o[2].clone());
        // 0,05 saniyelik ses parçası, kazançtan geçip çıkışa gider
        let pcm: Vec<u8> = (0..2400).flat_map(|i| (i as f32 * 0.05).sin().to_le_bytes()).collect();
        let clip = go(vec!["clip".into(), 48000.0.into(), V::Bytes(pcm.clone())]).unwrap();
        assert_eq!(go(vec!["data".into(), clip.clone(), 0.into()]).unwrap(), V::Bytes(pcm));
        let (src, gain) = (go(vec!["make".into(), desk.clone(), "clip".into()]).unwrap(), go(vec!["make".into(), desk.clone(), "gain".into()]).unwrap());
        for l in [vec!["set".into(), src.clone(), "buffer".into(), clip], vec!["wire".into(), src.clone(), gain.clone()], vec!["wire".into(), gain.clone(), out], vec!["param".into(), gain.clone(), "gain".into(), "set".into(), 0.5.into()], vec!["start".into(), src.clone(), 0.into()]] { go(l).unwrap(); }
        assert_eq!(go(vec!["run".into(), desk.clone()]).unwrap(), V::Bool(true));
        let V::Num(id) = src else { panic!() };
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), id as u32);
        assert_eq!(go(vec!["param".into(), gain, "gain".into(), "get".into()]).unwrap(), V::Num(0.5));
        // İkinci kez başlatmak hata verir, programı düşürmez
        assert!(go(vec!["start".into(), src, 0.into()]).is_err());
        let V::Num(t) = go(vec!["time".into(), desk.clone()]).unwrap() else { panic!() };
        assert!(t > 0.04);
        go(vec!["close".into(), desk]).unwrap();
    }
    #[test]
    fn opens_files() {
        // 16 bit, tek kanal WAV
        let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data".to_vec();
        w.extend(8820u32.to_le_bytes());
        w.extend((0..4410i16).flat_map(|i| ((i % 100) * 300).to_le_bytes()));
        let n = w.len() as u32 - 8;
        w[4..8].copy_from_slice(&n.to_le_bytes());
        let b = open(w, 48000.0).unwrap();
        assert_eq!((b.number_of_channels(), b.sample_rate()), (1, 48000.0));
        assert!((b.duration() - 0.1).abs() < 0.002, "{}", b.duration());
        assert!(open(b"ses degil".to_vec(), 48000.0).is_none());
    }
}
