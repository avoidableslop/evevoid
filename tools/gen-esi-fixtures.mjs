// Books and histories in the shape ESI answers them, made by eve's own mock ESI (scripts/dev-esi-mock.mjs, the deterministic stand-in eve
// is driven with when CCP cannot be reached). They are NOT market data: they are for checking that evevoid reads, pages, caches and draws
// what ESI sends. No real price is claimed anywhere that uses them.
//
//   node tools/gen-esi-fixtures.mjs /path/to/eve

import { writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { join } from "node:path";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-esi-fixtures.mjs <path to the eve checkout>");
  process.exit(2);
}
await import(pathToFileURL(join(eve, "scripts/dev-esi-mock.mjs")).href);

const regions = [10000002, 10000043, 10000032, 10000030, 10000042];
const types = [34, 35, 587, 11399, 40520];
const get = async (path) => {
  const r = await fetch(`https://esi.evetech.net/latest${path}`);
  if (!r.ok) throw new Error(`${path}: ${r.status}`);
  return r.json();
};
const books = {};
const history = {};
for (const region of regions) {
  for (const type of types) {
    books[`${region}/${type}`] = await get(`/markets/${region}/orders/?order_type=all&type_id=${type}&page=1`);
    if (region === 10000002) history[`${region}/${type}`] = await get(`/markets/${region}/history/?type_id=${type}`);
  }
}
writeFileSync(
  new URL("../crates/evo-esi/tests/fixtures/mock-esi.json", import.meta.url),
  JSON.stringify({ source: "eve scripts/dev-esi-mock.mjs, executed: a deterministic stand-in, not market data", books, history }) + "\n",
);
const sizes = Object.values(books).map((b) => b.length);
console.log(`${Object.keys(books).length} books (${Math.min(...sizes)}..${Math.max(...sizes)} orders), ${Object.keys(history).length} histories`);
