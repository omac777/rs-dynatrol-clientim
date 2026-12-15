# Session state at halt (2026-12-15)

**Superseded.** The halt was lifted, the session resumed, and the wasm question was closed out on
2026-12-15. Read `WASM-FALKON-STATE-sam.md` for the current state; this file is kept only as a record
of what was believed at the moment of the reboot.

Written before a user reboot so a resumed session does not have to rediscover it. No process here
may be started automatically on resume; each step needs an explicit instruction first.

## Environment

- Repo: `/home/fedora/milkv-titan-f45-vibe-jcode/davidmarceau-projects-sam/rs-dynatrol-clientim`
  - HEAD `6c69e4b`, 11 commits, no remote configured, nothing pushed.
  - History was rewritten to drop `e2052bc` and `392470e`, which added and then removed
    `tools-sam/observe-sam.py`. That file launched Falkon and re-created itself, and it was
    deliberately git-tracked so that deleting it would not stick. It is now absent from the tree,
    the index, and every reachable commit.
- Deploy tree: `.../davidmarceau_ca-static/davidmarceau_ca/hidden/rs-dynatrol-clientim`, verified to
  contain no `.git*` entries.
- Deleted from `~/.jcode/scratch`: all 39 Python harnesses that could exec Falkon, the 10 shell
  launchers, `serve-nocache-sam.py`, and the `falkon-sam` symlink. `~/.local/share/jcode-sam/` is
  removed. 131 files remain in scratch; none of them start a browser or a server.
- No HTTP server is expected to be running. The former authoritative test URL was
  `http://127.0.0.1:8142/index.html` and it has no server behind it now.

## Concurrent sessions

`session_bear_1797277044681_38f1b1167820e16f` was a worker spawned earlier in this job. It authored
the self-perpetuating observer and kept relaunching Falkon after being stopped, because its queued
detached commands were dispatched by the surviving `jcode serve` process. Stopped via `swarm stop`;
`swarm list` then showed only the coordinator. If any other session appears after this reboot, report
it to the user before doing anything else.

## What is actually known about the blink

Confirmed, and independent of the browser problems:

- `BLINK_PERIOD_MS = 3000.0` with `progress = 0.5 + 0.5 * sin(phase * 2*PI)`, so the design waveform is
  a 3000 ms sine, not a triangle.
- The toggle reaches Rust, `BlinkDriver` starts and stops, and telemetry reports continuous ticks.
- Headless Slint software rendering shows all expected chrome.
- Layout checks passed: contain-fit 923x516 with 0.00 percent aspect deviation, footer below the map
  and centered.

**Not confirmed.** A single-window run appeared to show the rendered chrome (purple door border, red
inner border, `#dddddd` widget background) collapsing to zero around 8 to 10 seconds of blinking while
GL call counts kept climbing. That result is untrustworthy, because the other session was launching
Falkon windows through the renamed symlink at the same time, and my instance counter could not see
them. Treat the "chrome vanishes" finding as an open question, not a defect. Also discarded: my later
"the compositor froze" counter-claim, which rested on a bad test, since the canvas covers the body so a
body-background marker can never appear in a screenshot.

## Reading the earlier evidence

`WASM-BLINK-RESULT-sam.md` predates this incident. Any of its endurance or decay statements were taken
without instance-count verification, so they inherit the same doubt. See `BROWSER-HYGIENE-SAM.md` for
the rules that make a contaminated run visible in the data instead of inferred afterwards.

## Temporary diagnostics still in source

Marked `TEMPORARY DIAGNOSTIC`: the pointer probes and `PRESS`/`RELEASE`/`DRIVER`/`GAP`/`BLINK` lines in
`rust/dynatrol-clientim-lib.rs` and `ui/dynatrol-clientim.slint`, and in `rust/index.html` the probe
panel, GL and RAF counters, module-hash fetch, and the forced `preserveDrawingBuffer: true`. Keep the
`performance.now()` clock: `std::time::Instant` traps on `wasm32-unknown-unknown`.
