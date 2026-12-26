//! The command line. `evevoid` opens the window; the rest never does:
//!
//! ```text
//! evevoid [TARGET]                 open the window (or hand TARGET to the one that is open)
//! evevoid open TARGET              the same, spelled out (the desktop entry's actions use it)
//! evevoid bar                      print one line for xcysh's bar and widgets, and exit
//! evevoid bg [on|off|toggle]       the animated backdrop: the open window is told, else the choice is written for the next start
//! evevoid hooks install [--autostart] | remove | doctor | print WHAT
//! evevoid notify SUMMARY [BODY] [--urgency low|normal|critical] [--progress N]
//! evevoid --shot FILE [--view V] [--style S] [--theme T] [--light] [--size WxH] [--bg on|off] [--at SECONDS]
//! ```
//!
//! TARGET is a command (`MKT TRITANIUM`), an `evevoid://` link or a page of eve.xcy.cx: the same three spellings `evo_hooks::link` reads.

use std::io::Write;
use std::time::{Duration, Instant};

use evo_core::Switch;
use evo_hooks::bus::{Bus, Event, Note, Req, Tray, Urgency};
use evo_hooks::files::{self, Dirs, Outcome, Presence};
use evo_hooks::{bar, instance, link, manifest, xcywm};

pub const USAGE: &str = "evevoid [TARGET]            open the window, or hand TARGET (MKT TRITANIUM, evevoid://open/MAP, an eve.xcy.cx page) to the open one
evevoid open TARGET         the same
evevoid bar                 one line for xcysh's bar and widgets
evevoid bg [on|off|toggle]  the animated backdrop (the open window is told; else it is written for the next start)
evevoid hooks install [--autostart] | remove | doctor | print manifest|script|desktop|autostart|window-rule|bar
evevoid notify SUMMARY [BODY] [--urgency low|normal|critical] [--progress N]
evevoid --shot FILE [--view home|look|xcyos|CODE] [--style S] [--theme T] [--light] [--size WxH] [--bg on|off] [--at SECONDS]
evevoid --version";

#[derive(Clone, Debug, PartialEq)]
pub struct Gui {
    pub shot: Option<String>,
    pub view: Option<String>,
    pub style: Option<String>,
    pub theme: Option<String>,
    pub light: bool,
    pub size: (f32, f32),
    /// `--bg`: the backdrop on or off whatever the person's file says (for pictures)
    pub background: Option<bool>,
    /// `--at`: the second of the scene's clock to stand at, which stops it moving (for pictures)
    pub at: Option<f64>,
    /// a command or link to open at start (already checked: the app understands it)
    pub target: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Manifest,
    Script,
    Desktop,
    Autostart,
    WindowRule,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HooksCmd {
    Install { autostart: bool },
    Remove,
    Doctor,
    Print(What),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Gui(Gui),
    Bar,
    Background(Switch),
    Hooks(HooksCmd),
    Notify { summary: String, body: String, urgency: Urgency, progress: Option<u8> },
    Version,
    Help,
}

fn target_of(words: &[String]) -> Result<Option<String>, String> {
    if words.is_empty() {
        return Ok(None);
    }
    // a link stands alone (a launcher may pass several); words are one command
    let raw = if words[0].contains("://") { words[0].clone() } else { words.join(" ") };
    link::command_of(&raw).map(Some).ok_or_else(|| format!("{raw:?} is neither a command of evevoid nor a link to it; try --help"))
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Cmd, String> {
    let args: Vec<String> = args.into_iter().collect();
    let rest = |n: usize| args.get(n..).unwrap_or(&[]);
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => return Ok(Cmd::Help),
        Some("--version" | "-V" | "version") => return Ok(Cmd::Version),
        Some("bar") if args.len() == 1 => return Ok(Cmd::Bar),
        Some("bg" | "background") if args.len() <= 2 => {
            let word = args.get(1).map(String::as_str).unwrap_or("toggle");
            return Switch::of(word).map(Cmd::Background).ok_or_else(|| format!("evevoid bg: {word:?} is not on, off or toggle"));
        }
        Some("open") => {
            return match target_of(rest(1))? {
                Some(t) => Ok(Cmd::Gui(Gui { target: Some(t), ..gui_default() })),
                None => Err("evevoid open needs a command or link".into()),
            };
        }
        Some("hooks") if args.get(1).is_some_and(|s| ["install", "remove", "doctor", "print"].contains(&s.as_str())) => return hooks(&args),
        Some("notify") => return notify(rest(1)),
        _ => {}
    }
    let mut g = gui_default();
    let mut words = vec![];
    let mut it = args.into_iter();
    while let Some(k) = it.next() {
        let mut val = |what: &str| it.next().ok_or_else(|| format!("{k} needs {what}"));
        match k.as_str() {
            "--shot" => g.shot = Some(val("a file name")?),
            "--view" => g.view = Some(val("home, look, xcyos or a module code")?),
            "--style" => g.style = Some(val("modern, terminal or pixel")?),
            "--theme" => g.theme = Some(val("a theme name")?),
            "--light" => g.light = true,
            "--bg" => {
                g.background = match Switch::of(&val("on or off")?) {
                    Some(Switch::On) => Some(true),
                    Some(Switch::Off) => Some(false),
                    _ => return Err("--bg is on or off".into()),
                }
            }
            "--at" => g.at = Some(val("seconds")?.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0).ok_or("--at is a number of seconds, 0 or more")?),
            "--size" => {
                let s = val("WxH")?;
                let (w, h) = s.split_once('x').ok_or("--size is WIDTHxHEIGHT")?;
                g.size = (w.parse().map_err(|_| "--size: a width")?, h.parse().map_err(|_| "--size: a height")?);
            }
            other if other.starts_with("--") => return Err(format!("unknown option {other}; try --help")),
            word => words.push(word.to_string()),
        }
    }
    g.target = target_of(&words)?;
    Ok(Cmd::Gui(g))
}

