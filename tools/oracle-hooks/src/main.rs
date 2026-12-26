//! `oracle-hooks DIR`: what oxcyde's own code makes of the files evevoid writes into DIR.
//!
//! DIR holds `integrations/evevoid.json` (the launcher manifest) and `bar-lines.txt` (one line a bar script printed). The manifest goes through
//! `integrations::load_with`, the real loader of the shell (unchanged, in orig/), the lines through the real `parse` of plugins.rs. The answer is
//! JSON on stdout, for crates/evo-hooks/tests/hooks.rs to compare with what evo-hooks makes today.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::path::PathBuf;

/// the shell's `crate::proc::have`: whether a program is on PATH. Here every program counts as present, so that `requires` never hides a manifest
mod proc {
    pub fn have(_program: &str) -> bool {
        true
    }
}

#[path = "../orig/shell/src/integrations.rs"]
mod integrations;

#[path = "../orig/plugin_line.rs"]
mod plugin_line;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("oracle-hooks DIR"));
    let reg = integrations::load_with(&[dir.join("integrations")], &|_| true);
    let actions: Vec<Value> = reg
        .actions
        .iter()
        .filter(|a| !a.builtin)
        .map(|a| json!({"from": a.from, "title": a.title, "keywords": a.keywords, "icon": a.icon, "command": a.command}))
        .collect();
    let text = std::fs::read_to_string(dir.join("bar-lines.txt")).unwrap_or_default();
    let lines: Vec<Value> = text
        .lines()
        .map(|l| {
            let (p, interval) = plugin_line::parse(l);
            json!({"line": l, "text": p.text, "icon": p.icon, "color": p.color, "click": p.click, "interval": interval})
        })
        .collect();
    let out = json!({"problems": reg.problems, "actions": actions, "lines": lines});
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
