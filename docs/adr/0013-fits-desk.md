# 0013: the fits desk

## Context

The next desk in the design's order is fits: eve.xcy.cx's fitting page, which takes a ship and its modules and says what the ship can do. It needs no EVE sign-in and no ESI route at all; everything it knows is the game's own dogma data, which eve already bakes into `public/data/fit.json`. That makes it the desk where "the same numbers as the web app" is hardest to promise and easiest to prove: the engine is a few thousand lines of arithmetic (a dogma evaluator with stacking penalties, a capacitor simulation, the reactive armor hardener's adaptation, the damage of eight kinds of weapon), and any slip in it shows as a wrong figure on a ship somebody flies.

## Decision

- **First slice: paste a fit, read it.** `FIT` takes a fit in EFT form (the game's own copy of a fitting, or any tool's export) and shows: four tiles (damage per second, effective hit points, speed with propulsion and align time, the capacitor over two hours), a table of every weapon (module or drone group, charge, damage per volley and per second, reach, sustained), the three layers of defence with their resists and what repairs them, resources against what the hull has (CPU, powergrid, calibration, drone bandwidth and bay, slots, turret and launcher hardpoints, fighter tubes and classes) with a bar that turns red when a fit is over, the capacitor, navigation and targeting. A paste that cannot be read says why in words. Three examples are one click away. Nothing is sent anywhere and nothing is stored.
- **eve's engine, replayed.** `evo-fit` ports `src/lib/fit` (`dogma`, `stats`, `rah`, `capsim`, `damage`, `fit`) and bakes eve's own dogma data (2.8 MB, the hull-bonus texts left out because the engine never reads them). `tools/gen-fit.mjs` runs eve's TypeScript under Node 22 and dumps what it makes of **1,284 whole fits**, **579 pastes**, **249 names**, **400 charge lists** and **1,334 module slots**. The fits are of three kinds: a few dozen written out of real modules (a frigate, a missile boat, a dreadnought in siege, a carrier, a fit with reactive hardeners, a fit that cannot hold its capacitor, a bubble beside a propulsion module), at least two for each active or targeted effect the data has (110 of them), the rare modules (bombs, breachers, doomsday weapons, vorton projectors, cynosural and jump drives, bastion and triage modules, titans' lances), a fit of every fighter, a few inputs that no paste can say (a structure's guided bomb launcher on a hull, a hardener that is offline beside one that is on, an Entosis link on a probe and a missile, which outrun its limit, fighter squadrons of no size, two buffs of one kind at different strengths), and the rest drawn by a seeded generator over every hull so that abyssal modules, command bursts, booster side effects, tactical modes, spool and skills at any level are reached by something nobody chose. A tenth of them are worked out again against an uneven damage profile (the reactive hardeners adapt to it and the repairs are worth what it makes them). The Rust test builds the same JSON out of its own answer and compares it to eve's: numbers to a relative 1e-9 (V8's and this machine's `exp` and `ln` can differ by an ulp), everything else exactly, including which fields exist. The first full run agreed on every figure.
- **No regular-expression crate.** The EFT reader is eve's `parseFit`, ported with the regular expressions written out as plain code (a count suffix like `x3`, `/OFFLINE`, an `[Empty High slot]` line, a header with a comma in the ship's name). The pastes include the ones people actually make: a byte-order mark, CRLF, a count with a comma, a name the game does not know, a charge that does not fit, no header, a spare module in the cargo.
- **One table for the weapons, and the same skin.** The weapons table is the shared sortable `grid` (Damage per second first; every column sorts). The resource bars, the layer table with a gauge for each damage type, and the tiles are drawn on whole pixels like every other desk.
- **Where it differs from eve, on purpose.** Skills are all level V, damage is against an even profile, there is no target (so a weapon's reach is its own), and the capacitor is read over two hours. Weapons are grouped (three of one gun is one row with `x3`). A fit that is over its CPU, powergrid, calibration or drone bandwidth is shown anyway, in red.

## Why not

- **Editing a fit module by module, swapping a module and seeing what changes, the damage profile and the skill levels as settings, projected effects (webs, neutralisers and repairs from other ships), fleet boosts, heat, comparing two fits, and prices.** Each is a desk's worth of interface on top of an engine that already takes the inputs (`FitInput` has skills, profile, fleet and projected effects; the oracle runs them). The page says what is left out, on the page, so nobody reads a figure as one that included them.
- **A regular-expression crate or a JavaScript engine** for the paste. Neither is needed and the first would be one more dependency for a reader of four patterns.
- **A saved library of fits.** Nothing is stored; a fit is text, and the desk keeps none.

## Consequences

- **Not seen:** the desk in the real window on a real GPU, and a fit that someone really flies: every picture is drawn from three made-up fits (a Rifter, a Drake and a Dominix, each written to be valid on this build's data), and the figures in them are those fits' and nothing else's. **Not known:** the speed of the engine on a Zen 4 or Zen 5 core. On this machine (not a Zen core) the whole oracle of 1,284 fits, with eve's answers compared, takes about seven seconds in a debug build.
- The module table already had `FIT`; the home page lists it as native, so the home pictures change.
- Twelve pictures join the gate (108 in all).
- `unsafe` stays forbidden and `evo-fit` adds `serde` and `serde_json` only; the scope check still passes.

## How it is checked

| what | how |
|---|---|
| whole fits, 1,284 (227 with every attribute of the ship dumped, 107 under an uneven damage profile) | `tools/gen-fit.mjs` runs eve's `analyse`; `evo-fit/tests/parity.rs` replays them, field for field, to 1e-9 |
| pastes, 579 | the same generator runs eve's `parseFit`; the Rust parser must give the same ship, the same modules in the same slots with the same states and charges, the same drones, the same words for what it could not read |
| names, charges, slots | 249 names resolved, 400 lists of charges that fit a module, 1,334 module slots |
| the engine's corners | mutants of `evo-fit` (operator swaps over every source file, each judged by the whole test set): three samples, about 310 mutants in all, each miss read and either closed with a case or listed below |
| the page's logic | `fit/model.rs` has the names, the figures, the counts, the tiles, the bars, the order of every line and column and the examples as plain functions with unit tests; mutants of that file (about 80 that compile) all fail a test but eight that are equal in practice, listed below |
| the page | `tests/fit.rs` draws it in three styles, a fit that is over, a fit with fighters, a narrow window, the empty page and a paste that is not a fit, and clicks the buttons and the columns |

## What the mutants showed

Operator mutants (a `+` for a `-`, a `<` for a `<=`, a `&&` for a `||`, a `floor` for a `ceil`, a `1.0` for a `0.0`, and so on) were put into the source one at a time and the whole test set was run against each. The replay of eve's answers is strong where the oracle reaches, so the survivors are the places the oracle does not reach. Each one was read.

**Gaps found and closed**, each by a case in the oracle or a test with eve's own (or python's) values:

- a fit that is only a count or an empty-slot line, glued slot words (`[Highslot]`), and empty sockets that shift the position of the module after them;
- an uneven damage profile, and a profile that weighs nothing;
- a lock time against a resolution under one, the order of an add, a subtract and a penalised percentage, python's way of rounding a tie, a negative tie, the spread of a reload over a clip, the time a shield takes to recharge;
- a reactive hardener beside a bastion module's armor multiplier, beside one that is offline, and offline itself;
- a structure's guided bomb launcher, fighter squadrons of no size and of too many, two buffs of one kind at different strengths;
- the speed limit of an online Entosis link, which no hull outruns and a probe does;
- a missile's range against a target that has a radius, which the page never sets.

**Left, and equal on this build's data** (the survivors of the last sample of 120 were 23, all of these kinds):

- a guard that a second line repeats: a check that a thing exists before a read that gives the same answer without it, a size of zero that the next line drops, a time of zero that the function it feeds already handles;
- an exact boundary that no module, drone or fighter of this build sits on: a cycle of one second or less, a damage multiplier that is missing and read as one, a charge with no volume, an attribute id of one;
- a tie that gives the same answer either way: a multiplier of exactly one in a penalty chain, a minimum and a maximum that meet, `ln 0`, the first of two equal capacitor levels;
- a word that is checked twice: the characters of an empty-slot word, which the table of slot names checks again;
- fighter rules that only apply to a standup hull's own attributes, and `floor` against `ceil` of a number that is always whole.

In `fit/model.rs` the eight that remain are the display precision of a lock time at 100 m and 101 m, a weapon whose optimal range is not a number (none is), a repair or a regeneration between 0 and 1 hit point a second, a warp range between 0 and 1 AU, and a `>` against a `>=` at exactly `1e-9`.

Code that nothing called (a warp-time calculation, a lookup of tactical modes, a lookup of mutaplasmids, a conversion of a slot word) was removed instead of tested.
