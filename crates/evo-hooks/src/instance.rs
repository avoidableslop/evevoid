//! One evevoid at a time. The first start takes an advisory lock on `$XDG_RUNTIME_DIR/evevoid/lock` (the kernel drops it when the process
//! dies, so a crash never leaves a stale claim) and listens on `evevoid.sock` next to it; every later start connects, hands over what it
//! was asked to open as one line of JSON, and leaves. The first one shows its window and runs the command, so `evevoid MKT TRITANIUM` from
//! a launcher action, a bar click, a tray menu or a link of the live site all land in the window that is already there.
//!
//! The folder is `0700`, the socket `0600`: only this user can talk to it. A request is one line of at most 4 KiB, answered by one line.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use serde_json::json;

const MAX_LINE: u64 = 4096;
const IO_TIMEOUT: Duration = Duration::from_secs(2);
/// how long a second start waits for the first to begin listening (it holds the lock a moment before it binds)
const CONNECT_FOR: Duration = Duration::from_secs(2);

/// what a later start asks of the running one
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// a command of the command line (`MKT TRITANIUM`), or none: just show the window
    pub command: Option<String>,
}

impl Request {
    fn json(&self) -> String {
        json!({"v": 1, "cmd": self.command}).to_string()
    }
    fn parse(line: &str) -> Option<Request> {
        let v: serde_json::Value = serde_json::from_str(line).ok()?;
        if v.get("v")?.as_u64()? != 1 {
            return None;
        }
        let command = match v.get("cmd")? {
            serde_json::Value::Null => None,
            serde_json::Value::String(s) if s.len() <= 300 && !s.chars().any(char::is_control) => Some(s.clone()),
            _ => return None,
        };
        Some(Request { command })
    }
}

pub fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|p| p.join("evevoid"))
}

/// whether something is listening for hand-overs (it is sent nothing: a connection that says nothing is dropped by the server)
pub fn running(dir: &Path) -> bool {
    UnixStream::connect(dir.join("evevoid.sock")).is_ok()
}

/// the running instance: it keeps the lock while it lives and removes its socket when it ends
pub struct Primary {
    _lock: File,
    sock: PathBuf,
    _thread: std::thread::JoinHandle<()>,
}

impl Drop for Primary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.sock);
    }
}

pub enum Claim {
    /// this process is the one instance; keep the value for as long as the app runs
    First(Primary),
    /// another evevoid took the request; this process has nothing left to do
    Handed,
    /// no claim could be made or answered (no runtime folder, an answer that never came): run without the guarantee, and say why
    Unavailable(String),
}

fn make_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// become the one instance, or hand `req` to the one that is; `on_request` runs on the listening thread for every later start's request
pub fn claim(dir: &Path, req: &Request, on_request: impl Fn(Request) + Send + 'static) -> Claim {
    if let Err(e) = make_dir(dir) {
        return Claim::Unavailable(format!("{}: {e}", dir.display()));
    }
    let lock = match std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(dir.join("lock")) {
        Ok(f) => f,
        Err(e) => return Claim::Unavailable(format!("lock: {e}")),
    };
    let sock = dir.join("evevoid.sock");
    match lock.try_lock() {
        Ok(()) => {
            let _ = std::fs::remove_file(&sock);
            let listener = match UnixListener::bind(&sock) {
                Ok(l) => l,
                Err(e) => return Claim::Unavailable(format!("{}: {e}", sock.display())),
            };
            let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
            let thread = std::thread::Builder::new().name("one-instance".into()).spawn(move || serve(&listener, &on_request)).expect("a thread can be started");
            Claim::First(Primary { _lock: lock, sock, _thread: thread })
        }
        Err(std::fs::TryLockError::WouldBlock) => hand_over(&sock, req),
        Err(std::fs::TryLockError::Error(e)) => Claim::Unavailable(format!("lock: {e}")),
    }
}

