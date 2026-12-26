//! Wakes the app when a look file changes. A thread blocks in `read(2)` on an inotify descriptor, so an idle evevoid costs nothing: no
//! timer, no polling. Folders are watched, not files, because settings are replaced by rename and a linked file changes where the folder
//! does not see it (xcysh has the same caveat and falls back to the clock; evevoid also looks again whenever its window gains focus).

use std::path::PathBuf;

use inotify::{Inotify, WatchMask};

use crate::paths;

pub struct Watcher {
    _thread: std::thread::JoinHandle<()>,
}

/// the files whose change matters
fn mine(name: &std::ffi::OsStr) -> bool {
    let n = name.to_string_lossy();
    n == "style.json" || n == "shell.json" || n == "look.json" || (n.starts_with("style.") && n.ends_with(".json"))
}

impl Watcher {
    /// `wake` is called from the watching thread for every change of a look file; keep it short (a repaint request)
    pub fn start(wake: impl Fn() + Send + 'static) -> Option<Watcher> {
        let ino = Inotify::init().ok()?;
        let mask = WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::MOVED_FROM | WatchMask::CREATE | WatchMask::DELETE;
        let dirs: Vec<PathBuf> = vec![paths::xcywm_dir(), paths::own_dir()];
        let mut armed = 0;
        for d in &dirs {
            // evevoid's own folder may not exist yet: it is made at the first save, and the config folder is watched for it
            if ino.watches().add(d, mask).is_ok() {
                armed += 1;
            }
        }
        if armed == 0 {
            return None;
        }
        let thread = std::thread::Builder::new()
            .name("look-watch".into())
            .spawn(move || {
                let mut ino = ino;
                let mut buf = [0u8; 4096];
                loop {
                    match ino.read_events_blocking(&mut buf) {
                        Ok(events) => {
                            if events.into_iter().any(|e| e.name.is_some_and(mine)) {
                                wake();
                            }
                        }
                        Err(_) => return,
                    }
                }
            })
            .ok()?;
        Some(Watcher { _thread: thread })
    }
}

#[cfg(test)]
mod tests {
    use super::mine;
    use std::ffi::OsStr;

    #[test]
    fn only_look_files_wake_the_app() {
        for n in ["style.json", "style.evevoid.json", "shell.json", "look.json"] {
            assert!(mine(OsStr::new(n)), "{n}");
        }
        for n in ["config.toml", "style.json.bad", ".tmp~1-look.json", "themes"] {
            assert!(!mine(OsStr::new(n)), "{n}");
        }
    }
}
