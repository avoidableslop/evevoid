// Dumps what eve's own `src/lib/eve/intel.ts` makes of pasted text, for crates/evo-intel/tests/parity.rs to replay.
//
//   node tools/gen-intel.mjs /path/to/eve
//
// The parsers are small and made of regular expressions, which is where a port goes wrong: JavaScript's `trim` and `\s` (which count the
// byte-order mark and not U+0085), `.` (which stops at U+2028 and U+2029), lengths counted in UTF-16 units, a lazy group that gives way
// to a later one. So the corpus is made of the awkward text on purpose: chat lines with timestamps and speech, brackets that never close,
// names of exactly 2, 3, 64 and 65 units (with an astral character inside), rows split by tabs or by runs of spaces, signature codes of
// every wrong length, and random strings out of an alphabet of all of those characters.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-intel.mjs <path to the eve checkout>");
  process.exit(2);
}
const intel = await import(pathToFileURL(join(eve, "src/lib/eve/intel.ts")).href);

let state = 0x1e7e1;
const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (xs) => xs[int(0, xs.length - 1)];

const texts = [];
const add = (t) => texts.push(t);

// the shapes people actually paste
const pilots = ["Alice Example", "Bob", "Ab", "Cy", "Dr. Strange-Love", "Ünïcode Pilot", "Name With  Two Spaces", "O'Brien", "x".repeat(64), "y".repeat(65), "z".repeat(3), "😀😀😀", "a😀", "😀😀" + "b".repeat(60), "1234", "12:30 Meeting", "12:30", "007 Bond"];
const junk = ["", " ", "\t", "  \t ", "\ufeff", "\ufeffAlice Example", "Alice\u00a0Example", "\u00a0Alice\u00a0", "\u0085Alice\u0085", "\u2028", "Ali\u2028ce", "Ali\u2029ce", "Ali\rce", "[", "]", "[]", "[ ]", "[12:00]", "[12:00] ", "[ 12:00 ] Alice Example", "[a]b", "[a] [b] c", "[a\u2028b] Name", "[a] \u2028Name", "[a]  Na\u2028me", "[a]\t\tName", "[a]\ufeffName", "[a]\u0085Name", "[a]\u00a0Name", "[a]\u3000Name", "[a] \ufeff Name", ">\ufeffAlice", ">\u0085Alice", ">\u3000Alice", "Alice\ufeff> hello", "Alice\u0085> hello", "Alice\u3000> hello", "Alice\u2028> hello", "> Alice", ">Alice", ">   Alice", "Alice > hello", "Alice >hello", "Alice > ", "Alice >", " > hello", "Alice>hello", "Alice  >  hello  >  again", "Alice\t> hello", "Alice\u00a0> hi", "[ 2026.12.26 12:00:01 ] Alice Example > o7", "[ 2026.12.26 12:00:01 ] > Alice", "\u2003Alice\u2003", "Alice\u200b"];
for (const p of pilots) add(p);
for (const j of junk) add(j);
for (const p of pilots) for (const j of ["", "\n", "\r\n", "\n\n", "\n \n"]) add(p + j + p);
add(pilots.join("\n"));
add(pilots.join("\r\n"));
add(pilots.join("\r\n") + "\r\n");
add("\n\n" + pilots.join("\n") + "\n\n");
add(junk.join("\n"));
add(junk.join("\r\n"));
add(["Alice Example", "Bob", "Alice Example", "alice example", "Alice Example "].join("\n"));

// d-scan: tabs, runs of spaces, distances in the three units
const objs = ["Rifter", "Loki", "Alice's Wreck", "Stargate (Jita)", "Cosmic Signature", "Large Collidable Structure"];
const dists = ["12 km", "1.5 AU", "3,000 m", "100km", "2AU", "0 m", "12", "-", "1.2.3 km", ",,, AU", "5 KM", "5 au", "5 Au", "5 M", "5 mm", "5 kmm", "5 \u212aM", "5\u00a0km", "5 \tkm"];
for (const o of objs) for (const t of ["Rifter", "Loki", "Stargate (Jita)", "Wreck", ""]) for (const d of dists) {
  add(`${o}\t${t}\t${d}`);
  add(`${o}  ${t}  ${d}`);
  add(`${o}    ${t} ${d}`);
}
for (const o of objs) {
  add(`${o}\tRifter`);
  add(`${o}\tRifter\t`);
  add(`${o}\t\t`);
  add(`\t${o}\tRifter\t1 km`);
  add(`${o}  Rifter`);
  add(`${o}   Rifter   `);
  add(`${o}  `);
  add(`${o} Rifter 1 km`);
  add(`${o}\u00a0\u00a0Rifter\u00a0\u00a01 km`);
  add(`${o}\u2028\u2028Rifter\u2028\u20281 km`);
  add(`${o}  Ri\u2028fter  1 km`);
}
add(["Alice\tRifter\t12 km", "Bob\tLoki\t1.5 AU", "", "Carol  Hulk  3,000 m", "Dave  Nothing", "   "].join("\n"));
add("12  345  678 km");
add("a  b  c  d  e  1 km");
add("a  b  1 km  2 km");
add("a  b  1 km  ");
add("a    b    c");
add("a  b  c km");
add("a  1 km");
add("a  b  1 km\n" + "c\td\t5 AU\n" + "e  f");