fn hand_over(sock: &Path, req: &Request) -> Claim {
    let start = Instant::now();
    let mut last = String::from("no answer");
    while start.elapsed() < CONNECT_FOR {
        match UnixStream::connect(sock) {
            Ok(mut s) => {
                let _ = s.set_read_timeout(Some(IO_TIMEOUT));
                let _ = s.set_write_timeout(Some(IO_TIMEOUT));
                if let Err(e) = writeln!(s, "{}", req.json()) {
                    last = e.to_string();
                } else {
                    let mut reply = String::new();
                    match BufReader::new(s).take(MAX_LINE).read_line(&mut reply) {
                        Ok(n) if n > 0 && reply.contains("\"ok\":true") => return Claim::Handed,
                        Ok(_) => last = format!("unexpected answer {reply:?}"),
                        Err(e) => last = e.to_string(),
                    }
                }
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Claim::Unavailable(format!("another evevoid holds the lock but does not answer ({last})"))
}

fn serve(listener: &UnixListener, on_request: &dyn Fn(Request)) {
    for conn in listener.incoming() {
        let Ok(mut s) = conn else { continue };
        let _ = s.set_read_timeout(Some(IO_TIMEOUT));
        let _ = s.set_write_timeout(Some(IO_TIMEOUT));
        let mut line = String::new();
        let got = BufReader::new(&s).take(MAX_LINE).read_line(&mut line);
        let reply = match got.ok().filter(|n| *n > 0).and_then(|_| Request::parse(line.trim())) {
            Some(req) => {
                on_request(req);
                "{\"ok\":true}"
            }
            None => "{\"ok\":false}",
        };
        let _ = writeln!(s, "{reply}");
    }
}

/// a channel-backed handler: the listening thread sends, the app polls
pub fn channel(tx: Sender<Request>, wake: impl Fn() + Send + 'static) -> impl Fn(Request) + Send + 'static {
    move |r| {
        let _ = tx.send(r);
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("a temporary folder")
    }

    #[test]
    fn the_first_start_is_the_instance_and_a_second_hands_over_and_leaves() {
        let d = dir();
        let (tx, rx) = mpsc::channel();
        let first = claim(d.path(), &Request { command: None }, channel(tx, || {}));
        let Claim::First(primary) = first else { panic!("the first start is not the instance") };
        let second = claim(d.path(), &Request { command: Some("MKT TRITANIUM".into()) }, |_| panic!("the second is not the instance"));
        assert!(matches!(second, Claim::Handed));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Request { command: Some("MKT TRITANIUM".into()) });
        let third = claim(d.path(), &Request { command: None }, |_| {});
        assert!(matches!(third, Claim::Handed));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Request { command: None });
        drop(primary);
    }

    #[test]
    fn running_tells_without_bothering_the_instance() {
        let d = dir();
        assert!(!running(d.path()));
        let (tx, rx) = mpsc::channel();
        let Claim::First(p) = claim(d.path(), &Request { command: None }, channel(tx, || {})) else { panic!() };
        assert!(running(d.path()));
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "asking is not a request");
        drop(p);
        assert!(!running(d.path()));
    }

    #[test]
    fn when_the_instance_ends_the_next_start_takes_over() {
        let d = dir();
        let Claim::First(p) = claim(d.path(), &Request { command: None }, |_| {}) else { panic!() };
        drop(p);
        assert!(!d.path().join("evevoid.sock").exists(), "the socket goes with the instance");
        assert!(matches!(claim(d.path(), &Request { command: None }, |_| {}), Claim::First(_)), "the lock went with it");
    }

    #[test]
    fn only_the_owner_can_reach_it() {
        let d = dir();
        let Claim::First(_p) = claim(d.path(), &Request { command: None }, |_| {}) else { panic!() };
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(d.path()), 0o700);
        assert_eq!(mode(&d.path().join("evevoid.sock")), 0o600);
        assert_eq!(mode(&d.path().join("lock")), 0o600);
    }

    #[test]
    fn junk_on_the_socket_is_refused_and_does_not_stop_it() {
        let d = dir();
        let (tx, rx) = mpsc::channel();
        let Claim::First(_p) = claim(d.path(), &Request { command: None }, channel(tx, || {})) else { panic!() };
        let sock = d.path().join("evevoid.sock");
        for junk in ["not json", "{\"v\":2,\"cmd\":null}", "{\"v\":1}", "{\"v\":1,\"cmd\":7}", "{\"v\":1,\"cmd\":\"a\\nb\"}", ""] {
            let mut s = UnixStream::connect(&sock).unwrap();
            writeln!(s, "{junk}").unwrap();
            let mut r = String::new();
            BufReader::new(s).read_line(&mut r).unwrap();
            assert!(r.contains("false"), "{junk:?} -> {r}");
        }
        let long = format!("{{\"v\":1,\"cmd\":\"{}\"}}", "x".repeat(5000));
        let mut s = UnixStream::connect(&sock).unwrap();
        let _ = writeln!(s, "{long}");
        assert!(rx.try_recv().is_err(), "nothing junk reached the app");
        assert!(matches!(claim(d.path(), &Request { command: None }, |_| {}), Claim::Handed), "and it still answers");
    }

    #[test]
    fn a_lock_that_is_a_link_is_not_followed() {
        let d = dir();
        let target = d.path().join("elsewhere");
        std::fs::write(&target, "mine").unwrap();
        std::os::unix::fs::symlink(&target, d.path().join("lock")).unwrap();
        assert!(matches!(claim(d.path(), &Request { command: None }, |_| {}), Claim::Unavailable(_)));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "mine");
    }
}
