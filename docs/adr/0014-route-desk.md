# 0014: the route desk

## Context

The last desk of the design's order is routes: eve.xcy.cx's planner, which takes two systems and says how to get from one to the other, by stargates or, for a capital ship, by a chain of cyno jumps. It needs no EVE sign-in and no ESI route; everything it knows is the map, which eve already bakes into `public/data/universe.json`. The map has places and gates but eve's engine decides what a route is, and that decision has details that a reader would get wrong: of two equal routes, which is shown; what a low-security system costs; how a jump's distance is rounded; when a chain is too long. All of them are visible in the answer, so the engine is replayed rather than rewritten from a reading.

## Decision

- **A gate path, or a cyno chain, or both ways at once.** `ROUTE` takes where from and where to (a system's name, the start of a name when it is the start of one system only, or an id), up to three stops on the way, and how: the fewest jumps, the way that prefers high security (a low-security system counts as six jumps, a null-security one as twelve), or the chain of jumps a capital's drive makes. The gate page shows four tiles (jumps, low or null security stops, regions crossed, and what the other way would have cost), a strip with one cell for each stop in the colour of its security, and the itinerary with a rail, the region and the security of each stop. The chain page shows the hull and skills it was planned for, four tiles (jumps, light-years, isotopes, the fatigue at the end), and one row for each jump with its distance, fuel, fatigue and cooldown. `ROUTE jita amarr` plans at once. A route can be copied as a list of names. Nothing is sent anywhere and nothing is stored.
- **eve's planner, replayed.** `evo-route` ports `route-graph.ts` and `jump.ts`. `tools/gen-route.mjs` runs eve's TypeScript under Node 22 and dumps what it makes of **4,842 gate routes** between real systems (found or not, in both modes; in 1,151 the prefer-safe way differs from the shortest), **10,240 gate cases on 320 small made-up maps** built to make what the real map never does (two equal routes, a gate to a system the table lacks, a gate to itself, a pair listed both ways, every security at its edge), **587 jump chains** between real systems for every hull and skill level, **2,654 jump chains on 194 small spaces** (wormhole and abyssal names among normal ones, regions on each side of the edges that bar Pochven and wormhole space, two systems at one place, a system exactly at the end of the range with a twin of it listed first, skills that are not whole numbers, lines of systems a light-year apart that run a chain to its sixty-jump limit and past it, and lines thirty light-years apart that run a cooldown into its thirty-minute cap), **4,000 distances** between real pairs and **600 odd ones**, **26 security bands** at their edges, the **five hull classes** and **6,051 typed names**. The Rust test builds the same JSON out of its own answer and compares it: every number bit for bit. The first full run agreed on all of it.
- **The distance is V8's `Math.hypot`, to the last bit.** The hypotenuse of three coordinates is not `sqrt(x*x + y*y + z*z)`: V8 scales by the largest and sums with Kahan's compensation, and the result differs in the last digit on some pairs. A distance on the edge of a hull's range decides whether a system is in reach, so `js::hypot3` repeats V8's algorithm and the 4,600 distances prove it.
- **Which route wins a tie.** The search takes its next system from the end of a queue, so of two equal routes the one through the gate listed last wins. The generator's made-up maps tie on purpose and the unit tests of `gate.rs` say it in words.
- **The map is baked.** `tools/gen-sde.mjs` writes `crates/evo-sde/data/map.tsv` (8,490 systems with their places in eve's order, and 13,978 stargates in eve's order, 508 KB) next to the table of types; `Map` reads it once. The order is the order eve lists them, because the tie rule above depends on it.
- **A hull is a range and a fuel figure.** The five classes (supercarrier and titan, dreadnought, carrier and force auxiliary, command carrier, black ops, rorqual and jump freighter) set the base range in light-years, the isotopes a light-year and the hull's own fuel bonus; the page starts on black ops with both skills at five. The fuel box takes any figure and the hull button puts the hull's own back.
- **Where the page goes past eve, on purpose.** A name that starts more than one system offers each of them as a button; each box says what its name is (`Jita · 0.9 · The Forge`) before anything is planned; the gate page names what the other way would cost. These are the page's, not the engine's, and are tested by the page's own tests.

## Why not

- **Kill heat for each system on the way, a link to a map site, and saved pairs.** The first is a killboard's data (a host the app does not reach and a feed the web page reads), the second is a link out, the third is something to store. The page says what it leaves out, on the page.
- **`depthsWithin` and `gateJumpDistance` of eve's `route-graph.ts`.** No desk uses them. They are not ported and so not claimed.
- **A graph library.** The gate search is a ring queue of thirteen rings (the weights are 1, 6 and 12 by the system entered) and a hundred lines of code; a dependency would hide the one rule that has to be exact.

## Consequences

- **Not seen:** the desk in the real window on a real GPU, and a route someone flies. The pictures use the real baked map, with real system names and real gates, and nothing else: no pilot, no fleet and no kill is anywhere in them. **Not known:** speed on a Zen 4 or Zen 5 core. On this machine (not a Zen core) the whole oracle, with eve's answers compared, takes about nineteen seconds in a debug build.
- The module table already had `ROUTE`; the home page lists it as native, so the home pictures change.
- Sixteen pictures join the gate (124 in all: the page in three styles, the safe way round, a way with stops, a chain in three styles, the empty page in three styles, the three ways a plan fails, and a narrow window for each of the two pages), and the shared widgets gain the pill `cell` and the `caption` that industry had kept to itself (its pictures did not change).
- `unsafe` stays forbidden and `evo-route` adds no dependency outside the workspace; the scope check still passes.

## How it is checked

| what | how |
|---|---|
| gate routes, 4,842 on the real map + 10,240 on 320 made-up ones | `tools/gen-route.mjs` runs eve's `findGatePath` in both modes; `evo-route/tests/parity.rs` replays them: the same legs, the same jump counts, the same found or not |
| jump chains, 587 + 2,654 | the same generator runs eve's `planJump`; the replay compares every leg, every total, the warnings and the words of a refusal, floats bit for bit, and the 60-jump limit from both sides |
| distances, 4,600 | eve's `distLy` and `Math.hypot` on real pairs and on odd ones (huge, tiny, equal, negative zero) |
| names and bands | 6,051 typed names and 26 security bands at their edges |
| the engine's corners | operator mutants of `evo-route` (every source file, each judged by the unit tests and the whole replay), each miss read and either closed with a case or listed below |
| the page's logic | `route/model.rs` has the names, the query, the tiles, the rows and the examples as plain functions with unit tests; mutants of that file are listed below |
| the page | `tests/route.rs` draws a gate route in three styles, the safe way round, a way with stops, a chain in three styles, the empty page in three styles and the three ways a plan fails, and clicks the buttons, the chips and the commands |

## What the mutants showed

Operator mutants (a `+` for a `-`, a `<` for a `<=`, a `&&` for a `||`, a `floor` for a `ceil`, a `1.0` for a `0.0`, and so on) were put into the source one at a time and the whole test set was run against each. The replay of eve's answers is strong where the oracle reaches, so the survivors are the places the oracle does not reach. Each one was read.

**The engine (`evo-route`), 140 tried and 133 compile.** 128 fail a test; the first run left 18 standing and 14 of them were gaps, closed by cases in the oracle:

- the five hull classes were typed in from eve's table and nothing compared them: the fixture now carries eve's `HULL_RANGES` and a test compares every range, fuel figure and multiplier;
- a jump of exactly the range, with a twin of the destination listed before it: the straight jump to the system asked for, not a landing on its twin first (`direct > range`);
- the regions on each side of the edges that bar a chain (`10000069`, `10000071`, `11000000`, `11000001`), with ordinary system names, so that only the region decides;
- a jump long enough to run a cooldown into its thirty-minute cap (`1 + ly` over thirty), at 29, 30 and 35 light-years.

**Left, and equal** (five):

- the starting cursor of the ring queue (`0` for `1`): the cursor walks the rings in a circle, so where it starts changes nothing;
- the guard on a stale queue entry (`||` for `&&`): a system is entered at one distance only, because a weight depends on the system entered, so a stale entry cannot exist, and the second half of the guard says what the first already did;
- the first of two equal largest numbers in the hypotenuse's scaling (`>` for `>=`): both give the same largest;
- the floor of the fatigue after a wait (`max(0, …)` for `max(1, …)`): it cannot bind, since a jump's cooldown is at most a tenth of the fatigue that jump leaves (which is at least `10 × (1 + ly)`), and a fatigue that is not a number stays one either way;
- a system with no security in the baked table read as `0.0` or `1.0`: every baked system has one.

**The page's model (`route/model.rs`), 74 tried and 52 compile; all 52 fail a test.** The first run left 11: the fatigue colour boundaries and the security boundary were written twice (once in the model and once where the rows are drawn), so they are one function each now (`fatigue_tone`, `exposed`, the latter through eve's own security band); the first of two equally low stops; a start that matches exactly two names; the reason given for a place without gates (now a function of two systems, tested on both sides of each edge); and a guard that region lists did twice (removed rather than tested).

**The desk and the view,** about forty more, were judged by the pictures and the clicks; each picture that changed under a mutant failed its comparison. The survivors are column widths of a header cell, the clip of a label that never reaches it, the origin of a maximum over positive widths, and the width of a label's box. They change no pixel.
