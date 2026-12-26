// Dumps what eve's own `src/lib/eve/market.ts` and `depth.ts` answer, for crates/evo-market/tests/parity.rs to replay.
// The TypeScript is run, not read: the fixture holds the numbers eve.xcy.cx would show for the same inputs.
//
//   node tools/gen-market.mjs /path/to/eve        (Node 22.18+ strips the types itself)
//
// Numbers that JSON cannot carry travel as the strings "NaN", "Infinity" and "-Infinity". The inputs come from a seeded generator,
// so the same eve gives the same file.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-market.mjs <path to the eve checkout>");
  process.exit(2);
}
const m = await import(pathToFileURL(join(eve, "src/lib/eve/market.ts")).href);
const d = await import(pathToFileURL(join(eve, "src/lib/eve/depth.ts")).href);
const f = await import(pathToFileURL(join(eve, "src/lib/fit/pricing.ts")).href);

// mulberry32: a small seeded generator, so the file does not change between runs
let state = 0x5eed1234;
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

const out = { source: "eve src/lib/eve/market.ts + depth.ts, executed" };

out.constants = {
  SALES_TAX_BASE: m.SALES_TAX_BASE, BROKER_FEE_BASE: m.BROKER_FEE_BASE, STRUCTURE_SCC_BROKER: m.STRUCTURE_SCC_BROKER, MIN_BROKER_ISK: m.MIN_BROKER_ISK,
  SALES_TAX: m.SALES_TAX, BROKER_FEE: m.BROKER_FEE, DEFAULT_FEE_PROFILE: m.DEFAULT_FEE_PROFILE,
};

// ---- fees
const odd = [NaN, Infinity, -Infinity, -1, 6, 11, 2.5, 0];
const level = (max) => (rnd() < 0.12 ? pick(odd) : rnd() < 0.5 ? int(0, max) : +(rnd() * (max + 1)).toFixed(2));
const profiles = [];
for (let a = 0; a <= 5; a++) for (let b = 0; b <= 5; b++) profiles.push({ accounting: a, brokerRelations: b, advancedBroker: 0, factionStanding: 0, corpStanding: 0 });
for (let b = 0; b <= 5; b++) for (const f of [0, 5, 10]) for (const c of [0, 5, 10]) profiles.push({ accounting: 5, brokerRelations: b, advancedBroker: 5, factionStanding: f, corpStanding: c });
for (let i = 0; i < 500; i++) {
  const p = { accounting: level(5), brokerRelations: level(5), advancedBroker: level(5), factionStanding: level(10), corpStanding: level(10) };
  const r = rnd();
  if (r < 0.2) p.structureOwnerPct = pick([0, 0.005, 0.01, 0.025, 0.05, -0.02, 1]);
  else if (r < 0.3) p.structureOwnerPct = null;
  profiles.push(p);
}
out.fee_profiles = profiles.map((p) => ({ in: p, sales_tax_rate: m.salesTaxRate(p.accounting), broker_fee_rate: m.brokerFeeRate(p), fees: m.feesFor(p) }));
out.default_fees = m.feesFor();

const money = () => (rnd() < 0.1 ? pick([0, 1, 99, 100, 101, 1e3, 5e8, 1e12]) : logu(1, 1e12));
out.broker_isk = Array.from({ length: 200 }, () => {
  const value = money(), pct = pick([0.01, 0.0075, 0.005, 0.025, 0.03, 0]);
  return { value, pct, out: m.brokerFeeIsk(value, pct) };
});
out.relist = Array.from({ length: 300 }, () => {
  const nv = money(), ov = rnd() < 0.5 ? nv * rnd() * 2 : money(), pct = pick([0.01, 0.005, 0.03, 0.025]), adv = rnd() < 0.2 ? undefined : int(0, 6);
  return { new: nv, old: ov, pct, adv, out: m.relistFee(nv, ov, pct, adv) };
});

