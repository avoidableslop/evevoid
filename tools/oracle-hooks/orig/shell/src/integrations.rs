// programs give the launcher actions by manifest file, not by code here
use std::path::PathBuf;
pub const API: u64 = 1;
const MAX_ACTIONS: usize = 64;
const MAX_TITLE: usize = 80;
const MAX_ARGV: usize = 32;
const MAX_FILES: usize = 64;
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub from: String,
    pub title: String,
    pub keywords: String,
    pub icon: String,
    pub command: Vec<String>,
    /// Russian titles, translated when shown; foreign ones as written
    pub builtin: bool,
}

#[derive(Default, Debug)]
pub struct Registry {
    pub actions: Vec<Action>,
    /// "file: reason"; empty: all fine
    pub problems: Vec<String>,
}

pub fn dirs() -> Vec<PathBuf> {
    let mut v = vec![xcywm_px::paths::config_dir().join("xcywm/integrations")];
    // an empty or effectively empty XDG_DATA_DIRS counts as unset (the system manifests of packages do not vanish)
    v.extend(xcywm_px::paths::data_dirs().into_iter().map(|d| d.join("xcywm/integrations")));
    v
}

fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// pure: the caller checks `requires`
pub fn parse(text: &str, builtin: bool) -> Result<(String, Option<String>, Vec<Action>), String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let api = v.get("api").and_then(|x| x.as_u64()).ok_or("no \"api\" number")?;
    if api != API {
        return Err(format!("api {api}, this shell speaks {API}"));
    }
    let id = v.get("id").and_then(|x| x.as_str()).filter(|s| id_ok(s)).ok_or("\"id\" must be 1-40 characters of a-z 0-9 - _")?.to_string();
    let requires = v.get("requires").and_then(|x| x.as_str()).map(|s| s.to_string());
    let list = v.get("actions").and_then(|x| x.as_array()).ok_or("no \"actions\" list")?;
    if list.len() > MAX_ACTIONS {
        return Err(format!("{} actions, at most {MAX_ACTIONS}", list.len()));
    }
    let mut out = vec![];
    for (i, a) in list.iter().enumerate() {
        let title = a.get("title").and_then(|x| x.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()).ok_or(format!("action {}: no title", i + 1))?;
        if title.chars().count() > MAX_TITLE {
            return Err(format!("action {}: title longer than {MAX_TITLE} characters", i + 1));
        }
        // a non-string element rejects the action instead of silently changing its arguments
        let command: Vec<String> = a
            .get("command")
            .and_then(|x| x.as_array())
            .and_then(|c| c.iter().map(|s| s.as_str().map(|s| s.to_string())).collect::<Option<Vec<String>>>())
            .filter(|c: &Vec<String>| !c.is_empty() && c.len() <= MAX_ARGV && !c[0].is_empty() && !c[0].contains(['\n', '\0']))
            .ok_or(format!("action {}: \"command\" must be a list of 1-{MAX_ARGV} strings, the first one the program", i + 1))?;
        out.push(Action {
            from: id.clone(),
            title: title.to_string(),
            keywords: a.get("keywords").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            icon: a.get("icon").and_then(|x| x.as_str()).unwrap_or("gear").to_string(),
            command,
            builtin,
        });
    }
    Ok((id, requires, out))
}
const BUILTIN: &[(&str, &str)] = &[
    ("xcysh.json", include_str!("../../config/integrations/xcysh.json")),
    ("xcyshot.json", include_str!("../../config/integrations/xcyshot.json")),
    ("xcyfiles.json", include_str!("../../config/integrations/xcyfiles.json")),
    ("xcyview.json", include_str!("../../config/integrations/xcyview.json")),
    ("xcyplay.json", include_str!("../../config/integrations/xcyplay.json")),
];

/// a repeated id is skipped: the first wins, own before system
pub fn load_with(dirs: &[PathBuf], have: &dyn Fn(&str) -> bool) -> Registry {
    let mut reg = Registry::default();
    let mut seen: Vec<String> = vec![];
    let mut take = |name: &str, text: &str, builtin: bool, reg: &mut Registry| match parse(text, builtin) {
        Ok((id, requires, acts)) => {
            if seen.contains(&id) {
                return;
            }
            seen.push(id);
            if requires.as_deref().is_none_or(have) {
                reg.actions.extend(acts);
            }
        }
        Err(e) => reg.problems.push(format!("{name}: {e}")),
    };
    // own first, so a person can replace an embedded one with the same id
    for d in dirs {
        let rd = match std::fs::read_dir(d) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                reg.problems.push(format!("{}: {e}", d.display()));
                continue;
            }
        };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        files.sort();
        for p in files.into_iter().take(MAX_FILES) {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            // a manifest is at most 64 KB
            match std::fs::metadata(&p) {
                Ok(m) if m.len() <= 65536 => {}
                Ok(_) => {
                    reg.problems.push(format!("{name}: larger than 64 KB"));
                    continue;
                }
                Err(e) => {
                    reg.problems.push(format!("{name}: {e}"));
                    continue;
                }
            }
            match std::fs::read_to_string(&p) {
                Ok(text) => take(&name, &text, false, &mut reg),
                Err(e) => reg.problems.push(format!("{name}: cannot read: {e}")),
            }
        }
    }
    for (name, text) in BUILTIN {
        take(name, text, true, &mut reg);
    }
    reg
}

pub fn load() -> Registry {
    load_with(&dirs(), &|p| crate::proc::have(p))
}

