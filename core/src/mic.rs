//! Records the microphone as 16 kHz mono.
//!
//! - Windows: winmm (`wavein.rs`).
//! - Linux, macOS: a recorder program writing raw samples to its stdout.
//! - Termux, and proot systems inside it: Termux:API, which writes a file; the sound comes when it stops.

use crate::engine::{RATE, lock};
use crate::{paths, tr};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorder {
    #[cfg_attr(not(windows), allow(dead_code))]
    Windows,
    Termux,
    Program(&'static str, &'static [&'static str]),
}

const PROGRAMS: &[Recorder] = &[
    Recorder::Program("parecord", &["--raw", "--format=s16le", "--rate=16000", "--channels=1", "--latency-msec=50"]),
    Recorder::Program("pw-record", &["--raw", "--format=s16", "--rate=16000", "--channels=1", "-"]),
    Recorder::Program("arecord", &["-q", "-t", "raw", "-f", "S16_LE", "-r", "16000", "-c", "1"]),
    Recorder::Program("rec", &["-q", "-t", "raw", "-e", "signed", "-b", "16", "-r", "16000", "-c", "1", "-"]),
];

const TERMUX: &str = "termux-microphone-record";
const TERMUX_BIN: &str = "/data/data/com.termux/files/usr/bin";

fn termux(name: &str) -> Option<PathBuf> {
    paths::which(name).or_else(|| Some(Path::new(TERMUX_BIN).join(name)).filter(|p| p.is_file()))
}

impl Recorder {
    pub fn name(self) -> &'static str {
        match self {
            Recorder::Windows => "windows",
            Recorder::Termux => "termux",
            Recorder::Program(n, _) => n,
        }
    }

    /// Whether the sound comes while recording, so that words can be shown live.
    pub fn live(self) -> bool {
        self != Recorder::Termux
    }

    fn usable(self) -> bool {
        match self {
            Recorder::Windows => cfg!(windows),
            Recorder::Termux => termux(TERMUX).is_some(),
            Recorder::Program(n, _) => paths::which(n).is_some(),
        }
    }

    pub fn all() -> impl Iterator<Item = Recorder> {
        [Recorder::Windows, Recorder::Termux].into_iter().chain(PROGRAMS.iter().copied()).filter(|r| r.usable())
    }

    /// `want`: "auto" or a recorder's name.
    pub fn choose(want: &str) -> Result<Recorder, String> {
        Recorder::all().find(|r| want == "auto" || r.name() == want).ok_or_else(|| {
            if want != "auto" {
                return tr!("ovoz yozuvchi topilmadi: {want}", "recorder not found: {want}");
            }
            tr!(
                "ovoz yozuvchi topilmadi. Termux: 'pkg install termux-api' va Termux:API ilovasi; Ubuntu: 'apt install pulseaudio-utils'",
                "no sound recorder found. Termux: 'pkg install termux-api' and the Termux:API app; Ubuntu: 'apt install pulseaudio-utils'"
            )
        })
    }
}

/// An open microphone. Dropping it stops the recording.
pub struct Mic {
    stop: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
}

impl Mic {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Waits until the device is free again.
    pub fn close(&self) {
        self.stop();
        let since = Instant::now();
        while !self.closed.load(Ordering::Relaxed) && since.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Why the recording ended by itself.
    pub fn error(&self) -> Option<String> {
        lock(&self.error).clone()
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How long the first sound may take before the recorder counts as started anyway.
const START: Duration = Duration::from_millis(1500);

/// Starts recording; the channel closes after the last sound. A recorder that fails at once is an error here.
pub fn start(r: Recorder, max_seconds: u32) -> Result<(Mic, Receiver<Vec<f32>>), String> {
    let mic = Mic { stop: Arc::default(), closed: Arc::default(), error: Arc::default() };
    let (stop, closed, error) = (mic.stop.clone(), mic.closed.clone(), mic.error.clone());
    let (tx, rx) = mpsc::channel();
    let (ready_tx, ready) = mpsc::channel();
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(max_seconds as u64);
        let over = move || stop.load(Ordering::Relaxed) || Instant::now() >= end;
        let done = match r {
            Recorder::Windows => crate::wavein::record(&tx, &ready_tx, &over),
            Recorder::Termux => record_termux(&tx, &ready_tx, &over, max_seconds),
            Recorder::Program(n, args) => record_program(n, args, &tx, &ready_tx, &over),
        };
        if let Err(e) = done {
            *lock(&error) = Some(e);
        }
        closed.store(true, Ordering::Relaxed);
    });
    match ready.recv_timeout(if r.live() { START } else { Duration::from_secs(20) }) {
        Ok(()) => Ok((mic, rx)),
        Err(RecvTimeoutError::Timeout) if r.live() => Ok((mic, rx)),
        // the thread has ended with an error, or hangs in Termux:API
        Err(_) => {
            Err(mic.error().unwrap_or_else(|| {
                tr!(
                    "Termux:API javob bermadi. Termux:API ilovasi o'rnatilganini tekshiring",
                    "Termux:API didn't answer. Check that the Termux:API app is installed"
                )
            }))
        }
    }
}

pub fn from_pcm16(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect()
}

/// Kills the recorder however its thread ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn record_program(name: &str, args: &[&str], tx: &Sender<Vec<f32>>, ready: &Sender<()>, over: &dyn Fn() -> bool) -> Result<(), String> {
    let mut c = Command::new(paths::which(name).ok_or(name)?);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = Running(c.spawn().map_err(|e| format!("{name}: {e}"))?);
    let (mut out, mut err) = (child.0.stdout.take().ok_or(name)?, child.0.stderr.take().ok_or(name)?);
    // read on another thread: a silent recorder must not keep us from stopping
    let (raw_tx, raw) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 3200];
        while let Ok(n) = out.read(&mut buf) {
            if n == 0 || raw_tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let said = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = err.by_ref().take(4096).read_to_end(&mut b);
        let _ = std::io::copy(&mut err, &mut std::io::sink());
        String::from_utf8_lossy(&b).trim().to_owned()
    });
    let mut odd: Vec<u8> = Vec::new();
    let mut heard = false;
    while !over() {
        match raw.recv_timeout(Duration::from_millis(50)) {
            Ok(b) => {
                if !std::mem::replace(&mut heard, true) {
                    let _ = ready.send(());
                }
                odd.extend(b);
                let n = odd.len() / 2 * 2;
                if tx.send(from_pcm16(&odd[..n])).is_err() {
                    return Ok(());
                }
                odd.drain(..n);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                drop(child);
                let why = said.join().unwrap_or_default();
                let why = why.lines().next().unwrap_or_default();
                return Err(tr!("mikrofon yozuvi to'xtadi ({name}): {why}", "the recording stopped ({name}): {why}"));
            }
        }
    }
    drop(child);
    for b in raw.try_iter() {
        odd.extend(b);
    }
    let _ = tx.send(from_pcm16(&odd));
    Ok(())
}

