// Dumps what eve's own fitting engine (`src/lib/fit`: the dogma evaluator, the ship statistics, the reactive armor hardener, the
// capacitor simulation and the EFT reader) makes of over a thousand fits and pastes, for crates/evo-fit/tests/parity.rs to replay. It also
// bakes eve's dogma data (public/data/fit.json, without the hull-bonus texts the engine never reads) into crates/evo-fit/data/fit.json.
//
//   node tools/gen-fit.mjs /path/to/eve
//
// The engine is run, not copied. The fits are of four kinds: a few dozen written by hand out of real modules (a frigate, a battlecruiser,
// a missile boat, a dreadnought in siege, a carrier, a fit with reactive hardeners, a fit that cannot hold its capacitor, a bubble beside
// a propulsion module); at least two for every active or targeted effect the data has, the rare modules (bombs, breachers, doomsday
// weapons, vorton projectors, cynosural and jump drives, bastion and triage), every fighter and pairs of drones; a few inputs that no
// paste can say (a structure's guided bomb launcher on a hull, an offline hardener beside a live one, an Entosis link on things faster than
// its limit, fighter squadrons of no size, two buffs of one kind at different strengths); and a few hundred drawn
// by a seeded generator over every hull, so that the corners of the engine (abyssal modules, command-burst buffs, booster side effects,
// tactical modes, spool, skills at any level) are reached by something nobody chose. A tenth of them are worked out under a damage profile
// that is not even. And a list of pastes: the same fits written out and read back, and ones damaged the ways pastes are (a byte-order
// mark, CRLF, an offline marker, empty-slot lines, a bare count or one with a comma, a name the game does not know, a charge that does
// not fit, no header, a spare module in the cargo).

import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { register } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const eve = process.argv[2];
if (!eve) {
  console.error("usage: node tools/gen-fit.mjs <path to the eve checkout>");
  process.exit(2);
}
register(pathToFileURL(join(eve, "tests/setup/alias-hooks.mjs")).href);
const load = (p) => import(pathToFileURL(join(eve, p)).href);
const { FitDB } = await load("src/lib/fit/data.ts");
const { analyse, parseFit, toEft, chargesFor, defaultState } = await load("src/lib/fit/fit.ts");
const { A } = await load("src/lib/fit/attrs.ts");

const raw = JSON.parse(readFileSync(join(eve, "public/data/fit.json"), "utf8"));
const db = new FitDB(raw);

// what the app bakes: everything but the texts that describe a hull's bonuses to a reader
const baked = { ...raw };
delete baked.bonus;
mkdirSync("crates/evo-fit/data", { recursive: true });
writeFileSync("crates/evo-fit/data/fit.json", JSON.stringify(baked));

let state = 0x51f7a;
const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (xs) => xs[int(0, xs.length - 1)];
const chance = (p) => rnd() < p;

const types = Object.entries(raw.types).map(([id, t]) => ({ id: +id, t }));
const ships = types.filter((x) => x.t[2] === 6);
const mods = { high: [], mid: [], low: [], rig: [], sub: [] };
for (const { id, t } of types) {
  if (t[2] !== 7 && t[2] !== 32 && t[2] !== 66) continue;
  const s = db.slotOf(id);
  if (s) mods[s].push(id);
}
const drones = types.filter((x) => x.t[2] === 18).map((x) => x.id);
const fighters = types.filter((x) => x.t[2] === 87).map((x) => x.id);
const implants = types.filter((x) => x.t[2] === 20).map((x) => x.id);
const skills = types.filter((x) => x.t[2] === 16).map((x) => x.id);
const buffIds = Object.keys(raw.dbuff ?? {}).map(Number);
const boosterSide = implants.flatMap((id) => db.type(id)[8].filter((e) => /^booster(?!Modify).*Penalty/.test(db.effect(e)?.[0] ?? "")));

// ---- the fits ---------------------------------------------------------------------------------------------------------------------------

