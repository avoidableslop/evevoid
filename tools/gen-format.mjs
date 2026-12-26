// Dumps what eve's own `src/lib/format.ts` prints, for crates/evo-core/tests/parity.rs to replay.
//
//   node tools/gen-format.mjs /path/to/eve
//
// The text is the answer, so the awkward numbers are the point: ties, values that round up into the next unit, negative values that
// round to zero, and the edges of the locale formatter. Numbers JSON cannot carry travel as the strings "NaN", "Infinity", "-Infinity".

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-format.mjs <path to the eve checkout>");
  process.exit(2);
}
const f = await import(pathToFileURL(join(eve, "src/lib/format.ts")).href);

let state = 0xf0a7;
const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (xs) => xs[int(0, xs.length - 1)];
const logu = (lo, hi) => Math.exp(Math.log(lo) + rnd() * (Math.log(hi) - Math.log(lo)));

const edges = [
  0, -0, 1, -1, 0.5, -0.5, 0.001, -0.001, 0.004, -0.004, 0.005, -0.005, 0.006, -0.006, 0.01, 0.125, -0.125, 0.375, 1.005, 2.675, 8.345, 99.995, 99.99, 100, 100.4,
  100.5, 999, 999.4, 999.5, 999.99, 999.994, 999.995, 1000, 1000.5, 9999, 9999.9, 99999, 99999.5, 99949, 99950, 100000, 999499, 999500, 999949, 999950, 999960, 999999,
  1e6, 1.0005e6, 9.9995e8, 999999999, 999999500, 999995000, 1e9, 1e12, 999.96e9, 999.5e9, 999.95e9, 999.995e9, 1e15, 1e21, 1e22, 1.5e25, 1e30, 1e33, 1e-7, 123456789.123,
  1234567.891, 0.1 + 0.2, 4.35, 1.45, 10.075, 1e5 - 0.01, 0.1, 0.2, 0.3, 1 / 3, 2 / 3, 1e7, 9999999, 9999999.5, 12345678, 123456789012, 2 ** 53, 2 ** 53 + 2, 5e-324, 1.7976931348623157e308,
  NaN, Infinity, -Infinity, null, undefined,
];
const mags = [];
for (const e of edges) mags.push(e, typeof e === "number" && e !== 0 ? -e : e);
for (let i = 0; i < 300; i++) {
  const v = logu(1e-4, 1e14);
  mags.push(rnd() < 0.5 ? v : -v, +v.toFixed(int(0, 4)), Math.round(v), rnd() < 0.5 ? +v.toPrecision(int(1, 5)) : v);
}
for (let i = 0; i < 100; i++) mags.push((int(0, 4000) + 0.5) / 2 ** int(0, 6), -(int(0, 400) + 0.5) / 100);

const enc = (v) => (typeof v === "number" ? (Number.isNaN(v) ? "NaN" : v === Infinity ? "Infinity" : v === -Infinity ? "-Infinity" : Object.is(v, -0) ? "-0" : v) : v === undefined ? null : v);
const out = { source: "eve src/lib/format.ts, executed" };
out.isk = mags.map((n) => ({ n: enc(n), d2: f.isk(n), d0: f.isk(n, 0), d3: f.isk(n, 3) }));
out.isk_full = mags.map((n) => ({ n: enc(n), out: f.iskFull(n) }));
out.num = mags.map((n) => ({ n: enc(n), out: f.num(n) }));
out.vol = mags.map((n) => ({ n: enc(n), out: f.vol(n) }));
out.units = mags.map((n) => ({ n: enc(n), out: f.units(n) }));
const fractions = [...mags.slice(0, 700).map((n) => (typeof n === "number" ? n / 100 : n)), 0.03375, 0.075, 0.03, 0.01, 0.005, 0.0075, 0.00125, 0.5, 1, 0.0001, 0.00049, 0.0005, 0.12345, -0.00004, -0.0004];
out.pct = fractions.flatMap((n) => [1, 0, 2].map((d) => ({ n: enc(n), digits: d, out: f.pct(n, d) })));
out.pct_default = fractions.map((n) => ({ n: enc(n), out: f.pct(n) }));
out.rate = fractions.map((n) => ({ n: enc(n), out: f.rate(n) }));
const secs = [0, 1, 59, 60, 61, 3599, 3600, 3661, 86399, 86400, 90061, 1e6, 59.9, 0.4, -1, NaN, Infinity, 1e9];
for (let i = 0; i < 200; i++) secs.push(logu(1, 5e6));
out.dur_long = secs.map((s) => ({ s: enc(s), out: f.durLong(s) }));
out.caseTotal = Object.values(out).reduce((n, v) => n + (Array.isArray(v) ? v.length : 0), 0);
writeFileSync(new URL("../crates/evo-core/tests/fixtures/format-oracle.json", import.meta.url), JSON.stringify(out));
console.log(`format-oracle.json: ${out.caseTotal} cases`);
