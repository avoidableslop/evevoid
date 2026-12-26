//! The module registry and the command grammar: a port of eve's `src/lib/modules.ts`. A command is a code or an alias, a prefix of one, or
//! a piece of a module's name, followed by an argument that is passed on untouched (`MKT TRITANIUM`). The table is generated from the web
//! app (`tools/gen-modules.mjs`) and `tests/parity.rs` replays 1,688 commands through eve's own functions to prove the answers agree.

pub use crate::table::{GROUPS, MODULES};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Ops,
    Market,
    Industry,
    Intel,
    War,
    You,
}

impl Group {
    /// what the home grid and the manual call the group
    pub fn label(self) -> &'static str {
        GROUPS.iter().find(|(g, _)| *g == self).map(|(_, l)| *l).unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Module {
    pub code: &'static str,
    pub name: &'static str,
    pub path: &'static str,
    pub desc: &'static str,
    pub aliases: &'static [&'static str],
    pub group: Option<Group>,
    /// one of the curated nine in the top rail
    pub nav: bool,
    /// needs an operator session: unsigned visitors get the gate
    pub auth: bool,
}

/// `s.split(/\s+/)` of a trimmed string; the empty string has one empty word, as in the original
fn words(s: &str) -> Vec<&str> {
    let t = s.trim();
    if t.is_empty() { vec![""] } else { t.split_whitespace().collect() }
}

fn starts(m: &Module, code: &str) -> bool {
    m.code.starts_with(code) || m.aliases.iter().any(|a| a.starts_with(code))
}

/// the module a typed command means and the argument that came with it; `None` when it means none, or more than one
pub fn resolve_command(raw: &str) -> Option<(&'static Module, String)> {
    let parts = words(raw);
    if parts[0].is_empty() {
        return None;
    }
    let code = parts[0].to_uppercase();
    let arg = parts[1..].join(" ");
    if let Some(m) = MODULES.iter().find(|m| m.code == code || m.aliases.iter().any(|a| *a == code)) {
        return Some((m, arg));
    }
    // a prefix of a code or of an alias, when it is only one module's
    let uniq: Vec<&Module> = MODULES.iter().filter(|m| starts(m, &code)).collect();
    if uniq.len() == 1 {
        return Some((uniq[0], arg));
    }
    // a name that contains it, when it is only one module's
    if uniq.is_empty() {
        let named: Vec<&Module> = MODULES.iter().filter(|m| m.name.to_uppercase().contains(&code)).collect();
        if named.len() == 1 {
            return Some((named[0], arg));
        }
    }
    None
}

/// the pages that belong to the app and not to eve's registry
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppPage {
    /// style, theme and the background
    Look,
    /// the xcyOS integration page: which hooks are installed and live
    Xcyos,
}

/// the app page a typed command names, by its first word
pub fn app_page(raw: &str) -> Option<AppPage> {
    match words(raw)[0].to_uppercase().as_str() {
        "LOOK" | "THEME" | "STYLE" | "SETTINGS" | "PREFS" => Some(AppPage::Look),
        "XCYOS" | "HOOKS" | "INTEGRATION" => Some(AppPage::Xcyos),
        _ => None,
    }
}

/// how a switch is thrown
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    Toggle,
}

impl Switch {
    /// the state after it is thrown
    pub fn apply(self, now: bool) -> bool {
        match self {
            Switch::On => true,
            Switch::Off => false,
            Switch::Toggle => !now,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Switch::On => "on",
            Switch::Off => "off",
            Switch::Toggle => "toggle",
        }
    }

    pub fn of(word: &str) -> Option<Switch> {
        match word.to_uppercase().as_str() {
            "ON" | "1" | "TRUE" | "YES" => Some(Switch::On),
            "OFF" | "0" | "FALSE" | "NO" => Some(Switch::Off),
            "TOGGLE" | "FLIP" => Some(Switch::Toggle),
            _ => None,
        }
    }
}

/// something a typed command does to the app instead of showing a page
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppAction {
    /// the animated backdrop: `BG`, `BG ON`, `BACKGROUND OFF`; with no word it flips
    Background(Switch),
}

/// the action a typed command is, when it is exactly one: a first word and at most one more, which has to be a switch
pub fn app_action(raw: &str) -> Option<AppAction> {
    let parts = words(raw);
    match parts[0].to_uppercase().as_str() {
        "BG" | "BACKGROUND" | "BACKDROP" => match parts.len() {
            1 => Some(AppAction::Background(Switch::Toggle)),
            2 => Switch::of(parts[1]).map(AppAction::Background),
            _ => None,
        },
        _ => None,
    }
}

/// the modules a half-typed command could mean, best first: an exact code or alias, then prefixes, then names
pub fn search_modules(raw: &str) -> Vec<&'static Module> {
    let q = raw.trim().to_uppercase();
    if q.is_empty() {
        return MODULES.iter().collect();
    }
    let code = words(&q)[0].to_string();
    let rank = |m: &Module| -> u8 {
        if m.code == code || m.aliases.iter().any(|a| *a == code) {
            0
        } else if starts(m, &code) {
            1
        } else {
            2
        }
    };
    let mut hits: Vec<&Module> = MODULES.iter().filter(|m| starts(m, &code) || m.name.to_uppercase().contains(&code)).collect();
    // stable, so ties keep the registry's order
    hits.sort_by_key(|m| rank(m));
    hits
}