const eft = (ship, name, o = {}) => {
  const out = [`[${ship}, ${name}]`];
  const rack = (l) => { if (l?.length) { out.push(...l, ""); } else out.push(""); };
  rack(o.low); rack(o.mid); rack(o.high); rack(o.rig);
  if (o.sub?.length) out.push(...o.sub, "");
  if (o.drones?.length) out.push(...o.drones, "");
  if (o.cargo?.length) out.push(...o.cargo);
  while (out.at(-1) === "") out.pop();
  return out.join("\n");
};
const rep = (n, x) => Array.from({ length: n }, () => x);

const CURATED = [
  eft("Rifter", "brawler", {
    low: ["Damage Control II", "Gyrostabilizer II", "Gyrostabilizer II", "Small Armor Repairer II"],
    mid: ["5MN Microwarpdrive II", "Warp Disruptor II", "Stasis Webifier II"],
    high: rep(3, "200mm AutoCannon II, Republic Fleet EMP S"),
    rig: ["Small Trimark Armor Pump I", "Small Core Defense Field Extender I"],
  }),
  eft("Harbinger", "laser", {
    low: ["Damage Control II", "Heat Sink II", "Heat Sink II", "Heat Sink II", "Large Armor Repairer II"],
    mid: ["50MN Microwarpdrive II", "Sensor Booster II", "Cap Recharger II", "Warp Scrambler II"],
    high: rep(6, "Heavy Pulse Laser II, Imperial Navy Multifrequency M"),
    rig: ["Medium Trimark Armor Pump I", "Medium Trimark Armor Pump I", "Medium Capacitor Control Circuit I"],
    drones: ["Hobgoblin II x3"],
  }),
  eft("Caracal", "missiles", {
    low: ["Ballistic Control System II", "Ballistic Control System II", "Ballistic Control System II", "Damage Control II"],
    mid: ["10MN Afterburner II", "Medium Shield Extender II", "Multispectrum Shield Hardener II", "Warp Disruptor II"],
    high: rep(5, "Heavy Assault Missile Launcher II, Scourge Heavy Assault Missile"),
    rig: ["Medium Core Defense Field Extender I", "Medium Core Defense Field Extender I"],
  }),
  eft("Kikimora", "disintegrator", {
    low: ["Magnetic Field Stabilizer II", "Damage Control II"],
    mid: ["5MN Microwarpdrive II", "Warp Scrambler II"],
    high: ["Light Entropic Disintegrator II, Void S"],
    rig: ["Small Core Defense Field Extender I"],
  }),
  eft("Paladin", "beams", {
    low: rep(3, "Heat Sink II").concat(["Large Armor Repairer II", "Damage Control II"]),
    mid: ["500MN Microwarpdrive II", "Large Shield Extender II", "Cap Recharger II"],
    high: rep(4, "Tachyon Beam Laser II, Imperial Navy Multifrequency L"),
    rig: ["Large Trimark Armor Pump I", "Large Trimark Armor Pump I"],
  }),
  // a hardener beside the bastion's armor multiplier: the multiplier is in the chain the hardener joins (and out of it when it is off)
  eft("Kronos", "bastion and hardener", {
    low: ["Reactive Armor Hardener", "Damage Control II", "Large Armor Repairer II", "Heat Sink II"],
    mid: ["500MN Microwarpdrive II", "Large Shield Extender II"],
    high: ["Bastion Module I"].concat(rep(3, "Heavy Assault Missile Launcher II")),
  }),
  eft("Paladin", "bastion offline", {
    low: ["Reactive Armor Hardener", "Damage Control II", "Large Armor Repairer II"],
    mid: ["500MN Microwarpdrive II"],
    high: ["Bastion Module I /OFFLINE"].concat(rep(2, "Tachyon Beam Laser II, Imperial Navy Multifrequency L")),
  }),
  eft("Phoenix", "siege", {
    low: rep(4, "Ballistic Control System II"),
    high: ["XL Torpedo Launcher II", "Siege Module II"],
  }),
  eft("Badger", "hauler", {
    low: ["Expanded Cargohold II", "Expanded Cargohold II", "Overdrive Injector System II", "Nanofiber Internal Structure II"],
    mid: ["10MN Afterburner II"],
  }),
  eft("Drake", "tank", {
    low: ["Damage Control II", "Ballistic Control System II", "Ballistic Control System II"],
    mid: ["Large Shield Extender II", "Multispectrum Shield Hardener II", "Multispectrum Shield Hardener II", "Warp Scrambler II", "50MN Microwarpdrive II"],
    high: rep(6, "Heavy Missile Launcher II, Scourge Heavy Missile"),
    rig: rep(3, "Medium Core Defense Field Extender I"),
    drones: ["Hammerhead II x5"],
  }),
  eft("Myrmidon", "reactive", {
    low: ["Damage Control II", "Reactive Armor Hardener", "Large Armor Repairer II", "Drone Damage Amplifier II"],
    mid: ["10MN Afterburner II", "Warp Scrambler II", "Cap Recharger II"],
    high: rep(3, "Light Neutron Blaster II, Void S"),
    drones: ["Ogre II x5", "Hammerhead II x2"],
  }),
  eft("Dominix", "sentries", {
    low: ["Reactive Armor Hardener", "Reactive Armor Hardener", "Large Armor Repairer II", "Drone Damage Amplifier II"],
    mid: ["Medium Capacitor Booster II, Cap Booster 400", "Warp Scrambler II"],
    drones: ["Garde II x5", "Ogre II x5"],
  }),
  eft("Tengu", "strategic", {
    sub: ["Tengu Defensive - Amplification Node", "Tengu Offensive - Accelerated Ejection Bay", "Tengu Propulsion - Fuel Catalyst", "Tengu Engineering - Capacitor Regeneration Matrix", "Tengu Core - Augmented Graviton Reactor"],
    mid: ["10MN Afterburner II", "Medium Shield Extender II"],
    high: rep(5, "Heavy Assault Missile Launcher II, Scourge Heavy Assault Missile"),
  }),
  eft("Hecate", "dd mode", {
    low: ["Damage Control II"],
    mid: ["1MN Afterburner II"],
    high: rep(3, "Small Focused Pulse Laser II, Multifrequency S"),
  }),
  eft("Nidhoggur", "fighters", {
    low: ["Damage Control II"],
    drones: ["Templar II x3", "Dragonfly II x3", "Firbolg II x3", "Equite II x3"],
  }),
  eft("Moros", "capital", {
    low: ["Capital Armor Repairer II", "Damage Control II"],
    high: rep(2, "Triage Module I").slice(0, 0).concat(["Siege Module II", "Capital Ancillary Armor Repairer, Nanite Repair Paste"]),
  }),
  eft("Vulture", "boosts", {
    low: ["Damage Control II"],
    high: ["Skirmish Command Burst II, Evasive Maneuvers", "Information Command Burst II, Electronic Superiority"],
  }),
  eft("Punisher", "empty", {}),
  eft("Capsule", "nothing", {}),
];

