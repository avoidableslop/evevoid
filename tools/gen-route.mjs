// Dumps what eve's own route code (`src/lib/eve/route-graph.ts`: the gate path, and `src/lib/eve/jump.ts`: the capital jump-drive chain)
// answers on the real map and on thousands of small made-up ones, for crates/evo-route/tests/parity.rs to replay.
//
//   node tools/gen-route.mjs /path/to/eve
//
// The code is run, not copied. The cases are of these kinds:
//   * the real map: pairs of systems drawn at random, pairs a few gates apart, every pair of the five trade hubs, pairs with nowhere to go
//     (wormhole space has no gates), the same system twice, and names typed every way a person types them (capitals, a start of a name,
//     an id, white space, a name that is two systems' start, one that is nobody's), planned in both modes;
//   * small made-up maps, where what the real one never does happens: two equal routes (the first of them wins, and which is first is
//     the order the gates were listed in), a gate to a system the list lacks, a gate from a system to itself, the same pair listed both
//     ways, every security at its edge (0.45, 0.449, 0.05, 0, -1);
//   * jump chains on the real map with every hull's range, every skill level, either way of counting fatigue, and the highsec rule;
//   * jump chains on small made-up spaces where the names of wormhole and abyssal systems stand among normal ones, regions bar Pochven and
//     the wormhole regions, two systems lie at the same place, a system sits just where the range ends, skills are not whole numbers or
//     not numbers at all, and a line of systems a light-year apart runs a chain to the sixty-jump limit and past it;
//   * the distance between two systems, to the last bit (V8's `Math.hypot` is not the C library's), the security band at its edges, and the
//     five hull classes with their ranges and fuel figures.
// A number that is not finite is written as the string "NaN", "Infinity" or "-Infinity" (JSON has none of them).

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-route.mjs <path to the eve checkout>");
  process.exit(2);
}
const load = (p) => import(pathToFileURL(join(eve, p)).href);
const { buildAdjacency, findGatePath, resolveSystem } = await load("src/lib/eve/route-graph.ts");
const { HULL_RANGES, distLy, planJump } = await load("src/lib/eve/jump.ts");
const { secBand } = await load("src/lib/format.ts");

const universe = JSON.parse(readFileSync(join(eve, "public/data/universe.json"), "utf8"));
const systems = universe.systems;
const regions = universe.regions;

