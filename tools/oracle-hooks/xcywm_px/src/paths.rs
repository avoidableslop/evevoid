use std::path::{Path, PathBuf};
/// unset, empty or relative is None, as the XDG spec asks
pub fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn passwd_home(uid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    passwd_field(uid, |p| p.pw_dir).map(|d| std::ffi::OsString::from_vec(d.into_bytes()).into())
}

pub fn runtime_dir() -> Option<PathBuf> {
    env_dir("XDG_RUNTIME_DIR")
}

/// None when unreadable, so a missing file never equals a present one
pub fn file_stamp(p: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// "pid path" of the running screen recording; without XDG_RUNTIME_DIR in the state directory, never a shared /tmp
pub fn record_pid() -> PathBuf {
    record_pid_in(runtime_dir(), state_dir)
}

/// "pid recorder dir" of xcywm-game's recording: a file of its own, so neither recorder can make the other's unstoppable
pub fn game_record() -> PathBuf {
    record_pid().with_file_name(GAME_RECORD)
}
pub const RECORD: &str = "xcywm-record.pid";
pub const GAME_RECORD: &str = "xcywm-game-record";
pub fn record_pid_in(runtime: Option<PathBuf>, state: impl FnOnce() -> PathBuf) -> PathBuf {
    runtime.unwrap_or_else(state).join(RECORD)
}

/// Never the runtime dir as home: logout would drop settings and keys without a word.
pub fn home() -> PathBuf {
    home_from(env_dir("HOME"), || passwd_home(uid()))
}

pub fn uid() -> u32 {
    // SAFETY: getuid cannot fail and touches nothing
    unsafe { libc::getuid() }
}

/// free and all bytes of the file system `p` is on
pub fn disk_free(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs is plain integers, all zero is one; `c` is NUL-terminated and `s` is ours
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let bs = s.f_frsize as u64;
    Some((s.f_bavail as u64 * bs, s.f_blocks as u64 * bs))
}

fn home_from(env: Option<PathBuf>, passwd: impl FnOnce() -> Option<PathBuf>) -> PathBuf {
    env.or_else(|| passwd().filter(|d| d.is_absolute())).unwrap_or_else(|| PathBuf::from("/nonexistent"))
}
pub fn config_dir() -> PathBuf {
    env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}
pub fn state_dir() -> PathBuf {
    let d = env_dir("XDG_STATE_HOME").unwrap_or_else(|| home().join(".local/state")).join("xcywm");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn data_dir() -> PathBuf {
    env_dir("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
}
pub fn data_dirs() -> Vec<PathBuf> {
    let v = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&v).filter(|p| p.is_absolute()).collect()
}

pub fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub const OCR: &str = "tesseract-ocr"; // text recognition: on Void `tesseract` is a game, and the engine's program is renamed
pub fn find_exe(name: &str) -> Option<PathBuf> {
    find_exe_in(&std::env::var_os("PATH")?, name)
}
pub fn find_exe_in(path: &std::ffi::OsStr, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path).map(|d| d.join(name)).find(|p| is_executable(p))
}

pub fn cache_dir() -> PathBuf {
    env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache"))
}
/// one pair of matching quotes (" or ') off; an unpaired or a doubled one stays
pub fn unquote(v: &str) -> &str {
    ['"', '\''].iter().find_map(|q| v.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(v)
}

pub fn xdg_dir(key: &str) -> Option<PathBuf> {
    let t = std::fs::read_to_string(config_dir().join("user-dirs.dirs")).ok()?;
    user_dir_in(&t, key, &home())
}

/// a dir equal to home counts as unset
fn user_dir_in(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let prefix = format!("XDG_{key}_DIR=");
    text.lines().find_map(|l| {
        let v = l.strip_prefix(&prefix)?.trim();
        let v = unquote(v).replace("$HOME", &home.to_string_lossy());
        let p = PathBuf::from(&v);
        (!v.is_empty() && p.is_absolute() && p != home).then_some(p)
    })
}

pub fn pictures() -> PathBuf {
    xdg_dir("PICTURES").unwrap_or_else(|| home().join("Pictures"))
}

pub fn expand(p: &str) -> PathBuf {
    let p = p.trim();
    if p == "~" {
        return home();
    }
    p.strip_prefix("~/").map(|r| home().join(r)).unwrap_or_else(|| PathBuf::from(p))
}

/// /proc/self/mounts writes space, tab, newline and backslash as \040 \011 \012 \134
pub fn unoctal(s: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && (b'0'..=b'3').contains(&b[i + 1]) && b[i + 2..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    PathBuf::from(std::ffi::OsString::from_vec(out))
}

/// the device is compared by its real path (/dev/dm-3 and /dev/mapper/luks-... are one)
pub fn mount_point(dev: &str) -> Option<PathBuf> {
    let want = std::fs::canonicalize(dev).unwrap_or_else(|_| PathBuf::from(dev));
    let text = std::fs::read_to_string("/proc/self/mounts").ok()?;
    text.lines().find_map(|l| {
        let mut f = l.split(' ');
        let (src, at) = (f.next()?, f.next()?);
        let src = unoctal(src);
        (std::fs::canonicalize(&src).unwrap_or(src) == want).then(|| unoctal(at))
    })
}

pub fn pretty(p: &Path) -> String {
    let h = home();
    if p == h {
        return "~".into();
    }
    match p.strip_prefix(&h) {
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

pub fn file_label(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// "natural": file2 < file10, case-insensitive
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    // sorts call this thousands of times: no allocations
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let (mut i, mut j) = (0, 0);
    loop {
        match (a[i..].chars().next(), b[j..].chars().next()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (ei, ej) = (i + digits(&a[i..]), j + digits(&b[j..]));
                let (ta, tb) = (a[i..ei].trim_start_matches('0'), b[j..ej].trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then(ta.cmp(tb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                (i, j) = (ei, ej);
            }
            (Some(x), Some(y)) => {
                let (lx, ly) = (x.to_lowercase().next().unwrap_or(x), y.to_lowercase().next().unwrap_or(y));
                if lx != ly {
                    return lx.cmp(&ly);
                }
                (i, j) = (i + x.len_utf8(), j + y.len_utf8());
            }
        }
    }
}

/// Mode 0700 and always new: a pre-made directory in /tmp with links inside would redirect our writes.
pub fn private_tmp(name: &str) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let base = env_dir("XDG_RUNTIME_DIR").filter(|p| p.is_dir()).unwrap_or_else(std::env::temp_dir);
    let pid = std::process::id();
    let named = |seq| {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        base.join(format!("{name}-{pid}-{n:08x}-{seq}"))
    };
    fresh(named, |d| std::fs::DirBuilder::new().mode(0o700).create(d)).map(|(d, ())| d)
}

pub fn xcywm_dir() -> PathBuf {
    config_dir().join("xcywm")
}
pub fn shell_settings() -> PathBuf {
    xcywm_dir().join("shell.json")
}
pub fn module_settings(name: &str) -> PathBuf {
    xcywm_dir().join(format!("{name}.json"))
}

/// XCYWM_STYLE names another file (checks, one-off runs)
pub fn style_file() -> PathBuf {
    match std::env::var_os("XCYWM_STYLE") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => xcywm_dir().join("style.json"),
    }
}

/// only the keys that differ
pub fn style_app_file(app: &str) -> PathBuf {
    xcywm_dir().join(format!("style.{app}.json"))
}

/// after an update the running file is "... (deleted)": take the new one
pub fn self_exe() -> PathBuf {
    let Some(p) = std::fs::read_link("/proc/self/exe").ok().or_else(|| std::env::current_exe().ok()) else { return PathBuf::from("xcysh") };
    let s = p.to_string_lossy();
    PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s))
}

/// by argv[0]'s last part (and an argument); own processes only, no zombies
pub fn pids(exe: &str, arg: &str) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let Ok(rd) = std::fs::read_dir("/proc") else { return vec![] };
    let me = uid();
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        // /proc/PID is owned by the process's user
        .filter(|pid| std::fs::metadata(format!("/proc/{pid}")).is_ok_and(|m| m.uid() == me))
        .filter(|pid| {
            let c = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let mut parts = c.split(|b| *b == 0);
            let first = parts.next().unwrap_or_default();
            first.rsplit(|b| *b == b'/').next() == Some(exe.as_bytes()) && (arg.is_empty() || parts.any(|p| p == arg.as_bytes()))
        })
        .collect()
}

/// fstat after a non-blocking open: a FIFO or device cannot hang it
pub fn open_regular(p: &Path, max: u64) -> Option<std::fs::File> {
    open_regular_with(p, max, 0).map(|(f, _)| f)
}

fn open_regular_with(p: &Path, max: u64, flags: i32) -> Option<(std::fs::File, u64)> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | flags).open(p).ok()?;
    let m = f.metadata().ok()?;
    (m.is_file() && m.len() <= max).then_some((f, m.len()))
}

