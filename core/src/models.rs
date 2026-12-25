//! Downloads models and checks every file by size and SHA-256 before it is used.

use crate::catalog::{self, Pack};
use crate::{gzip, paths, sha256, tr};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn path(file: &str) -> PathBuf {
    paths::models_dir().join(file)
}

/// Beside an unpacked model: the SHA-256 of the .gz it came from.
fn mark(file: &str) -> PathBuf {
    paths::models_dir().join(format!("{file}.sha256"))
}

pub fn installed(p: &Pack) -> bool {
    std::fs::metadata(path(p.file)).is_ok_and(|m| m.len() == p.raw) && std::fs::read_to_string(mark(p.file)).is_ok_and(|s| s.trim() == p.sha256)
}

pub fn missing(langs: &[String], detect: bool) -> Vec<&'static Pack> {
    catalog::files(langs, detect).into_iter().filter(|p| !installed(p)).collect()
}

pub fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// OVOZ_MODELS_FROM: a folder or address with the .gz files, instead of upstream (offline installs, mirrors). The
/// checks are the same.
fn sources(p: &Pack) -> Vec<String> {
    match std::env::var("OVOZ_MODELS_FROM") {
        Ok(s) if !s.is_empty() => vec![format!("{}/{}.gz", s.trim_end_matches('/'), p.file)],
        _ => vec![
            format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{}/models/{}.gz", catalog::COMMIT, p.file),
            format!("https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/{}.gz", p.file),
        ],
    }
}

fn fetch(from: &str, to: &Path, bar: bool) -> Result<(), String> {
    if !from.contains("://") {
        return std::fs::copy(from, to).map(drop).map_err(|e| format!("{from}: {e}"));
    }
    let mut c = if let Some(curl) = paths::which("curl") {
        let mut c = Command::new(curl);
        c.args(["-fL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60"]);
        c.arg(if bar { "-#" } else { "-sS" }).arg("-o").arg(to).arg(from);
        c
    } else if let Some(wget) = paths::which("wget") {
        let mut c = Command::new(wget);
        c.args(["-q", "--https-only", "--tries=3", "--timeout=30", "-O"]).arg(to).arg(from);
        c
    } else {
        return Err(tr!("curl yoki wget topilmadi: birini o'rnating", "neither curl nor wget found: install one"));
    };
    match c.stdin(Stdio::null()).stdout(Stdio::null()).status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(tr!("yuklab bo'lmadi ({s}): {from}", "download failed ({s}): {from}")),
        Err(e) => Err(e.to_string()),
    }
}

fn install_from(p: &Pack, from: &str, bar: bool) -> Result<(), String> {
    let dir = paths::models_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let part = dir.join(format!("{}.{}.part", p.file, std::process::id()));
    let done = fetch(from, &part, bar).and_then(|()| {
        let gz = std::fs::read(&part).map_err(|e| e.to_string())?;
        if gz.len() as u64 != p.gz || sha256::hex(&gz) != p.sha256 {
            return Err(tr!("SHA-256 mos kelmadi, fayl o'chirildi: {from}", "SHA-256 mismatch, file removed: {from}"));
        }
        let raw = gzip::unpack(&gz, p.raw as usize)?;
        let put = |to: PathBuf, b: &[u8]| paths::write_private(&to, b).map_err(|e| format!("{}: {e}", to.display()));
        put(path(p.file), &raw)?;
        put(mark(p.file), p.sha256.as_bytes())
    });
    let _ = std::fs::remove_file(&part);
    done
}

pub fn install(p: &Pack, bar: bool) -> Result<(), String> {
    let mut errors = Vec::new();
    for from in sources(p) {
        match install_from(p, &from, bar) {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(e),
        }
    }
    Err(errors.join("\n"))
}

/// Downloads what is missing, saying so on stderr.
pub fn install_all(langs: &[String], detect: bool) -> Result<(), String> {
    use std::io::IsTerminal;
    let todo = missing(langs, detect);
    for (i, p) in todo.iter().enumerate() {
        eprintln!("[{}/{}] {} ({})", i + 1, todo.len(), p.file, mb(p.gz));
        install(p, std::io::stderr().is_terminal())?;
    }
    Ok(())
}

/// Removes models no chosen language needs.
pub fn clean(langs: &[String], detect: bool) -> Vec<&'static str> {
    let keep = catalog::files(langs, detect);
    let extra = catalog::PACKS.iter().filter(|p| path(p.file).exists() && !keep.iter().any(|k| k.file == p.file));
    extra
        .filter(|p| {
            let _ = std::fs::remove_file(mark(p.file));
            std::fs::remove_file(path(p.file)).is_ok()
        })
        .map(|p| p.file)
        .collect()
}
