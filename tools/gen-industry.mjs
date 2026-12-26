// Bakes the industry data evevoid needs (blueprints that build or react something, the structure rigs, and which products each kind of rig
// bonuses) from eve's own baked files, and dumps what eve's own industry code answers, for the Rust crates to replay:
//
//   node tools/gen-industry.mjs /path/to/eve        (Node 22.18+ strips the types itself)
//
// writes crates/evo-sde/data/industry.tsv (embedded by evo-sde), crates/evo-sde/tests/fixtures/industry-oracle.json (the data as eve reads
// it) and crates/evo-industry/tests/fixtures/industry-oracle.json (the arithmetic: eve's formulas.ts, rigs.ts and depth-price.ts, executed,
// and the way features/industry/index.tsx puts them together for one job, written out below with its line numbers).
//
// Numbers JSON cannot carry travel as the strings "NaN", "Infinity" and "-Infinity". Inputs come from a seeded generator.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-industry.mjs <path to the eve checkout>");
  process.exit(2);
}
const read = (f) => JSON.parse(readFileSync(join(eve, "public/data", f), "utf8"));
const blueprints = read("blueprints.json");
const rigRows = read("rigs.json");
const types = read("types.json");
const meta = read("sde-meta.json");
const imp = (p) => import(pathToFileURL(join(eve, p)).href);
const F = await imp("src/lib/eve/industry/formulas.ts");
const R = await imp("src/lib/eve/industry/rigs.ts");
const D = await imp("src/lib/eve/industry/depth-price.ts");
const M = await imp("src/lib/eve/market.ts");

const groupOf = new Map(types.map((t) => [t.i, t.g]));

// features/industry/index.tsx:199-206 — the first blueprint (in file order) that builds or reacts a product owns it
const prodToBp = new Map();
for (const b of blueprints)
  for (const [act, prod, qty] of b.prods)
    if ((act === "manufacturing" || act === "reaction") && !prodToBp.has(prod)) prodToBp.set(prod, { bp: b, activity: act, qtyPerRun: qty || 1 });
const owners = [...new Set([...prodToBp.values()].map((p) => p.bp))];

// ---- the data -------------------------------------------------------------------------------------------------------------------------
const clean = (s) => {
  if (/[\t\r\n]/.test(s) || s !== s.trim()) throw new Error(`a name the format cannot hold: ${JSON.stringify(s)}`);
  return s;
};
const out = [];
out.push(`# evevoid industry data v1. Made by tools/gen-industry.mjs from eve's public/data (CCP static-data export, build ${meta.build}). Do not edit.`);
out.push(`#blueprints\tid\tmax runs\tmanufacturing seconds\treaction seconds`);
for (const b of owners) out.push(["", b.bp, b.mpl, b.mt, b.rt].join("\t"));
out.push(`#materials\tblueprint\tactivity\ttype\tquantity`);
for (const b of owners)
  for (const [a, t, q] of b.mats) if (a === "manufacturing" || a === "reaction") out.push(["", b.bp, a, t, q].join("\t"));
out.push(`#products\tblueprint\tactivity\ttype\tquantity`);
for (const b of owners)
  for (const [a, t, q] of b.prods) if (a === "manufacturing" || a === "reaction") out.push(["", b.bp, a, t, q].join("\t"));
out.push(`#rigs\ttype\tname\tset\tcategory\tmaterial bonus\ttime bonus`);
for (const r of rigRows) out.push(["", r.type_id, clean(r.name), r.set_size, r.category, r.me_bonus, r.te_bonus].join("\t"));
out.push(`#rig groups\trig group\tproduct groups`);
for (const [g, set] of [...R.RIG_AFFECTED_GROUPS].sort((a, b) => a[0] - b[0])) out.push(["", g, [...set].sort((a, b) => a - b).join(",")].join("\t"));
writeFileSync(new URL("../crates/evo-sde/data/industry.tsv", import.meta.url), out.join("\n") + "\n");

