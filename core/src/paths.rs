//! Where things live on each system.

use std::env;
use std::path::PathBuf;

const APP: &str = "opencode-ovoz";

fn var(key: &str) -> Option<PathBuf> {
    env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home() -> PathBuf {
    env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// OVOZ_HOME keeps everything in one folder (tests, portable use).
pub fn config_file() -> PathBuf {
    if let Some(d) = var("OVOZ_HOME") {
        return d.join("config.json");
    }
    let base = if cfg!(windows) {
        var("APPDATA").unwrap_or_else(|| home().join("AppData/Roaming"))
    } else {
        var("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
    };
    base.join(APP).join("config.json")
}

pub fn models_dir() -> PathBuf {
    if let Some(d) = var("OVOZ_HOME") {
        return d.join("models");
    }
    let base = if cfg!(windows) {
        var("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData/Local"))
    } else {
        var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
    };
    base.join(APP).join("models")
}

/// Hex's folder: OpenCode Desktop looks for `local-api.json` in it (its `hex-client`).
pub fn hex_dir() -> PathBuf {
    if let Some(d) = var("HEX_APPLICATION_SUPPORT_DIR") {
        return d;
    }
    if cfg!(windows) {
        var("APPDATA").unwrap_or_else(|| home().join("AppData/Roaming")).join("hex")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/hex")
    } else {
        var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")).join("hex")
    }
}

/// A program on PATH.
pub fn which(name: &str) -> Option<PathBuf> {
    let names: &[String] = &if cfg!(windows) { vec![format!("{name}.exe"), format!("{name}.cmd")] } else { vec![name.to_owned()] };
    env::split_paths(&env::var_os("PATH")?).filter(|d| d.is_absolute()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// Writes a file whole or not at all; only the user can read it.
pub fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let done = o.open(&tmp).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all())).and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}
