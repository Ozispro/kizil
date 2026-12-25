// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Linux ve macOS'ta ortak olanlar
use std::{ffi::OsString, fs::File, io, os::fd::{FromRawFd, OwnedFd}, path::PathBuf, process::{Child, Command, Stdio}, sync::Arc};

pub struct Kid(Child);
impl Kid {
    /// Kutu, kapanmadan önce dosyaları kendisi açar
    pub fn lend(&self, path: &str) -> String { path.into() }
    pub fn id(&self) -> u32 { self.0.id() }
    pub fn stop(&mut self) { let _ = self.0.kill(); }
    pub fn end(&mut self) { self.stop(); let _ = self.0.wait(); }
}
struct Map(memmap2::Mmap);
impl AsRef<[u8]> for Map { fn as_ref(&self) -> &[u8] { &self.0 } }
pub fn map(path: &str) -> Option<crate::Bytes> {
    let f = File::open(path).ok()?;
    // Dosya bu sırada kısaltılırsa okuyan sürecin sekmesi kapanır, pencere etkilenmez
    Some(Arc::new(Map(unsafe { memmap2::Mmap::map(&f) }.ok()?)))
}
pub fn open(args: &[&str], env: &[(&str, OsString)], loud: bool) -> io::Result<(Kid, File, File)> {
    // Program açıkken güncellenmiş olabilir: Linux'ta dosyanın adı değil, çalışan sürümün kendisi açılır
    let mut c = Command::new(if cfg!(target_os = "linux") { "/proc/self/exe".into() } else { std::env::current_exe()? });
    if let Some(a) = std::env::args_os().next() { std::os::unix::process::CommandExt::arg0(&mut c, a); }
    // Ortam değişkenlerinde şifre ve anahtar olabilir
    c.args(args).env_clear().envs(env.iter().map(|(k, v)| (*k, v))).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(if loud { Stdio::inherit() } else { Stdio::null() });
    let mut k = c.spawn()?;
    let (Some(w), Some(r)) = (k.stdin.take(), k.stdout.take()) else { return Err(io::ErrorKind::BrokenPipe.into()) };
    Ok((Kid(k), OwnedFd::from(w).into(), OwnedFd::from(r).into()))
}

pub fn pipes() -> Option<(File, File)> {
    unsafe {
        let (r, w) = (libc::fcntl(0, libc::F_DUPFD_CLOEXEC, 3), libc::fcntl(1, libc::F_DUPFD_CLOEXEC, 3));
        let none = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
        if r < 0 || w < 0 || none < 0 || libc::dup2(none, 0) < 0 || libc::dup2(none, 1) < 0 { return None }
        libc::close(none);
        Some((File::from_raw_fd(r), File::from_raw_fd(w)))
    }
}
pub fn quit(code: i32) -> ! { unsafe { libc::_exit(code) } }

/// Çöken sayfanın belleği diske yazılmaz
pub fn no_dumps() {
    let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none); }
}

pub fn leaks(own: &[PathBuf]) -> Vec<&'static str> {
    use std::{fs, net, os::unix::net::{UnixDatagram, UnixStream}};
    let mut l = vec![];
    let mut on = |name, out: bool| if out { l.push(name) };
    // Yazabildiyse izini siler
    let write = |d: &PathBuf| { let p = d.join(".kizil-kutu"); let done = fs::write(&p, b"x").is_ok(); let _ = fs::remove_file(p); done };
    on("dosya okuma", fs::read("/etc/passwd").is_ok() || std::env::args_os().next().is_some_and(|p| File::open(p).is_ok()));
    on("klasör okuma", fs::read_dir("/").is_ok() || own.iter().any(|d| fs::read_dir(d).is_ok()));
    on("dosya yazma", own.iter().chain([&std::env::temp_dir()]).any(write));
    on("dosya bilgisi", fs::metadata("/").is_ok() || fs::canonicalize("/etc/passwd").is_ok());
    on("ağ", net::UdpSocket::bind((net::Ipv4Addr::LOCALHOST, 0)).is_ok() || net::TcpListener::bind((net::Ipv4Addr::LOCALHOST, 0)).is_ok());
    on("yerel bağlantı", ["/dev/log", "/var/run/syslog"].iter().any(|p| UnixDatagram::unbound().is_ok_and(|s| s.connect(p).is_ok()) || UnixStream::connect(p).is_ok()));
    on("program açma", ["/usr/bin/true", "/bin/true"].iter().any(|p| Command::new(p).spawn().is_ok()));
    on("öteki süreçler", unsafe { libc::kill(libc::getppid(), 0) } == 0);
    l
}
