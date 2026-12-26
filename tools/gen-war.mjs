// Dumps what eve's own faction-warfare board (`src/server/services/fw.ts`: the front line and the scoreboard behind /api/fw) makes of
// boards built to lie on its edges, for crates/evo-war/tests/parity.rs to replay.
//
//   node tools/gen-war.mjs /path/to/eve
//
// The service is run, not copied: its two imports (the ESI client and `server-only`) are replaced by tools/war-hooks.mjs, and the
// universe it looks systems up in is eve's baked one. The edges are the ones a port gets wrong: a threshold of zero or none, points that
// are missing, a percent that lands on exactly a half (JavaScript rounds those up) or that a float lands just under one when the points are divided before they are scaled, a count that overshoots its threshold, a system in
// w-space or one the game's data does not know, an owner or occupier that is absent or null, and sorts full of ties (which must keep the
// order ESI gave).

import { readFileSync, writeFileSync } from "node:fs";
import { register } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-war.mjs <path to the eve checkout>");
  process.exit(2);
}
process.chdir(eve); // the service reads public/data relative to here
register(pathToFileURL(join(eve, "tests/setup/alias-hooks.mjs")).href);
register("./war-hooks.mjs", import.meta.url); // registered last, so it answers first
globalThis.__war = { systems: [], stats: [], factions: [] };
const { fwBoard } = await import(pathToFileURL(join(eve, "src/server/services/fw.ts")).href);
const { FACS: eveFacs } = await import(pathToFileURL(join(eve, "src/features/war/facs.ts")).href);
const { secDisp, secStr, secBand, secColor } = await import(pathToFileURL(join(eve, "src/lib/format.ts")).href);

const universe = JSON.parse(readFileSync(join(eve, "public/data/universe.json"), "utf8"));
const kspace = universe.systems.filter((s) => s.i < 31000000).map((s) => s.i);
const wspace = universe.systems.filter((s) => s.i >= 31000000).map((s) => s.i);

let state = 0x3a7f1;
const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (xs) => xs[int(0, xs.length - 1)];

const STATES = ["uncontested", "contested", "vulnerable", "captured"];
const FACTIONS = [500001, 500002, 500003, 500004, 500010, 500011];
// (points, threshold) pairs where the percent is awkward: exact halves, overshoot, zero, none, a third, a seventh
const PAIRS = [[0, 3000], [3000, 3000], [4500, 3000], [1, 200], [1, 8], [3, 8], [5, 8], [900, 75000], [37500, 75000], [74999, 75000], [75000, 75000], [100, 7], [1, 3], [2, 3],
  [199, 200], [201, 200], [23, 40], [29, 200], [92, 160], [161, 280], [-5, 100], [0, 0], [10, 0], [50, -10], [1, 1], [7, 14], [1, 400], [3, 400], [123456, 1000000]];

function system(id, extra = {}) {
  const [vp, th] = pick(PAIRS);
  const s = {
    contested: pick(STATES),
    occupier_faction_id: pick(FACTIONS),
    owner_faction_id: pick(FACTIONS),
    solar_system_id: id,
    victory_points: vp,
    victory_points_threshold: th,
    ...extra,
  };
  // what ESI may leave out, and what eve guards
  const r = rnd();
  if (r < 0.05) delete s.victory_points;
  else if (r < 0.1) delete s.victory_points_threshold;
  else if (r < 0.13) delete s.occupier_faction_id;
  else if (r < 0.16) delete s.owner_faction_id;
  else if (r < 0.18) s.owner_faction_id = null;
  else if (r < 0.2) s.advantage_faction_id = pick(FACTIONS);
  return s;
}

function stat(id) {
  const k = int(0, 6) === 0 ? pick([0, 100, 100, 250]) : int(0, 5000);
  const v = int(0, 2000000);
  const s = { faction_id: id, pilots: int(0, 60000), systems_controlled: int(0, 70) };
  const form = int(0, 6);
  if (form <= 2) { s.kills = { last_week: k, total: k * 10, yesterday: int(0, k) }; s.victory_points = { last_week: v, total: v * 10, yesterday: 0 }; }
  else if (form === 3) { s.kills_last_week = k; s.victory_points_last_week = v; }
  else if (form === 4) { s.kills = { last_week: k }; s.kills_last_week = k + 1; s.victory_points_last_week = v; } // the nested one wins
  else if (form === 5) { s.kills = { last_week: null }; s.kills_last_week = k; s.victory_points = {}; }
  // form 6: neither
  if (int(0, 8) === 0) delete s.pilots;
  if (int(0, 9) === 0) s.systems_controlled = null;
  return s;
}

const boards = [];
const add = (systems, stats) => boards.push({ systems, stats });