/// the module a path belongs to: the longest path prefix wins, so `/market` and its `?view=` tabs are MKT. Home and unknown paths: none.
pub fn module_at(pathname: &str) -> Option<&'static Module> {
    let trimmed = pathname.trim_end_matches('/');
    let path = if trimmed.is_empty() { "/" } else { trimmed };
    if path == "/" {
        return None;
    }
    let mut best: Option<&Module> = None;
    let mut best_len = 0;
    for m in MODULES {
        let base = m.path.split('?').next().unwrap_or("");
        if base == "/" {
            continue;
        }
        let inside = path == base || (path.starts_with(base) && path[base.len()..].starts_with('/'));
        if inside && base.len() > best_len {
            best = Some(m);
            best_len = base.len();
        }
    }
    best
}

/// the group a module's colour and heading come from; the home page and the manual have none
pub fn domain_of(m: Option<&Module>) -> Option<Group> {
    m.and_then(|m| m.group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_pages_are_named_by_their_first_word_and_shadow_no_module() {
        assert_eq!(app_page("look"), Some(AppPage::Look));
        assert_eq!(app_page("  Theme noir"), Some(AppPage::Look));
        assert_eq!(app_page("xcyos"), Some(AppPage::Xcyos));
        assert_eq!(app_page("MKT TRITANIUM"), None);
        assert_eq!(app_page(""), None);
    }

    #[test]
    fn a_background_command_is_a_word_and_at_most_one_switch() {
        use AppAction::Background as Bg;
        assert_eq!(app_action("bg"), Some(Bg(Switch::Toggle)));
        assert_eq!(app_action("  BG   on "), Some(Bg(Switch::On)));
        assert_eq!(app_action("background off"), Some(Bg(Switch::Off)));
        assert_eq!(app_action("Backdrop toggle"), Some(Bg(Switch::Toggle)));
        assert_eq!(app_action("bg 1"), Some(Bg(Switch::On)));
        assert_eq!(app_action("bg 0"), Some(Bg(Switch::Off)));
        assert_eq!(app_action("bg maybe"), None, "a word that is no switch is no command");
        assert_eq!(app_action("bg on please"), None, "nor is one with more words than it takes");
        assert_eq!(app_action("bgx"), None);
        assert_eq!(app_action("MKT"), None);
        assert_eq!(app_action(""), None);
        for (sw, now, then) in [
            (Switch::On, false, true),
            (Switch::On, true, true),
            (Switch::Off, true, false),
            (Switch::Off, false, false),
            (Switch::Toggle, true, false),
            (Switch::Toggle, false, true),
        ] {
            assert_eq!(sw.apply(now), then, "{sw:?} on {now}");
        }
        assert!(["on", "off", "toggle"].iter().all(|w| Switch::of(w).is_some_and(|s| s.word() == *w)), "the words round-trip");
        for w in ["LOOK", "THEME", "STYLE", "SETTINGS", "PREFS", "XCYOS", "HOOKS", "INTEGRATION"] {
            assert!(MODULES.iter().all(|m| m.code != w && !m.aliases.contains(&w)), "{w} is a module's code or alias");
        }
    }

    #[test]
    fn the_registry_is_eves_thirty_nine_modules_with_unique_codes() {
        assert_eq!(MODULES.len(), 39);
        let mut codes: Vec<&str> = MODULES.iter().map(|m| m.code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 39);
        assert_eq!(MODULES.iter().filter(|m| m.nav).count(), 9, "the curated nine of the top rail");
    }

    #[test]
    fn commands_resolve_as_the_web_app_does() {
        let r = |q: &str| resolve_command(q).map(|(m, a)| (m.code, a));
        assert_eq!(r("mkt tritanium"), Some(("MKT", "tritanium".to_string())));
        assert_eq!(r("MAP   JITA "), Some(("MAP", "JITA".to_string())));
        assert_eq!(r("market"), Some(("MKT", String::new())), "an alias");
        assert_eq!(r("reproc"), Some(("REPROC", String::new())));
        assert_eq!(r(""), None);
        assert_eq!(r("zzz"), None);
        assert_eq!(r("c"), None, "more than one module starts with it");
    }

    #[test]
    fn the_argument_keeps_what_was_typed() {
        let (m, arg) = resolve_command("kill Goons  Of   War").unwrap();
        assert_eq!((m.code, arg.as_str()), ("KILL", "Goons Of War"));
    }

    #[test]
    fn a_path_belongs_to_its_longest_module() {
        assert_eq!(module_at("/market?view=eco").map(|m| m.code), None, "a query string is not part of a pathname");
        assert_eq!(module_at("/market").map(|m| m.code), Some("MKT"));
        assert_eq!(module_at("/market/anything").map(|m| m.code), Some("MKT"));
        assert_eq!(module_at("/"), None);
        assert_eq!(module_at("/marketing"), None);
    }
}
