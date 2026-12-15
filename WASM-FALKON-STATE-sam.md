# WebAssembly on Milk-V Titan / Fedora 45: closed state

Status: **effort stopped by the author on 2026-12-15.** The native build is good. The WebAssembly
build in Falkon is not, and the cause is not settled. This file records where it stands so the work
can be resumed on other hardware without re-deriving any of it.

## Hardware and software under test

| Item | Value |
|---|---|
| Machine | Milk-V Titan |
| OS | Fedora Linux 45 (Server Edition), `riscv64` |
| Kernel | `7.3.8-300.0.riscv64.omni.fc45.riscv64` |
| CPU / RAM | 8 cores, 62 GiB |
| GPU | AMD Radeon R9 380 Series (`radeonsi`, `tonga`, ACO, DRM 3.64) |
| Mesa | 26.2.0, GLES 3.2 / GL 4.6 |
| Browser | Falkon 26.08.0 |
| Engine | `qt6-qtwebengine-6.11.2-4.4.riscv64.fc45.riscv64` |
| Build tag under test | `[b3e2361b]`, both targets, built 2026-12-14 19:15/19:17 |

The GPU matters to how this is read. This is not a weak integrated RISC-V graphics stack; it is a
desktop AMD card on Mesa. A WebGL2 page failing here is not obviously a capability problem.

## What works

**The native app works on both machines the author owns, on Fedora 45:**

| Machine | Arch | Native app |
|---|---|---|
| Milk-V Titan | `riscv64` | works, blinks correctly and indefinitely |
| ThinkCentre | `x86_64` | works |

The Titan result was confirmed in this session on 2026-12-15 by the author running
`rust/target/release/rs-dynatrol-clientim` directly and reporting no graying. The ThinkCentre result
is the author's own prior experience on that machine, not something measured here, since this checkout
is on the Titan.

That contrast is the whole point of the record: the same Rust and the same `.slint` are fine natively
on both architectures, and only the WebAssembly page in Falkon on the Titan degrades. So the fault is
not architecture-specific and not in the application code.

The native result on the Titan clears a lot:

- `BlinkDriver`, the 3000 ms sine, and the `performance.now()` clock are correct.
- The `BlinkingButton::background` binding, `red.mix(green, DmaGlobals.blink-progress)`, is correct.
- The toggle plumbing from the button through `rs_request_blink_toggle` into Rust and back is correct.
- Nothing in `.slint` or in the Rust library is at fault, on either architecture.

Layout and hit-testing were also confirmed good on the web build in the same session: a press at
`local=(245.7,20.0)` inside `box=(680.5,550.0)` hit the intended button, and `RELEASE` followed with
matching coordinates.

## What fails, and the measurement that shows it

In Falkon the door buttons animate correctly for a few seconds, then go uniformly gray everywhere
and stay gray. The author reproduced this on a fresh page load with a clean environment: one browser
process tree, `/usr/bin/falkon` executed directly with no rename and no symlink, no
`--remote-debugging-port`, clicks performed by hand, screenshot taken by the author. Provenance on
this run is the first one in this investigation that can be trusted.

The probe panel on that page, at the moment the UI was already gray:

```text
t28.92  RUST [b3e2361b] BLINK n=721 progress=0.9999 renders=721 anims=false
t30.20  PULSE  gl=webgl2 lost=false draws=39811 clears=702 raf=701/699/c2/p2
t32.20  PULSE  gl=webgl2 lost=false draws=42067 clears=750 raf=749/747/c2/p2
t32.20  RUST [b3e2361b] BLINK n=750 renders=750 anims=false
```

Read carefully, because each field rules something out:

- `lost=false` on every poll, and no `webglcontextlost` event ever fired. The WebGL context is alive.
- `draws` climbs by 2256 across two seconds, roughly 47 draw calls per frame. Slint is submitting.
- `raf=749/747` fired against requested. The browser is delivering animation frames to winit.
- `BLINK n=750` with `renders=750`. Every driver tick produced a `BeforeRendering` pass. The paint
  is happening, not merely being asked for.

So the failure is downstream of all of that: between a render pass completing inside Slint and pixels
appearing on the composited screen. It is not a stalled event loop, not a lost context, not a dead
timer, and not a broken binding.

## Two claims I am retracting, and one confound that is still open

**Retracted: the nudge test.** The previous session concluded that chrome disappeared based on pixel
counts from the page's own sampler. That conclusion does not hold. `SAMPLE green=0` followed by
`SAMPLE-after-nudge green=51` is not evidence of a repaint defect: the sampler buckets pixels as green
when `G>110 && R<110`, but `red.mix(green, 0.5)` is olive and matches neither the green nor the red
bucket. Two single-frame grabs of a 3 s animation, taken at unknown phases, cannot be compared. The
test would need a phase-matched pair, which was never captured.

**Still open, and it is my own instrumentation:** `rust/index.html:186` forces
`preserveDrawingBuffer: true` onto every WebGL context Slint creates. That flag exists only so the
sampler and DevTools can read back canvas pixels; with it off the buffer is cleared after compositing.
It changes the compositing path, and it is absent from the native build that works. Only the rAF
wrapper has an opt-out (`?nowrap`); the context override does not.

That means one alternative explanation has never been excluded: **the probe itself may be what turns
the page gray.** If so there is no web defect at all, and every "chrome decay" observation in this
project, including the one recorded in `WASM-BLINK-RESULT-sam.md` and the voided run before the
reboot, was an artefact of the measurement. The experiment that would settle it is one page load with
the override gated off, which was proposed and not run before the effort was stopped.

## State being handed to the x86_64 rebuild

The plan is to take this tree to a ThinkCentre and load it as a WebAssembly page there. Useful order:

1. Load `http://127.0.0.1:8142/index.html` from `rust/` and blink for a minute. If it never grays on
   x86_64, the fault is specific to this platform's QtWebEngine stack.
2. If it does gray, disable the `preserveDrawingBuffer` override first, before believing any pixel
   sampler output. That is the open confound above, and it is cheap.
3. Try a second browser only once one behaves; on the Titan none did, so there was never a
   cross-browser control.
4. Keep the same build tag discipline. Rust lines carry `[b<commit>]`; page lines carry the module
   hash `[m<hash>]`, which is what distinguishes a stale instance from stale bytes.

`preserveDrawingBuffer` and the `#dbg` panel are marked `TEMPORARY DIAGNOSTIC` in the source and
should be removed once this is closed for good. The `performance.now()` clock stays: `std::time::Instant`
traps with an `unreachable` instruction on bare `wasm32-unknown-unknown`, so removing it breaks the
build rather than cleaning it.

## Rules that came out of this

See `BROWSER-HYGIENE-SAM.md`. The short form: never rename or symlink the browser under test, one
window only, count instances as process-tree roots, and treat any conclusion taken while more than one
window could be alive as void rather than merely weak.
