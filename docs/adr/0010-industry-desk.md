# 0010: the industry desk

**Status:** accepted, 2026-12-26.

## Context

After the market desk, the next desk in the design's order is industry, and xCy's go-ahead was for the desks that work without an EVE sign-in. eve.xcy.cx's industry page prices one job: a product, a number of runs, the blueprint's ME and TE, a structure with a rig, a system, and what it costs to build and what it sells for. Everything it needs is public (the market books, ESI's adjusted prices, the systems' cost indices) except what is personal (the player's own blueprints and skills), which the page does not use either: it takes the ME and TE as set by hand and a maxed trader's fees.

## Decision

- **One flat job, as eve prices it.** Every material is bought at Jita 4-4 and nothing is built from a sub-job or netted against a hangar; the make-or-buy tree, invention, research and copying stay on the web for now. The page says so, in its "what this is" panel, rather than pretending to be more.
- **eve's maths, replayed.** `evo-industry` ports `features/industry` (the material and time rounding, the job cost with the SCC surcharge and the facility tax, structure and rig bonuses and whether a rig reaches a product, and the quote of each line off the book). `tools/gen-industry.mjs` runs eve's own TypeScript under Node and dumps 3,623 cases, 240 of them whole jobs priced end to end; the Rust tests replay them with every float compared bit for bit. The first mutation run found gaps in what the generator covered (a clamp, a role guard, research, invention and copying, a job of zero runs); the generator was extended and each mutant is now caught. One mutant, a `min` that changes nothing, is equivalent and is documented as such.
- **Blueprints and rigs are baked in.** `evo-sde::industry` carries 4,957 blueprints (with what each makes, in manufacturing or in reactions), 99 rigs and the 47 rig groups, in one table from eve's data, in the same way as the types (ADR 0008).
- **Two more public ESI routes.** `/markets/prices/` gives the adjusted price of each type (the base of the estimated item value, hence of the install cost) and `/industry/systems/` the cost indices. Both are read whole, cached by `Expires` like the rest.
- **One feed for every desk.** `Feed` is now shared by the app, so the market and industry desks use one cache and one back-off, and at most six requests are out at once: a job that needs ten books does not open ten connections (ADR 0008 said to wait until a second desk needed this; this is that).
- **Prices at Jita 4-4 only**, the station's own orders of the region's book, as the web page does. A book longer than the pages read (ten, as in ADR 0008) is not walked: its touch is the price, with no depth, and the page does not yet say on the row that the book was clipped. The default side is the bids (materials as placed bids, the product dumped into the bids), as the web page defaults.
- **No profit without the install cost.** Without ESI's adjusted prices the job has no estimated item value and the profit would forget the install cost; the page then shows the materials and says what is missing, but no profit and no ISK an hour.
- **The controls keep themselves valid.** A structure that cannot do the job moves to the one that can (a reaction goes to a refinery), a rig that does not reach the product comes off, ME is at most 10, TE is even and at most 20 (and not shown for a reaction), runs are at least one (over the blueprint's own limit the page warns and prices it as one job anyway, as the web page does). A new system moves "where it stands" to its own security, once; the buttons can then override it.
- **Facts the page draws on are plain functions.** `industry/model.rs` has what is decided (the Jita book, the cheapest systems, the depth note, the oldest book) apart from egui, with unit tests; `view.rs` draws and `status_line` is pure.

## Why not

- A recursive make-or-buy tree now: it needs the player's blueprint library and hangar to be worth anything, and those need sign-in. A tree priced at default levels would be a second, less honest page.
- Prices at every hub: eve's page prices at Jita only, and parity with it is the point of the oracle.
- Reading ESI's `X-Ratelimit-*` headers to pace the new requests: the six-at-once cap and `429` with `Retry-After` are enough so far (ADR 0008); revisit when sign-in adds authenticated routes with their own groups.

## Consequences

- **Run live once, by hand** (2026-12-26): the real binary on `IND Rifter` read the Jita books of its four materials and both lists. The unit price of each material and the cost of each line matched the best bids read separately from ESI to the cent; the manufacturing index of Jita was 17.46 %. The gate stays offline: the pictures are drawn from eve's own mock data, and no price in them is real.
- The baked blueprint table ages like the types: `cargo xtask industry ../eve` rebuilds it with its fixtures.
- Not known: how the page behaves over hours of refreshing, and how it feels on real hardware (it was drawn on a software Vulkan device).
- Ten desk pictures join the gate (66 in all).