const sample = (list, n) => Array.from({ length: n }, (_, k) => list[Math.floor((k * list.length) / n)]);
writeFileSync(
  new URL("../crates/evo-sde/tests/fixtures/industry-oracle.json", import.meta.url),
  JSON.stringify({
    source: "eve public/data/blueprints.json, rigs.json, src/lib/eve/industry/rigs.ts, executed",
    build: meta.build,
    counts: { blueprints: owners.length, products: prodToBp.size, rigs: rigRows.length, rigGroups: R.RIG_AFFECTED_GROUPS.size },
    // every product and the blueprint that owns it, with the activity and the quantity a run makes
    products: [...prodToBp].map(([p, v]) => [p, v.bp.bp, v.activity, v.qtyPerRun]),
    blueprints: sample(owners, 200).map((b) => ({
      bp: b.bp,
      mpl: b.mpl,
      mt: b.mt,
      rt: b.rt,
      mats: b.mats.filter(([a]) => a === "manufacturing" || a === "reaction").map(([a, t, q]) => [a, t, q]),
      prods: b.prods.filter(([a]) => a === "manufacturing" || a === "reaction").map(([a, t, q]) => [a, t, q]),
    })),
    rigs: rigRows,
    rigGroups: [...R.RIG_AFFECTED_GROUPS].map(([g, s]) => [g, [...s].sort((a, b) => a - b)]),
  }) + "\n",
);

// ---- the arithmetic -------------------------------------------------------------------------------------------------------------------
let state = 0x1d057217;
const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (xs) => xs[int(0, xs.length - 1)];
const logu = (lo, hi) => Math.exp(Math.log(lo) + rnd() * (Math.log(hi) - Math.log(lo)));
const enc = (v) => {
  if (typeof v === "number") return Number.isNaN(v) ? "NaN" : v === Infinity ? "Infinity" : v === -Infinity ? "-Infinity" : v;
  if (Array.isArray(v)) return v.map(enc);
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).filter(([, x]) => x !== undefined).map(([k, x]) => [k, enc(x)]));
  return v;
};

const material = [];
for (let i = 0; i < 700; i++) {
  const base = i % 5 === 0 ? int(1, 5) : int(1, 60000);
  const me = pick([0, 0, 1, 2, 5, 9, 10, int(0, 10)]);
  const bonus = pick([0, 0, 0.01, 0.042, 0.1, 0.113, rnd() * 0.3]);
  const runs = pick([1, 1, 2, 3, 5, 10, 11, 37, 100, 250, 1000, int(1, 400)]);
  const per = pick([runs, runs, 1, 2, 5, 10, int(1, runs)]);
  const adj = F.adjustedMaterialQuantity(base, me, bonus);
  material.push({ base, me, bonus, runs, per, adj, qty: F.jobMaterialQuantity(adj, runs, per), qtyWhole: F.jobMaterialQuantity(adj, runs) });
}
// the edges the random ones rarely land on: 0.9 x 10 drifts in floating point, 0 runs, a batch bigger than the order
for (const [base, me, bonus, runs, per] of [[10, 10, 0, 10, 10], [10, 10, 0, 1, 1], [1, 0, 0, 5, 5], [3, 10, 0.1, 7, 3], [100, 0, 0, 0, 1], [100, 0, 0, -3, 1], [7, 5, 0.01, 4, 9]]) {
  const adj = F.adjustedMaterialQuantity(base, me, bonus);
  material.push({ base, me, bonus, runs, per, adj, qty: F.jobMaterialQuantity(adj, runs, per), qtyWhole: F.jobMaterialQuantity(adj, runs) });
}

const time = [];
for (let i = 0; i < 400; i++) {
  const act = pick(["manufacturing", "manufacturing", "reaction"]);
  const base = pick([60, 600, 1800, 3600, 86400, int(1, 3000000)]);
  const runs = pick([1, 2, 10, 100, int(1, 600)]);
  const te = pick([0, 10, 20, int(0, 20)]);
  const bonus = pick([0, 0.15, 0.2, 0.25, 0.3, rnd() * 0.6]);
  time.push({ act, base, runs, te, bonus, secs: F.jobTimeSeconds(base, runs, te, bonus, act) });
}

