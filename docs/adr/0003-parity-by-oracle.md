# 0003: parity by oracle

Where evevoid must compute what another program computes, it is checked against that program's own answers, replayed from a committed fixture, not against a second reading of its code.

- **Theme maths**: `tools/oracle` includes xcywm-px's `theme.rs` and `style.rs` unchanged (`tools/oracle/orig`) behind a stub of the one type they need, runs them over 174 cases, and writes `theme-oracle.json`. `cargo xtask oracle` reproduces the committed file byte for byte.
- **Command grammar**: `tools/gen-modules.mjs` imports eve's `modules.ts`, runs `resolveCommand`, `searchModules` and `moduleAt` over 1,688 queries and 135 paths, and writes both the Rust table and the fixture.

**Rule for every later port** (the market core first): generate a fixture by running the TypeScript, commit it, replay it in a Rust test, and plant a bug once to see the test fail.
