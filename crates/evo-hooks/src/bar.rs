//! The bar module and desktop widget: `~/.config/xcywm/scripts/evevoid` is an executable that prints one JSON line (`evevoid bar` makes it), and
//! oxcyde lists it as the module `x:evevoid` in settings → bar and as a source of the `script` widget. It shows EVE time (UTC) and, in the hour
//! before the daily downtime, a countdown. Nothing is fetched: it is clock arithmetic, so it costs a process start every `INTERVAL` seconds.
//!
//! The line is the one `plugins.rs` of the shell parses (`tools/oracle-hooks` compiles that parser and `tests/hooks.rs` feeds it these lines).

use serde_json::json;

/// the daily downtime of Tranquility starts at 11:00 UTC
pub const DOWNTIME_HOUR_UTC: u64 = 11;
/// how often the shell runs the script again (it spawns a shell each time, so not faster than this)
pub const INTERVAL: u64 = 30;
/// the countdown replaces the clock this long before downtime
pub const WARN_SECS: u64 = 3600;

const DAY: u64 = 86_400;

/// seconds until the next downtime (0 at 11:00:00 itself)
pub fn secs_to_downtime(now: u64) -> u64 {
    let tod = now % DAY;
    (DOWNTIME_HOUR_UTC * 3600 + DAY - tod) % DAY
}

pub fn clock(now: u64) -> String {
    let tod = now % DAY;
    format!("{:02}:{:02}", tod / 3600, tod % 3600 / 60)
}

fn hm(secs: u64) -> String {
    format!("{}h {:02}m", secs / 3600, secs % 3600 / 60)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub icon: &'static str,
    pub color: &'static str,
    pub click: &'static str,
    pub interval: u64,
}

pub fn line(now: u64) -> Line {
    let until = secs_to_downtime(now);
    let (first, color) = if until == 0 {
        ("DT now".to_string(), "warn")
    } else if until <= WARN_SECS {
        (format!("DT {}m", until.div_ceil(60)), "warn")
    } else {
        (format!("EVE {}", clock(now)), "text")
    };
    // the bar shows the first line, a widget all of them
    let text = format!("{first}\ndowntime 11:00 UTC, in {}", hm(until));
    Line { text, icon: "clock", color, click: "evevoid", interval: INTERVAL }
}

impl Line {
    pub fn json(&self) -> String {
        json!({"text": self.text, "icon": self.icon, "color": self.color, "click": self.click, "interval": self.interval}).to_string()
    }
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// what goes in `~/.config/xcywm/scripts/evevoid`
pub const SCRIPT: &str = r#"#!/bin/sh
# xcywm-script: EVE time and the countdown to downtime (evevoid)
command -v evevoid >/dev/null 2>&1 || { printf '{"text":"evevoid?","icon":"close","color":"warn","interval":600}\n'; exit 0; }
exec evevoid bar
"#;

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_798_243_200; // a midnight UTC

    #[test]
    fn the_countdown_counts_to_eleven_and_wraps() {
        assert_eq!(secs_to_downtime(T0), 11 * 3600);
        assert_eq!(secs_to_downtime(T0 + 11 * 3600), 0);
        assert_eq!(secs_to_downtime(T0 + 11 * 3600 + 1), DAY - 1);
        assert_eq!(secs_to_downtime(T0 + 23 * 3600), 12 * 3600);
        for s in (0..DAY * 3).step_by(37) {
            let u = secs_to_downtime(T0 + s);
            assert!(u < DAY);
            assert_eq!((T0 + s + u) % DAY, DOWNTIME_HOUR_UTC * 3600);
        }
    }

    #[test]
    fn the_bar_shows_the_clock_and_then_the_countdown() {
        assert!(line(T0 + 3 * 3600 + 23 * 60).text.starts_with("EVE 03:23\n"));
        assert_eq!(line(T0 + 3 * 3600).color, "text");
        let near = line(T0 + 11 * 3600 - 42 * 60);
        assert!(near.text.starts_with("DT 42m\n") && near.color == "warn", "{}", near.text);
        assert!(line(T0 + 11 * 3600 - 1).text.starts_with("DT 1m\n"), "a minute started is a minute left");
        assert!(line(T0 + 11 * 3600).text.starts_with("DT now\n"));
        assert!(line(T0 + 11 * 3600 + 5).text.starts_with("EVE 11:00\n"));
    }

    #[test]
    fn the_line_is_one_json_object_on_one_line() {
        for s in (0..DAY).step_by(601) {
            let j = line(T0 + s).json();
            assert!(!j.contains('\n'), "{j}");
            let v: serde_json::Value = serde_json::from_str(&j).unwrap();
            assert_eq!(v["interval"], INTERVAL);
            assert!(v["text"].as_str().unwrap().lines().count() == 2);
        }
    }

    #[test]
    fn the_script_guards_a_missing_program() {
        assert!(SCRIPT.starts_with("#!/bin/sh\n"));
        assert!(SCRIPT.lines().any(|l| l.starts_with("# xcywm-script:")));
        assert!(SCRIPT.contains("exec evevoid bar"));
    }
}
