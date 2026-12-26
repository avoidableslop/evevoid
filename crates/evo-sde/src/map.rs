//! The map of New Eden: where each system lies, in light-years, and which pairs of systems a stargate joins. It is read from `data/map.tsv`,
//! which `tools/gen-sde.mjs` makes from the same file of eve's as the rest of the game data, in the order that file lists them: a route
//! between two equal ways is settled by that order, so it is kept.
//!
//! The names, regions and security of the systems are in [`crate::Sde`]; here is only what the route desk needs on top.

use std::sync::OnceLock;

use crate::ParseError;

static TEXT: &str = include_str!("../data/map.tsv");

/// where a system lies: light-years from the middle of the map
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub struct Map {
    places: Vec<Place>,
    jumps: Vec<(u32, u32)>,
}

fn num<T: std::str::FromStr>(s: &str, what: &str, line: usize) -> Result<T, ParseError> {
    s.parse().map_err(|_| ParseError(format!("line {line}: {what} is not a number: {s:?}")))
}

impl Map {
    /// the map of this build, parsed once
    pub fn get() -> &'static Map {
        static MAP: OnceLock<Map> = OnceLock::new();
        MAP.get_or_init(|| Map::parse(TEXT).expect("the embedded map is checked by the tests of evo-sde"))
    }

    pub fn parse(text: &str) -> Result<Map, ParseError> {
        #[derive(Clone, Copy, PartialEq)]
        enum Sec {
            None,
            Systems,
            Jumps,
        }
        let mut map = Map { places: Vec::new(), jumps: Vec::new() };
        let mut sec = Sec::None;
        for (n, line) in text.lines().enumerate() {
            let n = n + 1;
            if let Some(head) = line.strip_prefix('#') {
                if head.starts_with(" evevoid map v1") {
                    continue;
                }
                sec = match head.split('\t').next().unwrap_or("") {
                    "systems" => Sec::Systems,
                    "jumps" => Sec::Jumps,
                    other => return Err(ParseError(format!("line {n}: a section called {other:?}"))),
                };
                continue;
            }
            let Some(row) = line.strip_prefix('\t') else {
                if line.is_empty() {
                    continue;
                }
                return Err(ParseError(format!("line {n}: a row that does not start with a tab")));
            };
            let f: Vec<&str> = row.split('\t').collect();
            let need = match sec {
                Sec::None => return Err(ParseError(format!("line {n}: a row before any section"))),
                Sec::Systems => 4,
                Sec::Jumps => 2,
            };
            if f.len() != need {
                return Err(ParseError(format!("line {n}: {} fields, wanted {need}", f.len())));
            }
            match sec {
                Sec::Systems => map.places.push(Place { id: num(f[0], "system id", n)?, x: num(f[1], "x", n)?, y: num(f[2], "y", n)?, z: num(f[3], "z", n)? }),
                Sec::Jumps => map.jumps.push((num(f[0], "system id", n)?, num(f[1], "system id", n)?)),
                Sec::None => {}
            }
        }
        if map.places.is_empty() || map.jumps.is_empty() {
            return Err(ParseError("no systems or no stargates".into()));
        }
        Ok(map)
    }

    /// every system's place, in the order of eve's own list
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// every stargate pair, in the order of eve's own list (each pair once; the way back is the same gate)
    pub fn jumps(&self) -> &[(u32, u32)] {
        &self.jumps
    }
}
