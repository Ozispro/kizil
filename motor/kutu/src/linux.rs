// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Linux: seccomp süzgeci. Süreç yalnızca belleğini, iş parçacıklarını, saati ve açık borularını kullanabilir.
//! Listede olmayan her sistem çağrısı "bu çekirdekte yok" (ENOSYS) yanıtını alır.
use seccompiler::{apply_filter_all_threads, BpfProgram, SeccompAction, SeccompCmpArgLen::{Dword, Qword}, SeccompCmpOp::{Eq, MaskedEq}, SeccompCondition, SeccompFilter, SeccompRule};
use std::{collections::BTreeMap, fs::File, os::fd::FromRawFd};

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

pub fn tidy() {
    unsafe {
        // Görev yöneticisindeki adı
        libc::prctl(libc::PR_SET_NAME, c"kizil-kutu".as_ptr());
        // Pencerenin ekran, ses ve ağ bağlantıları buraya da geçmiş olabilir
        if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) != 0 { for i in 3..4096 { libc::close(i); } }
        // Çöken sayfanın belleği diske yazılmaz
        let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        libc::setrlimit(libc::RLIMIT_CORE, &none);
    }
    // Bellek biterse çekirdek önce sayfayı kapatsın, pencereyi değil
    let _ = std::fs::write("/proc/self/oom_score_adj", "300");
}

/// Koşulsuz izin verilenler
const FREE: &[i64] = &[
    libc::SYS_read, libc::SYS_write, libc::SYS_readv, libc::SYS_writev, libc::SYS_close,
    libc::SYS_mmap, libc::SYS_munmap, libc::SYS_mprotect, libc::SYS_mremap, libc::SYS_madvise, libc::SYS_brk,
    libc::SYS_pkey_alloc, libc::SYS_pkey_free, libc::SYS_pkey_mprotect, libc::SYS_membarrier,
    libc::SYS_clock_gettime, libc::SYS_clock_getres, libc::SYS_gettimeofday, libc::SYS_nanosleep, libc::SYS_clock_nanosleep,
    libc::SYS_sched_yield, libc::SYS_sched_getaffinity, libc::SYS_sched_getparam, libc::SYS_sched_getscheduler,
    libc::SYS_epoll_ctl, libc::SYS_epoll_pwait, libc::SYS_epoll_pwait2, libc::SYS_ppoll,
    libc::SYS_getpid, libc::SYS_getppid, libc::SYS_gettid, libc::SYS_getuid, libc::SYS_geteuid, libc::SYS_getgid, libc::SYS_getegid,
    libc::SYS_getrandom, libc::SYS_uname, libc::SYS_sysinfo, libc::SYS_getrusage,
    libc::SYS_rt_sigaction, libc::SYS_rt_sigprocmask, libc::SYS_rt_sigreturn, libc::SYS_sigaltstack, libc::SYS_restart_syscall,
    libc::SYS_set_robust_list, libc::SYS_rseq, libc::SYS_exit, libc::SYS_exit_group,
];
/// Eski adlarıyla aynı işler
#[cfg(target_arch = "x86_64")]
const OLD: &[i64] = &[libc::SYS_epoll_wait, libc::SYS_poll, libc::SYS_time];
#[cfg(not(target_arch = "x86_64"))]
const OLD: &[i64] = &[];

