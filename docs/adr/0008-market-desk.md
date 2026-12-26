# 0008: the market desk, the baked game data and the ESI client

**Status:** accepted, 2026-12-26.

## Context

Stage 1 had to turn the market module from a placeholder into a page, and the page needs three things the app did not have: the game's static data (to search an item by name and to know a station from a region), the ESI market endpoints, and eve's number formats, because a price that prints `5.01` on eve.xcy.cx must not print `5.0` here. The sandbox the work was done in cannot reach `esi.evetech.net`, so whatever is built has to be checkable without it, and honest about not having been run live.

## Decision

- **The game data is baked in.** `evo-sde` carries one table (`data/sde.tsv`, 2.2 MB) built from the same export eve.xcy.cx uses (build 3646012): 29,085 types, 2,114 market groups, 114 regions, 8,490 systems, 5,210 stations. It is parsed once at start. The search is a port of eve's `type-search.ts` and is checked on 403 queries from the oracle. Not mapped from disk: at this size it is cheaper to carry than to find, and one fewer file to get out of step.
- **The ESI client is small and blocking.** `evo-esi` uses `ureq` 3 on `rustls`, called from plain `std` threads (no async runtime, as in ADR 0002). It follows ESI's paging rules (a short page is the last, a 404 past page one is the end, at most ten pages, duplicates dropped by order id), keeps a cache by `Expires` and `ETag`, backs off on `420` and `429` and for as long as `Retry-After` says, and sends a generic `User-Agent` that names the project and nothing about its user. A history that answers 404 means nobody traded the item and is an empty history, not a failure.
- **The drawing thread never waits.** `desk::Feed` starts a worker per request and asks the window to repaint when it lands; the page shows what it has (the last good data stays while a refresh fails, with an error line) and says how old it is and when it will ask again.
- **The numbers are plain functions.** `desk/model.rs` computes the spread, the best flip with fees, the depth chart's window, the lanes between hubs and the history's averages without touching egui, so they have unit tests with hand-checked numbers. The lanes use the depth walk of `evo-market` on both books and leave out orders with a minimum volume. Fees are those of a maxed trader (Accounting V, Broker Relations V, neutral standings) until sign-in can say what the character really has.
- **eve's formats are ported with JavaScript's rounding.** `toFixed` rounds the exact binary value, `toLocaleString("en-US")` the shortest decimal; `evo-core::format` does both, and 11,713 oracle cases from `format.ts` replay them. `serde_json` is built with `float_roundtrip`, because its default parser can be one bit off on a 17-digit literal and that bit changed a printed cent.
- **A test hook, not a second backend.** `EVEVOID_ESI_BASE` replaces the ESI base URL, so the real binary can be run against a loopback stand-in. It exists for checking; there is no other service it is meant for.
- **The rail steps aside.** The bar's module rail used to be drawn whether or not it fitted, and with ten navigation modules it ran into the command line below about 1200 px. It is now drawn only when its measured width fits.

## Why not

- A background fetcher with a shared cache for all desks: wait until a second desk needs it; one `Feed` per desk is enough and keeps each page's failure its own.
- `reqwest` or any async client: it would bring a runtime into an app that has none, for four endpoints.
- Mapping the data from a file in `/usr/share`: a second thing to package and to keep in step with the binary.
- Fees read from a character: needs sign-in, which is stage 2. The default is labelled as such on the page.

## Consequences

- **Run live once, by hand.** The gate uses a loopback server written for the tests and fixtures taken from eve's own mock ESI (25 books, 5 histories): deterministic stand-in data, not market data, and no price in a picture is a real price. After the first version was pushed the sandbox was allowed to reach `esi.evetech.net`, and on 2026-12-26 the real client and the real desk were run against the public routes (no sign-in): Jita's Tritanium book (90 asks, 30 bids, best ask and bid and both unit totals) matched an independent read of the same routes exactly; PLEX's global book (1,022 orders) was walked over two pages; an answer past `Expires` was asked again with its `ETag` and ESI said `304`; an item nobody trades in a region came back as `200 []` (the 404 path stays, for the other reading); all five hub stations hold orders. `evo-esi/tests/live.rs` repeats those checks without naming a price (`cargo test -p evo-esi --test live -- --ignored`); it is not in the gate, which must pass offline. What is still not known: how it behaves over hours, and `420` and `429` live (they were never provoked). ESI now also sends `X-Ratelimit-*` headers (group `market-order`, about 12,000 tokens); the client does not read them and relies on `429` with `Retry-After`.
- The baked table ages: it is rebuilt with `cargo xtask sde ../eve` when eve's data moves. The page does not claim more than the build it carries.
- `ureq` and `rustls` are in the tree; `cargo xtask scope` still holds (no other display, GL or OS crate came with them).
- Nine desk pictures join the gate (56 in all) and are drawn on the software Vulkan device.
