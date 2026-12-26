//! What is chosen, and where it came from.

use std::path::Path;

use evo_theme::{Settings, look::merge};
use serde_json::{Map, Value};

use crate::paths;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// the shell's `style.json` (and `style.evevoid.json` over it)
    Oxcyde,
    /// evevoid's own `look.json`, or the defaults when there is none
    Own,
}

/// evevoid's own record: whether to follow oxcyde, what to use when not, and whether the animated backdrop is wanted. The backdrop is
/// evevoid's alone (oxcyde's style files have no key for it), so switching it never ends following.
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub follow: bool,
    pub background: bool,
    pub own: Settings,
}

impl Default for Store {
    fn default() -> Store {
        Store { follow: true, background: true, own: Settings::default() }
    }
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

impl Store {
    pub fn load() -> Store {
        Store::from_value(read_json(&paths::own_look()).as_ref())
    }
    pub fn from_value(v: Option<&Value>) -> Store {
        let Some(v) = v else { return Store::default() };
        Store {
            follow: v.get("follow").and_then(Value::as_bool).unwrap_or(true),
            background: v.get("background").and_then(Value::as_bool).unwrap_or(true),
            own: Settings::from_value(v),
        }
    }
    pub fn to_value(&self) -> Value {
        let mut v = self.own.to_value();
        if let Some(m) = v.as_object_mut() {
            m.insert("follow".into(), self.follow.into());
            m.insert("background".into(), self.background.into());
        }
        v
    }
    pub fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.to_value()).map_err(std::io::Error::other)? + "\n";
        paths::write_atomic(&paths::own_look(), &text)
    }

    /// the look in force and its source: oxcyde's files when they exist and are followed, else the person's own
    pub fn effective(&self) -> (Settings, Source) {
        match (self.follow, oxcyde()) {
            (true, Some(s)) => (s, Source::Oxcyde),
            _ => (self.own.clone(), Source::Own),
        }
    }
}

/// `style.json` (else `shell.json`, as xcywm-px does) with `style.evevoid.json` merged over it; None when oxcyde has written nothing
pub fn oxcyde() -> Option<Settings> {
    let shared = read_json(&paths::style_file()).or_else(|| read_json(&paths::shell_settings()))?;
    let mut map = match shared {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    if let Some(Value::Object(own)) = read_json(&paths::style_app_file()) {
        merge(&mut map, own);
    }
    Some(Settings::from_value(&Value::Object(map)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_theme::Kind;

    fn with_home<R>(f: impl FnOnce(&Path) -> R) -> R {
        let d = tempfile::tempdir().expect("a temporary folder");
        f(d.path())
    }

    #[test]
    fn nothing_on_disk_is_the_defaults_and_follows() {
        let s = Store::from_value(None);
        assert!(s.follow);
        assert_eq!(s.own, Settings::default());
    }

    #[test]
    fn the_record_keeps_follow_and_the_choices() {
        let mut s = Store { follow: false, background: false, own: Settings { kind: Kind::Pixel, palette: "moss".into(), ..Settings::default() } };
        s.own.light = Some(true);
        let back = Store::from_value(Some(&s.to_value()));
        assert_eq!(back, s);
        assert!(!back.background, "off is remembered");
    }

    #[test]
    fn the_backdrop_is_wanted_until_it_is_said_it_is_not() {
        assert!(Store::default().background);
        assert!(Store::from_value(None).background);
        assert!(Store::from_value(Some(&serde_json::json!({"preset": "pixel"}))).background, "a file from before the key");
        assert!(Store::from_value(Some(&serde_json::json!({"background": "no"}))).background, "a wrong kind takes the default");
        assert!(!Store::from_value(Some(&serde_json::json!({"background": false}))).background);
        let on = Store { background: true, ..Store::default() };
        assert_eq!(on.to_value()["background"], true);
    }

    #[test]
    fn a_file_is_replaced_whole_and_no_temporary_is_left_behind() {
        with_home(|d| {
            let p = d.join("sub").join("look.json");
            paths::write_atomic(&p, "{\"a\":1}\n").unwrap();
            paths::write_atomic(&p, "{\"a\":2}\n").unwrap();
            assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":2}\n");
            let left: Vec<_> = std::fs::read_dir(p.parent().unwrap()).unwrap().flatten().map(|e| e.file_name()).collect();
            assert_eq!(left.len(), 1, "{left:?}");
        });
    }
}
