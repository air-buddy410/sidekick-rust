//! `config set` (stdin): validate, back up to config.json.bak, replace atomically.
use crate::conf::Conf;
use crate::node::conf_paths;
use crate::{die, usage};
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

pub enum SaveErr {
    Invalid(String),
    Io(String),
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut b = p.as_os_str().to_os_string().into_vec();
    b.extend_from_slice(suffix.as_bytes());
    PathBuf::from(std::ffi::OsString::from_vec(b))
}

/// Validate text, back up an existing config to .bak, replace the config atomically.
pub fn save_valid(path: &Path, text: &str, quiet: bool) -> Result<(), SaveErr> {
    let new = with_suffix(path, ".baru");
    let io = |e: std::io::Error| SaveErr::Io(format!("{}: {e}", new.display()));
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && let Err(e) = fs::create_dir_all(parent)
    {
        return Err(SaveErr::Io(format!("{}: {e}", new.display())));
    }
    if let Err(e) = fs::write(&new, text) {
        return Err(io(e));
    }
    if let Err(e) = Conf::parse(text) {
        let _ = fs::remove_file(&new);
        return Err(SaveErr::Invalid(e));
    }
    if path.is_file() {
        let bak = with_suffix(path, ".bak");
        if let Err(e) = fs::copy(path, &bak) {
            let _ = fs::remove_file(&new);
            return Err(SaveErr::Io(format!("{}: {e}", path.display())));
        }
    }
    if let Err(e) = fs::rename(&new, path) {
        let _ = fs::remove_file(&new);
        return Err(SaveErr::Io(format!("{}: {e}", path.display())));
    }
    if !quiet {
        println!("saved {}", path.display());
    }
    Ok(())
}

pub fn config(args: &[String]) -> i32 {
    if args != ["set"] {
        usage();
    }
    let mut buf = Vec::new();
    if std::io::stdin().read_to_end(&mut buf).is_err() {
        let (_, path) = conf_paths();
        die(1, &format!("cannot write {}.baru", path.display()));
    }
    let text = String::from_utf8_lossy(&buf);
    let (_, path) = conf_paths();
    match save_valid(&path, &text, false) {
        Ok(()) => 0,
        Err(SaveErr::Invalid(e)) => die(2, &e),
        Err(SaveErr::Io(e)) => die(1, &e),
    }
}
