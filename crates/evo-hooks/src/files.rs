//! The files evevoid puts where oxcyde and the desktop look for them, and the ones it only prints. `evevoid hooks install` writes the first
//! kind into the person's folders (a package puts the same files under `/usr`), `hooks remove` takes back exactly what it wrote, and neither
//! ever touches a file it did not write: oxcyde's own rule for its ready scripts is "a file of your own with the same name is yours, left
//! alone", and the same holds here.
//!
//! | file | what reads it |
//! |---|---|
//! | `~/.config/xcywm/integrations/evevoid.json` | the launcher: actions for every module |
//! | `~/.config/xcywm/scripts/evevoid` | the bar (`x:evevoid` in settings → bar) and the `script` widget |
//! | `~/.local/share/applications/cx.xcy.evevoid.desktop` | the launcher, the dock (pin by this id), `evevoid://` links |
//! | `~/.config/autostart/cx.xcy.evevoid.desktop` | `xcy session autostart`, only when asked for |
//!
//! The window rule is printed, never installed: `~/.config/xcywm/config.toml` is the person's, and a file there replaces the system one.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use evo_xcy::paths::{config_dir, home, write_atomic};

use crate::{DESKTOP_FILE, bar, manifest};

/// the desktop entry the package installs; `hooks install` writes the same text for a build that no package installed
pub const DESKTOP: &str = include_str!("../../../packaging/cx.xcy.evevoid.desktop");

pub const WINDOW_RULE: &str = r#"# evevoid, in oxcyde's window rules. Paste into ~/.config/xcywm/config.toml (that file replaces the system one: copy
# /etc/xdg/xcywm/config.toml there first). Rules read the Wayland app_id, which evevoid sets to cx.xcy.evevoid.
[[window_rules]]
app_id = "cx.xcy.evevoid"
restore_windows = true      # back after a restart, as a window you relaunch when you want it
# capture = false           # black in screenshots, recordings and casts: your wallet and orders stay off a stream
# output = "DP-1"           # which monitor it goes fullscreen on
# size = [1280, 800]        # the size it opens at
# pinned_to_screen = "right"  # lock it to the screen edge, out of the canvas
"#;

/// the same entry, for `~/.config/autostart`: no actions, no scheme, and it starts the app without a link
pub fn autostart_entry() -> String {
    let head = DESKTOP.split("\n[Desktop Action").next().unwrap_or(DESKTOP);
    let mut out: Vec<String> = head
        .lines()
        .filter(|l| !l.starts_with("Actions=") && !l.starts_with("MimeType="))
        .map(|l| if l == "Exec=evevoid %U" { "Exec=evevoid".to_string() } else { l.to_string() })
        .collect();
    out.push("X-GNOME-Autostart-enabled=true".into());
    out.join("\n") + "\n"
}