// signatures
const codes = ["ABC_123", "ABC 123", "ABC.123", "123-456", "AB1-123", "A_C-123", "ABC-123", "abc-123", "AbC-123", "AB-123", "ABCD-123", "ABC-12", "ABC-1234", "ABC123", "ABC–123", "ABC-12a", "ABC-１２３", "ſſſ-123", "\u212aBC-123", " ABC-123", "ABC-123 ", "ABC-123x"];
for (const c of codes) {
  add(`${c}\tCosmic Signature\tGas Site\t12.3%\t5.2 AU`);
  add(`${c}\t\t\t`);
  add(c);
  add(`${c}\tCosmic Signature`);
  add(`  ${c}  \t  Data Site \t Relic \t 100% `);
}
add(["ABC-123\tCosmic Signature\tGas Site\t12.3%\t5.2 AU", "DEF-456\tCosmic Signature\tCombat Site\t0.0%\t1 AU", "junk", "", "GHI-789"].join("\n"));
add(["ABC-123", "DEF-456", "x", "GHI-789", "y", "z"].join("\n"));
add(["ABC-123", "DEF-456", "x", "y"].join("\n"));
add(["ABC-123", "x", "y"].join("\n"));
add(["ABC-123", "x"].join("\n"));
add(["ABC-123\tx", "y\tz"].join("\n"));

// the sniffing: lines with tabs against lines without, at the edges of 60 % and 50 %
for (let n = 1; n <= 12; n++) for (let tabbed = 0; tabbed <= n; tabbed++) {
  const lines = [];
  for (let i = 0; i < n; i++) lines.push(i < tabbed ? `row${i}\tvalue\t1 km` : `Pilot ${i}`);
  add(lines.join("\n"));
  const sig = [];
  for (let i = 0; i < n; i++) sig.push(i < tabbed ? `ABC-${100 + i}\tsite` : `Pilot ${i}`);
  add(sig.join("\n"));
}
add("\n\n");
add("   ");
add(" \n \n ");
add("");

// random text out of an alphabet made of every trouble
const alphabet = ["a", "B", "z", " ", " ", " ", "  ", "\t", "\t", "\n", "\r\n", "\r", "[", "]", "[", "]", ">", ">", ":", "1", "2", "9", "-", "-", ".", ",", "k", "m", "A", "U", "K", "M", "x", "\u00a0", "\ufeff", "\u0085", "\u2028", "\u2029", "\u2003", "é", "😀", "'", "(", ")", "ABC-123", " km", " AU", " m", "%"];
for (let i = 0; i < 3000; i++) {
  const n = int(1, 40);
  let s = "";
  for (let j = 0; j < n; j++) s += pick(alphabet);
  add(s);
}
// random lines built from the shapes, glued with the three kinds of line end
for (let i = 0; i < 1500; i++) {
  const n = int(1, 7);
  const lines = [];
  for (let j = 0; j < n; j++) {
    const r = rnd();
    lines.push(
      r < 0.3 ? pick(pilots) : r < 0.45 ? `[ 12:0${int(0, 9)}:00 ] ${pick(pilots)} > ${pick(["o7", "hi", ""])}` : r < 0.65 ? `${pick(objs)}\t${pick(["Rifter", "Loki"])}\t${pick(dists)}` : r < 0.8 ? `${pick(objs)}  ${pick(["Rifter", "Loki"])}  ${pick(dists)}` : r < 0.92 ? `${pick(codes)}\tsite\ttype\t${int(0, 100)}%` : pick(junk),
    );
  }
  add(lines.join(pick(["\n", "\r\n", "\n"])) + pick(["", "\n", "\r\n"]));
}

const out = { source: "eve src/lib/eve/intel.ts, executed", cases: [] };
for (const text of texts) {
  out.cases.push({ text, local: intel.parseLocal(text), dscan: intel.parseDscan(text), sigs: intel.parseSigs(text), sniff: intel.sniffPaste(text) });
}
const dest = "crates/evo-intel/tests/fixtures/intel-oracle.json";
import { mkdirSync } from "node:fs";
mkdirSync("crates/evo-intel/tests/fixtures", { recursive: true });
writeFileSync(dest, JSON.stringify(out) + "\n");
const sum = (f) => out.cases.reduce((n, c) => n + f(c), 0);
console.log(`${out.cases.length} texts -> ${dest}: ${sum((c) => c.local.length)} pilots, ${sum((c) => c.dscan.length)} scan rows, ${sum((c) => c.sigs.length)} signatures; sniffed: ${["local", "dscan", "sigs", "unknown"].map((k) => `${k} ${out.cases.filter((c) => c.sniff === k).length}`).join(", ")}`);