const jobcost = [];
for (let i = 0; i < 500; i++) {
  // the page passes only the first two; the formula also takes the others by name, and the surcharge differs
  const act = pick(["manufacturing", "reaction", "manufacturing", "invention", "copying", "research_me", "research_te"]);
  const eiv = i % 7 === 0 ? 0 : logu(1000, 5e10);
  const sci = pick([0, 0.0001, 0.02, 0.03, 0.1, rnd() * 0.5]);
  const o = { activity: act };
  if (i % 3) o.structureRoleBonusPct = pick([0, 3, 4, 5]);
  if (i % 4) o.facilityTaxPct = pick([0, 0.25, 1, 4, 10]);
  if (i % 5 === 0) o.isAlpha = true;
  jobcost.push({ eiv, sci, act, role: o.structureRoleBonusPct ?? null, tax: o.facilityTaxPct ?? null, alpha: !!o.isAlpha, out: F.jobCost(eiv, sci, o) });
}
// the surcharge by activity name, including the research spellings the page also passes
const surcharge = ["manufacturing", "reaction", "invention", "copying", "research_me", "research_te", "research_material", "research_time"].map((a) => [a, F.sccSurcharge(a)]);

// quotes: one book, one quantity, one leg
const levels = (n, ask) => {
  const out = [];
  let p = logu(1, 1e7);
  for (let i = 0; i < n; i++) {
    out.push({ p, v: pick([1, 5, 10, 100, 1000, int(1, 5e6)]) });
    p = ask ? p * (1 + rnd() * 0.05 + (rnd() < 0.2 ? 0 : 0.0001)) : p / (1 + rnd() * 0.05 + (rnd() < 0.2 ? 0 : 0.0001));
  }
  return out;
};
const quote = [];
for (let i = 0; i < 450; i++) {
  const role = pick(["pay", "get"]);
  const side = pick(["sell", "buy"]);
  const qty = pick([0, 1, 2, 17, 1000, 123456, 1e7, int(1, 90000), -4]);
  const book = i % 9 === 0 ? null : { asks: levels(int(0, 8), true), bids: levels(int(0, 8), false) };
  const touch = i % 11 === 0 ? null : i % 13 === 0 ? 0 : logu(1, 1e7);
  const q = D.quoteUnit(role, side, qty, touch ?? undefined, book ?? undefined);
  quote.push({ role, side, qty, touch, book, out: q ?? null });
}