#[derive(Clone, Debug)]
pub struct Dirs {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Dirs {
    pub fn from_env() -> Dirs {
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local/share"));
        Dirs { config: config_dir(), data }
    }
    pub fn manifest(&self) -> PathBuf {
        self.config.join("xcywm/integrations").join(format!("{}.json", manifest::ID))
    }
    pub fn script(&self) -> PathBuf {
        self.config.join("xcywm/scripts").join(manifest::ID)
    }
    pub fn desktop(&self) -> PathBuf {
        self.data.join("applications").join(DESKTOP_FILE)
    }
    pub fn autostart(&self) -> PathBuf {
        self.config.join("autostart").join(DESKTOP_FILE)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Absent,
    /// written by evevoid, and current
    Current,
    /// written by evevoid, an older text
    Stale,
    /// somebody else's file under our name: never touched
    Foreign,
}

struct Kind {
    path: PathBuf,
    want: String,
    /// text only evevoid's own file has
    mark: &'static str,
    executable: bool,
}

fn kinds(d: &Dirs, exec: &str, autostart: bool) -> Vec<Kind> {
    let desktop = DESKTOP.replace("Exec=evevoid", &format!("Exec={exec}"));
    let mut v = vec![
        Kind { path: d.manifest(), want: manifest::text(), mark: "\"id\": \"evevoid\"", executable: false },
        Kind { path: d.script(), want: bar::SCRIPT.to_string(), mark: "exec evevoid bar", executable: true },
        Kind { path: d.desktop(), want: desktop, mark: "StartupWMClass=cx.xcy.evevoid", executable: false },
    ];
    if autostart {
        v.push(Kind {
            path: d.autostart(),
            want: autostart_entry().replace("Exec=evevoid", &format!("Exec={exec}")),
            mark: "X-GNOME-Autostart-enabled=true",
            executable: false,
        });
    }
    v
}

fn presence(k: &Kind) -> Presence {
    match std::fs::read_to_string(&k.path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Presence::Absent,
        Err(_) => Presence::Foreign,
        Ok(t) if t == k.want => Presence::Current,
        Ok(t) if t.contains(k.mark) => Presence::Stale,
        Ok(_) => Presence::Foreign,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub manifest: Presence,
    pub script: Presence,
    pub desktop: Presence,
    pub autostart: Presence,
}

/// what is where; the `Exec` of the desktop entries is judged as `evevoid` (the launcher on PATH)
pub fn status(d: &Dirs) -> Installed {
    let all = kinds(d, "evevoid", true);
    Installed { manifest: presence(&all[0]), script: presence(&all[1]), desktop: presence(&all[2]), autostart: presence(&all[3]) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Written,
    Unchanged,
    Removed,
    Absent,
    /// not ours: left exactly as it was
    Kept,
}

pub type Report = Vec<(PathBuf, Outcome)>;

/// the program a desktop entry should start: `evevoid` when the launcher is on PATH, else this very binary
pub fn exec_command() -> String {
    let on_path = std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("evevoid").is_file()));
    if on_path { "evevoid".into() } else { std::env::current_exe().map_or_else(|_| "evevoid".into(), |p| p.display().to_string()) }
}

pub fn install(d: &Dirs, autostart: bool, exec: &str) -> io::Result<Report> {
    let mut report = vec![];
    for k in kinds(d, exec, autostart) {
        let out = match presence(&k) {
            Presence::Foreign => Outcome::Kept,
            Presence::Current => Outcome::Unchanged,
            Presence::Absent | Presence::Stale => {
                write_atomic(&k.path, &k.want)?;
                if k.executable {
                    std::fs::set_permissions(&k.path, std::fs::Permissions::from_mode(0o755))?;
                }
                Outcome::Written
            }
        };
        report.push((k.path, out));
    }
    Ok(report)
}

/// the autostart entry alone: written when asked for, removed when not (and only if it is ours)
pub fn set_autostart(d: &Dirs, on: bool, exec: &str) -> io::Result<Outcome> {
    let k = kinds(d, exec, true).pop().expect("the autostart kind is last");
    match (on, presence(&k)) {
        (_, Presence::Foreign) => Ok(Outcome::Kept),
        (true, Presence::Current) => Ok(Outcome::Unchanged),
        (true, _) => {
            write_atomic(&k.path, &k.want)?;
            Ok(Outcome::Written)
        }
        (false, Presence::Absent) => Ok(Outcome::Absent),
        (false, _) => {
            std::fs::remove_file(&k.path)?;
            Ok(Outcome::Removed)
        }
    }
}

/// removes what `install` wrote (any text of ours, current or old), nothing else
pub fn remove(d: &Dirs) -> io::Result<Report> {
    let mut report = vec![];
    for k in kinds(d, "evevoid", true) {
        let out = match presence(&k) {
            Presence::Absent => Outcome::Absent,
            Presence::Foreign => Outcome::Kept,
            Presence::Current | Presence::Stale => {
                std::fs::remove_file(&k.path)?;
                Outcome::Removed
            }
        };
        report.push((k.path, out));
    }
    Ok(report)
}

/// a desktop entry's `Key=value` lines of its first group, for checks and for the xcyOS page
pub fn entry_keys(text: &str) -> Vec<(String, String)> {
    text.lines()
        .skip_while(|l| !l.starts_with("[Desktop Entry]"))
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

pub fn is_installed_somewhere(path: &Path) -> bool {
    path.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let t = tempfile::tempdir().unwrap();
        let d = Dirs { config: t.path().join("config"), data: t.path().join("data") };
        (t, d)
    }
    fn key<'a>(k: &'a [(String, String)], name: &str) -> Option<&'a str> {
        k.iter().find(|(a, _)| a == name).map(|(_, v)| v.as_str())
    }

