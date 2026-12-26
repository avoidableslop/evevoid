//! What oxcyde's own code makes of the files evevoid writes. `cargo xtask hooks` compiles the shell's manifest loader (`integrations.rs`) and
//! its bar-line parser (`plugins.rs`), unchanged, feeds them what evo-hooks makes today, and stores their answer in
//! `fixtures/shell-oracle.json`. This test then
//!
//!  1. regenerates the same files in memory and requires them to equal what the oracle was fed (a fixture that is stale fails here, with the
//!     command to run), and
//!  2. requires the shell's answer to be what evo-hooks says it wants: no problems, every action loaded with its title, keywords, icon and
//!     argv, every bar line parsed into the fields evo-hooks put in it.
//!
//! Both halves matter: the first alone would check a fixture against itself, the second alone would check evo-hooks against its own idea of
//! the contract.

use evo_hooks::{bar, manifest};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/shell-oracle.json")).expect("the fixture is JSON")
}

#[test]
fn the_fixture_was_made_from_what_evo_hooks_writes_today() {
    let f = fixture();
    assert_eq!(f["manifest"].as_str().unwrap(), manifest::text(), "the manifest changed: run `cargo xtask hooks`");
    let times: Vec<u64> = f["times"].as_array().unwrap().iter().map(|t| t.as_u64().unwrap()).collect();
    assert!(times.len() >= 10);
    let lines: Vec<&str> = f["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
    assert_eq!(lines.len(), times.len());
    for (t, l) in times.iter().zip(&lines) {
        assert_eq!(bar::line(*t).json(), *l, "the bar line at {t} changed: run `cargo xtask hooks`");
    }
}

#[test]
fn the_shells_loader_takes_the_manifest_whole() {
    let v = &fixture()["verdict"];
    assert_eq!(v["problems"].as_array().unwrap().len(), 0, "the shell reported problems: {}", v["problems"]);
    let loaded = v["actions"].as_array().unwrap();
    let wanted = manifest::actions();
    assert_eq!(loaded.len(), wanted.len(), "the shell dropped or merged actions");
    for (got, want) in loaded.iter().zip(&wanted) {
        assert_eq!(got["from"], manifest::ID);
        assert_eq!(got["title"].as_str().unwrap(), want.title);
        assert_eq!(got["icon"].as_str().unwrap(), want.icon);
        assert_eq!(got["command"], serde_json::json!(want.command), "{}", want.title);
        assert_eq!(got["keywords"].as_str().unwrap(), want.keywords.to_lowercase(), "{}", want.title);
    }
}

#[test]
fn the_shells_parser_reads_every_bar_line_as_written() {
    let f = fixture();
    let times: Vec<u64> = f["times"].as_array().unwrap().iter().map(|t| t.as_u64().unwrap()).collect();
    let parsed = f["verdict"]["lines"].as_array().unwrap();
    assert_eq!(parsed.len(), times.len());
    for (t, got) in times.iter().zip(parsed) {
        let want = bar::line(*t);
        assert_eq!(got["text"].as_str().unwrap(), want.text, "at {t}");
        assert_eq!(got["icon"].as_str().unwrap(), want.icon);
        assert_eq!(got["color"].as_str().unwrap(), want.color);
        assert_eq!(got["click"].as_str().unwrap(), want.click);
        assert_eq!(got["interval"].as_u64().unwrap(), want.interval);
    }
    // the countdown is visible in what the shell parsed, not only in what we built
    let firsts: Vec<&str> = parsed.iter().map(|p| p["text"].as_str().unwrap().lines().next().unwrap()).collect();
    assert!(firsts.iter().any(|l| l.starts_with("EVE ")) && firsts.iter().any(|l| l.starts_with("DT ")) && firsts.contains(&"DT now"));
}

/// the shell loads an unknown icon name or colour without a word and draws a fallback, so its loader cannot catch a typo: the names come from
/// the shell's own tables (`px/src/gfx.rs`, the 98 pixel icons; `plugins.rs`, the bar colours), kept in `fixtures/shell-icons.txt`
const BAR_COLORS: [&str; 6] = ["accent", "bright", "ok", "warn", "dim", "text"];

fn icons() -> Vec<&'static str> {
    include_str!("fixtures/shell-icons.txt").lines().collect()
}

#[test]
fn every_icon_and_colour_we_name_is_one_the_shell_draws() {
    let known = icons();
    assert!(known.len() > 90 && known.contains(&"leaf") && known.contains(&"clock"), "the list was extracted from the shell's table");
    for a in manifest::actions() {
        assert!(known.contains(&a.icon), "{}: the shell has no icon {:?}", a.title, a.icon);
    }
    for t in [0u64, 36_000, 39_000, 39_600, 80_000] {
        let l = bar::line(t);
        assert!(known.contains(&l.icon), "bar icon {:?}", l.icon);
        assert!(BAR_COLORS.contains(&l.color), "bar colour {:?}", l.color);
    }
}

/// The links the live site puts behind its "open in evevoid" buttons (`src/lib/native.ts` of eve, run by `tools/gen-modules.mjs`): the app
/// must spell the same link for the same command, and read each of them back as that command. A site that wrote links the app would not
/// open, or the app drifting from the spelling the site uses, fails here.
#[test]
fn the_links_of_the_live_site_open_what_they_say() {
    let f: Value = serde_json::from_str(include_str!("fixtures/site-links.json")).expect("the fixture is JSON");
    let links = f["links"].as_array().unwrap();
    assert!(links.len() >= 40, "every module and the examples: {}", links.len());
    let mut codes = 0;
    for l in links {
        let (command, link) = (l["command"].as_str().unwrap(), l["link"].as_str().unwrap());
        assert_eq!(evo_hooks::link::app_url(command), link, "the site and the app spell {command:?} differently");
        assert_eq!(evo_hooks::link::command_of(link).as_deref(), Some(command.trim()), "the app does not open {link}");
        codes += usize::from(evo_core::MODULES.iter().any(|m| m.code == command));
    }
    assert_eq!(codes, evo_core::MODULES.len(), "a button for every module of the app");
}
