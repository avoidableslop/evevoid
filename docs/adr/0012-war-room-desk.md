# 0012: the war room desk

**Status:** accepted, 2026-12-26.

## Context

The next desk in the design's order is the war room: eve.xcy.cx's faction warfare, incursions, insurgency, sovereignty and leaderboard pages. The live half of the first two needs no EVE sign-in and only ESI's public routes (`/fw/systems/`, `/fw/stats/`, `/incursions/`); the other half is a year of history that eve bakes at build time from EVE Ref's archive of the same feeds. The archive host is not reachable from here, and neither is the insurgency feed (`www.eveonline.com`), so the history cannot be read, and a page claiming it would be claiming what nothing here could check. The window reads the live routes only.

## Decision

- **First slice: two pages, `FW` and `INC`.** `FW` is the live board of eve's `/api/fw`: a tile for each militia (how many of the war zone's systems it occupies, and its pilots), the front line (the twenty systems furthest along toward flipping: how far, who owns and who holds each, and its state) and the militias' week (systems, pilots, kills and victory points). `INC` is eve's "on the board now": three tiles (incursions, systems infested, how many have their boss) and each incursion's constellation and region, staging system, phase, boss and influence. Every table sorts by every column.
- **eve's board, replayed.** `evo-war` ports `src/server/services/fw.ts` (which systems are on the front line, the percent of a capture, the order and the cut at twenty, the scoreboard's order) and the display of a security (`src/lib/format.ts`: `secDisp`, `secStr`, `secBand`, `secColor`). `tools/gen-war.mjs` runs eve's own TypeScript under Node with its two imports (the ESI client and `server-only`) stubbed by loader hooks, on 134 boards built to lie on the edges of that code: a threshold of zero or none, points that are missing or negative, a percent that lands on exactly a half (JavaScript rounds those up) or that a float lands just under when the points are divided before they are scaled (`23/40`, `29/200`), a count that overshoots its threshold, a system in w-space or one the game's data does not know, an owner or occupier that is absent or null, and sorts full of ties (which must keep the order ESI gave). It also dumps 2,000 securities (every thousandth from -1 to 1, the rounding edges and the true security of every system there is) and eve's seven factions. The Rust tests replay all of it, through the same ESI parsers the window uses.
- **Game data grew by one table.** The baked SDE now knows the 1,184 constellations (a system's constellation, a constellation's region), because an incursion is named by its constellation. `tools/gen-sde.mjs` writes them and the oracle checks them.
- **ESI.** `Esi::incursions`, `fw_systems` and `fw_stats` with strict parsers (a row of the wrong shape refuses the whole answer, and is not kept) and the same cache, back-off and error-limit floor as the rest. The stats are read nested (`kills.last_week`, what ESI sends) or flat (what eve's types declare), the nested ones first.
- **One table for every desk.** The sortable table of the intel desk moved to `grid` (ordering in `grid/mod.rs`, the drawing in `grid/view.rs`); the intel pictures were redrawn from it and came out pixel for pixel the same. A cell can carry a gauge (the contest of a system, the influence of an incursion), drawn on whole pixels.
- **Where it differs from eve, on purpose.** Each front-line system shows its region. A system the faction that owns it also holds says one name, where eve prints it twice (`Caldari`, not `Caldari -> Caldari`). The tiles count who occupies each system of `/fw/systems/`, and the militias' table is ESI's own tally from `/fw/stats/`; the two can differ by a system (they did, by one, in the live run), and the page says so under the table.

## Why not

- **A year of history** (flips, kills, corporations, how long each incursion ran). eve bakes it from a public archive this machine cannot reach, and the copy in eve's repository is months old. The pages say it stays on the web for now.
- **The insurgency, sovereignty, the campaigns and the leaderboards.** The first needs a host that is not reachable; the others are separate pages with their own data, and each is a desk of its own.
- **Charts.** The pictures read the front line well as a table with gauges; a map of the war zone needs system coordinates and gate links, which the baked data does not carry yet and which the routes desk will need anyway.

## Consequences

- **Run live** (2026-12-26): the three real routes answered, the 160-system war zone read into boards that hold together (`tests/war_live.rs`, ignored by default), and the tiles, the twenty front-line rows, the militias' week and the four incursions equalled an independent read of the same routes in Python, number for number. **Not seen:** the desk in the real window over time, or on a real GPU.
- The gate stays offline: the pictures are drawn from a war made up on the game's own map (real system names, invented victory points and tallies), and are drawn that way in all three styles; nothing in them is a reading of ESI.
- Fourteen pictures join the gate (96 in all), and the home pictures change: five desks are native.

## How it is checked

| what | how |
|---|---|
| the board, 134 boards + 2,958 input rows + 935 front-line rows | `tools/gen-war.mjs` runs eve's `fwBoard`; `evo-war/tests/parity.rs` replays it. Planted bugs were each seen to fail it; the ones that first survived (the order of operations in the percent) were the reason the awkward pairs went into the generator |
| a security shown, banded and coloured, 2,000+ values | the same generator runs eve's `format.ts`; the same test replays it |
| the factions, their names and colours | the generator dumps eve's table; the test replays it against the colours of eve's stylesheet |
| the ESI parsers and routes | `evo-esi` unit tests and `tests/client.rs` (paths, cache, wrong shapes refused and not kept); nineteen planted bugs on the parsers, each seen to fail |
| the page's logic | `war/model.rs`: names, every column's order, tiles, the status line, as plain functions with unit tests; about forty planted bugs, each seen to fail them (one is equivalent: the fallback for a region the game's data lacks, which no system has) |
| the page | `tests/war.rs` draws both pages in three styles, with ESI down, with one route missing, with nothing under attack, with a bare board and with one incursion, and clicks the columns; planted bugs in the view code were seen to fail it |