// the awkward pairs, each on a known system, in every state
for (const [vp, th] of PAIRS) {
  add(STATES.map((c, i) => ({ contested: c, occupier_faction_id: 500001, owner_faction_id: 500002, solar_system_id: kspace[i * 7], victory_points: vp, victory_points_threshold: th })), []);
}
// unknown places: w-space, an id the game does not have, an abyssal one, and a state eve does not list
add([
  { contested: "contested", occupier_faction_id: 500001, owner_faction_id: 500001, solar_system_id: wspace[0], victory_points: 5, victory_points_threshold: 10 },
  { contested: "contested", occupier_faction_id: 500001, owner_faction_id: 500001, solar_system_id: 30999999, victory_points: 5, victory_points_threshold: 10 },
  { contested: "contested", occupier_faction_id: 500001, owner_faction_id: 500001, solar_system_id: 32000001, victory_points: 5, victory_points_threshold: 10 },
  { contested: "contested", occupier_faction_id: 500001, owner_faction_id: 500001, solar_system_id: 1, victory_points: 5, victory_points_threshold: 10 },
  { contested: "disputed", occupier_faction_id: 500001, owner_faction_id: 500001, solar_system_id: kspace[3], victory_points: 9, victory_points_threshold: 10 },
  { contested: "vulnerable", occupier_faction_id: 500003, owner_faction_id: 500001, solar_system_id: kspace[4], victory_points: 9, victory_points_threshold: 10 },
], []);
add([], []);
// random boards, of every size that matters, over few distinct points so the sort is full of ties
for (const n of [1, 2, 3, 5, 8, 12, 19, 20, 21, 22, 25, 30, 40, 60, 100, 160, 160, 160, 200]) {
  for (let rep = 0; rep < (n >= 100 ? 2 : 4); rep++) {
    const ids = new Set();
    while (ids.size < n) ids.add(pick(kspace));
    const systems = [...ids].map((id) => system(id));
    // a w-space system and a duplicate row now and then
    if (rep % 2 === 1) systems.splice(int(0, systems.length), 0, system(pick(wspace)));
    if (rep === 3 && systems.length) systems.push({ ...systems[0] });
    add(systems, []);
  }
}
// scoreboards
for (const n of [0, 1, 2, 4, 6, 7, 9]) {
  for (let rep = 0; rep < 5; rep++) {
    const ids = [...FACTIONS, 500019, 500012, 500013].slice(0, n);
    add([], ids.map((id) => stat(id)));
  }
}
// ties: every faction with the same kills, in ESI's order
add([], FACTIONS.map((id) => ({ faction_id: id, pilots: id - 500000, systems_controlled: 1, kills: { last_week: 100 }, victory_points: { last_week: id } })));
// and both together, a real-looking board
add(boards[boards.length - 25 > 0 ? boards.length - 25 : 0].systems, FACTIONS.map((id) => stat(id)));

const cases = [];
for (const b of boards) {
  globalThis.__war = { systems: b.systems, stats: b.stats, factions: [] };
  const out = await fwBoard();
  cases.push({
    systems: b.systems,
    stats: b.stats,
    front: out.systems.map((s) => ({ id: s.id, name: s.name, sec: s.sec ?? null, contest: s.contest, state: s.state, owner: s.owner, occupier: s.occupier })),
    board: out.stats.map((s) => ({ id: s.id, pilots: s.pilots, kills: s.kills_last_week, vp: s.vp_last_week, held: s.systems_controlled })),
  });
}
// how a security is shown: every thousandth from -1 to 1, the edges of the rounding, and the true security of every system there is
const secs = new Set();
for (let k = -1000; k <= 1000; k++) secs.add(k / 1000);
for (const e of [0.0499999, 0.05, 0.0500001, 0.44999999, 0.45, 0.4500001, 0.95, 0.9500001, -0.05, -0.0499999, -0.45, -0.95, 0.25, 0.35, 0.15, 1e-9]) secs.add(e);
for (const s of universe.systems) if (typeof s.s === "number") secs.add(s.s);
const sec = [...secs].map((v) => ({ v, disp: secDisp(v), str: secStr(v), band: secBand(v), color: secColor(v) }));
writeFileSync(
  new URL("../crates/evo-war/tests/fixtures/war-oracle.json", import.meta.url),
  JSON.stringify({ source: "eve src/server/services/fw.ts fwBoard and src/lib/format.ts, executed on boards and values built to lie on their edges", cases, sec, facs: eveFacs }) + "\n",
);
const rows = cases.reduce((n, c) => n + c.systems.length + c.stats.length, 0);
console.log(`${cases.length} boards, ${rows} input rows, ${cases.reduce((n, c) => n + c.front.length, 0)} front-line rows`);
