# Wasm blink: result

Status: **resolved and measured** on Falkon / QtWebEngine 6.11.2 (riscv64), 2026-12-14.
Build under test: commit `3e2361b`, module `45f1b3a2`, 7208318 B. Served from
`http://127.0.0.1:8142/index.html`.

## The fix

The blink no longer uses `animation-tick()`. Rust owns the phase in `BlinkDriver`
(`rust/dynatrol-clientim-lib.rs`): a repeated 16 ms `slint::Timer` advances a cycle position, writes
`DmaGlobals.blink-progress`, and calls `ui.window().request_redraw()` directly. The binding in
`ui/dynatrol-clientim.slint` is a plain function of a stored value:

```slint
background: DmaGlobals.blinking_toggled
    ? red.mix(green, DmaGlobals.blink-progress)
    : blue;
```

Why this works where the old form did not: the previous version handed repainting to Slint's
animation subsystem, and on the web backend winit only keeps requesting redraws while
`has_active_animations()` holds, a flag refreshed from the animation cache during a paint. The new
form needs no animation to be registered. The measurement below confirms the separation: every
`BLINK` line reports `anims=false` while draws keep climbing, so redraws are now driven by explicit
requests rather than by the animation subsystem.

## Measurement

`~/.jcode/scratch/verify-sam.sh` is the current entry point. It checks the build identity, then runs
each phase against **its own** Falkon instance, launched with
`QTWEBENGINE_CHROMIUM_FLAGS="--remote-debugging-port=9333"`: `onepixel-sam.py` for the pixel sweep,
`final-sam.py` for the on/off behaviour. A run is only valid when three identities agree: local wasm
hash, deployed hash, and served hash, with the Rust `[b...]` tag matching `HEAD`.

Values from the final two-instance run; later builds at `3e2361b` / `45f1b3a2` reproduce them.

| Phase | Observation |
| --- | --- |
| Toggle on | `PRESS blink local=(149.2,22.0) box=(232.5,550.0 440.0x44.0) hover=true`, then `DRIVER start from ticks=0`, `app.on_rs_request_blink_toggle: blinking:<<true>>`, `RELEASE blink` at the same local point |
| Fullscreen button | `PRESS fullscreen local=(156.7,22.0) box=(680.5,550.0 440.0x44.0) hover=true`, `app.on_rs_fullscreenbutton_clicked`, `fullscreen:<<true>>`, `RELEASE fullscreen`, and `document.fullscreenElement` set. The box grows to 447.5 wide between press and release because entering fullscreen reflows the footer mid-click |
| 12 s, no input | draws 6958 → 21516, increasing every second, longest stall 0 s |
| Toggle off | `DRIVER stop ticks=327`, `blinking:<<false>>` |
| 6 s idle | draws frozen at 22268 for 5 consecutive seconds, so the page returns to Slint's quiet-redraw behaviour |
| Gaps | 0 `GAP` lines, so no tick interval exceeded 250 ms |
| Pixels, direct readback | 60 `canvas.toDataURL()` samples ~50 ms apart, panel hidden: **57 distinct frames, 53 distinct door-centre colours**, `(80,79,·)` to `(249,165,·)`, R spread 169, G spread 86 |

The earlier run at commit `792847b` agreed: draws 3613 → 27474 over 12 s, 11 distinct `progress`
values across a cycle, `DRIVER stop ticks=466`, idle frozen at 28931, and a 40-sample readback giving
34 distinct colours from red `(249,64,64)` to green `(64,157,64)` with blue pinned at 64.

The idle result matters as much as the animated one: the driver stops rather than spinning in the
background, and the page returns to Slint's normal quiet-redraw behaviour.

## Pixel evidence, and why an earlier attempt looked frozen

Draw counts and `progress` values are internal state, so the colour was verified from rendered pixels.
The first attempt was wrong in a way worth recording: `Page.captureScreenshot` returned
**byte-identical PNGs across 24 captures over 10 s** while Rust reported the phase cycling from 0.328
to 0.960. That read as "no colour change" and would have been a false negative.

The cause is Slint's web backend requesting `preserveDrawingBuffer: false`. The buffer is cleared
after compositing, so reads from outside a paint see a stale composited frame rather than what was
drawn. Forcing the attribute on in the page's probe patch made the canvas readable, and the sweep is
then unambiguous: consecutive samples step through the red/green mix as the sine advances, e.g.
`(218,80,64) -> (240,69,64) -> (249,64,64) -> (247,65,64) -> (232,72,64) -> ... -> (64,157,64)`, with
blue pinned at 64 throughout, which is what `red.mix(green, progress)` over the dark background
should produce.