// a bubble with and without a script, beside a propulsion module of each size (the bubble slows what a propulsion module gives)
{
  const bubble = db.name(28654);
  const script = chargesFor(db, 28654)[0];
  CURATED.push(
    eft("Onyx", "bubble", { low: ["Damage Control II"], mid: [bubble, "50MN Microwarpdrive II", "10MN Afterburner II"], high: [] }),
    eft("Onyx", "bubble with a script", { low: ["Damage Control II"], mid: [script ? `${bubble}, ${db.name(script)}` : bubble, "50MN Microwarpdrive II"], high: [] }),
    eft("Broadsword", "bubble and mwd", { low: ["Damage Control II", "Nanofiber Internal Structure II"], mid: [bubble, "500MN Microwarpdrive II"], high: rep(4, "Heavy Missile Launcher II, Scourge Heavy Missile") }),
    eft("Rifter", "entosis", { low: ["Damage Control II"], mid: ["Entosis Link II", "5MN Microwarpdrive II"], high: rep(3, "200mm AutoCannon II") }),
  );
}

const CHECKED_NAMES = new Set();
const curated = [];
for (const text of CURATED) {
  const p = parseFit(db, text);
  if (!p) throw new Error(`curated fit does not parse:\n${text}`);
  for (const u of p.unknown) console.error(`  note: curated fit ${p.shipName}: "${u}" unknown to eve's data (kept as a case: it is an unknown name)`);
  curated.push({ text, name: p.name });
  CHECKED_NAMES.add(p.shipName);
}

