// Bakes the game data evevoid needs (item types, market groups, regions, systems, NPC stations) from eve's own baked files
// (`public/data`, which `npm run data:sde` makes from CCP's static-data export), and writes the oracle that checks the Rust reader against
// eve's own type search, run, not copied.
//
//   node tools/gen-sde.mjs /path/to/eve            (Node 22.18+ strips the types itself)
//
// writes crates/evo-sde/data/sde.tsv and crates/evo-sde/data/map.tsv (what the crate embeds) and crates/evo-sde/tests/fixtures/sde-oracle.json

import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { join } from "node:path";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-sde.mjs <path to the eve checkout>");
  process.exit(2);
}
const read = (f) => JSON.parse(readFileSync(join(eve, "public/data", f), "utf8"));
const types = read("types.json");
const groups = read("market-groups.json");
const universe = read("universe.json");
const stations = read("stations.json");
const meta = read("sde-meta.json");
const { searchTypes, resolveType } = await import(pathToFileURL(join(eve, "src/lib/eve/type-search.ts")).href);

const clean = (s) => {
  if (/[\t\r\n]/.test(s) || s !== s.trim()) throw new Error(`a name the format cannot hold: ${JSON.stringify(s)}`);
  return s;
};
const num = (v) => (v === undefined || v === null ? "" : String(v));

const out = [];
out.push(`# evevoid game data v1. Made by tools/gen-sde.mjs from eve's public/data (CCP static-data export, build ${meta.build}, ${meta.release}). Do not edit.`);
out.push(`#types\tid\tname\tgroup\tmarket group\tvolume`);
for (const t of types) out.push(["", t.i, clean(t.n), t.g ?? 0, t.m ?? 0, num(t.v)].join("\t"));
out.push(`#market groups\tid\tname\tparent`);
for (const g of groups) out.push(["", g.i, clean(g.n), g.p ?? 0].join("\t"));
out.push(`#regions\tid\tname`);
for (const r of universe.regions) out.push(["", r.i, clean(r.n)].join("\t"));
out.push(`#constellations\tid\tname\tregion`);
for (const c of universe.consts) out.push(["", c.i, clean(c.n), universe.regions[c.r].i].join("\t"));
out.push(`#systems\tid\tname\tregion\tconstellation\tsecurity`);
for (const s of universe.systems) out.push(["", s.i, clean(s.n), universe.regions[s.r].i, universe.consts[s.c].i, num(s.s)].join("\t"));
out.push(`#stations\tid\tname\tsystem\tregion`);
for (const s of stations) out.push(["", s.i, clean(s.n), s.s, s.r].join("\t"));
writeFileSync(new URL("../crates/evo-sde/data/sde.tsv", import.meta.url), out.join("\n") + "\n");

// the map: each system's place in light-years and the stargate pairs between them, in the order eve's own file lists them (which is the
// order its route planner walks them in, and a tie between two equal routes is settled by that order)
const map = [];
map.push(`# evevoid map v1. Made by tools/gen-sde.mjs from eve's public/data/universe.json (CCP static-data export, build ${meta.build}, ${meta.release}). Do not edit.`);
map.push(`#systems\tid\tx\ty\tz`);
for (const s of universe.systems) map.push(["", s.i, num(s.x), num(s.y), num(s.z)].join("\t"));
map.push(`#jumps\tfrom\tto`);
for (const [a, b] of universe.jumps) map.push(["", a, b].join("\t"));
writeFileSync(new URL("../crates/evo-sde/data/map.tsv", import.meta.url), map.join("\n") + "\n");

// what eve's own search answers: every prefix of some names, mid-name pieces, other cases, short and odd queries
const rng = (() => {
  let h = 2463534242;
  return () => {
    h ^= h << 13; h >>>= 0; h ^= h >>> 17; h ^= h << 5; h >>>= 0;
    return h / 4294967296;
  };
})();
const queries = new Set(["tritanium", "TRITANIUM", "  Tritanium ", "trit", "plex", "raven", "mk", "ab", "a", "", " ", "zzzz", "ß", "i", "ii", "isogen", "pyerite", "compressed", "blueprint", "Rifter", "a b", "-", "100mn", "'", "τ", "\ufeffTritanium", "\u0085Tritanium", "\u00a0Tritanium\u2003", "\u2028Isogen\u3000", "\u200bPyerite", "😀", "😀😀"]);
const pick = () => types[Math.floor(rng() * types.length)];
for (let i = 0; i < 160; i++) {
  const n = pick().n;
  const len = 2 + Math.floor(rng() * Math.max(1, n.length - 1));
  queries.add(n.slice(0, len));
  const at = Math.floor(rng() * n.length);
  queries.add(n.slice(at, at + 2 + Math.floor(rng() * 5)));
  if (i % 4 === 0) queries.add(n.toLowerCase());
  if (i % 7 === 0) queries.add(n);
}
const ids = (rows) => rows.map((t) => t.i);
const search = [...queries].map((q) => ({ q, ids: ids(searchTypes(types, q, 24)), top: ids(searchTypes(types, q, 1)), resolved: resolveType(types, q)?.i ?? null }));

// a spread of records straight from eve's files, to compare with what the Rust reader makes of the baked text
const sample = (list, n) => Array.from({ length: n }, (_, k) => list[Math.floor((k * list.length) / n)]);
const records = {
  types: [...sample(types, 300), ...types.filter((t) => /[^\x20-\x7e]/.test(t.n)).slice(0, 20), types[0], types[types.length - 1]].map((t) => ({ i: t.i, n: t.n, g: t.g ?? 0, m: t.m ?? 0, v: t.v ?? null })),
  groups: sample(groups, 80).map((g) => ({ i: g.i, n: g.n, p: g.p ?? 0 })),
  regions: universe.regions,
  constellations: universe.consts.map((c) => ({ i: c.i, n: c.n, r: universe.regions[c.r].i })),
  systems: sample(universe.systems, 150).map((s) => ({ i: s.i, n: s.n, r: universe.regions[s.r].i, c: universe.consts[s.c].i, s: s.s ?? null })),
  stations: sample(stations, 150).map((s) => ({ i: s.i, n: s.n, s: s.s, r: s.r })),
  points: sample(universe.systems, 200).map((s) => ({ i: s.i, x: s.x, y: s.y, z: s.z })),
  jumps: sample(universe.jumps, 300),
};
const counts = { types: types.length, groups: groups.length, regions: universe.regions.length, constellations: universe.consts.length, systems: universe.systems.length, stations: stations.length, jumps: universe.jumps.length };
writeFileSync(
  new URL("../crates/evo-sde/tests/fixtures/sde-oracle.json", import.meta.url),
  JSON.stringify({ source: "eve public/data + src/lib/eve/type-search.ts, executed", build: meta.build, counts, search, records }) + "\n",
);
console.log(`${types.length} types, ${groups.length} market groups, ${universe.regions.length} regions, ${universe.consts.length} constellations, ${universe.systems.length} systems, ${universe.jumps.length} gate pairs, ${stations.length} stations; ${search.length} searches`);