// ---- trade arithmetic
const feeOf = () => ({ sales: pick([0.075, 0.03375, 0.0, 0.05, 0.1]), broker: pick([0.01, 0.03, 0.0, 0.005, 0.02]) });
out.net_of = Array.from({ length: 400 }, () => {
  const sell = rnd() < 0.1 ? pick([0, 1]) : logu(0.01, 1e9), buy = rnd() < 0.1 ? pick([0, 1]) : logu(0.01, 1e9);
  const opts = {};
  if (rnd() < 0.6) opts.buyPlaced = rnd() < 0.5;
  if (rnd() < 0.6) opts.sellPlaced = rnd() < 0.5;
  if (rnd() < 0.5) opts.fees = feeOf();
  return { sell, buy, opts, out: m.netOf(sell, buy, opts) };
});
out.proceeds_cost = Array.from({ length: 200 }, () => {
  const gross = money(), fees = feeOf(), flag = rnd() < 0.5;
  return { gross, fees, flag, proceeds: m.saleProceeds(gross, fees, flag), cost: m.purchaseCost(gross, fees, flag) };
});
const sp = [0, 1, 4_999_999, 5_000_000, 5_000_001, 49_999_999, 50_000_000, 79_999_999, 80_000_000, 1e9, -5, NaN];
out.injector = [];
for (const total of sp) for (const nominal of [150_000, 400_000, 500_000, 1_000_000, 123_457]) out.injector.push({ nominal, total, out: m.injectorSp(nominal, total) });

// ---- price grid
const prices = [0.01, 0.1, 0.99, 1, 1.5, 9.99, 10, 99.9, 100, 999, 999.9, 1000, 1000.1, 9999, 10000, 99999, 100000, 999999, 1e6, 1e7, 1e8, 1e9, 1e10, 1e12, 0, -3, 0.125, 0.135];
for (let e = -2; e <= 12; e++) for (const k of [1, 1.0001, 5.5, 9.999, 9.9999]) prices.push(k * 10 ** e);
for (const b of [1e-3, 1, 10, 100, 1000, 1e4, 1e5, 1e6, 1e7, 1e8]) prices.push(b * (1 + 1e-12), b * (1 - 1e-12), b * (1 + 1e-9), b * (1 - 1e-9));
for (let i = 0; i < 400; i++) prices.push(+logu(0.005, 1e12).toPrecision(int(1, 6)));
out.ticks = prices.map((p) => ({ p, tick: m.priceTick(p), outbid: m.outbidPrice(p), undercut: m.undercutPrice(p) }));

// ---- books
const orders = () => {
  const n = int(0, 9), hub = 60003760, base = logu(1, 1e8);
  return Array.from({ length: n }, () => {
    const o = { is_buy_order: rnd() < 0.5, price: +(base * (0.8 + rnd() * 0.4)).toFixed(2) };
    if (rnd() < 0.8) o.location_id = rnd() < 0.7 ? hub : pick([60008494, 1000000000001]);
    return o;
  });
};
out.books = Array.from({ length: 300 }, () => {
  const o = orders(), station = rnd() < 0.5 ? 60003760 : undefined;
  return { orders: o, station, best: m.bookBest(o, station), best_or_null: m.bookBestOrNull(o, station) };
});
out.quotes = Array.from({ length: 300 }, () => {
  const o = orders(), station = rnd() < 0.5 ? 60003760 : undefined;
  const hist = Array.from({ length: int(0, 3) }, () => ({ average: rnd() < 0.05 ? 0 : logu(1, 1e8) }));
  const ref = rnd() < 0.4 ? undefined : rnd() < 0.1 ? 0 : logu(1, 1e8);
  return { orders: o, hist, ref, station, out: m.tickQuote(o, hist, ref, station) };
});

// ---- a book as price levels (fit/pricing.ts toBook, which the desk's own depth views are built from)
out.to_books = Array.from({ length: 400 }, () => {
  const n = int(0, 14), hub = 60003760;
  const orders = Array.from({ length: n }, () => ({
    is_buy_order: rnd() < 0.5,
    // few distinct prices, so levels pool; the odd ones are the rows toBook has to skip
    price: rnd() < 0.08 ? pick([0, -1, NaN, Infinity]) : pick([5, 5.5, 6, 6, 6.01, 100, 100.05, 0.01]),
    volume_remain: rnd() < 0.08 ? pick([0, -3, NaN]) : rnd() < 0.3 ? pick([0.1, 0.2, 0.3, 1.5, 2.25]) : int(1, 500),
    location_id: rnd() < 0.7 ? hub : pick([60008494, 1000000000001]),
  }));
  const station = rnd() < 0.5 ? hub : undefined;
  return { orders, station, out: f.toBook(orders, station) };
});