function randomInput() {
  const { id: ship, t: st } = pick(ships);
  const nSlots = { high: st[7][A.hi] ?? 0, mid: st[7][A.med] ?? 0, low: st[7][A.low] ?? 0, rig: st[7][A.rigs] ?? 0, sub: st[7][1367] ?? 0 };
  const input = { ship, modules: [], drones: [], implants: [], skills: { all: 5 } };
  const fill = chance(0.85) ? 1 : 0.5;
  for (const slot of ["low", "mid", "high", "rig", "sub"]) {
    const n = Math.floor(nSlots[slot] * (chance(0.7) ? fill : rnd()));
    for (let i = 0; i < n; i++) {
      const type = pick(mods[slot]);
      const r = rnd();
      const m = { slot, type, state: slot === "rig" || slot === "sub" ? 1 : r < 0.1 ? 0 : r < 0.3 ? 1 : r < 0.85 ? 2 : 3 };
      if (m.state > 0 && slot !== "rig" && slot !== "sub" && chance(0.3)) m.state = defaultState(db, type);
      const cs = chargesFor(db, type);
      if (cs.length && chance(0.85)) m.charge = pick(cs);
      if (chance(0.5)) m.pos = i;
      if (slot !== "rig" && slot !== "sub" && chance(0.06)) {
        const ms = db.mutaplasmidsFor(type);
        if (ms.length) {
          const mp = pick(ms);
          const rolls = {};
          for (const a of Object.keys(raw.muta[mp.id].a)) if (chance(0.7)) rolls[a] = rnd();
          m.mut = { m: mp.id, r: rolls };
        }
      }
      input.modules.push(m);
    }
  }
  if (chance(0.35)) for (let i = int(1, 3); i > 0; i--) input.drones.push({ type: pick(drones), count: int(1, 5), active: chance(0.8) });
  if (chance(0.1)) for (let i = int(1, 3); i > 0; i--) input.drones.push({ type: pick(fighters), count: int(1, 9), active: chance(0.8), squads: chance(0.5) ? int(1, 3) : undefined });
  if (chance(0.25)) for (let i = int(1, 3); i > 0; i--) input.implants.push(pick(implants));
  if (input.implants.length && chance(0.4)) input.boosterSide = Array.from({ length: int(1, 3) }, () => pick(boosterSide));
  if (chance(0.15)) input.skills = { all: int(0, 5), over: Object.fromEntries(Array.from({ length: int(0, 6) }, () => [pick(skills), int(0, 5)])) };
  if (chance(0.2)) input.spool = pick([0, 0.3, 0.5, 1]);
  const modes = db.modesOf(ship);
  if (modes.length && chance(0.6)) input.mode = pick(modes);
  if (buffIds.length && chance(0.15)) input.buffs = Array.from({ length: int(1, 3) }, () => ({ id: pick(buffIds), value: Math.round((rnd() * 100 - 50) * 100) / 100 }));
  return input;
}

// ---- what is dumped ---------------------------------------------------------------------------------------------------------------------

const slotOfItem = (calc, item) => (item ? calc.modules.indexOf(item) : -1);
function weaponDump(calc, w) {
  const { mod, drone, ...rest } = w;
  return { ...rest, mod: mod ? calc.modules.indexOf(mod) : null, drone: drone ? calc.drones.indexOf(drone) : null };
}