/// for paths a foreign process gave: /dev/zero, a fifo or a giant file cannot eat memory or hang
pub fn read_capped(p: &Path, max: u64) -> Option<Vec<u8>> {
    read_capped_with(p, max, 0)
}

/// O_NOFOLLOW: a link in a folder another user writes must not be read with our rights
pub fn read_capped_nofollow(p: &Path, max: u64) -> Option<Vec<u8>> {
    read_capped_with(p, max, libc::O_NOFOLLOW)
}

fn read_capped_with(p: &Path, max: u64, flags: i32) -> Option<Vec<u8>> {
    use std::io::Read;
    let (f, len) = open_regular_with(p, max, flags)?;
    let mut v = Vec::with_capacity(len as usize);
    f.take(max).read_to_end(&mut v).ok()?;
    Some(v)
}

/// once a day: drops files older than `days`, then the oldest down to `max_bytes`
pub fn tidy(dir: &Path, days: u64, max_bytes: u64) {
    use std::time::{Duration, SystemTime};
    let now = SystemTime::now();
    let stamp = dir.join(".tidy");
    let fresh = std::fs::symlink_metadata(&stamp)
        .and_then(|m| m.modified())
        .map(|t| now.duration_since(t).unwrap_or_default() < Duration::from_secs(86_400))
        .unwrap_or(false);
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    if fresh {
        return;
    }
    // a planted link is not followed
    {
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::OpenOptions::new().write(true).create(true).truncate(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(&stamp);
    }
    let old = now.checked_sub(Duration::from_secs(days.saturating_mul(86_400))).unwrap_or(SystemTime::UNIX_EPOCH);
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = vec![];
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() || e.file_name() == ".tidy" {
            continue;
        }
        let t = m.modified().unwrap_or(now);
        // a broken-off write (icons::thumb_tmp) never completes after a day
        let part = e.file_name().to_str().is_some_and(|n| n.ends_with(".part"));
        if t < old || (part && now.duration_since(t).unwrap_or_default() > Duration::from_secs(86_400)) {
            let _ = std::fs::remove_file(e.path());
        } else {
            kept.push((t, m.len(), e.path()));
        }
    }
    let mut total: u64 = kept.iter().map(|k| k.1).sum();
    kept.sort_by_key(|k| k.0);
    for (_, len, p) in kept {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}

pub fn user_name_of(uid: u32) -> Option<std::ffi::CString> {
    passwd_field(uid, |p| p.pw_name)
}

/// getpwuid_r: getpwuid's static buffer is shared by threads; None: no such user (K-18, F-56)
fn passwd_field(uid: u32, field: fn(&libc::passwd) -> *mut libc::c_char) -> Option<std::ffi::CString> {
    let mut buf = vec![0u8; 1024];
    loop {
        // SAFETY: passwd and result are ours; getpwuid_r writes strings only into `buf` (its length is passed) and sets `result` to
        // &pwd or null; the string is copied out before `buf` goes away
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: as above
        let rc = unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr() as *mut libc::c_char, buf.len(), &mut result) };
        if rc == libc::ERANGE && buf.len() < 1 << 20 {
            let n = buf.len() * 2;
            buf.resize(n, 0);
            continue;
        }
        let at = field(&pwd);
        if rc != 0 || result.is_null() || at.is_null() {
            return None;
        }
        // SAFETY: the field points into `buf`, NUL-terminated by getpwuid_r
        return Some(unsafe { std::ffi::CStr::from_ptr(at) }.to_owned());
    }
}