fn gui_default() -> Gui {
    Gui { shot: None, view: None, style: None, theme: None, light: false, size: (1180.0, 760.0), background: None, at: None, target: None }
}

fn hooks(args: &[String]) -> Result<Cmd, String> {
    let c = match args[1].as_str() {
        "install" => match args.get(2).map(String::as_str) {
            None => HooksCmd::Install { autostart: false },
            Some("--autostart") if args.len() == 3 => HooksCmd::Install { autostart: true },
            Some(o) => return Err(format!("hooks install: unknown {o:?}; only --autostart")),
        },
        "remove" if args.len() == 2 => HooksCmd::Remove,
        "doctor" if args.len() == 2 => HooksCmd::Doctor,
        "print" => HooksCmd::Print(match args.get(2).map(String::as_str) {
            Some("manifest") => What::Manifest,
            Some("script") => What::Script,
            Some("desktop") => What::Desktop,
            Some("autostart") => What::Autostart,
            Some("window-rule") => What::WindowRule,
            Some("bar") => What::Bar,
            _ => return Err("hooks print manifest|script|desktop|autostart|window-rule|bar".into()),
        }),
        other => return Err(format!("hooks {other}: not understood; try --help")),
    };
    Ok(Cmd::Hooks(c))
}

fn notify(rest: &[String]) -> Result<Cmd, String> {
    let (mut words, mut urgency, mut progress) = (vec![], Urgency::Normal, None);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--urgency" => {
                urgency = match it.next().map(String::as_str) {
                    Some("low") => Urgency::Low,
                    Some("normal") => Urgency::Normal,
                    Some("critical") => Urgency::Critical,
                    _ => return Err("--urgency is low, normal or critical".into()),
                }
            }
            "--progress" => progress = Some(it.next().and_then(|v| v.parse::<u8>().ok()).filter(|p| *p <= 100).ok_or("--progress is 0 to 100")?),
            o if o.starts_with("--") => return Err(format!("notify: unknown option {o}")),
            w => words.push(w.to_string()),
        }
    }
    let mut w = words.into_iter();
    let summary = w.next().ok_or("evevoid notify needs a summary")?;
    let body = w.next().unwrap_or_default();
    if w.next().is_some() {
        return Err("evevoid notify SUMMARY [BODY]: quote the words of each".into());
    }
    Ok(Cmd::Notify { summary, body, urgency, progress })
}

