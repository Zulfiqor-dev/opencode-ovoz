//! The default microphone through winmm's waveIn. Windows converts to 16 kHz mono itself (WAVE_MAPPER).
//! Off Windows `sys` is a stand-in, so the logic is tested everywhere.

use crate::tr;
use std::sync::mpsc::Sender;
use std::time::Duration;

#[repr(C)]
struct Format {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_second: u32,
    block: u16,
    bits: u16,
    extra: u16,
}

#[repr(C)]
struct Header {
    data: *mut u8,
    size: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut Header,
    reserved: usize,
}

type Handle = *mut std::ffi::c_void;

#[cfg(windows)]
#[allow(clippy::upper_case_acronyms)]
mod sys {
    use super::{Format, Handle, Header};
    #[link(name = "winmm")]
    unsafe extern "system" {
        pub fn waveInOpen(h: *mut Handle, device: u32, f: *const Format, callback: usize, instance: usize, flags: u32) -> u32;
        pub fn waveInPrepareHeader(h: Handle, b: *mut Header, size: u32) -> u32;
        pub fn waveInUnprepareHeader(h: Handle, b: *mut Header, size: u32) -> u32;
        pub fn waveInAddBuffer(h: Handle, b: *mut Header, size: u32) -> u32;
        pub fn waveInStart(h: Handle) -> u32;
        pub fn waveInReset(h: Handle) -> u32;
        pub fn waveInClose(h: Handle) -> u32;
    }
}

#[cfg(not(windows))]
#[allow(non_snake_case)]
mod sys {
    use super::{Format, Handle, Header};
    use std::cell::RefCell;

    thread_local! {
        /// (buffers given, prepared count, next sample)
        pub static FAKE: RefCell<(Vec<*mut Header>, i32, i16)> = const { RefCell::new((Vec::new(), 0, 0)) };
    }

    fn fill(all: bool) {
        FAKE.with_borrow_mut(|f| {
            let n = if all { f.0.len() } else { f.0.len().min(1) };
            for b in f.0.drain(..n) {
                let b = unsafe { &mut *b };
                let k = if all { 4 } else { b.size as usize };
                for s in unsafe { std::slice::from_raw_parts_mut(b.data, k) }.chunks_exact_mut(2) {
                    s.copy_from_slice(&f.2.to_le_bytes());
                    f.2 = f.2.wrapping_add(1);
                }
                b.recorded = k as u32;
                b.flags |= super::DONE;
            }
        })
    }

    pub unsafe fn waveInOpen(h: *mut Handle, _: u32, f: *const Format, _: usize, _: usize, _: u32) -> u32 {
        assert_eq!(unsafe { ((*f).tag, (*f).rate, (*f).bytes_per_second, (*f).block) }, (1, 16000, 32000, 2));
        unsafe { *h = std::ptr::dangling_mut::<u8>().cast() };
        0
    }
    pub unsafe fn waveInPrepareHeader(_: Handle, _: *mut Header, n: u32) -> u32 {
        assert_eq!(n as usize, size_of::<Header>());
        FAKE.with_borrow_mut(|f| f.1 += 1);
        0
    }
    pub unsafe fn waveInUnprepareHeader(_: Handle, b: *mut Header, _: u32) -> u32 {
        assert!(unsafe { (*b).flags } & super::DONE != 0, "a buffer still in the queue");
        FAKE.with_borrow_mut(|f| f.1 -= 1);
        0
    }
    pub unsafe fn waveInAddBuffer(_: Handle, b: *mut Header, _: u32) -> u32 {
        unsafe { (*b).flags &= !super::DONE };
        FAKE.with_borrow_mut(|f| f.0.push(b));
        0
    }
    pub unsafe fn waveInStart(_: Handle) -> u32 {
        0
    }
    pub unsafe fn waveInReset(_: Handle) -> u32 {
        fill(true);
        0
    }
    pub unsafe fn waveInClose(_: Handle) -> u32 {
        FAKE.with_borrow(|f| assert_eq!((f.0.len(), f.1), (0, 0)));
        0
    }
    pub fn tick() {
        fill(false);
    }
}

const DONE: u32 = 1;
const MAPPER: u32 = u32::MAX;
const BUFFERS: usize = 8;
/// 50 ms of 16 kHz PCM16.
const SIZE: usize = 1600;