function dump(a) {
  const { stats: s, cap, m, calc } = a;
  return {
    res: s.res,
    def: {
      shield: s.def.shield, armor: s.def.armor, hull: s.def.hull, ehp: s.def.ehp,
      shieldRegenPeak: s.def.shieldRegenPeak, shieldRegenAvg25: s.def.shieldRegenAvg25, rep: s.def.rep, capPerSecRep: s.def.capPerSecRep,
    },
    cap: { ...s.cap, cycles: s.cap.cycles.map(({ mod, ...c }) => ({ ...c, mod: slotOfItem(calc, mod) })) },
    capsim: { stable: cap.stable, pct: cap.pct, lasts: cap.lasts, emptyAt: cap.emptyAt, minPct: cap.minPct },
    nav: s.nav,
    tgt: { range: s.tgt.range, scanRes: s.tgt.scanRes, locks: s.tgt.locks, probeSize: s.tgt.probeSize, sensor: s.tgt.sensor, lock0: s.tgt.lockTime(0), lock100: s.tgt.lockTime(100), lock400: s.tgt.lockTime(400) },
    off: { dps: s.off.dps, volley: s.off.volley, sustained: s.off.sustained, weapons: s.off.weapons.map((w) => weaponDump(calc, w)) },
    m,
  };
}

// the attributes themselves: the hull and every fitted item, each as the evaluator makes it
function attrsDump(a) {
  const { calc } = a;
  const of = (it) => {
    const keys = new Set(Object.keys(it.base).map(Number));
    return Object.fromEntries([...keys].sort((x, y) => x - y).map((k) => [k, calc.get(it, k)]));
  };
  return {
    ship: of(calc.ship),
    char: Object.fromEntries([9, 37, 76, 192, 212, 352, 458, 1137].map((k) => [k, calc.get(calc.char, k)])),
    mods: calc.modules.map((it) => ({ type: it.typeId, attrs: of(it), charge: it.other ? { type: it.other.typeId, attrs: of(it.other) } : null })),
    drones: calc.drones.map((it) => ({ type: it.typeId, attrs: of(it) })),
  };
}

const analysis = [];
let dropped = 0;
const PROFILES = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1], [0.5, 0.5, 0, 0], [0, 0, 0.5, 0.5], [0.1, 0.2, 0.3, 0.4], [0.4, 0.1, 0.1, 0.4], [0, 0, 0, 0], [3, 1, 0, 0]];
function record(input, withAttrs, profile) {
  let a;
  try {
    a = analyse(db, input, profile);
  } catch (e) {
    dropped++;
    console.error(`  dropped (eve's engine threw: ${e.message})`);
    return;
  }
  const c = { input, out: dump(a) };
  if (profile) c.profile = profile;
  if (withAttrs) c.attrs = attrsDump(a);
  analysis.push(c);
}