/// The backdrop switch from outside. The open window is told and changes at once (it keeps the choice itself); with none open the choice
/// is written to the file the next start reads, and nothing else in it changes.
fn background(sw: Switch, look: &std::path::Path, runtime: Option<&std::path::Path>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if let Some(dir) = runtime.filter(|d| instance::running(d)) {
        let req = instance::Request { command: Some(format!("bg {}", sw.word())) };
        match instance::claim(dir, &req, |_| {}) {
            instance::Claim::Handed => {
                let _ = writeln!(out, "told the open window: background {}", sw.word());
                return 0;
            }
            // it ended between the look and the knock: this start is not to become evevoid, only to write the choice
            instance::Claim::First(p) => drop(p),
            instance::Claim::Unavailable(_) => {}
        }
    }
    let mut store = evo_xcy::Store::from_value(std::fs::read_to_string(look).ok().and_then(|t| serde_json::from_str(&t).ok()).as_ref());
    store.background = sw.apply(store.background);
    let text = match serde_json::to_string_pretty(&store.to_value()) {
        Ok(t) => t + "\n",
        Err(e) => {
            let _ = writeln!(err, "evevoid bg: {e}");
            return 1;
        }
    };
    match evo_xcy::paths::write_atomic(look, &text) {
        Ok(()) => {
            let _ = writeln!(out, "background {}; no window is open, so the next start has it", if store.background { "on" } else { "off" });
            0
        }
        Err(e) => {
            let _ = writeln!(err, "evevoid bg: {}: {e}", look.display());
            1
        }
    }
}