// the facility multipliers — features/industry/index.tsx:365-379, with the structures of shared.ts:13-20
const STRUCTURES = [
  { id: "npc", me: 0, te: 0, tax: 0.25, set: "-", kind: "any", cost: 0 },
  { id: "raitaru", me: 1, te: 15, tax: 4, set: "M", kind: "manufacturing", cost: 3 },
  { id: "azbel", me: 1, te: 20, tax: 4, set: "L", kind: "manufacturing", cost: 4 },
  { id: "sotiyo", me: 1, te: 30, tax: 4, set: "XL", kind: "manufacturing", cost: 5 },
  { id: "athanor", me: 0, te: 0, tax: 4, set: "M", kind: "reaction", cost: 0 },
  { id: "tatara", me: 0, te: 25, tax: 4, set: "L", kind: "reaction", cost: 0 },
];
const facilityMult = (struct, rigRow, rigGroup, sec, productGroup, activity) => {
  const secMult = F.RIG_SEC_MULT[activity][sec];
  const inRole = struct.kind === "any" || struct.kind === activity;
  let meMult = 1 - (inRole ? struct.me : 0) / 100, teMult = 1 - (inRole ? struct.te : 0) / 100;
  if (rigRow && R.rigAppliesToGroup(rigGroup, productGroup)) {
    if (rigRow.me_bonus) meMult *= 1 - (rigRow.me_bonus * secMult) / 100;
    if (rigRow.te_bonus) teMult *= 1 - (rigRow.te_bonus * secMult) / 100;
  }
  return { meMult: Math.max(0.01, meMult), teMult: Math.max(0.01, teMult) };
};
const rigsFor = (struct, activity) => rigRows.filter((r) => r.set_size === struct.set && r.category === activity);
const facility = [];
const groups = [...new Set(types.map((t) => t.g))];
for (let i = 0; i < 700; i++) {
  const activity = pick(["manufacturing", "reaction"]);
  const struct = pick(STRUCTURES.filter((s) => s.kind === "any" || s.kind === activity));
  const opts = rigsFor(struct, activity);
  const rig = opts.length && i % 4 ? pick(opts) : null;
  const rigGroup = rig ? groupOf.get(rig.type_id) : undefined;
  // half of the products are ones the rig reaches, so that both answers are asked
  const reach = rig && R.RIG_AFFECTED_GROUPS.get(rigGroup);
  const productGroup = reach && i % 2 ? pick([...reach]) : pick(groups);
  const sec = pick(["hs", "ls", "ns"]);
  facility.push({ struct: struct.id, rig: rig?.type_id ?? 0, sec, productGroup, activity, out: facilityMult(struct, rig, rigGroup, sec, productGroup, activity) });
}
// what the clamp and the role guard do, which the real structures never reach: a facility that takes everything off, and one asked to
// do the other kind of work than it is built for
const facilityEdge = [];
for (const [me, te, kind, activity, sec] of [
  [100, 100, "any", "manufacturing", "hs"], [100, 0, "any", "reaction", "ns"], [0, 100, "manufacturing", "manufacturing", "ls"],
  [99.5, 99.5, "reaction", "reaction", "hs"], [50, 50, "any", "manufacturing", "ns"], [120, 120, "any", "reaction", "ls"],
]) {
  const struct = { me, te, kind };
  facilityEdge.push({ me, te, kind, sec, activity, out: facilityMult(struct, null, undefined, sec, 0, activity) });
}
for (const s of STRUCTURES) {
  const activity = s.kind === "manufacturing" ? "reaction" : "manufacturing";
  for (const sec of ["hs", "ns"]) facilityEdge.push({ me: s.me, te: s.te, kind: s.kind, sec, activity, out: facilityMult(s, null, undefined, sec, 0, activity) });
}
// a pair is asked directly too
const applies = [];
for (let i = 0; i < 600; i++) {
  const g = pick([...R.RIG_AFFECTED_GROUPS.keys(), 1, 999999]);
  const set = R.RIG_AFFECTED_GROUPS.get(g);
  const pg = set && i % 2 ? pick([...set]) : pick(groups);
  applies.push([g, pg, R.rigAppliesToGroup(g, pg)]);
}