// ---- depth
const levels = (base, n, dir) => {
  const ls = [];
  let p = base;
  for (let i = 0; i < n; i++) {
    ls.push({ p: +p.toFixed(rnd() < 0.5 ? 2 : 0), v: int(1, 5000) });
    p *= 1 + dir * rnd() * 0.04;
    if (rnd() < 0.15) ls.push({ p: ls[ls.length - 1].p, v: int(1, 300) }); // two levels at one price
  }
  if (rnd() < 0.15) ls.push(pick([{ p: 0, v: 5 }, { p: 10, v: 0 }, { p: -1, v: 3 }, { p: NaN, v: 1 }, { p: 5, v: Infinity }, { p: 5, v: -2 }]));
  if (rnd() < 0.4) ls.reverse();
  else if (rnd() < 0.3) ls.sort(() => rnd() - 0.5);
  return ls;
};
const books = () => {
  const base = logu(5, 5e7), gap = rnd() < 0.15 ? 0 : (rnd() - 0.2) * 0.3;
  const asks = levels(base * (1 + Math.max(gap, 0)), pick([0, 1, 2, 3, 5, 8]), 1);
  const bids = levels(base, pick([0, 1, 2, 3, 5, 8]), -1);
  return rnd() < 0.5 ? { asks: levels(base, int(1, 6), 1), bids: levels(base * (1 + 0.03 + rnd() * 0.3), int(1, 8), -1) } : { asks, bids };
};
const walkOpts = () => {
  const o = {};
  if (rnd() < 0.5) o.buyPlaced = rnd() < 0.5;
  if (rnd() < 0.5) o.sellPlaced = rnd() < 0.5;
  if (rnd() < 0.4) o.minMargin = pick([0, 0.01, 0.05, 0.2, -0.5]);
  if (rnd() < 0.4) o.carry = pick([0, 1, 5, 100.5, 1e5]);
  return o;
};
out.walks = Array.from({ length: 800 }, () => {
  const { asks, bids } = books(), fees = m.feesFor(profiles[rnd() < 0.5 ? int(0, 35) : int(0, profiles.length - 1)]), opts = walkOpts();
  return { asks, bids, fees, opts, out: d.walkArb(asks, bids, fees, opts) };
});
// the edges a random book almost never lands on: a pair worth exactly the epsilon, exactly the margin floor, exactly break-even
for (const [asks, bids, fees, opts] of [
  [[{ p: 100, v: 5 }], [{ p: 100, v: 5 }], { sales: 0, broker: 0 }, { carry: -1e-9 }],
  [[{ p: 100, v: 5 }], [{ p: 100, v: 5 }], { sales: 0, broker: 0 }, { carry: -1.0000000000000002e-9 }],
  [[{ p: 100, v: 5 }], [{ p: 110, v: 5 }], { sales: 0, broker: 0 }, { minMargin: 0.1 }],
  [[{ p: 100, v: 5 }], [{ p: 110, v: 5 }], { sales: 0, broker: 0 }, { minMargin: 0.10000000000000002 }],
  [[{ p: 100, v: 5 }], [{ p: 100, v: 5 }], { sales: 0, broker: 0 }, {}],
  [[{ p: 100, v: 5 }, { p: 100, v: 3 }], [{ p: 120, v: 4 }, { p: 120, v: 4 }], { sales: 0.03375, broker: 0.015 }, { buyPlaced: true, sellPlaced: true }],
  [[{ p: 1, v: 1 }], [{ p: 2, v: 1 }], { sales: 0.5, broker: 0.5 }, { buyPlaced: true, sellPlaced: true }],
]) out.walks.push({ asks, bids, fees, opts, out: d.walkArb(asks, bids, fees, opts) });
out.trims = Array.from({ length: 400 }, () => {
  const { asks, bids } = books();
  return { asks, bids, out: d.trimForArb(asks, bids) };
});

out.caseTotal = Object.values(out).reduce((n, v) => n + (Array.isArray(v) ? v.length : 0), 0);
writeFileSync(new URL("../crates/evo-market/tests/fixtures/market-oracle.json", import.meta.url), JSON.stringify(enc(out)));
console.log(
  `market-oracle.json: ${out.fee_profiles.length} fee profiles, ${out.net_of.length} net_of, ${out.ticks.length} prices, ${out.books.length} books, ` +
    `${out.quotes.length} quotes, ${out.to_books.length} level books, ${out.walks.length} walks, ${out.trims.length} trims`,
);
