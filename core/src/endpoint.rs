//! `local-api.json`: how OpenCode Desktop finds the server. The file is Hex's; a running Hex is never displaced.

use crate::json::Json;
use crate::paths;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

pub const APP: &str = "opencode-ovoz";

pub struct Endpoint {
    pub port: u16,
    pub token: String,
    pub ours: bool,
}

pub fn file() -> PathBuf {
    paths::hex_dir().join("local-api.json")
}

pub fn read() -> Option<Endpoint> {
    let v = Json::parse(&std::fs::read_to_string(file()).ok()?).ok()?;
    Some(Endpoint {
        port: v.get("port")?.as_u64()?.try_into().ok()?,
        token: v.get("token")?.as_str()?.to_owned(),
        ours: v.get("app").and_then(Json::as_str) == Some(APP),
    })
}

pub fn publish(port: u16, token: &str) -> std::io::Result<()> {
    let v = Json::obj([("port", Json::Num(port as f64)), ("token", Json::str(token)), ("pid", Json::Num(std::process::id() as f64)), ("app", Json::str(APP))]);
    paths::write_private(&file(), v.to_string().as_bytes())
}

/// Removes the file if it is still this server's.
pub fn withdraw(token: &str) {
    if read().is_some_and(|e| e.token == token) {
        let _ = std::fs::remove_file(file());
    }
}

impl Endpoint {
    /// One request; the status and the body.
    pub fn call(&self, method: &str, path: &str, body: &str, wait: Duration) -> Option<(u16, String)> {
        let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_secs(1)).ok()?;
        s.set_read_timeout(Some(wait)).ok()?;
        // a token with a line break would write headers of its own
        let token: String = self.token.chars().filter(|c| c.is_ascii_graphic()).collect();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).ok()?;
        let mut all = Vec::new();
        s.take(4 << 20).read_to_end(&mut all).ok()?;
        let all = String::from_utf8_lossy(&all);
        let (head, body) = all.split_once("\r\n\r\n")?;
        Some((head.split(' ').nth(1)?.parse().ok()?, body.to_owned()))
    }

    pub fn alive(&self) -> bool {
        self.call("GET", "/capabilities", "", Duration::from_secs(3)).is_some()
    }
}

/// Tells a running server to read the settings again. False: none is running.
pub fn reload() -> bool {
    read().filter(|e| e.ours).and_then(|e| e.call("POST", "/ovoz/reload", "", Duration::from_secs(5))).is_some_and(|(s, _)| s == 200)
}
