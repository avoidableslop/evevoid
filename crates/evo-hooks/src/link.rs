//! Links into the app. Three spellings mean the same thing and all of them end up as a command for the command line, so the grammar (and its
//! 1,688-command parity test) is the one place that decides what a link opens:
//!
//! * `evevoid://open/MKT%20TRITANIUM`, `evevoid://MAP`: the scheme the desktop entry claims
//! * `https://eve.xcy.cx/market?q=Tritanium`: a page of the live site opens its twin in the app
//! * `MKT TRITANIUM`: a plain command, as typed
//!
//! Anything else (another scheme, another host, control characters) opens nothing.

use evo_core::{MODULES, app_page, module_at, resolve_command};

use crate::{REPO, SCHEME, SITE, SITE_HOST};

const MAX_LEN: usize = 300;

/// `%XX` and, in a query, `+` for a space; `None` for a bad escape or text that is not UTF-8
fn decode(s: &str, plus: bool) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let h = b.get(i + 1..i + 3)?;
                let v = u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()?;
                out.push(v);
                i += 3;
            }
            b'+' if plus => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for c in s.bytes() {
        if c.is_ascii_alphanumeric() || b"-._~".contains(&c) {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

/// whether the app's command line knows what this says: one of its own pages, or a module
pub fn accepts(command: &str) -> bool {
    app_page(command).is_some() || resolve_command(command).is_some()
}

/// the command a link, a site URL or a typed command stands for; a command the app would not understand is not one
pub fn command_of(arg: &str) -> Option<String> {
    spell(arg).filter(|c| accepts(c))
}

fn spell(arg: &str) -> Option<String> {
    let arg = arg.trim();
    if arg.is_empty() || arg.len() > MAX_LEN || arg.chars().any(char::is_control) {
        return None;
    }
    let lower = arg.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix(&format!("{SCHEME}:")) {
        // keep the original case of what follows the scheme: module codes are matched without case, an argument is passed on as written
        let rest = &arg[arg.len() - rest.len()..];
        let rest = rest.strip_prefix("//").unwrap_or(rest);
        let rest = rest.strip_prefix("open/").unwrap_or(rest);
        let cmd = decode(rest, false)?;
        let cmd = cmd.trim();
        if cmd.is_empty() || cmd.chars().any(char::is_control) {
            return None;
        }
        return Some(cmd.to_string());
    }
    if let Some(rest) = lower.strip_prefix("https://") {
        let rest = &arg[arg.len() - rest.len()..];
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        if !rest[..end].eq_ignore_ascii_case(SITE_HOST) {
            return None;
        }
        let tail = rest[end..].split('#').next().unwrap_or("");
        let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
        let path = decode(if path.is_empty() { "/" } else { path }, false)?;
        // the site's front page is the home page; any other path is a module's or nothing
        let m = if path.trim_end_matches('/').is_empty() { MODULES.iter().find(|m| m.code == "HOME")? } else { module_at(&path)? };
        let q = query.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == "q").and_then(|(_, v)| decode(v, true)).unwrap_or_default();
        let q = q.trim();
        return Some(if q.is_empty() { m.code.to_string() } else { format!("{} {q}", m.code) });
    }
    if lower.contains("://") {
        return None;
    }
    Some(arg.to_string())
}

/// the same page on the live site, for "open on eve.xcy.cx"
pub fn site_url(code: &str, arg: &str) -> String {
    let path = resolve_command(code).map_or("/", |(m, _)| m.path);
    let arg = arg.trim();
    if arg.is_empty() {
        format!("{SITE}{path}")
    } else {
        let sep = if path.contains('?') { '&' } else { '?' };
        format!("{SITE}{path}{sep}q={}", encode(arg))
    }
}

/// the `evevoid://` link of a command, what the live site puts behind its "open in evevoid" buttons
pub fn app_url(command: &str) -> String {
    format!("{SCHEME}://open/{}", encode(command.trim()))
}

/// whether this is an address of ours: the live site or the repository, whole-host and over https
pub fn is_ours(url: &str) -> bool {
    let ok = |base: &str| url == base || url.strip_prefix(base).is_some_and(|rest| rest.starts_with(['/', '?', '#']));
    !url.chars().any(|c| c.is_control() || c.is_whitespace()) && (ok(SITE) || ok(REPO))
}

/// opens one of our own addresses in the person's browser (`xdg-open`); anything else is refused, so a link in a request can never start a program
pub fn open_in_browser(url: &str) -> Result<(), String> {
    if !is_ours(url) {
        return Err(format!("not an address of evevoid: {url}"));
    }
    let mut child = std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_spellings_of_one_module_agree() {
        for a in ["MKT", "evevoid://open/MKT", "evevoid://MKT", "EVEVOID://open/mkt", "https://eve.xcy.cx/market", "https://EVE.xcy.cx/market#top"] {
            let c = command_of(a).unwrap_or_else(|| panic!("{a}"));
            assert_eq!(resolve_command(&c).map(|(m, _)| m.code), Some("MKT"), "{a} -> {c}");
        }
    }

    #[test]
    fn an_argument_survives_every_spelling() {
        assert_eq!(command_of("evevoid://open/MKT%20TRITANIUM").as_deref(), Some("MKT TRITANIUM"));
        assert_eq!(command_of("https://eve.xcy.cx/market?q=Tritanium").as_deref(), Some("MKT Tritanium"));
        assert_eq!(command_of("https://eve.xcy.cx/market?x=1&q=Zydrine+Crystal").as_deref(), Some("MKT Zydrine Crystal"));
        assert_eq!(command_of("MKT TRITANIUM").as_deref(), Some("MKT TRITANIUM"));
    }

    #[test]
    fn what_is_not_ours_opens_nothing() {
        for a in [
            "",
            "   ",
            "https://example.com/market",
            "https://eve.xcy.cx.evil.example/market",
            "https://eve.xcy.cx@evil.example/market",
            "http://eve.xcy.cx/market",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "evevoid://open/%ZZ",
            "evevoid://open/%FF%FE",
            "evevoid://open/%0A",
            "https://eve.xcy.cx/no-such-page",
            "ssh://eve.xcy.cx/market",
            "javascript",
            "zzz nonsense",
        ] {
            assert_eq!(command_of(a), None, "{a:?}");
        }
        assert_eq!(command_of(&"x".repeat(301)), None);
    }

    #[test]
    fn a_site_url_and_an_app_url_round_trip() {
        for m in evo_core::MODULES {
            let url = site_url(m.code, "");
            let back = command_of(&url);
            // a module whose path carries a query (ECO is /market?view=eco) shares its page with another: it must still open some module
            assert!(back.is_some(), "{} {url}", m.code);
            let cmd = format!("{} Tritanium Isogen", m.code);
            assert_eq!(command_of(&app_url(&cmd)).as_deref(), Some(cmd.as_str()), "{}", m.code);
        }
    }

    #[test]
    fn only_our_own_addresses_are_opened_in_a_browser() {
        for ok in [
            crate::NATIVE_PAGE,
            "https://eve.xcy.cx",
            "https://eve.xcy.cx/market?q=Tritanium",
            crate::REPO,
            "https://github.com/avoidableslop/evevoid/releases",
        ] {
            assert!(is_ours(ok), "{ok}");
        }
        for no in [
            "https://eve.xcy.cx.evil.example/",
            "https://eve.xcy.cx@evil.example/",
            "http://eve.xcy.cx/",
            "file:///etc/passwd",
            "-x",
            "https://eve.xcy.cx/ --new-window",
            "https://github.com/avoidableslop/evevoid-evil",
            "",
        ] {
            assert!(!is_ours(no), "{no:?}");
            assert!(open_in_browser(no).is_err());
        }
    }

    #[test]
    fn the_site_host_is_matched_whole() {
        assert_eq!(command_of("https://eve.xcy.cx").as_deref(), Some("HOME"));
        assert_eq!(command_of("https://eve.xcy.cx/").as_deref(), Some("HOME"));
        assert_eq!(command_of("evevoid://open/xcyos").as_deref(), Some("xcyos"), "the app's own pages are links too");
        assert!(command_of("https://eve.xcy.cx:443/market").is_none(), "a port is not the site");
    }
}