    #[test]
    fn the_desktop_entry_ties_the_window_the_launcher_and_the_scheme_together() {
        let k = entry_keys(DESKTOP);
        assert_eq!(key(&k, "StartupWMClass"), Some(crate::APP_ID), "the app_id xcywm sees is the entry xcywm relaunches from");
        assert_eq!(format!("{}.desktop", key(&k, "StartupWMClass").unwrap()), DESKTOP_FILE, "the exact file-name match xcywm tries first");
        assert_eq!(key(&k, "Terminal"), Some("false"), "xcywm does not relaunch a Terminal=true entry");
        assert_eq!(key(&k, "Icon"), Some(crate::APP_ID));
        assert!(key(&k, "MimeType").unwrap().contains(&format!("x-scheme-handler/{}", crate::SCHEME)));
        assert!(key(&k, "Exec").unwrap().ends_with("%U"));
        assert_eq!(key(&k, "StartupNotify"), Some("true"), "the activation token reaches the window");
        for a in key(&k, "Actions").unwrap().split(';').filter(|a| !a.is_empty()) {
            assert!(DESKTOP.contains(&format!("[Desktop Action {a}]")), "{a}");
        }
    }

    #[test]
    fn every_desktop_action_opens_something_the_app_knows() {
        for l in DESKTOP.lines().filter(|l| l.starts_with("Exec=evevoid open ")) {
            let what = l.trim_start_matches("Exec=evevoid open ");
            assert!(matches!(what, "look" | "xcyos") || evo_core::resolve_command(what).is_some(), "{what}");
        }
    }

    #[test]
    fn the_autostart_entry_is_the_same_app_without_the_extras() {
        let a = autostart_entry();
        let k = entry_keys(&a);
        assert_eq!(key(&k, "Exec"), Some("evevoid"));
        assert_eq!(key(&k, "StartupWMClass"), Some(crate::APP_ID));
        assert!(key(&k, "Actions").is_none() && key(&k, "MimeType").is_none());
        assert!(!a.contains("[Desktop Action"));
    }

    #[test]
    fn the_window_rule_is_toml_and_says_only_what_xcywm_documents() {
        let known: Vec<&str> = include_str!("../tests/fixtures/xcywm-window-rule-fields.txt").lines().collect();
        assert!(known.contains(&"app_id") && known.contains(&"capture"), "the field list was extracted from xcywm's config reference");
        let uncommented: String = WINDOW_RULE.lines().map(|l| l.strip_prefix("# ").filter(|r| r.contains(" = ")).unwrap_or(l)).collect::<Vec<_>>().join("\n");
        for text in [WINDOW_RULE, uncommented.as_str()] {
            let v: toml::Table = text.parse().unwrap_or_else(|e| panic!("{e}\n{text}"));
            let rules = v["window_rules"].as_array().expect("[[window_rules]]");
            assert_eq!(rules.len(), 1);
            let rule = rules[0].as_table().unwrap();
            assert_eq!(rule["app_id"].as_str(), Some(crate::APP_ID));
            for field in rule.keys() {
                assert!(known.contains(&field.as_str()), "{field} is not a window-rule field of xcywm");
            }
        }
    }