Two further traps showed up while getting this. Page-level screenshot diffs also counted the probe
panel, a fixed overlay whose telemetry text rewrites several times a second, so the largest "animated
region" was the log itself; hiding it during capture is what made the region correspond to the map.
And because the blink period is 3000 ms, sampling slower than that aliases onto a single phase and the
colour looks static even when the readback works.

`readPixels` is not a way around this. Hooked inside Slint's own `drawArrays`/`drawElements` it
returned the flat `#101010` window background for every cell, because the read forces
`bindFramebuffer(null)` while Slint renders into its own target. Hooking `clear` is also useless:
it fired about 4 times in 5 seconds, so Slint clears through `clearBufferfv` rather than `glClear`.

The canvas readback is racy in a way that constrains how it can be used. On an instance that has been
running a while it eventually returns the same stale frame every time (hash `602b61c8` appeared at the
tail of an otherwise good sweep, and reproduced exactly in the blind screenshot run), so the result
only counts when the frame hashes actually vary. Worse, the sweep itself degrades the instance: 60
`toDataURL` encodes against a buffer held open by `preserveDrawingBuffer: true` is heavy enough that a
behaviour test run *afterwards on the same instance* reported an 11 s stall and 3 `GAP` lines, reading
as `FAIL: still stalling`. The identical behaviour test on a fresh instance passed with 0 gaps. Each
phase therefore needs its own browser, which is what `verify-sam.sh` now enforces.

## Testing method notes

Four things invalidate runs or break the deployment rules, recorded so they are not repeated.

* `--remote-debugging-port` on Falkon's own command line is ignored. It is a Chromium flag and has
  to reach QtWebEngine through `QTWEBENGINE_CHROMIUM_FLAGS`, which is also what enables
  `--remote-allow-origins`.
* Console forwarding over CDP is lossy here. The page's own ring buffer held every Rust line while
  the CDP stream delivered only some. Read the panel for discrete events; treat CDP as secondary.
* `pkill -f falkon` matches the harness's own command line and kills the run, including the wrapper
  shell that issued it. Kill by exact name (`pkill -x`) or by the pid captured at launch.
* The pixel sweep and the behaviour test cannot share one browser instance, because the sweep
  degrades the instance it runs on. See the note above; `verify-sam.sh` gives each phase its own.
* The footer widths the harness predicts from the stretch ratios are wrong, because `Button` also
  carries `min-width` from its label and Slint honours it over the ratio. At 1368x604 the blink
  button is 440 wide, not the predicted 303. Both predicted centres still land inside their real
  widgets, but the derivation is approximate and the `PRESS`/`RELEASE` box from Rust is the
  authoritative geometry.

## Diagnostics to remove once the browser check passes

The automated checks pass, so this list is now actionable. All items are marked
`TEMPORARY DIAGNOSTIC` in source.

* `ui/dynatrol-clientim.slint`: `PointerProbe` struct, `probe-name`, `pressed-probe` /
  `released-probe` callbacks and the `changed pressed` block, the two footer wirings, and
  `rs_pointer_press` / `rs_pointer_release`.
* `rust/dynatrol-clientim-lib.rs`: `PRESS`, `RELEASE`, `DRIVER start` / `DRIVER stop`, `GAP`, and
  the periodic `BLINK` line, plus the `ticks` counter and the rendering notifier's `renders` count.
* `rust/index.html`: the probe panel and its event/telemetry split, the module hash fetch, the
  GL/RAF counters, and the forced `preserveDrawingBuffer: true` (added only so pixels can be read
  back for measurement).

Keep regardless of cleanup: the `performance.now()` clock on wasm. `std::time::Instant` traps with
an `unreachable` instruction on `wasm32-unknown-unknown`, which takes the page down instead of
returning a time.

## Deploy tree hygiene

The deployment directory is not a git source of truth and must hold no git metadata. `wasm-pack
build` writes a one-byte `*` ignore file as `pkg/.gitignore`, so an `rsync -a --delete pkg` into the
deploy tree copies it in. Delete it after every sync, then verify with
`find "$D" -name '.git*'` returning nothing. `verify-sam.sh` reports that count as `gitmd`.

## Still open

* Visual confirmation by the user, native and wasm. The automated checks now cover rendered pixels,
  but the sine shape, layout, fonts, and door-button placement are still a human judgement.
* No push to GitHub: the repo has **no remote configured**, so pushing needs a remote URL first,
  plus explicit approval. All work so far is local commits on `main`.