// one job, the way the page puts it together — features/industry/index.tsx:
//   needed quantities 477-485, the product's quote 513, the lines 518-560 (no hangar here: nothing is netted),
//   time 755-757, eiv 762, job cost 765-767, revenue and profit 786-799
const fees = M.feesFor(M.DEFAULT_FEE_PROFILE);
const quoteFrom = D.quoteFrom;
const jobs = [];
const productIds = [...prodToBp.keys()];
for (let i = 0; i < 240; i++) {
  const product = pick(productIds);
  const { bp, activity, qtyPerRun } = prodToBp.get(product);
  const isRxn = activity === "reaction";
  const mats = bp.mats.filter(([a]) => a === activity);
  const prod = bp.prods.find(([a]) => a === activity);
  const runs = pick([1, 1, 2, 5, 10, 25, 100, int(1, Math.max(1, bp.mpl)), 0]);
  const me = int(0, 10), te = pick([0, 10, 20]);
  const struct = pick(STRUCTURES.filter((s) => s.kind === "any" || s.kind === activity));
  const opts = rigsFor(struct, activity);
  const rig = opts.length && i % 3 ? pick(opts) : null;
  const sec = pick(["hs", "ls", "ns"]);
  const sci = pick([0, 0.01, 0.03, rnd() * 0.2]);
  const side = pick(["sell", "buy"]);
  // prices: most things are priced, some books were clipped (a touch and no levels), a few are missing altogether
  const pm = { sell: new Map(), buy: new Map(), books: new Map() };
  const adj = new Map();
  const price = (t) => {
    const r = rnd();
    if (r < 0.06) return;
    const book = { asks: levels(int(1, 6), true), bids: levels(int(1, 6), false) };
    pm.sell.set(t, book.asks[0].p);
    pm.buy.set(t, book.bids[0].p);
    if (r > 0.18) pm.books.set(t, book);
  };
  for (const [, t] of mats) {
    price(t);
    if (rnd() > 0.07) adj.set(t, logu(1, 1e6));
  }
  price(prod[1]);
  const prodGroup = groupOf.get(prod[1]);
  const rigGroup = rig ? groupOf.get(rig.type_id) : undefined;
  const { meMult, teMult } = facilityMult(struct, rig, rigGroup, sec, prodGroup, activity);
  const bpMe = isRxn ? 0 : me;
  const needed = mats.map(([, tid, baseQty]) => ({ tid, qty: F.jobMaterialQuantity(F.adjustedMaterialQuantity(baseQty, bpMe, 1 - meMult), runs) }));
  const productQuote = quoteFrom(pm, side, "get", prod[1], (prod[2] || 1) * runs);
  const lines = needed.map(({ tid, qty }) => {
    const bought = Math.max(1, qty);
    const q = quoteFrom(pm, side, "pay", tid, bought);
    return { type: tid, qty, unit: q?.unit, touch: q?.touch, short: q?.short, walked: q?.walked, cost: (q?.unit ?? 0) * qty };
  });
  const timeSec = F.jobTimeSeconds(isRxn ? bp.rt || bp.mt : bp.mt, runs, isRxn ? 0 : te, 1 - teMult, activity);
  const eiv = mats.reduce((a, [, t, bq]) => a + (adj.get(t) ?? 0) * bq * runs, 0);
  const eivGap = mats.filter(([, t]) => adj.get(t) == null).length;
  const jc = eiv > 0 && lines.length > 0 ? F.jobCost(eiv, sci, { structureRoleBonusPct: struct.cost, facilityTaxPct: struct.tax, activity }) : null;
  const matCost = lines.reduce((a, l) => a + l.cost, 0);
  const outQty = (prod[2] || 1) * runs;
  const revenue = M.saleProceeds((productQuote?.unit ?? 0) * outQty, fees, side === "sell");
  const profitCost = M.purchaseCost(matCost, fees, side === "buy") + (jc?.totalJobCost ?? 0);
  const profit = revenue - profitCost;
  const unpriced = lines.some((l) => !l.unit);
  const profitOk = lines.length > 0 && !unpriced && !!productQuote;
  const perHour = profitOk && timeSec > 0 ? profit / (timeSec / 3600) : null;
  jobs.push({
    in: {
      product, runs, me, te, struct: struct.id, rig: rig?.type_id ?? 0, sec, sci, side,
      adjusted: [...adj],
      prices: [...new Set([...mats.map(([, t]) => t), prod[1]])].map((t) => [t, pm.sell.get(t) ?? null, pm.buy.get(t) ?? null, pm.books.get(t) ?? null]),
    },
    out: { bp: bp.bp, activity, qtyPerRun, lines, productQuote: productQuote ?? null, timeSec, eiv, eivGap, jc, matCost, outQty, revenue, profitCost, profit, profitOk, perHour },
  });
}

const counts = { material: material.length, time: time.length, jobcost: jobcost.length, quote: quote.length, facility: facility.length, facilityEdge: facilityEdge.length, applies: applies.length, jobs: jobs.length };
writeFileSync(
  new URL("../crates/evo-industry/tests/fixtures/industry-oracle.json", import.meta.url),
  JSON.stringify(enc({ source: "eve src/lib/eve/industry/{formulas,rigs,depth-price}.ts and features/industry/index.tsx's composition, executed", build: meta.build, fees, counts, material, time, jobcost, surcharge, quote, facility, facilityEdge, applies, jobs })) + "\n",
);
console.log(`industry.tsv: ${owners.length} blueprints, ${prodToBp.size} products, ${rigRows.length} rigs, ${R.RIG_AFFECTED_GROUPS.size} rig groups; oracle:`, counts);