/// a missing file is "", an unreadable one an error: the caller writes it back
pub fn read_for_append(path: &Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        r => r,
    }
}

/// writes through a symlinked settings file (stow, dotfiles); a dangling link is created at its target
pub fn link_target(path: &Path) -> std::io::Result<PathBuf> {
    let mut cur = path.to_path_buf();
    for _ in 0..16 {
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => {
                let to = std::fs::read_link(&cur)?;
                cur.pop();
                cur.push(to);
            }
            _ => return Ok(cur),
        }
    }
    Err(std::io::Error::other(format!("too many levels of symbolic links: {}", path.display())))
}

/// follows links; unchanged text is not rewritten, an existing file keeps its mode, a new one gets 0600
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let target = link_target(path)?;
    let path = target.as_path();
    // only for a regular file: a FIFO would block
    let existing_meta = std::fs::symlink_metadata(path).ok().filter(|m| m.is_file());
    if let Some(ref m) = existing_meta {
        if m.len() == text.len() as u64 && read_capped_nofollow(path, m.len()).is_some_and(|b| b == text.as_bytes()) {
            return Ok(());
        }
    }
    replace_file(path, text.as_bytes(), existing_meta.map(|m| m.permissions()))
}

fn fresh<T>(name: impl Fn(u64) -> PathBuf, make: impl Fn(&Path) -> std::io::Result<T>) -> std::io::Result<(PathBuf, T)> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    for _ in 0..32 {
        let p = name(SEQ.fetch_add(1, Ordering::Relaxed));
        match make(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            made => return made.map(|t| (p, t)),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// a link at `path` is replaced, not followed: O_EXCL|O_NOFOLLOW temporary (0600 until `perm`), fsync of file and parent
pub fn replace_file(path: &Path, data: &[u8], perm: Option<std::fs::Permissions>) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(p) = dir {
        std::fs::create_dir_all(p)?;
    }
    let pid = std::process::id();
    let create = |p: &Path| std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(p);
    let (tmp, mut f) = fresh(|seq| path.with_file_name(format!(".tmp~{pid}-{seq}")), create)?;
    let write_res = f.write_all(data).and_then(|_| {
        if let Some(perm) = perm {
            f.set_permissions(perm)?;
        }
        f.sync_all()
    });
    drop(f);
    if let Err(e) = write_res.and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Ok(d) = std::fs::File::open(dir.unwrap_or(Path::new("."))) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Settings of the program `xcywm-NAME`; no file: the first run.
pub fn load_settings<T: serde::de::DeserializeOwned + serde::Serialize + Default>(name: &str) -> T {
    let p = module_settings(name);
    match std::fs::read_to_string(&p) {
        Ok(t) => {
            keep_unparsable(name, &p, &t);
            lenient_json(&t)
        }
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("xcywm-{name}: {}: {e}, defaults used", p.display());
            }
            T::default()
        }
    }
}