let state = 0x51a7e;
const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (xs) => xs[int(0, xs.length - 1)];
const enc = (x) => (typeof x === "number" && !Number.isFinite(x) ? (Number.isNaN(x) ? "NaN" : x > 0 ? "Infinity" : "-Infinity") : x);
const shuffle = (xs) => {
  const a = xs.slice();
  for (let i = a.length - 1; i > 0; i--) {
    const j = int(0, i);
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
};

// ── the security band, at its edges ────────────────────────────────────────────────────────────
const SECS = [1, 0.9999, 0.95, 0.5, 0.45, 0.449999, 0.4499999999, 0.450000001, 0.44, 0.3, 0.1, 0.05, 1e-9, 5e-324, 0, -0, -0.001, -0.1, -0.45, -1, -1.05, -1.1, 2, NaN, Infinity, -Infinity];
const bands = SECS.map((s) => [enc(s), secBand(s)]);

// ── the five hull classes, as eve's page lists them ──────────────────────────────────────────────
const hulls = HULL_RANGES.map((h) => [h.id, h.name, h.baseLy, h.isoPerLy, h.fuelMult]);

// ── the distance, to the last bit ──────────────────────────────────────────────────────────────
const dist = [];
for (let k = 0; k < 4000; k++) {
  const a = pick(systems);
  const b = k % 10 === 0 ? pick(systems.filter((s) => Math.abs(s.x - a.x) < 3)) : pick(systems);
  dist.push([a.i, b.i, distLy(a, b)]);
}
const ODD = [0, -0, 1, -1, 3, 4, 12, 13, 0.1, 0.2, 0.30000000000000004, 1e-200, 1e200, 1e154, 3e-320, 5e-324, 1.7976931348623157e308, NaN, Infinity, -Infinity];
const hypot = [];
for (let k = 0; k < 600; k++) {
  const p = [pick(ODD), pick(ODD), pick(ODD), pick(ODD), pick(ODD), pick(ODD)];
  hypot.push([...p.map(enc), enc(distLy({ x: p[0], y: p[1], z: p[2] }, { x: p[3], y: p[4], z: p[5] }))]);
}

// ── names typed every way ──────────────────────────────────────────────────────────────────────
const byId = new Map(systems.map((s) => [s.i, s]));
const byName = new Map(systems.map((s) => [s.n.toUpperCase(), s]));
const resolve = [];
const ask = (q) => resolve.push([q, resolveSystem(byId, byName, q)?.i ?? null]);
const mixCase = (n) => [...n].map((c) => (rnd() < 0.5 ? c.toLowerCase() : c.toUpperCase())).join("");
for (let k = 0; k < 2500; k++) {
  const s = pick(systems);
  const r = rnd();
  ask(r < 0.4 ? s.n : r < 0.6 ? s.n.toLowerCase() : r < 0.8 ? mixCase(s.n) : r < 0.9 ? ` ${s.n}\t` : String(s.i));
}
for (let k = 0; k < 3500; k++) {
  const s = pick(systems);
  const len = int(1, Math.min(5, s.n.length));
  ask(pick(["", " ", "\u00a0"]) + s.n.slice(0, len) + pick(["", " "]));
}
for (const q of ["", " ", "\t", "J", "j", "Ji", "Jit", "jita", "JITA", "Jita ", "A", "Am", "Ama", "Amarr", "amar", "0", "00", "0030000142", "30000142", " 30000142 ", "3e7", "-30000142", "30000142.0", "30000142a", "99999999999999999999999", "4294967296", "30000142\n", "Nowhere", "ıtamo", "ſ", "ß", "İ", "Ａｍａｒｒ", "\ufeffJita", "Jita\u2028", "Jita\u200b", "\u0085Jita", "D-P", "D-PNP9", "d-pnp9", "1DQ1-A", "J7-BDX", "j1226-0", "Thera", "thera", "TH", "Sentinel", "AD001", "J000001", "😀", "Jita😀"]) ask(q);

// ── gate paths on the real map ─────────────────────────────────────────────────────────────────
const adj = buildAdjacency(universe.jumps);
const kspace = systems.filter((s) => adj.has(s.i));
const walk = (from, steps) => {
  let cur = from.i;
  for (let k = 0; k < steps; k++) {
    const nb = adj.get(cur);
    if (!nb?.length) break;
    cur = pick(nb);
  }
  return byId.get(cur);
};
const idOf = (q) => resolveSystem(byId, byName, q);
// `/api/route`: a name that is nobody's is no route
const planRoute = (fq, tq, mode) => {
  const from = resolveSystem(byId, byName, fq);
  const to = resolveSystem(byId, byName, tq);
  if (!from || !to) return { legs: [], jumps: 0, mode, found: false };
  return findGatePath(adj, byId, from, to, mode);
};
const routeRow = (fq, tq, mode) => {
  const r = planRoute(fq, tq, mode);
  const ids = r.legs.map((l) => l.system.i);
  const nums = r.legs.map((l) => l.jumps);
  const plain = nums.every((n, i) => n === i);
  return { f: fq, t: tq, m: mode, ok: r.found, jumps: r.jumps, legs: ids, ...(plain ? {} : { nums }) };
};
const names = (s, how) => (how < 0.6 ? s.n : how < 0.8 ? String(s.i) : how < 0.9 ? s.n.toLowerCase() : ` ${s.n} `);
const gates = [];
const pair = (a, b) => {
  const fq = names(a, rnd());
  const tq = names(b, rnd());
  for (const mode of ["shortest", "secure"]) gates.push(routeRow(fq, tq, mode));
};
for (let k = 0; k < 1800; k++) pair(pick(kspace), pick(kspace));
for (let k = 0; k < 500; k++) {
  const a = pick(kspace);
  pair(a, walk(a, int(1, 14)));
}
const hubs = ["Jita", "Amarr", "Dodixie", "Rens", "Hek"];
for (const a of hubs) for (const b of hubs) pair(idOf(a), idOf(b));
for (let k = 0; k < 40; k++) {
  const w = pick(systems.filter((s) => !adj.has(s.i)));
  pair(w, pick(systems));
  pair(pick(kspace), w);
}
for (let k = 0; k < 8; k++) pair(pick(kspace), { n: pick(["Nowhere", "", "J", "Ama"]), i: 0 });
for (let k = 0; k < 8; k++) {
  const a = pick(kspace);
  pair(a, a);
}

// ── gate paths on small made-up maps ───────────────────────────────────────────────────────────
const PALETTE = [1, 0.95, 0.7, 0.5, 0.45, 0.449, 0.44, 0.3, 0.1, 0.05, 0, -0.1, -0.5, -1];
const small = [];
for (let g = 0; g < 320; g++) {
  const n = int(2, g % 4 === 0 ? 40 : 14);
  const ids = [];
  while (ids.length < n) {
    const id = 30000000 + int(1, 9999);
    if (!ids.includes(id)) ids.push(id);
  }
  const list = ids.map((i) => ({ i, n: `S${i}`, r: 0, c: 0, s: pick(PALETTE), f: 0, x: 0, y: 0, z: 0 }));
  const edges = [];
  const m = int(n - 1, n * 3);
  for (let k = 0; k < m; k++) {
    // now and then a gate to a system the list lacks, to itself, or the same pair once more the other way
    const a = pick(ids);
    const r = rnd();
    const b = r < 0.04 ? 30010000 + int(1, 9) : r < 0.07 ? a : pick(ids);
    edges.push([a, b]);
    if (rnd() < 0.08) edges.push([b, a]);
  }
  if (g % 3 === 0) for (let k = 1; k < n; k++) edges.push([ids[k - 1], ids[k]]); // a chain: connected, so there is a route to find
  const sadj = buildAdjacency(edges);
  const sbyId = new Map(list.map((s) => [s.i, s]));
  const cases = [];
  for (let k = 0; k < 16; k++) {
    const a = pick(list);
    const b = k % 8 === 0 ? a : pick(list);
    for (const [mode, bit] of [["shortest", 0], ["secure", 1]]) {
      const r = findGatePath(sadj, sbyId, a, b, mode);
      const nums = r.legs.map((l) => l.jumps);
      cases.push([a.i, b.i, bit, r.found, r.jumps, r.legs.map((l) => l.system.i), nums.every((x, i) => x === i) ? null : nums]);
    }
  }
  small.push({ systems: list.map((s) => [s.i, s.s]), jumps: edges, cases });
}

// ── jump chains on the real map ────────────────────────────────────────────────────────────────
const planRow = (list, regs, fq, tq, base, opts) => {
  const p = planJump(list, fq, tq, base, { ...opts, ...(regs ? { regions: regs } : {}) });
  return {
    ok: p.found,
    reason: p.reason ?? null,
    legs: p.legs.map((l) => [l.from.i, l.to.i, enc(l.ly), enc(l.isotopes), enc(l.cooldownMin), enc(l.fatigueAfterMin), enc(l.fromSec), enc(l.toSec)]),
    totals: [enc(p.totalLy), enc(p.totalIsotopes), enc(p.totalCooldownMin), enc(p.finalFatigueMin), enc(p.rangeLy)],
    warnings: p.warnings,
  };
};
const optsRow = (o) => ({
  jdc: o.jdc === undefined ? null : enc(o.jdc),
  jfc: o.jfc === undefined ? null : enc(o.jfc),
  iso: o.isoPerLy === undefined ? null : enc(o.isoPerLy),
  avoid: !!o.avoidHs,
  fuel: o.fuelMult === undefined ? null : enc(o.fuelMult),
  wait: o.waitOutCooldown !== false,
  regions: !!o.regions,
});
const jumps = [];
const jump = (fq, tq, base, o) => {
  const p = planRow(systems, o.regions ? regions : undefined, fq, tq, base, o);
  jumps.push({ f: fq, t: tq, base: enc(base), opts: optsRow(o), ...p });
};
const lowsec = systems.filter((s) => s.s <= 0.45 && adj.has(s.i));
for (let k = 0; k < 520; k++) {
  const h = pick(HULL_RANGES);
  const a = pick(k % 3 === 0 ? kspace : lowsec);
  const b = pick(k % 3 === 0 ? kspace : lowsec);
  jump(a.n, k % 5 === 0 ? b.n.toLowerCase() : b.n, h.baseLy, {
    jdc: pick([undefined, 5, 4, 3, 0, 2.5]),
    jfc: pick([undefined, 5, 4, 0, 1]),
    isoPerLy: pick([undefined, h.isoPerLy, 3000, 700, 9100]),
    avoidHs: rnd() < 0.4,
    fuelMult: pick([undefined, h.fuelMult, 1]),
    waitOutCooldown: pick([undefined, true, false]),
    regions: rnd() < 0.8,
  });
}
// the trips people plan: hub to hub, every hull, the longest range and the shortest
for (const [a, b] of [["Jita", "Amarr"], ["Jita", "Dodixie"], ["Amarr", "Hek"], ["Rens", "Jita"], ["Hek", "Dodixie"]]) {
  for (const h of HULL_RANGES) for (const jdc of [5, 0]) jump(a, b, h.baseLy, { jdc, regions: true, avoidHs: false, isoPerLy: h.isoPerLy, fuelMult: h.fuelMult });
}
// the same system, a name that is nobody's, a range that is none
for (const [a, b, base, o] of [["Jita", "Jita", 4, {}], ["Jita", "Nowhere", 4, {}], ["Jita", "", 4, {}], ["", "Jita", 4, {}], ["Jita", "Amarr", 0, {}], ["Jita", "Amarr", -3, {}], ["Jita", "Amarr", NaN, {}], ["Jita", "Amarr", Infinity, {}], ["Jita", "Amarr", 4, { jdc: NaN }], ["Jita", "Amarr", 4, { jdc: -9 }], ["Jita", "Amarr", 4, { jdc: 99, jfc: 99 }], ["Jita", "Amarr", 4, { isoPerLy: NaN }], ["Jita", "Amarr", 4, { fuelMult: Infinity }], ["Thera", "Jita", 4, { regions: true }], ["Jita", "J123456", 4, { regions: true }], ["Jita", "AD001", 4, {}], ["Jita", "Jita2", 4, {}]]) {
  jump(a, b, base, { regions: true, ...o });
}

// ── jump chains on small made-up spaces ────────────────────────────────────────────────────────
// the regions that bar a chain are Pochven (10000070) and every id from 11000001 up: the ids on each side of those edges are here too
const REGIONS = [10000002, 10000043, 10000070, 11000005, 14000001, 19000001, 10000069, 10000071, 11000000, 11000001];
const WEIRD = ["J123456", "J1226-0", "AD123", "Thera", "thera", "Sentinel MZ", "J7-BDX", "J2-PZ6", "AD12", "J12345", "J1234567", "j123456", "J123-4", "J12345-6", "J1226-", "J1226-0-1", "ad123", "Conflux Eyrie", "Azdaja Redoubt", "Liberated Barbican", "Sanctified Videtre"];
const SSEC = [1, 0.9, 0.5, 0.45, 0.4, 0.2, 0.05, 0, -0.3, -1, -1.04, -1.05, -1.06, -1.1];
const space = [];
for (let sp = 0; sp < 180; sp++) {
  const n = int(4, sp % 3 === 0 ? 70 : 22);
  const reach = pick([2, 5, 9, 20]);
  const list = [];
  const used = new Set();
  for (let k = 0; k < n; k++) {
    let name = rnd() < 0.2 ? pick(WEIRD) : `Sys${k}${pick(["", "A", "-B"])}`;
    while (used.has(name.toUpperCase())) name += "x";
    used.add(name.toUpperCase());
    const at = list.length && rnd() < 0.12 ? pick(list) : null; // two systems at one place: equal distances, a tie for the order to settle
    list.push({
      i: 30000000 + k * 7 + int(0, 6),
      n: name,
      r: int(0, REGIONS.length - 1),
      c: 0,
      s: pick(SSEC),
      f: 0,
      x: at ? at.x : Math.round((rnd() * 2 - 1) * reach * 100) / 100,
      y: at ? at.y : Math.round((rnd() * 2 - 1) * reach * 100) / 100,
      z: at ? at.z : Math.round((rnd() * 2 - 1) * reach * 100) / 100,
    });
  }
  // a system just where the range ends: 3 ly along the x axis from the first, so a range of 3 (or 6 at JDC 0 of a 6-ly hull) reaches it exactly
  if (sp % 4 === 0 && list.length > 2) Object.assign(list[1], { x: list[0].x + 3, y: list[0].y, z: list[0].z });
  // two systems at the same place just where the range ends, the nearer in the list first: a jump of exactly the range goes straight to the
  // one asked for, and does not land on its twin first
  const twins = sp % 8 === 0 && list.length > 3;
  if (twins) {
    for (const [k, name] of [[1, "TwinA"], [2, "TwinB"]]) Object.assign(list[k], { n: name, r: 0, s: 0.2, x: list[0].x + 3, y: list[0].y, z: list[0].z });
  }
  const regs = REGIONS.map((i) => ({ i, n: `R${i}` }));
  const cases = [];
  const ask = (s) => {
    const r = rnd();
    return r < 0.55 ? s.n : r < 0.7 ? s.n.toLowerCase() : r < 0.8 ? s.n.slice(0, int(1, 3)) : r < 0.9 ? String(s.i) : pick(["", "nowhere", " "]);
  };
  for (let k = 0; k < 14; k++) {
    const a = pick(list);
    const b = k % 9 === 0 ? a : pick(list);
    const o = {
      jdc: pick([undefined, 5, 3, 0, 1.5, -2, 8, NaN]),
      jfc: pick([undefined, 5, 0, 2, 7, NaN]),
      isoPerLy: pick([undefined, 0, 700, 3000, 9100, 123.45, -50]),
      avoidHs: rnd() < 0.5,
      fuelMult: pick([undefined, 0.5, 1, 2]),
      waitOutCooldown: pick([undefined, true, false]),
      regions: rnd() < 0.7,
    };
    const base = pick([1, 2.5, 3, 3.5, 3.75, 4, 5, 6, 0.4, 0, NaN]);
    const fq = ask(a);
    const tq = ask(b);
    cases.push({ f: fq, t: tq, base: enc(base), opts: optsRow(o), ...planRow(list.map((s) => ({ ...s })), o.regions ? regs : undefined, fq, tq, base, o) });
  }
  if (twins) {
    for (const o of [{ jdc: 0, regions: true }, { jdc: 0, avoidHs: true, regions: true }, { jdc: 0, regions: false }, { jdc: 0, waitOutCooldown: false, regions: true }]) {
      cases.push({ f: list[0].n, t: "TwinB", base: enc(3), opts: optsRow(o), ...planRow(list.map((s) => ({ ...s })), o.regions ? regs : undefined, list[0].n, "TwinB", 3, o) });
    }
  }
  space.push({ systems: list.map((s) => [s.i, s.n, REGIONS[s.r], enc(s.s), s.x, s.y, s.z]), cases });
}

// a line of systems a light-year apart: the range ends exactly on the next one, sixty jumps is the most a chain may make, and the fatigue
// and the cooldown climb to their caps on the way
for (const [count, spacing, base, jdc, waitOutCooldown] of [[2, 1, 1, 0, true], [3, 1, 1, 0, true], [61, 1, 1, 0, true], [62, 1, 1, 0, true], [63, 1, 1, 0, false], [80, 1, 1, 0, true], [40, 1, 1, 0, false], [40, 1.01, 1, 0, true], [30, 2, 2.5, 0, true], [30, 1, 1, 5, true], [12, 1, 3, 5, false], [3, 29, 40, 0, true], [3, 30, 40, 0, true], [3, 35, 40, 0, true]]) {
  const list = Array.from({ length: count }, (_, k) => ({ i: 31000000 + k, n: `L${k}`, r: 0, c: 0, s: -0.2, f: 0, x: k * spacing, y: 0, z: 0 }));
  const regs = [{ i: 10000002, n: "R" }];
  const cases = [];
  for (const [fq, tq] of [["L0", `L${count - 1}`], [`L${count - 1}`, "L0"], ["L0", `L${Math.floor(count / 2)}`]]) {
    const o = { jdc, waitOutCooldown, regions: true };
    cases.push({ f: fq, t: tq, base: enc(base), opts: optsRow(o), ...planRow(list, regs, fq, tq, base, o) });
  }
  space.push({ systems: list.map((s) => [s.i, s.n, 10000002, enc(s.s), s.x, s.y, s.z]), cases });
}

const stats = {
  gateReal: gates.length,
  gateRealFound: gates.filter((g) => g.ok).length,
  gateRealSafeDiffers: gates.filter((g, i) => g.m === "shortest" && g.ok && gates[i + 1].ok && (gates[i + 1].jumps !== g.jumps || gates[i + 1].legs.join() !== g.legs.join())).length,
  gateSmall: small.reduce((n, g) => n + g.cases.length, 0),
  gateSmallMaps: small.length,
  gateSmallFound: small.reduce((n, g) => n + g.cases.filter((c) => c[3]).length, 0),
  jumpReal: jumps.length,
  jumpRealFound: jumps.filter((j) => j.ok).length,
  jumpSmall: space.reduce((n, s) => n + s.cases.length, 0),
  jumpSmallSpaces: space.length,
  jumpSmallFound: space.reduce((n, s) => n + s.cases.filter((c) => c.ok).length, 0),
  names: resolve.length,
  namesFound: resolve.filter((r) => r[1] !== null).length,
  distances: dist.length + hypot.length,
};
writeFileSync(
  new URL("../crates/evo-route/tests/fixtures/route-oracle.json", import.meta.url),
  JSON.stringify({ source: "eve src/lib/eve/route-graph.ts + jump.ts + format.ts, executed", stats, bands, hulls, dist, hypot, resolve, gates, small, jumps, space }) + "\n",
);
console.log(JSON.stringify(stats));
