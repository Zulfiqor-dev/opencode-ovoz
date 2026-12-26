//! The local API: Hex's desktop capture API, which OpenCode Desktop's own microphone button uses, and a few calls
//! of ours under /ovoz. Listens on 127.0.0.1 only; every call needs the token from the endpoint file.

use crate::config::Config;
use crate::engine::{Engine, Heard, Job, Partial, lock};
use crate::json::Json;
use crate::mic::{self, Mic, Recorder};
use crate::{catalog, endpoint, models, signal, tr};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A dictation whose app stops sending heartbeats this long is thrown away: the microphone never stays on by itself.
const LEASE: Duration = Duration::from_secs(10);
const MAX_BODY: usize = 128 << 20;
const MAX_CONNECTIONS: usize = 64;

/// 256 bits. The hasher's keys come from the system's random source.
pub fn token() -> String {
    use std::hash::{BuildHasher, RandomState};
    (0..4u64).map(|i| format!("{:016x}", RandomState::new().hash_one((i, Instant::now(), std::process::id())))).collect()
}

struct Active {
    id: u64,
    owner: String,
    mic: Mic,
    partial: Arc<Mutex<Partial>>,
    stopping: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    reply: Option<Receiver<Result<Heard, String>>>,
    beat: Instant,
}

pub struct Server {
    token: String,
    engine: Engine,
    cfg: Mutex<Config>,
    active: Mutex<Option<Active>>,
    ids: AtomicUsize,
    connections: AtomicUsize,
}

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct Reply(u16, Json);

fn fail(status: u16, code: &str, message: String) -> Reply {
    Reply(status, Json::obj([("code", Json::str(code)), ("message", Json::Str(message))]))
}