pub fn check_cli() -> i32 {
    let reg = load();
    let mine = reg.actions.iter().filter(|a| !a.builtin).count();
    println!("{} actions ({} of them from your manifests)", reg.actions.len(), mine);
    for a in reg.actions.iter().filter(|a| !a.builtin) {
        println!("  {}: {}  →  {}", a.from, a.title, a.command.join(" "));
    }
    for p in &reg.problems {
        println!("problem: {p}");
    }
    i32::from(!reg.problems.is_empty())
}
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    const OK: &str = r#"{ "api": 1, "id": "my-tool", "name": "My Tool", "actions": [ { "title": "Do it", "keywords": "go run", "command": ["my-tool", "--go"] } ], "future": 5 }"#;
    #[test]
    fn a_valid_manifest_parses_and_unknown_fields_are_ignored() {
        let (id, req, acts) = parse(OK, false).unwrap();
        assert_eq!(id, "my-tool");
        assert_eq!(req, None);
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].command, vec!["my-tool", "--go"]);
        assert_eq!(acts[0].icon, "gear", "a default icon");
        assert!(!acts[0].builtin);
    }
    #[test]
    fn a_number_among_the_arguments_rejects_the_action() {
        let text = r#"{"api":1,"id":"a","actions":[{"title":"t","command":["viewer",2,"photo.png"]}]}"#;
        assert!(parse(text, false).unwrap_err().contains("\"command\""));
    }
    #[test]
    fn an_unreadable_manifest_is_a_problem_not_a_vanishing() {
        let d = crate::testdir("xcywm-integr");
        std::fs::write(d.join("bad.json"), [0xff, 0xfe, 0x00]).unwrap();
        std::os::unix::fs::symlink(d.join("nowhere"), d.join("dangling.json")).unwrap();
        let reg = load_with(std::slice::from_ref(&d), &|_| true);
        assert!(reg.problems.iter().any(|p| p.starts_with("bad.json: cannot read")), "{:?}", reg.problems);
        assert!(reg.problems.iter().any(|p| p.starts_with("dangling.json:") && !p.contains("64 KB")), "{:?}", reg.problems);
    }
    #[test]
    fn broken_manifests_say_why() {
        for (text, why) in [
            ("nope", "not JSON"),
            (r#"{"id":"a","actions":[]}"#, "no \"api\""),
            (r#"{"api":2,"id":"a","actions":[]}"#, "api 2"),
            (r#"{"api":1,"id":"Bad Id","actions":[]}"#, "\"id\""),
            (r#"{"api":1,"id":"a"}"#, "no \"actions\""),
            (r#"{"api":1,"id":"a","actions":[{"command":["x"]}]}"#, "no title"),
            (r#"{"api":1,"id":"a","actions":[{"title":"t"}]}"#, "\"command\""),
            (r#"{"api":1,"id":"a","actions":[{"title":"t","command":[]}]}"#, "\"command\""),
            (r#"{"api":1,"id":"a","actions":[{"title":"t","command":[""]}]}"#, "\"command\""),
        ] {
            let e = parse(text, false).unwrap_err();
            assert!(e.contains(why), "{text} -> {e}");
        }
        let long = format!(r#"{{"api":1,"id":"a","actions":[{{"title":"{}","command":["x"]}}]}}"#, "x".repeat(81));
        assert!(parse(&long, false).unwrap_err().contains("title longer"));
        let many = format!(r#"{{"api":1,"id":"a","actions":[{}]}}"#, vec![r#"{"title":"t","command":["x"]}"#; 65].join(","));
        assert!(parse(&many, false).unwrap_err().contains("at most"));
    }
    #[test]
    fn the_builtin_manifests_are_valid_and_their_programs_are_required() {
        for (name, text) in BUILTIN {
            let (_, _, acts) = parse(text, true).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!acts.is_empty(), "{name}");
        }
        let none = load_with(&[], &|_| false);
        assert!(none.problems.is_empty());
        assert!(none.actions.iter().all(|a| a.from == "xcysh"), "without the apps only the shell's own actions remain");
        let all = load_with(&[], &|_| true);
        assert!(all.actions.len() > none.actions.len());
        assert!(all.actions.iter().any(|a| a.from == "xcyshot" && a.command.last().map(|s| s.as_str()) == Some("record")));
    }
    #[test]
    fn your_own_folder_loads_and_wins_over_a_builtin_with_the_same_id() {
        let d = crate::testdir("xcywm-integ");
        std::fs::write(d.join("mine.json"), OK).unwrap();
        std::fs::write(d.join("broken.json"), "{").unwrap();
        std::fs::write(d.join("override.json"), r#"{"api":1,"id":"xcyview","name":"x","actions":[{"title":"my viewer","command":["imv"]}]}"#).unwrap();
        std::fs::write(d.join("notes.txt"), "ignored").unwrap();
        let r = load_with(std::slice::from_ref(&d), &|_| true);
        assert!(r.actions.iter().any(|a| a.title == "Do it" && !a.builtin));
        assert!(r.problems.iter().any(|p| p.starts_with("broken.json")), "{:?}", r.problems);
        assert!(r.actions.iter().any(|a| a.title == "my viewer"));
        assert!(!r.actions.iter().any(|a| a.from == "xcyview" && a.builtin), "the user's manifest replaced the built-in one");
    }
    #[test]
    fn an_oversized_manifest_is_refused_not_read() {
        let d = crate::testdir("xcywm-integ-big");
        std::fs::write(d.join("big.json"), vec![b' '; 70000]).unwrap();
        let r = load_with(std::slice::from_ref(&d), &|_| true);
        assert!(r.problems.iter().any(|p| p.contains("larger than 64 KB")));
    }
    proptest! {
        /// a manifest that is not one (any text, with or without the fields it needs) is refused with a reason, never a panic
        #[test]
        fn a_broken_manifest_is_an_error_not_a_crash(text in "\\PC{0,300}", builtin in any::<bool>()) {
            let _ = super::parse(&text, builtin);
        }
    }
}
