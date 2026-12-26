//! The launcher's actions. oxcyde's launcher finds what a program lists in `integrations/*.json` (`~/.config/xcywm/integrations/` or
//! `$XDG_DATA_DIRS/xcywm/integrations/`): type "market" or "evevoid" and the actions appear, each running `evevoid open CODE`, which the
//! running evevoid takes over (one instance) or which starts it. One action per module of the registry, plus the look, the xcyOS page and the switch of the background.
//!
//! The limits are the shell's (`shell/src/integrations.rs`): `api` 1, an id of a-z 0-9 - _, a title of at most 80 characters, at most 64
//! actions of at most 32 arguments, a file of at most 64 KB. `tests/hooks.rs` runs the shell's own loader over this text.

use evo_core::{Group, MODULES};

pub const ID: &str = "evevoid";
/// the shell shows nothing from a manifest whose `requires` program is not on PATH
pub const REQUIRES: &str = "evevoid";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub title: String,
    pub keywords: String,
    /// one of the shell's 7x7 icons
    pub icon: &'static str,
    pub command: Vec<String>,
}

fn icon_of(g: Option<Group>) -> &'static str {
    match g {
        None => "leaf",
        Some(Group::Ops) => "gauge",
        Some(Group::Market) => "chart",
        Some(Group::Industry) => "gear",
        Some(Group::Intel) => "net",
        Some(Group::War) => "bolt",
        Some(Group::You) => "user",
    }
}

fn open(what: &str) -> Vec<String> {
    ["evevoid", "open", what].map(String::from).to_vec()
}

pub fn actions() -> Vec<Action> {
    let mut v: Vec<Action> = MODULES
        .iter()
        .map(|m| {
            let mut kw = vec![m.code.to_lowercase()];
            kw.extend(m.aliases.iter().map(|a| a.to_lowercase()));
            kw.push(m.desc.replace('·', " "));
            kw.push("eve online".into());
            Action {
                title: format!("evevoid · {}", m.name),
                keywords: kw.join(" ").split_whitespace().collect::<Vec<_>>().join(" "),
                icon: icon_of(m.group),
                command: open(m.code),
            }
        })
        .collect();
    v.push(Action {
        title: "evevoid · Look: style and theme".into(),
        keywords: "look style theme palette modern terminal pixel appearance".into(),
        icon: "image",
        command: open("look"),
    });
    v.push(Action {
        title: "evevoid · xcyOS integration".into(),
        keywords: "xcyos hooks tray notifications launcher bar widget autostart doctor".into(),
        icon: "gear",
        command: open("xcyos"),
    });
    v.push(Action {
        title: "evevoid · Background: drifting glyphs on or off".into(),
        keywords: "background backdrop glyphs drift animated field wallpaper toggle switch".into(),
        icon: "mosaic",
        command: ["evevoid", "bg", "toggle"].map(String::from).to_vec(),
    });
    v
}

fn s(x: &str) -> String {
    serde_json::to_string(x).expect("a string is JSON")
}

pub fn text() -> String {
    let mut out = String::new();
    out.push_str(&format!("{{\n  \"api\": 1,\n  \"id\": {},\n  \"name\": \"evevoid\",\n  \"requires\": {},\n  \"actions\": [\n", s(ID), s(REQUIRES)));
    let acts = actions();
    for (i, a) in acts.iter().enumerate() {
        let cmd: Vec<String> = a.command.iter().map(|c| s(c)).collect();
        out.push_str(&format!(
            "    {{ \"title\": {}, \"keywords\": {}, \"icon\": {}, \"command\": [{}] }}{}\n",
            s(&a.title),
            s(&a.keywords),
            s(a.icon),
            cmd.join(", "),
            if i + 1 < acts.len() { "," } else { "" }
        ));
    }
    out.push_str("  ]\n}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_keeps_the_shells_limits() {
        let t = text();
        assert!(t.len() <= 65_536, "{} bytes", t.len());
        let acts = actions();
        assert!(acts.len() <= 64, "{}", acts.len());
        assert_eq!(acts.len(), MODULES.len() + 3);
        for a in &acts {
            assert!(!a.title.trim().is_empty() && a.title.chars().count() <= 80, "{}", a.title);
            assert!(!a.command.is_empty() && a.command.len() <= 32 && !a.command[0].is_empty());
        }
        let v: serde_json::Value = serde_json::from_str(&t).expect("valid JSON");
        assert_eq!(v["api"], 1);
        assert!(v["id"].as_str().unwrap().chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'));
    }

    #[test]
    fn every_action_opens_something_the_command_line_knows() {
        for a in actions() {
            let (verb, what) = (&a.command[1], &a.command[2]);
            match verb.as_str() {
                "open" => assert!(matches!(what.as_str(), "look" | "xcyos") || evo_core::resolve_command(what).is_some(), "{what}"),
                // the switch: a word `evevoid bg` takes
                "bg" => assert!(evo_core::Switch::of(what).is_some(), "{what}"),
                other => panic!("{other}: not a command of evevoid"),
            }
        }
    }

    #[test]
    fn the_launcher_finds_a_module_by_what_a_person_types() {
        let acts = actions();
        let finds = |q: &str| acts.iter().any(|a| a.title.to_lowercase().contains(q) || a.keywords.contains(q));
        for q in ["market", "evevoid", "star map", "chart", "tritanium"].iter().take(4) {
            assert!(finds(q), "{q}");
        }
    }
}
