// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! macOS: Seatbelt. Chromium ve Firefox'un da sayfa süreçlerini kapattığı çekirdek süzgeci: her şey yasaktır,
//! yalnızca işlemci sayısı gibi sistem bilgileri okunabilir. Açık borular çalışmayı sürdürür.
use std::{ffi::{c_char, c_int, CStr}, path::PathBuf, ptr::null_mut};

pub use crate::unix::{map, open, pipes, quit, Kid};

#[link(name = "sandbox")]
unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
    fn sandbox_free_error(error: *mut c_char);
}

pub fn tidy() {
    // Pencerenin ekran, ses ve ağ bağlantıları buraya da geçmiş olabilir
    unsafe { for i in 3..libc::getdtablesize().clamp(256, 10240) { libc::close(i); } }
    crate::unix::no_dumps();
}

pub fn lock() -> Result<(), String> {
    const RULES: &CStr = c"(version 1)(deny default)(allow sysctl-read)(allow signal (target self))";
    let mut e = null_mut();
    unsafe {
        if sandbox_init(RULES.as_ptr(), 0, &mut e) == 0 { return Ok(()) }
        if e.is_null() { return Err("sandbox_init".into()) }
        let t = CStr::from_ptr(e).to_string_lossy().into_owned();
        sandbox_free_error(e);
        Err(t)
    }
}

#[allow(deprecated)] // mach_task_self
pub fn leaks(own: &[PathBuf]) -> Vec<&'static str> {
    let mut l = crate::unix::leaks(own);
    unsafe {
        let mut p = 0;
        if libc::task_for_pid(libc::mach_task_self(), libc::getppid(), &mut p) == 0 { l.push("izleme") }
        // Ayrılması değil bağlanabilmesi önemlidir: başka süreçle ancak öyle konuşulur
        let m = libc::shmget(libc::IPC_PRIVATE, 4096, libc::IPC_CREAT | 0o600);
        if m >= 0 {
            let at = libc::shmat(m, null_mut(), 0);
            if at as isize != -1 { l.push("ortak bellek"); libc::shmdt(at); }
            libc::shmctl(m, libc::IPC_RMID, null_mut());
        }
    }
    l
}