/// Where Termux:API can write and we can read: Termux's own private home (the app shares its user), else the shared
/// storage, for proot systems that don't have it bound.
fn termux_folder() -> PathBuf {
    let home = Path::new("/data/data/com.termux/files/home");
    let probe = home.join(format!(".ovoz-{}", std::process::id()));
    if std::fs::write(&probe, b"").is_ok() {
        let _ = std::fs::remove_file(&probe);
        return home.to_owned();
    }
    PathBuf::from("/sdcard")
}

/// Stops Termux:API's recorder and removes the recording, however the thread ends.
struct TermuxTake {
    bin: PathBuf,
    file: PathBuf,
    on: bool,
}

impl TermuxTake {
    fn stop(&mut self) {
        if std::mem::replace(&mut self.on, false) {
            let _ = Command::new(&self.bin).arg("-q").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
}

impl Drop for TermuxTake {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_file(&self.file);
    }
}

fn record_termux(tx: &Sender<Vec<f32>>, ready: &Sender<()>, over: &dyn Fn() -> bool, max_seconds: u32) -> Result<(), String> {
    let bin = termux(TERMUX).ok_or(TERMUX)?;
    if paths::which("ffmpeg").is_none() {
        return Err(tr!("ffmpeg kerak (pkg install ffmpeg yoki apt install ffmpeg)", "ffmpeg is needed (pkg install ffmpeg, or apt install ffmpeg)"));
    }
    let file = termux_folder().join(format!(".ovoz-{}.m4a", &crate::server::token()[..12]));
    let limit = max_seconds.to_string();
    let mut take = TermuxTake { bin, file, on: true };
    let said = Command::new(&take.bin).arg("-f").arg(&take.file).args(["-e", "aac", "-r", "16000", "-c", "1", "-b", "64", "-l", &limit]).stdin(Stdio::null()).output();
    let said = said.map_err(|e| format!("{TERMUX}: {e}"))?;
    let said = [said.stdout, said.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    let low = said.to_lowercase();
    if low.contains("permission") || low.contains("record_audio") {
        take.on = false;
        return Err(tr!(
            "mikrofonga ruxsat yo'q: Android sozlamalari > Ilovalar > Termux:API > Ruxsatlar > Mikrofon",
            "no microphone permission: Android settings > Apps > Termux:API > Permissions > Microphone"
        ));
    }
    if low.contains("already in progress") {
        // someone else's recording: leave it running
        take.on = false;
        return Err(tr!("Termux:API allaqachon ovoz yozmoqda", "Termux:API is already recording"));
    }
    let since = Instant::now();
    while !take.file.exists() {
        if since.elapsed() > Duration::from_secs(3) {
            let said = said.trim();
            return Err(tr!("yozuv boshlanmadi: {said}", "the recording didn't start: {said}"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = ready.send(());
    while !over() {
        std::thread::sleep(Duration::from_millis(50));
    }
    take.stop();
    // the app finishes the file after the command returns
    let size = |f: &Path| std::fs::metadata(f).map_or(0, |m| m.len());
    let (mut last, mut same, since) = (size(&take.file), 0, Instant::now());
    while same < 3 && since.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(100));
        let now = size(&take.file);
        same = if now == last && now > 0 { same + 1 } else { 0 };
        last = now;
    }
    let _ = tx.send(decode_file(&take.file)?);
    Ok(())
}

/// Any sound file as 16 kHz mono: WAV by itself, the rest through ffmpeg.
pub fn decode_file(f: &Path) -> Result<Vec<f32>, String> {
    let mut head = [0u8; 12];
    let is_wav = std::fs::File::open(f).and_then(|mut h| h.read_exact(&mut head)).is_ok() && &head[..4] == b"RIFF" && &head[8..] == b"WAVE";
    if is_wav && let Ok(a) = crate::wav::read(&std::fs::read(f).map_err(|e| e.to_string())?) {
        return Ok(a);
    }
    if !f.is_file() {
        let f = f.display();
        return Err(tr!("fayl topilmadi: {f}", "file not found: {f}"));
    }
    let ffmpeg = paths::which("ffmpeg").ok_or_else(|| tr!("bu fayl uchun ffmpeg kerak", "this file needs ffmpeg"))?;
    let rate = RATE.to_string();
    let mut c = Command::new(ffmpeg);
    // "file:": a name can't be taken for an option or an address
    c.args(["-v", "error", "-nostdin", "-i"]).arg(format!("file:{}", f.display())).args(["-vn", "-ac", "1", "-ar", &rate, "-f", "s16le", "-"]);
    let out = c.stdin(Stdio::null()).output().map_err(|e| format!("ffmpeg: {e}"))?;
    if !out.status.success() {
        return Err(format!("ffmpeg: {}", String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("?")));
    }
    Ok(from_pcm16(&out.stdout))
}

/// Loudness, 0..1.
pub fn rms(a: &[f32]) -> f32 {
    (a.iter().map(|x| x * x).sum::<f32>() / a.len().max(1) as f32).sqrt()
}