// the hand-written fits, then the drawn ones
for (const c of curated) record(parseFit(db, c.text).input, true);
// each curated fit again against a damage profile that is not even (the reactive hardeners adapt to it, and the repairs are worth what it makes them)
for (const [i, c] of curated.entries()) record(parseFit(db, c.text).input, false, PROFILES[i % PROFILES.length]);
// inputs a paste cannot say, for the corners that the draws and the pastes leave alone: a structure's guided bomb launcher on a hull, a
// reactive armor hardener that is offline beside one that is on, an entosis link that is online and not active, fighter squadrons of no
// size and of too many, and two command-burst buffs of one kind with different strengths (the stronger one counts, or the weaker, by the
// buff's aggregate mode)
{
  const input = (text) => parseFit(db, text).input;
  const lone = (ship, mod) => ({ ship, modules: [mod], drones: [], implants: [], skills: { all: 5 } });
  for (const lid of [35923, 47325]) for (const ch of chargesFor(db, lid)) record(lone(587, { slot: "high", type: lid, state: 2, charge: ch }), true);
  record(input(eft("Dominix", "rah offline", { low: ["Reactive Armor Hardener", "Reactive Armor Hardener /OFFLINE", "Damage Control II"], drones: ["Ogre II x3"] })), true);
  record(input(eft("Dominix", "rah offline first", { low: ["Reactive Armor Hardener /OFFLINE", "Reactive Armor Hardener", "Armor Thermal Hardener II"], drones: ["Ogre II x3"] })), true);
  const entosis = input(eft("Rifter", "entosis online", { low: ["Damage Control II"], mid: ["Entosis Link II", "5MN Microwarpdrive II"], high: rep(3, "200mm AutoCannon II") }));
  for (const m of entosis.modules) m.state = Math.min(m.state, 1);
  record(entosis, true);
  // the link caps a ship's speed at 4000 m/s, which no hull here outruns: a probe and a missile do, and run the same code
  for (const ship of [18626, 41287, 32782]) for (const state of [0, 1, 2, 3]) {
    record({ ship, modules: [{ slot: "high", type: 34595, state }, { slot: "high", type: 34593, state: Math.min(state, 1) }], drones: [], implants: [], skills: { all: 5 } }, true);
  }
  const fighterFit = eft("Nidhoggur", "fighters", { low: ["Damage Control II"], drones: ["Templar II x3", "Dragonfly II x3", "Firbolg II x3", "Equite II x3"] });
  for (const [count, squads] of [[0, undefined], [99, undefined], [3, 0], [0, 2], [1, 3]]) {
    const f = input(fighterFit);
    f.drones[0].count = count;
    f.drones[1].count = count;
    if (squads !== undefined) { f.drones[0].squads = squads; f.drones[1].squads = squads; }
    record(f, true);
  }
  const mins = buffIds.filter((id) => raw.dbuff[id][0] === "Minimum");
  const maxs = buffIds.filter((id) => raw.dbuff[id][0] !== "Minimum").filter((_, i) => i % 9 === 0);
  const drake = eft("Drake", "buffed", { low: ["Damage Control II", "Ballistic Control System II"], mid: ["Large Shield Extender II", "Large Shield Extender II", "Adaptive Invulnerability Field II", "10MN Afterburner II"], high: rep(4, "Heavy Missile Launcher II, Scourge Heavy Missile"), rig: ["Medium Core Defense Field Extender I"] });
  for (const id of [...mins, ...maxs]) for (const values of [[12.5, -30], [40, 25]]) {
    const f = input(drake);
    f.buffs = values.map((value) => ({ id, value }));
    record(f, false);
  }
}
const RANDOM = 520;
for (let i = 0; i < RANDOM; i++) record(randomInput(), i < 70, chance(0.2) ? pick(PROFILES) : undefined);

// focused fits: at least two with a module of every kind of activation the data has, every kind of module that is rare (bombs,
// breacher pods, doomsdays, lances, vortons), every fighter and a sample of drones, so that no branch of the engine rests on a draw
const byEffect = new Map();
const rare = [];
for (const { id, t } of types) {
  if (t[2] !== 7 && t[2] !== 32 && t[2] !== 66) continue;
  if (!db.slotOf(id)) continue;
  for (const e of t[8]) {
    const ef = db.effect(e);
    if (ef && (ef[1] === 1 || ef[1] === 2)) {
      if (!byEffect.has(ef[0])) byEffect.set(ef[0], []);
      byEffect.get(ef[0]).push(id);
    }
  }
  if (/bomb|breacher|doomsday|super ?weapon|lance|vorton|disintegrator|siege|triage|bastion|cyno|jump|burst|titan/i.test(`${db.groupName?.(t[1]) ?? ""} ${t[0]}`)) rare.push(id);
}
const focused = (ids) => {
  const input = randomInput();
  const id = pick(ids);
  const cs = chargesFor(db, id);
  const slot = db.slotOf(id);
  for (let i = int(1, 3); i > 0; i--) input.modules.unshift({ slot, type: id, state: chance(0.2) ? 3 : 2, ...(cs.length && chance(0.9) ? { charge: pick(cs) } : {}) });
  return input;
};
for (const [, ids] of [...byEffect].sort((a, b) => (a[0] < b[0] ? -1 : 1))) for (let k = 0; k < 2; k++) record(focused(ids), k === 0);
for (const id of rare.slice(0, 120)) record(focused([id]), false);
for (const id of fighters) {
  const input = randomInput();
  input.drones = [{ type: id, count: int(1, 9), active: chance(0.9), ...(chance(0.5) ? { squads: int(1, 3) } : {}) }];
  record(input, false);
}
for (let i = 0; i < 60; i++) {
  const input = randomInput();
  input.drones = [{ type: pick(drones), count: int(1, 5), active: chance(0.9) }, { type: pick(drones), count: int(1, 5), active: true }];
  record(input, false);
}

