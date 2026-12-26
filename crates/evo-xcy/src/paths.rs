//! XDG paths, the way xcywm-px finds them: an unset, empty or relative variable is as good as unset.

use std::path::{Path, PathBuf};

use crate::MODULE;

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn home() -> PathBuf {
    env_dir("HOME").unwrap_or_else(|| PathBuf::from("/nonexistent"))
}
pub fn config_dir() -> PathBuf {
    env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}
/// `~/.config/xcywm`, which oxcyde owns
pub fn xcywm_dir() -> PathBuf {
    config_dir().join("xcywm")
}
/// `XCYWM_STYLE` names another file for one run
pub fn style_file() -> PathBuf {
    match std::env::var_os("XCYWM_STYLE") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => xcywm_dir().join("style.json"),
    }
}
/// only the keys that differ for this program
pub fn style_app_file() -> PathBuf {
    xcywm_dir().join(format!("style.{MODULE}.json"))
}
pub fn shell_settings() -> PathBuf {
    xcywm_dir().join("shell.json")
}
/// `~/.config/evevoid`, which evevoid owns
pub fn own_dir() -> PathBuf {
    config_dir().join(MODULE)
}
pub fn own_look() -> PathBuf {
    own_dir().join("look.json")
}

/// a file replaced whole or not at all: a temporary next to it (0600, never a followed link), fsync, rename, fsync of the folder
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".tmp~{}-{}", std::process::id(), path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&tmp)?;
    let res = f.write_all(text.as_bytes()).and_then(|()| f.sync_all()).and_then(|()| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res?;
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