fn filter() -> Result<BpfProgram, String> {
    let say = |e: seccompiler::BackendError| e.to_string();
    let one = |l: &[(u8, u64, u64)]| -> Result<SeccompRule, String> {
        // (kaçıncı değişken, bakılacak bitler, olması gereken)
        SeccompRule::new(l.iter().map(|&(i, mask, v)| if mask == u64::MAX { SeccompCondition::new(i, Qword, Eq, v) } else if mask > u32::MAX as u64 { SeccompCondition::new(i, Qword, MaskedEq(mask), v) } else { SeccompCondition::new(i, Dword, MaskedEq(mask), v) }).collect::<Result<_, _>>().map_err(say)?).map_err(say)
    };
    let mut r: BTreeMap<i64, Vec<SeccompRule>> = FREE.iter().chain(OLD).map(|n| (*n, vec![])).collect();
    // Yeni iş parçacığı olur, yeni süreç ya da ad alanı olmaz. clone3 bayraklarını bellekte tuttuğundan denetlenemez;
    // ENOSYS alan glibc eski çağrıya döner
    let thread = (libc::CLONE_VM | libc::CLONE_THREAD | libc::CLONE_SIGHAND) as u32 as u64;
    let space = (libc::CLONE_NEWNS | libc::CLONE_NEWCGROUP | libc::CLONE_NEWUTS | libc::CLONE_NEWIPC | libc::CLONE_NEWUSER | libc::CLONE_NEWPID | libc::CLONE_NEWNET | libc::CLONE_PTRACE | libc::CLONE_VFORK) as u32 as u64;
    r.insert(libc::SYS_clone, vec![one(&[(0, thread | space, thread)])?]);
    // Öncelik devreden (PI) işlemler dışındaki futex işleri
    let futex = [libc::FUTEX_WAIT, libc::FUTEX_WAKE, libc::FUTEX_REQUEUE, libc::FUTEX_CMP_REQUEUE, libc::FUTEX_WAKE_OP, libc::FUTEX_WAIT_BITSET, libc::FUTEX_WAKE_BITSET];
    r.insert(libc::SYS_futex, futex.iter().map(|o| one(&[(1, libc::FUTEX_CMD_MASK as u32 as u64, *o as u64)])).collect::<Result<_, _>>()?);
    // İş parçacığına ve belleğe ad vermek
    r.insert(libc::SYS_prctl, vec![one(&[(0, u32::MAX as u64, libc::PR_SET_NAME as u64)])?, one(&[(0, u32::MAX as u64, 0x5356_4d41)])?]);
    // Yalnızca kendini durdurabilir (abort)
    r.insert(libc::SYS_tgkill, vec![one(&[(0, u32::MAX as u64, std::process::id() as u64)])?]);
    // Kendi sınırlarını okur, değiştiremez
    r.insert(libc::SYS_prlimit64, vec![one(&[(0, u32::MAX as u64, 0), (2, u64::MAX, 0)])?]);
    let arch = std::env::consts::ARCH.try_into().map_err(say)?;
    SeccompFilter::new(r, SeccompAction::Errno(libc::ENOSYS as u32), SeccompAction::Allow, arch).map_err(say)?.try_into().map_err(say)
}

pub fn lock() -> Result<(), String> {
    // Açılmış bütün iş parçacıkları aynı anda kapanır
    apply_filter_all_threads(&filter()?).map_err(|e| e.to_string())
}

pub fn leaks() -> Vec<&'static str> {
    use std::{fs, net, os::unix::net::UnixDatagram, process::Command};
    let mut l = vec![];
    let mut on = |name, out: bool| if out { l.push(name) };
    on("dosya okuma", fs::read("/etc/passwd").is_ok() || fs::read("/proc/self/environ").is_ok());
    on("klasör okuma", fs::read_dir("/").is_ok());
    on("dosya yazma", fs::write(std::env::temp_dir().join("kizil-kutu"), b"x").is_ok());
    on("dosya bilgisi", fs::metadata("/").is_ok() || fs::canonicalize("/etc/passwd").is_ok());
    on("ağ", net::UdpSocket::bind((net::Ipv4Addr::LOCALHOST, 0)).is_ok() || net::TcpListener::bind((net::Ipv4Addr::LOCALHOST, 0)).is_ok());
    on("yerel bağlantı", UnixDatagram::unbound().is_ok());
    on("program açma", Command::new("/bin/true").spawn().is_ok());
    unsafe {
        on("öteki süreçler", libc::kill(libc::getppid(), 0) == 0);
        on("bellek okuma", { let mut b = [0u8; 8]; let v = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: 8 }; libc::process_vm_readv(libc::getppid(), &v, 1, &v, 1, 0) >= 0 });
        on("izleme", libc::ptrace(libc::PTRACE_SEIZE, libc::getppid(), 0, 0) == 0);
        on("uçbirim", libc::ioctl(2, libc::TIOCGWINSZ, &mut std::mem::zeroed::<libc::winsize>()) == 0);
        on("ortak bellek", libc::shmget(libc::IPC_PRIVATE, 4096, libc::IPC_CREAT | 0o600) >= 0 || libc::memfd_create(c"x".as_ptr(), 0) >= 0);
        on("ad alanı", libc::unshare(libc::CLONE_NEWUSER) == 0);
    }
    l
}