// ---- the pastes --------------------------------------------------------------------------------------------------------------------------

const parsed = (text) => {
  const p = parseFit(db, text);
  return p && { input: p.input, name: p.name, shipName: p.shipName, unknown: p.unknown, cargo: p.cargo };
};
const pastes = [];
const addPaste = (text) => pastes.push({ text, out: parsed(text) });

for (const c of curated) {
  const base = c.text;
  addPaste(base);
  addPaste(`\uFEFF${base}`);                                  // a byte-order mark
  addPaste(`\n\n  ${base}\n\n`);                               // blank lines and spaces before and after
  addPaste(base.replace(/\n/g, "\r\n"));                       // CRLF
  addPaste(base.replace(/\n\n/g, "\n\n\n"));                    // two blank lines between groups
  addPaste(base.replace(/^(.*, .*)$/m, "$1 /OFFLINE").replace(/\n(?=[A-Z])/m, " /offline\n")); // an offline marker on a line
  addPaste(base.replace(/\n\n/, "\n[Empty Low slot]\n\n"));      // an empty-slot stub
  addPaste(base.replace(/^(\[.+?, .+?)\]/, "$1  ]  "));          // spaces around the header's end
  addPaste(`${base}\n\n\n\nTritanium x1,000\nScourge Heavy Missile x 5\nHobgoblin II x2\n${c.name}`); // a cargo block with counts
  addPaste(base.replace(/Hobgoblin II x3/, "Hobgoblin II X 3\nHobgoblin II x1,0"));             // drones twice, odd counts
  addPaste(base.replace(/, [A-Z][^\n]*/g, (m) => (chance(0.5) ? m : ""))); // some charges dropped
  addPaste(base.replace(/^(.*)$/gm, (l, i) => l).split("\n").slice(1).join("\n")); // no header
  addPaste(base.replace(/^\[(.+?),/, "[Not A Ship Name,"));      // a header that names nothing
  addPaste(base.replace(/^\[(.+?),/, "[Tritanium,"));            // a header that names a thing that is not a hull
  addPaste(base.replace(/\n([A-Z][^\n,]*)/, "\nSuper Imaginary Module Mk 9\n$1")); // a name nobody knows
  addPaste(base.replace(/\n\n/, "\n\nTritanium\n"));             // an item that is not a module in a rack
}
for (const c of analysis.slice(0, 160)) {
  const cargo = chance(0.3) ? [{ type: pick(mods.low), qty: int(1, 3) }, { type: pick(drones), qty: int(1, 20) }] : [];
  addPaste(toEft(db, c.input, "written out", cargo));
}
for (const t of ["", "\n", "[", "[Rifter]", "[Rifter, x]", "[Rifter, ]", "[Rifter,\u00a0\u00a0x]", "[ Rifter , name ]", "[rifter, lower]", "\t[Rifter, tab]\t",
  "[Rifter, a]\n200mm autocannon ii, republic fleet emp s x2", "[Rifter, a]\n\n\n\n\n\nDamage Control II\n\nTritanium x",
  "[Rifter, a]\nDamage Control II x2\nDamage Control II x 2\nDamage Control II  x2", "[Rifter, a]\nTritanium x,,,", "[Rifter, a]\n[Empty Rig slot]\n[empty med slot]\n[Empty sub slot]\n[Empty foo slot]",
  "[Rifter, a]\nDamage Control II /OFFLINE\nDamage Control II / OFFLINE \nDamage Control II/OFFLINE", "[Rifter, a], with a comma]",
  "[Rifter, a]\n5", "[Rifter, a]\nx5", "[Rifter, a]\n x 5", "[Rifter, a]\nx", "[Rifter, a]\n,", "[Rifter, a]\n,Damage Control II", "[Rifter, a]\nDamage Control II,", "[Rifter, a]\nDamage Control II, , ",
  "[Rifter, a]\n/OFFLINE", "[Rifter, a]\nDamage Control II /OFFLINE x2", "[Rifter, a]\nDamage Control II x2 /OFFLINE", "[Rifter, a]\n[Empty   ]", "[Rifter, a]\n[Empty]", "[Rifter, a]\n[empty low slot]\nDamage Control II",
  "[Rifter, a]\n[Empty Low slot]\n[Empty Low slot]\nDamage Control II\n\n[Empty Med slot]\n1MN Afterburner II", "[Rifter, a]\n[Empty Low  slot]", "[Rifter, a]\n[EMPTY HIGH SLOT]\n[slot]\n[x slot]\n[Empty slot]",
  "[Rifter, a]\n[Highslot]\nDamage Control II", "[Rifter, a]\n[Empty Lowslot]\nDamage Control II", "[Rifter, a]\n[Empty  slot]\nDamage Control II", "[Rifter, a]\n[Empty Lo-w slot]\nDamage Control II", "[Rifter, a]\n[Empty Lo_w slot]\n[Empty Low slot]\nDamage Control II", "[Rifter, a]\n[Empty Med slot]\n[Empty Med slot]\n\n1MN Afterburner II", "[Rifter, a]\n[ slot]", "[Rifter, a]\n[empty   slot]", "[Rifter, a]\n[Empty High\tslot]", "[Rifter, a]\n[Empty  \t  Med slot ]",
  "[Rifter, a]\nDamage Control II x1,0,0", "[Rifter, a]\nDamage Control II x0", "[Rifter, a]\nDamage Control II x 007", "[Rifter, a]\nHobgoblin II x2\nHobgoblin II x 3\nHobgoblin II",
  "[Rifter, a]\n\n\n\n\n\n\n\nDamage Control II\n\n\nDamage Control II", "[Rifter, a]\nDamage Control II\n\n1MN Afterburner II\n\n200mm AutoCannon II\n\nSmall Trimark Armor Pump I\n\n1MN Afterburner II, Nope\n200mm AutoCannon II, Republic Fleet EMP S x3",
  "[Rifter, a]\nDamage Control II\n\n1MN Afterburner II\n\n200mm AutoCannon II\n\nSmall Trimark Armor Pump I\n\nTengu Defensive - Amplification Node"]) addPaste(t);

// ---- names, charges ----------------------------------------------------------------------------------------------------------------------

const byName = [];
for (const t of ["Rifter", " rifter ", "RIFTER", "Tritanium", "damage control ii", "Nope", "", "Hobgoblin II", "hobgoblin ii "]) byName.push([t, db.byName(t) ?? null]);
for (const { id, t } of Array.from({ length: 120 }, () => pick(types))) byName.push([t[0], db.byName(t[0]) ?? null], [t[0].toUpperCase(), db.byName(t[0].toUpperCase()) ?? null]);

const charges = [];
for (let i = 0; i < 400; i++) {
  const id = pick([...mods.high, ...mods.mid, ...mods.low]);
  charges.push({ module: id, charges: chargesFor(db, id).slice().sort((x, y) => x - y) });
}
const slots = types.filter((x) => [7, 32, 66, 18, 87, 20, 8, 6].includes(x.t[2])).slice(0, 4000).filter((_, i) => i % 3 === 0).map((x) => [x.id, db.slotOf(x.id)]);

const json = JSON.stringify({ analysis, pastes, byName, charges, slots, counts: { dropped } }, (k, v) =>
  typeof v === "number" && !Number.isFinite(v) ? (Number.isNaN(v) ? "NaN" : v > 0 ? "Infinity" : "-Infinity") : v);
mkdirSync("crates/evo-fit/tests/fixtures", { recursive: true });
writeFileSync("crates/evo-fit/tests/fixtures/fit-oracle.json", json);
console.log(`${analysis.length} fits (${dropped} dropped), ${pastes.length} pastes, ${byName.length} names, ${charges.length} charge lists, ${slots.length} slots; ${(json.length / 1e6).toFixed(2)} MB`);
