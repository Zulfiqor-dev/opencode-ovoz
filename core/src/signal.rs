//! Ctrl-C and termination as a flag, so that the microphone and the endpoint file are always cleaned up.

use std::sync::atomic::{AtomicU32, Ordering};

static STOPS: AtomicU32 = AtomicU32::new(0);

pub fn stopped() -> bool {
    times() > 0
}

/// How many times it was asked to stop.
pub fn times() -> u32 {
    STOPS.load(Ordering::Relaxed)
}

/// Also stops when stdin closes: whoever started the server has gone. Works the same on every system.
pub fn watch_stdin() {
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        STOPS.fetch_add(1, Ordering::Relaxed);
    });
}

#[cfg(unix)]
pub fn watch() {
    extern "C" fn on(_: i32) {
        STOPS.fetch_add(1, Ordering::Relaxed);
    }
    unsafe extern "C" {
        fn signal(n: i32, f: extern "C" fn(i32)) -> usize;
    }
    // SAFETY: the handler only adds to an atomic. SIGHUP, SIGINT, SIGTERM.
    unsafe {
        for n in [1, 2, 15] {
            signal(n, on);
        }
    }
}

/// Whether Windows ends the process when the handler of this event returns: closing the window, logging off, shutting
/// down. Not Ctrl+C and Ctrl+Break: Windows holds back the second press until the handler of the first returns.
#[cfg(windows)]
fn ends_the_process(event: u32) -> bool {
    !matches!(event, 0 | 1)
}

#[cfg(windows)]
pub fn watch() {
    extern "system" fn on(event: u32) -> i32 {
        STOPS.fetch_add(1, Ordering::Relaxed);
        if ends_the_process(event) {
            // leave time to clean up
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        1
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(f: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }
    // SAFETY: the handler only adds to an atomic and may sleep, on its own thread.
    unsafe {
        SetConsoleCtrlHandler(on, 1);
    }
}

#[cfg(not(any(unix, windows)))]
pub fn watch() {}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn only_closing_waits() {
        assert_eq!([0, 1, 2, 5, 6].map(super::ends_the_process), [false, false, true, true, true]);
    }
}