/// Text that is no JSON is kept as `.bad`, or the first settings change would overwrite a hand edit with the defaults.
fn keep_unparsable(name: &str, p: &Path, text: &str) {
    if text.trim().is_empty() || serde_json::from_str::<serde_json::Value>(text).is_ok() {
        return;
    }
    let bad = p.with_extension("json.bad");
    match write_atomic(&bad, text) {
        Ok(()) => eprintln!("xcywm-{name}: {} is not valid JSON, defaults used; the text is kept in {}", p.display(), bad.display()),
        Err(e) => eprintln!("xcywm-{name}: {} is not valid JSON and could not be backed up: {e}", p.display()),
    }
}

/// A bad key takes its default, not the whole file; unknown keys are skipped.
pub fn lenient_json<T: serde::de::DeserializeOwned + serde::Serialize + Default>(text: &str) -> T {
    if let Ok(v) = serde_json::from_str::<T>(text) {
        return v;
    }
    let Some(user) = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v.as_object().cloned()) else { return T::default() };
    let mut base = serde_json::to_value(T::default()).unwrap_or_default();
    for (k, x) in user {
        let mut one = base.clone();
        one[&k] = x.clone();
        if serde_json::from_value::<T>(one).is_ok() {
            base[&k] = x;
        } else {
            eprintln!("bad value for {k}, default used");
        }
    }
    serde_json::from_value(base).unwrap_or_default()
}
#[cfg(test)]
mod tests {
    #[test]
    fn without_a_home_nothing_is_written_to_the_runtime_dir() {
        let p = |s: &str| Some(std::path::PathBuf::from(s));
        assert_eq!(super::home_from(None, || p("rel")), std::path::PathBuf::from("/nonexistent"));
        assert_eq!(super::home_from(None, || p("/home/a")), std::path::PathBuf::from("/home/a"));
        assert_eq!(super::home_from(p("/h"), || unreachable!()), std::path::PathBuf::from("/h"));
    }
    use super::{file_stamp, natural, private_tmp, read_for_append, record_pid_in, tidy, user_name_of, write_atomic};
    use std::cmp::Ordering::*;
    #[test]
    fn a_file_that_cannot_be_read_is_not_empty_and_a_stamp_moves_with_the_file() {
        let d = private_tmp("read-test").unwrap();
        assert_eq!(read_for_append(&d.join("none")).unwrap(), "");
        std::fs::write(d.join("bin"), [0xff, 0xfe, b'x']).unwrap();
        assert!(read_for_append(&d.join("bin")).is_err());
        let f = d.join("a");
        assert_eq!(file_stamp(&f), None, "a missing file has none");
        std::fs::write(&f, b"x").unwrap();
        let first = file_stamp(&f);
        assert_eq!(first.map(|(_, n)| n), Some(1));
        std::fs::write(&f, b"xyz").unwrap();
        assert_ne!(file_stamp(&f), first, "the size changed");
        let _ = std::fs::remove_dir_all(&d);
    }
    /// xcyshot and the shell once chose differently without a runtime dir: the red dot never came
    #[test]
    fn the_recording_file_is_in_the_runtime_dir_or_the_state_dir_never_tmp() {
        let (rt, st) = (std::path::PathBuf::from("/run/user/1"), std::path::PathBuf::from("/home/u/.local/state/xcywm"));
        assert_eq!(record_pid_in(Some(rt), || st.clone()), std::path::Path::new("/run/user/1/xcywm-record.pid"));
        assert_eq!(record_pid_in(None, || st.clone()), st.join("xcywm-record.pid"));
    }
    #[test]
    fn unquote_takes_exactly_one_pair() {
        for (raw, want) in [("\"Papirus\"", "Papirus"), ("\"\"a\"\"", "\"a\""), ("run \"x\"", "run \"x\""), ("\"a", "\"a"), ("\"", "\"")] {
            assert_eq!(super::unquote(raw), want);
        }
    }
    #[test]
    fn user_dirs_take_one_pair_of_quotes() {
        let t = "XDG_PICTURES_DIR=\"$HOME/pics\"\nXDG_VIDEOS_DIR=\"\"/srv/vid\"\"\nXDG_MUSIC_DIR=\"/srv/mu\nXDG_DESKTOP_DIR=\"$HOME\"\n";
        let home = std::path::Path::new("/home/u");
        assert_eq!(super::user_dir_in(t, "PICTURES", home), Some("/home/u/pics".into()));
        assert_eq!(super::user_dir_in(t, "VIDEOS", home), None, "doubled quotes are not a path");
        assert_eq!(super::user_dir_in(t, "MUSIC", home), None, "an unpaired quote is not a path");
        assert_eq!(super::user_dir_in(t, "DESKTOP", home), None, "the home folder counts as unset");
    }
    #[test]
    fn mounts_are_read_with_their_octal_escapes() {
        for (raw, want) in [
            (r"/run/media/u/My\040Disk\040at\040home", "/run/media/u/My Disk at home"),
            (r"/mnt/a\134b\011c", "/mnt/a\\b\tc"),
            (r"/mnt/\777\04", r"/mnt/\777\04"),
        ] {
            assert_eq!(super::unoctal(raw), std::path::Path::new(want), "{raw}");
        }
        assert!(super::mount_point("/dev/nonexistent-xcywm").is_none());
    }
    #[test]
    fn natural_order() {
        let mut v = ["ep10.mkv", "Ep2.mkv", "ep1.mkv", "ep02b.mkv", "ёж 3", "ёж 20", "a"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["a", "ep1.mkv", "Ep2.mkv", "ep02b.mkv", "ep10.mkv", "ёж 3", "ёж 20"]);
        assert_eq!(natural("file007", "file7"), "file007".cmp("file7"));
        assert_eq!(natural("x99999999999999999999999", "x100000000000000000000000"), Less);
        assert_eq!(natural("A", "a"), Less);
    }
    #[test]
    fn tidy_ages_and_caps() {
        use std::time::{Duration, SystemTime};
        let d = private_tmp("tidy-test").unwrap();
        let put = |name: &str, len: usize, age_days: u64| {
            let p = d.join(name);
            std::fs::write(&p, vec![0u8; len]).unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(age_days * 86_400)).unwrap();
        };
        put("old", 10, 200);
        put("mid", 100, 50);
        put("new", 100, 1);
        put("x.123.part", 1, 2);
        std::fs::create_dir(d.join("sub")).unwrap();
        tidy(&d, 120, 150);
        assert!(!d.join("x.123.part").exists());
        assert!(!d.join("old").exists());
        assert!(!d.join("mid").exists());
        assert!(d.join("new").exists() && d.join("sub").is_dir());
        put("again", 10, 300);
        tidy(&d, 120, 150);
        assert!(d.join("again").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn write_atomic_is_whole_unique_and_leaves_nothing_behind() {
        let d = private_tmp("atomic-test").unwrap();
        let f = d.join("a/b/state.json");
        write_atomic(&f, "one").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one");
        write_atomic(&f, "one").unwrap();
        write_atomic(&f, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        let left: Vec<_> = std::fs::read_dir(f.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, vec!["state.json".to_string()], "left: {left:?}");
        // no shared temporary name
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let f = f.clone();
                std::thread::spawn(move || {
                    for n in 0..20 {
                        write_atomic(&f, &format!("writer {i} round {n} {}", "x".repeat(4000))).unwrap();
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.starts_with("writer ") && t.ends_with(&"x".repeat(4000)), "torn: {}", &t[..t.len().min(40)]);
        let left = std::fs::read_dir(f.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "temporary files left behind");
        let longest = d.join("n".repeat(255));
        write_atomic(&longest, "one").expect("the temporary name does not grow with the name");
        let dd = d.join("a/dir");
        std::fs::create_dir_all(dd.join("inside")).unwrap();
        assert!(write_atomic(&dd, "x").is_err());
        let names: Vec<_> = std::fs::read_dir(d.join("a")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().all(|n| !n.contains(".tmp~")), "left: {names:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_user_id_gives_a_name_and_nonsense_gives_none() {
        // SAFETY: getuid has no arguments and cannot fail
        let me = user_name_of(unsafe { libc::getuid() }).expect("the current user is in the passwd database");
        assert!(!me.to_bytes().is_empty());
        assert_eq!(user_name_of(0).map(|n| n.to_bytes().to_vec()), Some(b"root".to_vec()));
        assert!(user_name_of(4_000_000_123).is_none());
        // the old getpwuid shared one buffer
        let hs: Vec<_> = (0..8)
            .map(|_| {
                std::thread::spawn(|| (user_name_of(0).unwrap().to_bytes().to_vec(), unsafe { user_name_of(libc::getuid()) }.unwrap().to_bytes().to_vec()))
            })
            .collect();
        for h in hs {
            let (a, b) = h.join().unwrap();
            assert_eq!(a, b"root");
            assert!(!b.is_empty());
        }
    }
    #[test]
    fn write_atomic_writes_through_a_symlink_and_keeps_a_private_mode() {
        use std::os::unix::fs::PermissionsExt;
        let d = private_tmp("atomic-link").unwrap();
        let real = d.join("repo/shell.json");
        write_atomic(&real, "{}\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = d.join("shell.json");
        std::os::unix::fs::symlink("repo/shell.json", &link).unwrap();
        write_atomic(&link, "{\"a\":1}\n").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link must stay a link");
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "{\"a\":1}\n");
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        let dangling = d.join("new.json");
        std::os::unix::fs::symlink("repo/new.json", &dangling).unwrap();
        write_atomic(&dangling, "x").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("repo/new.json")).unwrap(), "x");
        let a = d.join("loop");
        std::os::unix::fs::symlink("loop", &a).unwrap();
        assert!(write_atomic(&a, "x").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn write_atomic_bare_and_mode() {
        use std::os::unix::fs::PermissionsExt;
        let d = private_tmp("atomic-test").unwrap();
        let p = d.join("secret.json");
        super::write_atomic(&p, "{}\n").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        super::write_atomic(&p, "{\"a\":1}\n").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o644);
        // create_dir_all("") must not fail
        let prev = std::env::current_dir().unwrap();
        std::env::set_current_dir(&d).unwrap();
        let res = super::write_atomic(std::path::Path::new("bare.txt"), "ok");
        let _ = std::env::set_current_dir(&prev);
        res.unwrap();
        assert_eq!(std::fs::read_to_string(d.join("bare.txt")).unwrap(), "ok");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_settings_file_with_a_syntax_error_is_kept_before_defaults_overwrite_it() {
        let d = private_tmp("cfg-bad-test").unwrap();
        super::keep_unparsable("x", &d.join("shot.json"), "{\"zoom\": 3,, }");
        assert_eq!(std::fs::read_to_string(d.join("shot.json.bad")).unwrap(), "{\"zoom\": 3,, }");
        super::keep_unparsable("x", &d.join("ok.json"), "{\"zoom\": 3}");
        assert!(!d.join("ok.json.bad").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
