//! The command line. `evevoid` opens the window; the rest never does:
//!
//! ```text
//! evevoid [TARGET]                 open the window (or hand TARGET to the one that is open)
//! evevoid open TARGET              the same, spelled out (the desktop entry's actions use it)
//! evevoid bar                      print one line for xcysh's bar and widgets, and exit
//! evevoid hooks install [--autostart] | remove | doctor | print WHAT
//! evevoid notify SUMMARY [BODY] [--urgency low|normal|critical] [--progress N]
//! evevoid --shot FILE [--view V] [--style S] [--theme T] [--light] [--size WxH]
//! ```
//!
//! TARGET is a command (`MKT TRITANIUM`), an `evevoid://` link or a page of eve.xcy.cx: the same three spellings `evo_hooks::link` reads.

use std::io::Write;
use std::time::{Duration, Instant};

use evo_hooks::bus::{Bus, Event, Note, Req, Tray, Urgency};
use evo_hooks::files::{self, Dirs, Outcome, Presence};
use evo_hooks::{bar, instance, link, manifest, xcywm};

pub const USAGE: &str = "evevoid [TARGET]            open the window, or hand TARGET (MKT TRITANIUM, evevoid://open/MAP, an eve.xcy.cx page) to the open one
evevoid open TARGET         the same
evevoid bar                 one line for xcysh's bar and widgets
evevoid hooks install [--autostart] | remove | doctor | print manifest|script|desktop|autostart|window-rule|bar
evevoid notify SUMMARY [BODY] [--urgency low|normal|critical] [--progress N]
evevoid --shot FILE [--view home|look|xcyos|CODE] [--style S] [--theme T] [--light] [--size WxH]
evevoid --version";

#[derive(Clone, Debug, PartialEq)]
pub struct Gui {
    pub shot: Option<String>,
    pub view: Option<String>,
    pub style: Option<String>,
    pub theme: Option<String>,
    pub light: bool,
    pub size: (f32, f32),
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
    Gui { shot: None, view: None, style: None, theme: None, light: false, size: (1180.0, 760.0), target: None }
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
}
