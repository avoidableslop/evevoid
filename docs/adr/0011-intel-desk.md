# 0011: the intel desk

**Status:** accepted, 2026-12-26.

## Context

The next desk in the design's order is intel, again one that needs no EVE sign-in. eve.xcy.cx's intel page takes pasted text and reads it three ways: a **local** list (one pilot name a line, as the chat window copies it), a **d-scan** (what the directional scanner lists: name, type, distance), and a **probe scan** (signature codes with a group, a name, a strength). A local is then looked up on ESI: names to ids, ids to corporation and alliance, the corporation and alliance names, and each pilot's security status. Everything it needs is public. What the page also does with a local (a danger check against zKillboard, the war boards, a dotlan feed) goes to hosts the sandbox cannot reach, and none of it is part of "paste, read, sort".

## Decision

- **First slice: the `INTEL` page.** Paste, check, read. Three tiles (pilots, top alliance, top corporation), a table of pilots sortable by every column, or the d-scan with its kinds counted, or the signatures. Nothing is stored: a paste of a d-scan or a probe scan is read on this machine and sent nowhere, a local goes to ESI by name only, and the page says which of the two it is doing next to the box.
- **eve's parsers, replayed.** `evo-intel` ports `src/lib/eve/intel.ts` (the sniffer that tells a local from a d-scan from a probe scan, the three parsers, the counts). The parsers are small and made of regular expressions, which is where a port goes wrong: JavaScript's `trim` and `\s` (which count the byte-order mark and not U+0085), `.` (which stops at U+2028 and U+2029), lengths counted in UTF-16 units, a lazy group that gives way to a later one. `tools/gen-intel.mjs` runs eve's own TypeScript under Node on 6,754 pastes made of that awkward text on purpose (chat lines with timestamps and speech, brackets that never close, names of exactly 2, 3, 64 and 65 units with an astral character inside, rows split by tabs or by runs of spaces, codes of every wrong length, and random strings from an alphabet of all of those) and dumps what it makes of each: 19,060 pilots, scan rows and signatures in all. The Rust tests replay every one. There is no `regex` crate in the tree: the matchers are written by hand (`js.rs` has the JavaScript character classes they need).
- **The local goes through ESI as eve's does.** Names (cut at 500) to `/universe/ids/`, one `/characters/affiliation/` call for everyone found, the security status from each pilot's own sheet for the first 60 (six at a time, the calling thread among them), and `/universe/names/` for the corporations and alliances. The two POST routes are new in `evo-esi` (`Transport::post`); they share the cache, the back-off and the error-limit floor of the GETs. A failed id or affiliation call fails the whole check, as eve's does, and the page says so; a failed sheet or name does not, and is counted instead.
- **What the page says that eve's page does not.** A name ESI does not know ("1 of 3 names is not a pilot ESI knows"), a name past the cap, a sheet that failed, the cap of 60 sheets, and organisation names that could not be read (shown as `#id`) are all written under the table.
- **Two places where it sorts better than eve, on purpose.** A d-scan distance sorts by the real distance (`12 km`, `1.2 AU`, `850 m` become metres) where eve's sort reads only a leading number, so `0.5 AU` sat before `12 km`. A text column sorts case-insensitively with the lower case first on a tie. Missing values sink to the bottom in both directions, as eve's do. The row matcher also has a cap on the length of a row (`MAX_ROW = 2000`); eve's regular expression has none and can take very long on a long line of the wrong shape.
- **A paste runs on the shared feed.** `Feed::run` hands a job to a thread with the one shared ESI client and a wake-up for the window, so the local's several calls share the cache and the six-at-once limit of every other desk, and the drawing thread never waits. In tests the job runs inline.
- **The table is virtual.** Rows are drawn through `show_rows`, so a local of 500 draws about twenty rows a frame. Clicking a header sorts; the arrow is a pixel arrow; the first click starts ascending for text and descending for numbers, as eve's does.

## Why not

- **The zKillboard danger check, the war boards, the dotlan feed, a character lookup, portraits.** The hosts are not reachable from the sandbox (and portraits are `images.evetech.net`), so none of it could be checked, and the page would have claimed more than it knows. They stay on the web page.
- **Dropping a file on the window.** The text box already takes a paste; a drop would add a second way in for nothing the paste cannot do.

## Consequences

- **Run live, as far as the sandbox allows** (2026-12-26): the real routes `/universe/ids/`, `/characters/affiliation/`, `/universe/names/` and a character sheet answered as the client expects (a roster built from an NPC character, whom ESI still resolves by name), and a local of invented names against the live ESI ended in an empty roster with no error and only the first step reported (`tests/intel_live.rs`, ignored by default). **Not seen:** a roster of real pilots drawn in the real window. Pilot names are not put in tests or in checks here, the pictures use invented names, corporations and alliances, and the headless compositor has no pointer, so the box could not be typed into in the real binary; the page was drawn and the paste tested through the kittest harness instead.
- The gate stays offline: the pictures are drawn from a stand-in that invents pilots from the hash of their names. Nothing in them is a real person or a real corporation.
- Sixteen pictures join the gate (82 in all).
- **An observation for eve, not changed here:** eve's probe-scan parser reads the strength from the fourth column. The game's own copy of a scan result may have six columns, with the strength in the fifth. This was not checked against a real paste, so the port keeps eve's reading and the oracle replays it; if the web page is wrong the port is wrong in the same way, and a fixture will say where when eve changes.
- Not known: how the page behaves on a very long local from a real fleet, and how it feels on real hardware.

## How it is checked

| what | how |
|---|---|
| the parsers, 6,754 pastes, 19,060 rows | `tools/gen-intel.mjs` runs eve's `intel.ts` and dumps every answer; `evo-intel/tests/parity.rs` replays them. Eleven planted bugs were each seen to fail it (a trim that missed the byte-order mark, a line terminator left out, a length counted in bytes, the name bounds 3 and 64 moved by one, the clock test, the dedupe, the longest run of spaces, and the two thresholds of the sniffer) |
| the ESI routes | `evo-esi/tests/client.rs` against the loopback stand-in: the POST body and its cap, a call that 404s as a whole, the cache of names for a day, the error-limit floor for either kind of call, and a name that is not found; planted bugs on the caps and the lifetimes were each seen to fail it |
| the roster | `intel/model.rs`: the pipeline, the steps never going backwards, the caps and the notes, and the ordering of every column, as plain functions with unit tests; about fifty planted bugs each seen to fail them (two that change nothing are equivalent and are documented) |
| the desk | `tests/intel.rs` clicks and types in three styles and the states that matter (resolving, ESI down, a failed sheet, a failed names call, an over-cap local, all unknown, a d-scan, a probe scan, nothing recognisable); a planted bug in the page logic was seen to fail it, after a test was added for each that first survived |
