//! The compositor's own IPC. xcywm listens on `$XDG_RUNTIME_DIR/xcywm/ipc-$WAYLAND_DISPLAY.sock` (`XCYWM_SOCKET` names another), takes one JSON
//! request per line and answers one JSON line: `{"Ok":…}` or `{"Err":"…"}` (docs/ipc.md of xcywm). evevoid uses two requests: `{"Focus":"app_id"}`
//! to raise its window when a second start hands over, and `"State"` to read what xcywm knows about the window (for the xcyOS page).
//!
//! No crate for it: the wire form is one line each way, and xcywm's own client crate is GPL while evevoid is MIT.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use crate::APP_ID;

const TIMEOUT: Duration = Duration::from_secs(1);
const MAX_REPLY: u64 = 4 << 20;

pub fn socket_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("XCYWM_SOCKET").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute())?;
    let display = std::env::var("WAYLAND_DISPLAY").ok().filter(|d| !d.is_empty() && !d.contains('/'))?;
    Some(run.join("xcywm").join(format!("ipc-{display}.sock")))
}

/// one request, one answer; `Ok` carries the inside of `{"Ok":…}`
pub fn call(sock: &std::path::Path, request: &str) -> Result<Value, String> {
    let mut s = UnixStream::connect(sock).map_err(|e| format!("{}: {e}", sock.display()))?;
    s.set_read_timeout(Some(TIMEOUT)).map_err(|e| e.to_string())?;
    s.set_write_timeout(Some(TIMEOUT)).map_err(|e| e.to_string())?;
    writeln!(s, "{request}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s.take(MAX_REPLY)).read_line(&mut line).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(line.trim()).map_err(|e| format!("not JSON: {e}"))?;
    if let Some(e) = v.get("Err") {
        return Err(e.as_str().unwrap_or("error").to_string());
    }
    v.get("Ok").cloned().ok_or_else(|| "neither Ok nor Err".to_string())
}

/// bring the window with this app id to the front: xcywm moves the camera to it and focuses it
pub fn focus(sock: &std::path::Path, app_id: &str) -> Result<(), String> {
    call(sock, &serde_json::json!({"Focus": app_id}).to_string()).map(|_| ())
}

pub fn focus_own() -> Result<(), String> {
    focus(&socket_path().ok_or("no xcywm socket: not in an oxcyde session")?, APP_ID)
}

/// what xcywm says about one window
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: u64,
    pub app_id: String,
    pub title: String,
    pub mode: String,
    pub focused: bool,
    pub widget: bool,
    pub suspended: bool,
    pub pid: Option<u32>,
}

pub fn windows(sock: &std::path::Path) -> Result<Vec<Window>, String> {
    let st = call(sock, "\"State\"")?;
    let list = st.pointer("/State/windows").and_then(Value::as_array).ok_or("no window list in the state")?;
    Ok(list
        .iter()
        .filter_map(|w| {
            Some(Window {
                id: w.get("id")?.as_u64()?,
                app_id: w.get("app_id").and_then(Value::as_str).unwrap_or("").to_string(),
                title: w.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
                mode: w.get("mode").and_then(Value::as_str).unwrap_or("").to_string(),
                focused: w.get("is_focused").and_then(Value::as_bool).unwrap_or(false),
                widget: w.get("is_widget").and_then(Value::as_bool).unwrap_or(false),
                suspended: w.get("suspended").and_then(Value::as_bool).unwrap_or(false),
                pid: w.get("pid").and_then(Value::as_u64).and_then(|p| u32::try_from(p).ok()),
            })
        })
        .collect())
}

/// this process's window, as the compositor lists it (matched by pid, then by app id)
pub fn own_window() -> Result<Option<Window>, String> {
    let sock = socket_path().ok_or("no xcywm socket: not in an oxcyde session")?;
    let all = windows(&sock)?;
    let me = std::process::id();
    Ok(all.iter().find(|w| w.pid == Some(me) && !w.suspended).or_else(|| all.iter().find(|w| w.app_id == APP_ID && !w.suspended)).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    /// a compositor that answers what docs/ipc.md says it answers
    fn serve(dir: &std::path::Path, replies: Vec<(&'static str, &'static str)>) -> (PathBuf, std::thread::JoinHandle<Vec<String>>) {
        let sock = dir.join("ipc.sock");
        let l = UnixListener::bind(&sock).unwrap();
        let h = std::thread::spawn(move || {
            let mut got = vec![];
            for (want_start, reply) in replies {
                let (s, _) = l.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&s).read_line(&mut line).unwrap();
                assert!(line.trim().starts_with(want_start), "{line}");
                got.push(line.trim().to_string());
                writeln!(&s, "{reply}").unwrap();
            }
            got
        });
        (sock, h)
    }

    #[test]
    fn focus_names_the_window_by_app_id() {
        let d = tempfile::tempdir().unwrap();
        let (sock, h) = serve(d.path(), vec![("{\"Focus\":\"cx.xcy.evevoid\"}", "{\"Ok\":{\"Focused\":{\"id\":5,\"app_id\":\"cx.xcy.evevoid\"}}}")]);
        assert_eq!(focus(&sock, APP_ID), Ok(()));
        assert_eq!(h.join().unwrap(), vec!["{\"Focus\":\"cx.xcy.evevoid\"}"]);
    }

    #[test]
    fn an_error_of_the_compositor_comes_back_as_text() {
        let d = tempfile::tempdir().unwrap();
        let (sock, h) = serve(d.path(), vec![("{\"Focus\"", "{\"Err\":\"no window matches\"}")]);
        assert_eq!(focus(&sock, "nope"), Err("no window matches".to_string()));
        h.join().unwrap();
    }

    #[test]
    fn the_state_lists_windows_and_ours_is_found_by_pid() {
        let d = tempfile::tempdir().unwrap();
        let me = std::process::id();
        let reply: &'static str = Box::leak(
            format!(
                "{{\"Ok\":{{\"State\":{{\"camera\":[0.0,0.0],\"zoom\":1.0,\"windows\":[{{\"id\":3,\"app_id\":\"foot\",\"title\":\"~\",\"is_focused\":false,\"is_widget\":false,\"suspended\":false,\"mode\":\"Normal\",\"pid\":1}},{{\"id\":9,\"app_id\":\"cx.xcy.evevoid\",\"title\":\"evevoid\",\"is_focused\":true,\"is_widget\":false,\"suspended\":false,\"mode\":\"Normal\",\"pid\":{me}}}]}}}}}}"
            )
            .into_boxed_str(),
        );
        let (sock, h) = serve(d.path(), vec![("\"State\"", reply)]);
        let w = windows(&sock).unwrap();
        h.join().unwrap();
        assert_eq!(w.len(), 2);
        let ours = w.iter().find(|w| w.pid == Some(me)).unwrap();
        assert_eq!((ours.id, ours.app_id.as_str(), ours.mode.as_str(), ours.focused), (9, "cx.xcy.evevoid", "Normal", true));
    }

    #[test]
    fn no_compositor_is_an_error_not_a_hang() {
        let d = tempfile::tempdir().unwrap();
        assert!(focus(&d.path().join("none.sock"), APP_ID).is_err());
    }
}