    #[test]
    fn install_writes_what_is_documented_and_the_script_runs() {
        let (_t, d) = dirs();
        let r = install(&d, false, "evevoid").unwrap();
        assert_eq!(r.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>(), vec![Outcome::Written; 3]);
        assert_eq!(std::fs::read_to_string(d.manifest()).unwrap(), manifest::text());
        assert_eq!(std::fs::metadata(d.script()).unwrap().permissions().mode() & 0o111, 0o111, "the shell lists only executables");
        assert!(!d.autostart().exists(), "autostart is opt-in");
        let again = install(&d, false, "evevoid").unwrap();
        assert!(again.iter().all(|(_, o)| *o == Outcome::Unchanged));
        assert_eq!(status(&d), Installed { manifest: Presence::Current, script: Presence::Current, desktop: Presence::Current, autostart: Presence::Absent });
        install(&d, true, "evevoid").unwrap();
        assert_eq!(status(&d).autostart, Presence::Current);
    }

    #[test]
    fn a_file_of_the_persons_own_is_never_touched() {
        let (_t, d) = dirs();
        for p in [d.manifest(), d.script(), d.desktop()] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "mine").unwrap();
        }
        let r = install(&d, true, "evevoid").unwrap();
        assert_eq!(r[0].1, Outcome::Kept);
        assert_eq!(r[1].1, Outcome::Kept);
        assert_eq!(r[2].1, Outcome::Kept);
        assert_eq!(r[3].1, Outcome::Written, "the autostart entry was not there");
        for p in [d.manifest(), d.script(), d.desktop()] {
            assert_eq!(std::fs::read_to_string(p).unwrap(), "mine");
        }
        let gone = remove(&d).unwrap();
        assert_eq!(gone.iter().filter(|(_, o)| *o == Outcome::Removed).count(), 1, "only the autostart entry was ours");
        assert_eq!(std::fs::read_to_string(d.script()).unwrap(), "mine");
    }

    #[test]
    fn an_older_text_of_ours_is_brought_up_to_date_and_remove_takes_all_back() {
        let (_t, d) = dirs();
        std::fs::create_dir_all(d.manifest().parent().unwrap()).unwrap();
        std::fs::write(d.manifest(), "{ \"api\": 1, \"id\": \"evevoid\", \"actions\": [] }").unwrap();
        assert_eq!(status(&d).manifest, Presence::Stale);
        install(&d, true, "evevoid").unwrap();
        assert_eq!(status(&d).manifest, Presence::Current);
        let r = remove(&d).unwrap();
        assert!(r.iter().all(|(_, o)| *o == Outcome::Removed));
        assert!(remove(&d).unwrap().iter().all(|(_, o)| *o == Outcome::Absent));
    }

    #[test]
    fn autostart_is_a_switch_that_touches_only_its_own_file() {
        let (_t, d) = dirs();
        assert_eq!(set_autostart(&d, false, "evevoid").unwrap(), Outcome::Absent);
        assert_eq!(set_autostart(&d, true, "evevoid").unwrap(), Outcome::Written);
        assert_eq!(set_autostart(&d, true, "evevoid").unwrap(), Outcome::Unchanged);
        assert!(!d.manifest().exists() && !d.desktop().exists(), "nothing else was written");
        assert_eq!(set_autostart(&d, false, "evevoid").unwrap(), Outcome::Removed);
        std::fs::create_dir_all(d.autostart().parent().unwrap()).unwrap();
        std::fs::write(d.autostart(), "mine").unwrap();
        assert_eq!(set_autostart(&d, true, "evevoid").unwrap(), Outcome::Kept);
        assert_eq!(set_autostart(&d, false, "evevoid").unwrap(), Outcome::Kept);
        assert_eq!(std::fs::read_to_string(d.autostart()).unwrap(), "mine");
    }

    #[test]
    fn a_build_that_no_package_installed_starts_itself() {
        let (_t, d) = dirs();
        install(&d, false, "/home/me/evevoid/target/release/evevoid").unwrap();
        let k = entry_keys(&std::fs::read_to_string(d.desktop()).unwrap());
        assert_eq!(key(&k, "Exec"), Some("/home/me/evevoid/target/release/evevoid %U"));
        assert_eq!(status(&d).desktop, Presence::Stale, "judged against the launcher name, so a package's file wins later");
    }
}