fn check(code: u32) -> Result<(), String> {
    match code {
        0 => Ok(()),
        2 | 6 => Err(tr!("mikrofon topilmadi", "no microphone found")),
        4 => Err(tr!("mikrofon band", "the microphone is in use")),
        1 => Err(tr!(
            "Windows mikrofonga ruxsat bermadi: Sozlamalar > Maxfiylik > Mikrofon",
            "Windows blocks the microphone: Settings > Privacy > Microphone"
        )),
        n => Err(tr!("mikrofon xatosi {n}", "microphone error {n}")),
    }
}

/// The open device. The buffers live here, so they outlive the driver's use of them.
struct Device {
    h: Handle,
    // boxed: the driver keeps their addresses
    headers: Vec<Box<Header>>,
    _data: Vec<Box<[u8; SIZE]>>,
}

const HEADER: u32 = size_of::<Header>() as u32;

impl Device {
    fn open() -> Result<Device, String> {
        let f = Format { tag: 1, channels: 1, rate: 16000, bytes_per_second: 32000, block: 2, bits: 16, extra: 0 };
        let mut h: Handle = std::ptr::null_mut();
        // SAFETY: `h` and `f` live through the call; no callback is given.
        check(unsafe { sys::waveInOpen(&mut h, MAPPER, &f, 0, 0, 0) })?;
        let mut d = Device { h, headers: Vec::new(), _data: Vec::new() };
        for _ in 0..BUFFERS {
            let mut data = Box::new([0u8; SIZE]);
            let mut b = Box::new(Header { data: data.as_mut_ptr(), size: SIZE as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0 });
            // SAFETY: the header and its data are boxed and kept in `d` until after waveInReset (see Drop).
            check(unsafe { sys::waveInPrepareHeader(h, &mut *b, HEADER) })?;
            d._data.push(data);
            d.headers.push(b);
            let b = d.headers.last_mut().map_or(std::ptr::null_mut(), |b| &mut **b as *mut Header);
            check(unsafe { sys::waveInAddBuffer(h, b, HEADER) })?;
        }
        check(unsafe { sys::waveInStart(h) })?;
        Ok(d)
    }

    /// The sound of buffer `k` if the driver has filled it.
    fn take(&mut self, k: usize) -> Option<Vec<f32>> {
        let b: *mut Header = &mut *self.headers[k];
        // SAFETY: the driver writes the flags from its thread, hence the volatile read; a done buffer is ours.
        unsafe {
            if std::ptr::read_volatile(&raw const (*b).flags) & DONE == 0 {
                return None;
            }
            std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
            let n = ((*b).recorded as usize).min(SIZE);
            Some(crate::mic::from_pcm16(std::slice::from_raw_parts((*b).data, n)))
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: waveInReset hands every buffer back before they are unprepared and freed.
        unsafe {
            sys::waveInReset(self.h);
            for b in &mut self.headers {
                b.flags |= if cfg!(windows) { 0 } else { DONE };
                sys::waveInUnprepareHeader(self.h, &mut **b, HEADER);
            }
            sys::waveInClose(self.h);
        }
    }
}

pub fn record(tx: &Sender<Vec<f32>>, ready: &Sender<()>, over: &dyn Fn() -> bool) -> Result<(), String> {
    let mut d = Device::open()?;
    let _ = ready.send(());
    let mut k = 0;
    while !over() {
        #[cfg(not(windows))]
        sys::tick();
        while let Some(a) = d.take(k) {
            if tx.send(a).is_err() {
                return Ok(());
            }
            // SAFETY: as in `open`.
            check(unsafe { sys::waveInAddBuffer(d.h, &mut *d.headers[k], HEADER) })?;
            k = (k + 1) % BUFFERS;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // the buffers in the queue come back with what they have; oldest first
    check(unsafe { sys::waveInReset(d.h) })?;
    for i in 0..BUFFERS {
        if let Some(a) = d.take((k + i) % BUFFERS).filter(|a| !a.is_empty()) {
            let _ = tx.send(a);
        }
    }
    Ok(())
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn records_everything_once_and_in_order() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (ready, _r) = std::sync::mpsc::channel();
        let n = std::cell::Cell::new(0);
        record(&tx, &ready, &|| {
            n.set(n.get() + 1);
            n.get() > 20
        })
        .unwrap();
        drop(tx);
        let all: Vec<i32> = rx.iter().flatten().map(|x| (x * 32768.0) as i32).collect();
        assert_eq!(all.len(), 20 * 800 + BUFFERS * 2);
        assert!(all.iter().enumerate().all(|(i, x)| *x == i as i32), "samples lost or out of order");
    }

    #[test]
    fn layout_matches_windows() {
        assert_eq!((size_of::<Header>(), std::mem::offset_of!(Header, flags), std::mem::offset_of!(Format, extra)), (48, 24, 16));
    }
}
