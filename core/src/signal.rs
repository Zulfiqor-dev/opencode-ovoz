//! Ctrl-C and termination as a flag, so that the microphone and the endpoint file are always cleaned up.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

pub fn stopped() -> bool {
    STOP.load(Ordering::Relaxed)
}

#[cfg(unix)]
pub fn watch() {
    extern "C" fn on(_: i32) {
        STOP.store(true, Ordering::Relaxed);
    }
    unsafe extern "C" {
        fn signal(n: i32, f: extern "C" fn(i32)) -> usize;
    }
    // SAFETY: the handler only stores to an atomic. SIGHUP, SIGINT, SIGTERM.
    unsafe {
        for n in [1, 2, 15] {
            signal(n, on);
        }
    }
}

#[cfg(windows)]
pub fn watch() {
    extern "system" fn on(_: u32) -> i32 {
        STOP.store(true, Ordering::Relaxed);
        // closing the window ends the process when this returns: leave time to clean up
        std::thread::sleep(std::time::Duration::from_secs(2));
        1
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(f: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }
    // SAFETY: the handler only stores to an atomic and sleeps on its own thread.
    unsafe {
        SetConsoleCtrlHandler(on, 1);
    }
}

#[cfg(not(any(unix, windows)))]
pub fn watch() {}
