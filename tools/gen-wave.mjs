// Dumps what eve's own `src/lib/wave.ts` draws (the ascii wave on every module card), for crates/evo-core/tests/wave.rs to replay.
//
//   node tools/gen-wave.mjs /path/to/eve
//
// The seeds are every module code of the registry plus the ones a hash can trip on: the empty string, one letter, words with letters
// outside ASCII (the seed is hashed by UTF-16 unit) and an emoji (two units). The lengths include 0, 1 and the odd ones.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-wave.mjs <path to the eve checkout>");
  process.exit(2);
}
const { wave, isWave } = await import(pathToFileURL(join(eve, "src/lib/wave.ts")).href);
const { MODULES } = await import(pathToFileURL(join(eve, "src/lib/modules.ts")).href);

const seeds = [...MODULES.map((m) => m.code), "", "a", "MKT", "mkt", "Zürich", "наймення", "日本語", "😀", "a😀b", "0", " ", "a very long seed, longer than any module code is"];
const lens = [0, 1, 2, 7, 14, 16, 33, 64];
const cases = [];
for (const seed of seeds) for (const n of lens) cases.push({ seed, n, out: wave(seed, n) });
for (const c of cases) if (!isWave(c.out) || [...c.out].length !== c.n) throw new Error(`wave.ts broke its own contract on ${JSON.stringify(c)}`);

writeFileSync(
  new URL("../crates/evo-core/tests/fixtures/wave-oracle.json", import.meta.url),
  JSON.stringify({ source: "eve src/lib/wave.ts, executed", cases }) + "\n",
);
console.log(`wave-oracle.json: ${cases.length} cases`);