/// everything that is not the window; returns the exit code
pub fn run(cmd: &Cmd, dirs: &Dirs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match cmd {
        Cmd::Help => {
            let _ = writeln!(out, "{USAGE}");
            0
        }
        Cmd::Version => {
            let _ = writeln!(out, "evevoid {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Cmd::Bar => {
            let _ = writeln!(out, "{}", bar::line(bar::now_unix()).json());
            0
        }
        Cmd::Background(sw) => background(*sw, &evo_xcy::paths::own_look(), instance::runtime_dir().as_deref(), out, err),
        Cmd::Hooks(HooksCmd::Print(w)) => {
            let text = match w {
                What::Manifest => manifest::text(),
                What::Script => bar::SCRIPT.to_string(),
                What::Desktop => files::DESKTOP.to_string(),
                What::Autostart => files::autostart_entry(),
                What::WindowRule => files::WINDOW_RULE.to_string(),
                What::Bar => bar::line(bar::now_unix()).json() + "\n",
            };
            let _ = write!(out, "{text}");
            0
        }
        Cmd::Hooks(HooksCmd::Install { autostart }) => report(files::install(dirs, *autostart, &files::exec_command()), out, err),
        Cmd::Hooks(HooksCmd::Remove) => report(files::remove(dirs), out, err),
        Cmd::Hooks(HooksCmd::Doctor) => doctor(dirs, out),
        Cmd::Notify { summary, body, urgency, progress } => {
            let bus = Bus::start(None, std::sync::Arc::new(|| {}));
            let mut n = Note::new(summary.clone(), body.clone());
            n.urgency = *urgency;
            n.progress = *progress;
            bus.send(Req::Notify(n));
            match wait(&bus, |e| if let Event::Notified(r) = e { Some(r.clone()) } else { None }) {
                Some(Ok(id)) => {
                    let _ = writeln!(out, "{id}");
                    0
                }
                Some(Err(e)) => {
                    let _ = writeln!(err, "evevoid notify: {e}");
                    1
                }
                None => {
                    let _ = writeln!(err, "evevoid notify: the bus did not answer");
                    1
                }
            }
        }
        Cmd::Gui(_) => 0,
    }
}

fn wait<T>(bus: &Bus, mut pick: impl FnMut(&Event) -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(4);
    loop {
        let e = bus.events.recv_timeout(end.saturating_duration_since(Instant::now())).ok()?;
        if let Some(t) = pick(&e) {
            return Some(t);
        }
    }
}

fn report(r: std::io::Result<files::Report>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match r {
        Ok(list) => {
            for (p, o) in list {
                let w = match o {
                    Outcome::Written => "written",
                    Outcome::Unchanged => "already current",
                    Outcome::Removed => "removed",
                    Outcome::Absent => "not there",
                    Outcome::Kept => "yours, left alone",
                };
                let _ = writeln!(out, "{w:>16}  {}", p.display());
            }
            0
        }
        Err(e) => {
            let _ = writeln!(err, "evevoid hooks: {e}");
            1
        }
    }
}

fn doctor(dirs: &Dirs, out: &mut dyn Write) -> i32 {
    let st = files::status(dirs);
    let word = |p: Presence| match p {
        Presence::Current => "ok",
        Presence::Absent => "not installed",
        Presence::Stale => "older text (hooks install updates it)",
        Presence::Foreign => "a file of your own, left alone",
    };
    let mut line = |name: &str, text: String| {
        let _ = writeln!(out, "{name:<14}{text}");
    };
    line("launcher", format!("{}  {}", word(st.manifest), dirs.manifest().display()));
    line("bar script", format!("{}  {}", word(st.script), dirs.script().display()));
    line("desktop entry", format!("{}  {}", word(st.desktop), dirs.desktop().display()));
    line("autostart", format!("{}  {}", word(st.autostart), dirs.autostart().display()));
    line(
        "xcywm",
        match xcywm::socket_path() {
            None => "no socket named (XDG_RUNTIME_DIR or WAYLAND_DISPLAY is not set)".into(),
            Some(p) => match xcywm::windows(&p) {
                Ok(w) => format!("answers on {} ({} windows)", p.display(), w.len()),
                Err(e) => format!("does not answer: {e}"),
            },
        },
    );
    line(
        "instance",
        match instance::runtime_dir() {
            Some(d) if instance::running(&d) => "an evevoid is open and takes hand-overs".into(),
            Some(_) => "none open".into(),
            None => "no XDG_RUNTIME_DIR".into(),
        },
    );
    let bus = Bus::start(None, std::sync::Arc::new(|| {}));
    bus.send(Req::Probe);
    match wait(&bus, |e| if let Event::Status(s) = e { Some(s.clone()) } else { None }) {
        Some(s) => {
            match &s.bus {
                Ok(n) => line("session bus", format!("connected as {n}")),
                Err(e) => line("session bus", e.clone()),
            }
            line(
                "notifications",
                match &s.server {
                    Ok(i) => format!("{} {} (spec {})", i.name, i.version, i.spec),
                    Err(e) => format!("none: {e}"),
                },
            );
            line(
                "tray",
                match &s.tray {
                    Tray::Registered(n) => format!("registered as {n}"),
                    Tray::NoWatcher => "no StatusNotifierWatcher yet; it registers by itself when one appears (only while evevoid runs)".into(),
                    Tray::Failed(e) => format!("refused: {e}"),
                },
            );
        }
        None => line("session bus", "did not answer".into()),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> Result<Cmd, String> {
        parse(a.iter().map(ToString::to_string))
    }
    fn gui(a: &[&str]) -> Gui {
        match p(a).unwrap() {
            Cmd::Gui(g) => g,
            c => panic!("{c:?}"),
        }
    }

    #[test]
    fn the_window_takes_a_command_a_link_or_a_page_of_the_site() {
        assert_eq!(gui(&[]).target, None);
        assert_eq!(gui(&["MKT", "TRITANIUM"]).target.as_deref(), Some("MKT TRITANIUM"));
        assert_eq!(gui(&["open", "MAP", "JITA"]).target.as_deref(), Some("MAP JITA"));
        assert_eq!(gui(&["evevoid://open/MKT%20TRITANIUM"]).target.as_deref(), Some("MKT TRITANIUM"));
        assert_eq!(
            gui(&["https://eve.xcy.cx/market?q=Tritanium", "evevoid://MAP"]).target.as_deref(),
            Some("MKT Tritanium"),
            "a launcher may pass several links: the first"
        );
        assert_eq!(gui(&["open", "look"]).target.as_deref(), Some("look"));
        assert_eq!(gui(&["open", "xcyos"]).target.as_deref(), Some("xcyos"));
        assert_eq!(gui(&["hooks"]).target.as_deref(), Some("hooks"), "bare, it is the page of that name");
        let g = gui(&["--style", "pixel", "--theme", "abyss", "--light", "--size", "800x500", "--shot", "a.png", "--view", "xcyos"]);
        assert_eq!(
            (g.style.as_deref(), g.theme.as_deref(), g.light, g.size, g.shot.as_deref(), g.view.as_deref()),
            (Some("pixel"), Some("abyss"), true, (800.0, 500.0), Some("a.png"), Some("xcyos"))
        );
    }

    #[test]
    fn what_is_not_ours_is_refused_before_a_window_opens() {
        for bad in [&["https://example.com/market"][..], &["evevoid://open/%ZZ"], &["file:///etc/passwd"], &["zzz", "nonsense"], &["open"]] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
        assert!(p(&["--nope"]).is_err());
        assert!(p(&["--style"]).is_err());
        assert!(p(&["--size", "wide"]).is_err());
    }

    #[test]
    fn the_other_commands() {
        assert_eq!(p(&["bar"]), Ok(Cmd::Bar));
        assert_ne!(p(&["bar", "now"]), Ok(Cmd::Bar), "the bar line takes no words");
        assert_eq!(p(&["--version"]), Ok(Cmd::Version));
        assert_eq!(p(&["--help"]), Ok(Cmd::Help));
        assert_eq!(p(&["hooks", "install"]), Ok(Cmd::Hooks(HooksCmd::Install { autostart: false })));
        assert_eq!(p(&["hooks", "install", "--autostart"]), Ok(Cmd::Hooks(HooksCmd::Install { autostart: true })));
        assert_eq!(p(&["hooks", "remove"]), Ok(Cmd::Hooks(HooksCmd::Remove)));
        assert_eq!(p(&["hooks", "doctor"]), Ok(Cmd::Hooks(HooksCmd::Doctor)));
        assert_eq!(p(&["hooks", "print", "window-rule"]), Ok(Cmd::Hooks(HooksCmd::Print(What::WindowRule))));
        assert!(p(&["hooks", "print", "nothing"]).is_err());
        assert!(p(&["hooks", "install", "--force"]).is_err());
        assert_eq!(
            p(&["notify", "Downtime", "in ten minutes", "--urgency", "critical", "--progress", "40"]),
            Ok(Cmd::Notify { summary: "Downtime".into(), body: "in ten minutes".into(), urgency: Urgency::Critical, progress: Some(40) })
        );
        assert!(
            p(&["notify"]).is_err()
                && p(&["notify", "a", "b", "c"]).is_err()
                && p(&["notify", "a", "--progress", "101"]).is_err()
                && p(&["notify", "a", "--urgency", "loud"]).is_err()
        );
    }

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let t = tempfile::tempdir().unwrap();
        let d = Dirs { config: t.path().join("c"), data: t.path().join("d") };
        (t, d)
    }
    fn go(c: &Cmd, d: &Dirs) -> (i32, String, String) {
        let (mut o, mut e) = (vec![], vec![]);
        let code = run(c, d, &mut o, &mut e);
        (code, String::from_utf8(o).unwrap(), String::from_utf8(e).unwrap())
    }

    #[test]
    fn install_remove_and_print_do_what_they_say() {
        let (_t, d) = dirs();
        let (code, out, _) = go(&Cmd::Hooks(HooksCmd::Install { autostart: true }), &d);
        assert_eq!(code, 0);
        assert_eq!(out.matches("written").count(), 4, "{out}");
        assert!(d.script().exists() && d.autostart().exists());
        let (_, out, _) = go(&Cmd::Hooks(HooksCmd::Install { autostart: true }), &d);
        assert_eq!(out.matches("already current").count(), 4, "{out}");
        let (_, out, _) = go(&Cmd::Hooks(HooksCmd::Remove), &d);
        assert_eq!(out.matches("removed").count(), 4, "{out}");
        assert!(!d.manifest().exists());
        let (_, m, _) = go(&Cmd::Hooks(HooksCmd::Print(What::Manifest)), &d);
        assert_eq!(m, manifest::text());
        let (_, rule, _) = go(&Cmd::Hooks(HooksCmd::Print(What::WindowRule)), &d);
        assert!(rule.contains("[[window_rules]]") && rule.contains("cx.xcy.evevoid"));
        let (_, b, _) = go(&Cmd::Bar, &d);
        let v: serde_json::Value = serde_json::from_str(b.trim()).unwrap();
        assert!(v["text"].as_str().unwrap().contains("UTC") && v["interval"] == 30);
        assert_eq!(b.matches('\n').count(), 1, "one line");
        let (_, v, _) = go(&Cmd::Version, &d);
        assert_eq!(v, format!("evevoid {}\n", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn bg_is_a_switch_and_nothing_else() {
        assert_eq!(p(&["bg"]), Ok(Cmd::Background(Switch::Toggle)), "alone it flips");
        assert_eq!(p(&["bg", "on"]), Ok(Cmd::Background(Switch::On)));
        assert_eq!(p(&["background", "off"]), Ok(Cmd::Background(Switch::Off)));
        assert_eq!(p(&["bg", "toggle"]), Ok(Cmd::Background(Switch::Toggle)));
        assert!(p(&["bg", "maybe"]).unwrap_err().contains("not on, off or toggle"));
        assert!(p(&["bg", "on", "now"]).is_err(), "more words are not the switch, and are no command either");
        let g = gui(&["--shot", "a.png", "--bg", "off", "--at", "12.5"]);
        assert_eq!((g.background, g.at), (Some(false), Some(12.5)));
        assert_eq!(gui(&["--bg", "on"]).background, Some(true));
        assert!(p(&["--bg", "toggle"]).is_err() && p(&["--bg", "perhaps"]).is_err() && p(&["--bg"]).is_err());
        assert!(p(&["--at", "-1"]).is_err() && p(&["--at", "soon"]).is_err() && p(&["--at", "inf"]).is_err());
        assert_eq!(gui(&[]).background, None, "nothing asked, nothing forced");
        // a link can open a page but cannot throw a switch: the page of eve.xcy.cx cannot change the person's settings
        assert!(p(&["evevoid://open/bg%20off"]).is_err());
        assert!(p(&["open", "bg", "off"]).is_err());
    }

    #[test]
    fn with_no_window_open_bg_writes_the_choice_and_only_the_choice() {
        let d = tempfile::tempdir().unwrap();
        let look = d.path().join("evevoid").join("look.json");
        let run = |sw| {
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let code = background(sw, &look, None, &mut o, &mut e);
            (code, String::from_utf8(o).unwrap(), String::from_utf8(e).unwrap())
        };
        let (code, out, _) = run(Switch::Off);
        assert_eq!(code, 0);
        assert!(out.contains("background off") && out.contains("next start"), "{out}");
        let stored = evo_xcy::Store::from_value(serde_json::from_str(&std::fs::read_to_string(&look).unwrap()).ok().as_ref());
        assert!(!stored.background && stored.follow, "the switch moved and following did not");
        // a choice of the look made in between survives the next switch
        let mut s = stored.clone();
        s.own.palette = "moss".into();
        s.follow = false;
        std::fs::write(&look, serde_json::to_string(&s.to_value()).unwrap()).unwrap();
        let (_, out, _) = run(Switch::Toggle);
        assert!(out.contains("background on"), "{out}");
        let after = evo_xcy::Store::from_value(serde_json::from_str(&std::fs::read_to_string(&look).unwrap()).ok().as_ref());
        assert!(after.background && !after.follow && after.own.palette == "moss", "{after:?}");
        assert!(run(Switch::On).1.contains("background on"));
        let left: Vec<_> = std::fs::read_dir(look.parent().unwrap()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "no temporary is left: {left:?}");
        // a path that cannot be written is said, with a failing code
        let blocked = d.path().join("evevoid").join("look.json").join("under-a-file");
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(background(Switch::On, &blocked, None, &mut o, &mut e), 1);
        assert!(String::from_utf8(e).unwrap().contains("evevoid bg:"));
    }

    #[test]
    fn with_a_window_open_bg_tells_it_and_writes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let sock_dir = d.path().join("run");
        let (tx, rx) = std::sync::mpsc::channel();
        let first = instance::claim(&sock_dir, &instance::Request { command: None }, instance::channel(tx, || {}));
        let instance::Claim::First(_primary) = first else { panic!("the first is the instance") };
        let look = d.path().join("look.json");
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(background(Switch::Off, &look, Some(&sock_dir), &mut o, &mut e), 0);
        assert!(String::from_utf8(o).unwrap().contains("told the open window"));
        assert!(!look.exists(), "the window keeps the choice itself: the file is its to write");
        let req = rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        assert_eq!(req.command.as_deref(), Some("bg off"), "the window is told in the words of its own command line");
    }
}