impl Server {
    pub fn new(cfg: Config) -> Arc<Server> {
        Arc::new(Server {
            token: token(),
            engine: Engine::start(cfg.clone()),
            cfg: Mutex::new(cfg),
            active: Mutex::new(None),
            ids: AtomicUsize::new(1),
            connections: AtomicUsize::new(0),
        })
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Serves until a stop signal, or until `replaced` between two recordings.
    pub fn run(self: &Arc<Server>, on: &TcpListener, replaced: impl Fn() -> bool) -> std::io::Result<()> {
        on.set_nonblocking(true)?;
        let mut checked = Instant::now();
        while !signal::stopped() {
            match on.accept() {
                Ok((s, _)) => {
                    let me = self.clone();
                    if me.connections.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
                        me.connections.fetch_sub(1, Ordering::Relaxed);
                        continue;
                    }
                    std::thread::spawn(move || {
                        let _ = me.connection(s);
                        me.connections.fetch_sub(1, Ordering::Relaxed);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(15)),
            }
            if checked.elapsed() > Duration::from_millis(500) {
                checked = Instant::now();
                let mut a = lock(&self.active);
                if let Some(a) = a.take_if(|a| a.reply.is_some() && a.beat.elapsed() > LEASE) {
                    a.cancelled.store(true, Ordering::Relaxed);
                    a.mic.close();
                }
                if a.is_none() && replaced() {
                    break;
                }
            }
        }
        if let Some(a) = lock(&self.active).take() {
            a.cancelled.store(true, Ordering::Relaxed);
            a.mic.close();
        }
        Ok(())
    }

    fn connection(&self, s: TcpStream) -> std::io::Result<()> {
        s.set_nonblocking(false)?;
        s.set_nodelay(true)?;
        s.set_read_timeout(Some(Duration::from_secs(60)))?;
        s.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut out = s.try_clone()?;
        let mut from = BufReader::new(s);
        loop {
            let r = match read_request(&mut from, &self.token) {
                Ok(Some(r)) => r,
                Ok(None) => return Ok(()),
                Err(Reply(status, body)) => return send(&mut out, status, Some(&body), false),
            };
            let keep = !r.headers.get("connection").is_some_and(|c| c.eq_ignore_ascii_case("close"));
            let parts: Vec<&str> = r.path.split('?').next().unwrap_or("").trim_matches('/').split('/').collect();
            let owner = r.headers.get("x-hex-dictation-token").map_or("", String::as_str);
            let id = |s: &str| s.parse().unwrap_or(0);
            let done = match (r.method.as_str(), parts.as_slice()) {
                ("GET", ["capabilities"]) => self.capabilities(),
                ("POST", ["dictations"]) => self.start(),
                ("POST", ["dictations", n, "heartbeat"]) => self.heartbeat(id(n), owner),
                ("POST", ["dictations", n, "finish"]) => self.finish(id(n), owner),
                ("POST", ["dictations", n, "cancel"]) => self.cancel(id(n), owner),
                ("GET", ["dictations", n, "partials"]) => return self.partials(id(n), owner, &mut out),
                ("GET", ["models"]) => self.list(),
                ("POST", ["transcriptions"]) => self.transcribe(&r.body),
                ("GET", ["ovoz", "status"]) => self.status(),
                ("POST", ["ovoz", "language"]) => self.language(&r.body),
                ("POST", ["ovoz", "reload"]) => self.reload(),
                _ => fail(404, "not_found", "no such call".into()),
            };
            send(&mut out, done.0, (done.0 != 204).then_some(&done.1), keep)?;
            if !keep {
                return Ok(());
            }
        }
    }

    fn recorder(&self) -> Result<Recorder, String> {
        Recorder::choose(&lock(&self.cfg).recorder)
    }

    fn capabilities(&self) -> Reply {
        let live = self.recorder().is_ok_and(Recorder::live);
        Reply(200, Json::obj([("serviceCapture", Json::Bool(true)), ("dictationPartials", Json::Bool(live))]))
    }

    fn start(&self) -> Reply {
        let mut active = lock(&self.active);
        if active.is_some() {
            return fail(409, "dictation-busy", tr!("yozuv ketmoqda", "already recording"));
        }
        let cfg = lock(&self.cfg).clone();
        if let Some(p) = models::missing(&cfg.languages, cfg.auto).first() {
            let f = p.file;
            return fail(503, "model-not-installed", tr!("model o'rnatilmagan: {f}. 'ovoz setup' ni bajaring", "model not installed: {f}. Run 'ovoz setup'"));
        }
        let (mic, audio) = match Recorder::choose(&cfg.recorder).and_then(|r| mic::start(r, cfg.max_seconds)) {
            Ok(m) => m,
            Err(e) => return fail(503, "microphone-unavailable", e),
        };
        let (reply, rx) = mpsc::channel();
        let a = Active {
            id: self.ids.fetch_add(1, Ordering::Relaxed) as u64,
            owner: token(),
            mic,
            partial: Arc::default(),
            stopping: Arc::default(),
            cancelled: Arc::default(),
            reply: Some(rx),
            beat: Instant::now(),
        };
        let job = Job { audio, partial: a.partial.clone(), stopping: a.stopping.clone(), cancelled: a.cancelled.clone(), reply };
        if let Err(e) = self.engine.dictate(job) {
            return fail(500, "engine-error", e);
        }
        let said = Json::obj([("id", Json::Num(a.id as f64)), ("ownerToken", Json::str(&a.owner))]);
        *active = Some(a);
        Reply(200, said)
    }

    /// Runs `f` on the dictation the caller owns.
    fn owned<T>(&self, id: u64, owner: &str, f: impl FnOnce(&mut Option<Active>) -> T) -> Result<T, Reply> {
        let mut a = lock(&self.active);
        if a.as_ref().is_some_and(|a| a.id == id && same(&a.owner, owner)) {
            return Ok(f(&mut a));
        }
        Err(fail(404, "dictation-not-found", "no such dictation".into()))
    }

    fn heartbeat(&self, id: u64, owner: &str) -> Reply {
        let beat = |a: &mut Option<Active>| {
            if let Some(a) = a {
                a.beat = Instant::now();
            }
        };
        self.owned(id, owner, beat).map_or_else(|r| r, |()| Reply(204, Json::Null))
    }

    fn finish(&self, id: u64, owner: &str) -> Reply {
        // the slot stays taken until the text is ready: the microphone is still closing
        let took = self.owned(id, owner, |a| {
            let a = a.as_mut()?;
            a.stopping.store(true, Ordering::Relaxed);
            a.mic.stop();
            a.reply.take()
        });
        let rx = match took {
            Ok(Some(rx)) => rx,
            Ok(None) => return fail(409, "dictation-busy", "already finishing".into()),
            Err(r) => return r,
        };
        let heard = rx.recv_timeout(Duration::from_secs(125));
        let gone = self.owned(id, owner, |a| a.take()).ok().flatten();
        let broke = gone.as_ref().and_then(|a| {
            a.mic.close();
            a.mic.error()
        });
        match (heard, broke) {
            (Ok(Err(e)), _) if e == "cancelled" => fail(409, "cancelled", e),
            (Ok(Ok(h)), Some(e)) if h.text.is_empty() => fail(503, "microphone-lost", e),
            (Ok(Ok(h)), _) => {
                let sure = h.confidence();
                Reply(200, Json::obj([("transcript", Json::Str(h.text)), ("language", Json::Str(h.lang)), ("confidence", sure)]))
            }
            (Ok(Err(e)), _) => fail(500, "engine-error", e),
            (Err(_), _) => fail(500, "engine-error", tr!("tanish juda uzoq cho'zildi", "recognition took too long")),
        }
    }

    fn cancel(&self, id: u64, owner: &str) -> Reply {
        match self.owned(id, owner, |a| a.take()) {
            Ok(a) => {
                if let Some(a) = a {
                    a.cancelled.store(true, Ordering::Relaxed);
                    a.mic.close();
                }
                Reply(204, Json::Null)
            }
            Err(r) => r,
        }
    }

    /// Server-sent events: each carries the whole text so far. Ends with the recording.
    fn partials(&self, id: u64, owner: &str, out: &mut TcpStream) -> std::io::Result<()> {
        let (partial, stopping, cancelled) = match self.owned(id, owner, |a| a.as_ref().map(|a| (a.partial.clone(), a.stopping.clone(), a.cancelled.clone()))) {
            Ok(Some(p)) => p,
            Ok(None) => return Ok(()),
            Err(Reply(s, b)) => return send(out, s, Some(&b), false),
        };
        out.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")?;
        let mut last = None;
        let mut wrote = Instant::now();
        while !stopping.load(Ordering::Relaxed) && !cancelled.load(Ordering::Relaxed) && !signal::stopped() {
            let now = lock(&partial).clone();
            if last.as_ref() != Some(&now) {
                let v = Json::obj([("stable", Json::str(&now.stable)), ("tentative", Json::str(&now.tentative))]);
                write!(out, "data: {v}\n\n")?;
                last = Some(now);
                wrote = Instant::now();
            } else if wrote.elapsed() > Duration::from_secs(5) {
                // a comment: finds out that the reader has gone
                out.write_all(b": \n\n")?;
                wrote = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        Ok(())
    }

    /// OpenCode asks for this before /transcriptions.
    fn list(&self) -> Reply {
        let cfg = lock(&self.cfg).clone();
        let ok = models::missing(&cfg.languages, cfg.auto).is_empty();
        Reply(200, Json::Arr(vec![Json::obj([("id", Json::str("tinyasr")), ("installed", Json::Bool(ok)), ("verified", Json::Bool(ok))])]))
    }

    fn transcribe(&self, body: &[u8]) -> Reply {
        let audio = match crate::wav::read(body) {
            Ok(a) => a,
            Err(e) => return fail(400, "bad-audio", e.into()),
        };
        match self.engine.transcribe(audio) {
            Ok(h) => Reply(200, Json::obj([("transcript", Json::Str(h.text)), ("language", Json::Str(h.lang))])),
            Err(e) => fail(500, "engine-error", e),
        }
    }

    fn status(&self) -> Reply {
        let c = lock(&self.cfg).clone();
        let langs = c.languages.iter().map(|l| Json::obj([("code", Json::str(l)), ("name", Json::str(catalog::name(l)))])).collect();
        Reply(
            200,
            Json::obj([
                ("app", Json::str(endpoint::APP)),
                ("ui", Json::str(&c.ui)),
                ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                ("languages", Json::Arr(langs)),
                ("auto", Json::Bool(c.auto)),
                ("language", Json::str(&c.language)),
                ("recorder", self.recorder().map_or(Json::Null, |r| Json::str(r.name()))),
                ("ready", Json::Bool(models::missing(&c.languages, c.auto).is_empty())),
                ("recording", Json::Bool(lock(&self.active).is_some())),
            ]),
        )
    }

    /// {"language": "ru"} or {"language": "auto"}, among the installed ones.
    fn language(&self, body: &[u8]) -> Reply {
        let v = std::str::from_utf8(body).ok().and_then(|t| Json::parse(t).ok());
        let Some(want) = v.as_ref().and_then(|v| v.get("language")).and_then(Json::as_str) else {
            return fail(400, "bad-request", "\"language\" is missing".into());
        };
        let mut c = lock(&self.cfg).clone();
        if let Err(e) = switch(&mut c, want).and_then(|()| c.save()) {
            return fail(400, "bad-language", e);
        }
        self.apply(c)
    }

    fn reload(&self) -> Reply {
        match Config::load() {
            Ok(c) => self.apply(c.unwrap_or_default()),
            Err(e) => fail(400, "bad-config", e),
        }
    }

    fn apply(&self, c: Config) -> Reply {
        *lock(&self.cfg) = c.clone();
        match self.engine.configure(c) {
            Ok(()) => self.status(),
            Err(e) => fail(500, "engine-error", e),
        }
    }
}

/// Switches to one of the user's languages, or to detection among them.
pub fn switch(c: &mut Config, want: &str) -> Result<(), String> {
    if want.eq_ignore_ascii_case("auto") {
        if c.languages.len() < 2 {
            return Err(tr!("avtomatik aniqlash uchun kamida 2 ta til kerak: ovoz setup", "detection needs at least 2 languages: ovoz setup"));
        }
        let l = c.languages.clone();
        return c.set_languages(&l, true);
    }
    let code = catalog::resolve(want).ok_or_else(|| tr!("noma'lum til: {want}", "unknown language: {want}"))?;
    if !c.languages.iter().any(|l| l == code) {
        return Err(tr!("{code} o'rnatilmagan: ovoz add {code}", "{code} is not installed: ovoz add {code}"));
    }
    c.language = code.to_owned();
    c.auto = false;
    Ok(())
}

/// Compares secrets without telling by the time taken where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn line(from: &mut impl BufRead) -> Result<Option<String>, Reply> {
    let mut b = Vec::new();
    let n = from.take(16 << 10).read_until(b'\n', &mut b);
    match n {
        Ok(0) | Err(_) => Ok(None),
        Ok(_) if b.last() != Some(&b'\n') => Err(fail(431, "bad-request", "line too long".into())),
        Ok(_) => Ok(Some(String::from_utf8_lossy(&b).trim_end().to_owned())),
    }
}

/// None: the connection is over. The token is checked before the body is read.
fn read_request(from: &mut impl BufRead, token: &str) -> Result<Option<Request>, Reply> {
    let Some(first) = line(from)? else { return Ok(None) };
    let mut parts = first.split(' ');
    let (Some(method), Some(path)) = (parts.next(), parts.next()) else { return Err(fail(400, "bad-request", "bad request line".into())) };
    let mut headers = HashMap::new();
    loop {
        let Some(l) = line(from)? else { return Ok(None) };
        if l.is_empty() {
            break;
        }
        if headers.len() >= 100 {
            return Err(fail(431, "bad-request", "too many headers".into()));
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_owned());
        }
    }
    if !headers.get("authorization").and_then(|a| a.strip_prefix("Bearer ")).is_some_and(|t| same(t, token)) {
        return Err(fail(401, "unauthorized", "missing or wrong token".into()));
    }
    let mut body = Vec::new();
    if headers.get("transfer-encoding").is_some_and(|t| t.eq_ignore_ascii_case("chunked")) {
        loop {
            let Some(l) = line(from)? else { return Ok(None) };
            let n = usize::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16).map_err(|_| fail(400, "bad-request", "bad chunk".into()))?;
            if n > MAX_BODY || body.len() + n > MAX_BODY {
                return Err(fail(413, "too-large", "body too large".into()));
            }
            let had = body.len();
            if from.take(n as u64).read_to_end(&mut body).is_err() || body.len() != had + n {
                return Ok(None);
            }
            if line(from)?.is_none() {
                return Ok(None);
            }
            if n == 0 {
                break;
            }
        }
    } else if let Some(n) = headers.get("content-length") {
        let n: usize = n.parse().map_err(|_| fail(400, "bad-request", "bad length".into()))?;
        if n > MAX_BODY {
            return Err(fail(413, "too-large", "body too large".into()));
        }
        if from.take(n as u64).read_to_end(&mut body).is_err() || body.len() != n {
            return Ok(None);
        }
    }
    Ok(Some(Request { method: method.to_owned(), path: path.to_owned(), headers, body }))
}

fn send(out: &mut TcpStream, status: u16, body: Option<&Json>, keep: bool) -> std::io::Result<()> {
    let name = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Content Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let conn = if keep { "keep-alive" } else { "close" };
    let text = match body {
        Some(b) => {
            let b = b.to_string();
            format!("HTTP/1.1 {status} {name}\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nConnection: {conn}\r\nContent-Length: {}\r\n\r\n{b}", b.len())
        }
        None => format!("HTTP/1.1 {status} {name}\r\nConnection: {conn}\r\n\r\n"),
    };
    out.write_all(text.as_bytes())
}

/// Opens the server and tells OpenCode about it. `publish` false: prints the address only (a second instance, tests).
pub fn serve(cfg: Config) -> Result<(), String> {
    if let Some(e) = endpoint::read().filter(endpoint::Endpoint::alive) {
        if e.ours {
            println!("{}", tr!("server allaqachon ishlab turibdi", "the server is already running"));
            return Ok(());
        }
        return Err(tr!(
            "Hex ishlab turibdi, u bilan to'qnashmaymiz. opencode-ovoz ishlatish uchun avval Hex'ni yoping",
            "Hex is running, and only one of them can serve OpenCode. Quit Hex first to use opencode-ovoz"
        ));
    }
    let on = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let port = on.local_addr().map_err(|e| e.to_string())?.port();
    let s = Server::new(cfg);
    signal::watch();
    endpoint::publish(port, s.token()).map_err(|e| format!("{}: {e}", endpoint::file().display()))?;
    println!("{}", tr!("server tayyor: 127.0.0.1:{port}", "server ready: 127.0.0.1:{port}"));
    // two that start at the same moment don't see each other: the one that published last stays. Hex may come later, too
    let done = s.run(&on, || endpoint::read().is_some_and(|e| e.token != s.token()));
    endpoint::withdraw(s.token());
    done.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(text: &str) -> Result<Option<Request>, u16> {
        read_request(&mut text.as_bytes(), "t").map_err(|r| r.0)
    }

    #[test]
    fn reads_requests() {
        let r = req("POST /a?b HTTP/1.1\r\nAuthorization: Bearer t\r\nContent-Length: 2\r\n\r\nhi").unwrap().unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str(), r.body.as_slice()), ("POST", "/a?b", &b"hi"[..]));
        let r = req("POST / HTTP/1.1\r\nauthorization: Bearer t\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nhi\r\n1\r\n!\r\n0\r\n\r\n").unwrap().unwrap();
        assert_eq!(r.body, b"hi!");
    }

    #[test]
    fn refuses_bad_requests() {
        assert_eq!(req("GET / HTTP/1.1\r\n\r\n").err(), Some(401));
        assert_eq!(req("GET / HTTP/1.1\r\nAuthorization: Bearer tt\r\n\r\n").err(), Some(401));
        assert_eq!(req("GET\r\n\r\n").err(), Some(400));
        assert_eq!(req("POST / HTTP/1.1\r\nAuthorization: Bearer t\r\nContent-Length: 99999999999\r\n\r\n").err(), Some(413));
        assert_eq!(req("POST / HTTP/1.1\r\nAuthorization: Bearer t\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n").err(), Some(413));
        assert_eq!(req(&"a".repeat(20 << 10)).err(), Some(431));
        assert!(req("GET / HT").is_err() || req("").unwrap().is_none());
    }

    #[test]
    fn tokens_differ() {
        let (a, b) = (token(), token());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn switches_language() {
        let mut c = Config::default();
        assert!(switch(&mut c, "auto").is_err());
        assert!(switch(&mut c, "ru").is_err());
        c.set_languages(&["uz".into(), "ru".into()], true).unwrap();
        switch(&mut c, "RU").unwrap();
        assert_eq!((c.auto, c.language.as_str()), (false, "ru"));
        switch(&mut c, "auto").unwrap();
        assert!(c.auto);
    }
}
