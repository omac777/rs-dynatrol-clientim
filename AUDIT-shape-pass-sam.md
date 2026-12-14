# Web build: shape/pass rendering audit (superseded conclusion)

## HEADLINE: the shape-pass failure was self-inflicted, and the app is fine

A clean 2x2 on identical inputs (same `.slint` md5 `f9a9664a`, same `Cargo.lock`
`3c78b195`, Slint 1.19.1, same Falkon, CDP screenshots only, no `readPixels`) shows the
missing-shapes state was produced by **my own diagnostic code**, not by the app:

| variant | notifier | 8ms DIAG timer | footer green | footer #ddd | verdict |
|---|---|---|---|---|---|
| A (`6c402fec`) | yes | yes | **0** | **0** | BAD, deterministic |
| A1 (`78c4c1a4`) | yes | no | 5526 | 32104 | GOOD |
| A2 (`38e4051a`) | no | yes | 5526 | 32104 | GOOD |
| B (`4967d004`) | no | no | 5526 | 32104 | GOOD |

Every number reproduced exactly on a second run. So the whole "femtovg stops submitting
the shape pass" theory, and the earlier good/bad flakiness, were measuring my probe. The
interaction that makes notifier+timer together fatal is unexplained and is not the user's
bug, so it is not worth chasing further.

## The user's reported defect does not reproduce on the pristine build

`fsbug-sam.py` / `narrow-sam.py`, clicking the real pill via `Input.dispatchMouseEvent`
at coordinates located from the screenshot (so a missed click is impossible):

| state | normal | fullscreen | after exit |
|---|---|---|---|
| 1368x604 | green 5526 / ddd 32119 | green 7292 / ddd 43615, canvas 1368x768, `fullscreenElement=true` | green 24510 / ddd 32108, `fullscreenElement=false` |

Pills keep their green border and `#ddd` fill through enter and exit. Verified at four
viewports with the backing buffer asserted to follow the request (`buf=[500,900]`,
`[640,900]`, `[1368,604]`, `[900,500]`); the two-row layout appears at 900x500 as designed
(`rows=2`). No pill loss anywhere.

## What IS still broken: the blink animation does not self-sustain

`anim3-sam.py` tracks four fixed door-button fill pixels (located by BFS connected
components, not a contaminated region mean) for 12 s after clicking Toggle Blinking. The
binding is `red.mix(green, 0.5 + 0.5*sin(animation-tick()/3s))`, so red must sweep 34..255
with a 3 s period. Observed instead:

```
blinking OFF control: 74 74 74 74 74 58 58 58 58 58          (1 change / 9)
blinking ON  12s    : 127 127 130 x12  97 x14  93 x11        (3 changes / 39)
autocorr(lag10 ~ 3.0s)/var = 0.168   => no 3 s oscillation
```

Flat plateaus of ~4 s, then a jump: the colour advances only when something else forces a
compositor frame, which is the freeze the diagnostic code was written to chase. The app's
own DIAG log (visible in `shot-pinned8143-sam.png`) states it directly:

```
RUST DIAG tick=250  blink=false anims=false renders=3 sf=1.000 px=1368x604
RUST DIAG tick=1000 blink=false anims=false renders=3 sf=1.000 px=1368x604
```

3 render passes in 8.6 s, and `has_active_animations() == false`. That matches the
`WinitWindowAdapter::request_redraw` latch noted in the source comments
(`if !self.pending_redraw.replace(true)`, cleared only in `draw()`): once the latch is
stuck high, every further request is a silent no-op, and because the animation flag is
only refreshed during a paint, the loop never restarts itself.

## Measurement hazards found (these caused most earlier confusion)

1. `build.rs` documents that a reload in QtWebEngine returns the *same live module*, so a
   post-reload log can describe a binary no longer on disk.
2. A rebuild mid-session yields `304` for the glue JS and `200` for the wasm; the mismatched
   pair throws at init and the page sits on "Loading Dynatrol ClientIM..." with `gl=none`.
   That was briefly mistaken for a render bug. Always cache-bust.
3. A dead HTTP server plus a CDP screenshot is indistinguishable from a rendering failure
   unless the harness asserts the canvas exists. Added `assert_loaded()` to all harnesses.
4. `readPixels` without `preserveDrawingBuffer` returns a cleared buffer; the PNG path via
   PIL is the reliable one, and the earlier hand-rolled PNG writer produced unreadable files.
5. `index.html:254-256` binds the `n` key to a 2px canvas shrink, which is where the
   `1366x602` viewport in the per-draw dump came from. Not a bug.
6. Falkon implements no `Browser` domain (`Browser.getWindowForTarget` -> `-32601`), so
   viewport changes need `Emulation.setDeviceMetricsOverride` plus a buffer assertion.
7. A concurrent process owns `rust/` and restarts Falkon on 9333; measurements now use a
   dedicated copy on 8143 and CDP 9334.

Scratch harnesses live in `~/.jcode/scratch/*-sam.py`. Nothing here is a claim about
the native build.

## What is solidly established

1. **Bad state is real GL output, not a screenshot artifact.** With
   `preserveDrawingBuffer: true` forced on the app's own WebGL2 context, `readPixels`
   on the 1368x604 buffer gives `green ~= 0`, `#ddd ~= 328-436`, while
   `text ~= 46693` and `bg ~= 354357` stay at full-frame counts. Background, text and
   image content are present; the shape colours are not.
2. **The shape pass is not submitted at all.** Per-frame GL call histograms differ by
   geometry, not by state:
   - good: `da:10 da:24 da:74 da:90 da:102 de:102`
   - bad: `da:6 de:6` (glyph/image quads only)
   So this is not "shapes painted transparent"; tessellated path geometry is absent.
3. **GL state is healthy in the bad frame.** `stencil: true`, `STENCIL_BITS: 8`,
   `DEPTH_BITS: 24`, 54 shaders / 27 programs with zero compile or link errors,
   `lost: false`, full colour mask, blend on, correct viewport. The classic
   missing-stencil shape-only failure is ruled out.
4. **Forced repaints do not recover a bad page.** Clicking "Toggle Blinking" drove the
   render-pass count from 3 to 956 with `green` pinned at 0.
5. **Only one visual reference is trustworthy.** `~/.jcode/scratch/ff-sam-GOOD-rgb-sam.png`
   is valid and shows green pill borders, `#ddd` fills and the purple/red/blue door
   buttons (footer band: 5526 green, 32104 `#ddd`). Every "BAD" PNG written so far came
   from the hand-rolled encoder and is unreadable (`statediff-sam-BAD-sam.png` fails to
   decode; `vb-BAD-sam.png` is a 300x150 buffer, not the app frame). There is still no
   valid image of the bad state.

## Layout numbers worth keeping

`ui/dynatrol-clientim.slint` binds the footer to the stage width, and the stage is
contain-fit against a 1923:1075 artwork:

```
narrow = self.width < 620px          (line 161)
rows   = narrow ? 2 : 1              (line 162)
stage  := Rectangle { clip: true }   (line 181)
```

Evaluating that chain at the canvas element's *default* backing size, before any
resize reaches Slint:

| size | narrow | rows | foot_h | stage_w | grid_w | btn1_w | btn2_w |
|---|---|---|---|---|---|---|---|
| 300x150 (canvas default) | yes | 2 | 116 | 17.9 | 17.9 | **0.0** | **0.0** |
| 620x604 (narrow boundary) | no | 1 | 64 | 596.0 | 596.0 | 189.3 | 378.7 |
| 1366x602 (nudged) | no | 1 | 64 | 919.5 | 919.5 | 297.2 | 594.3 |
| 1368x604 (CSS box) | no | 1 | 64 | 923.0 | 923.0 | 298.3 | 596.7 |

At 300x150 both footer buttons are exactly zero wide, so a scene graph evaluated at
that size legitimately emits no pill geometry while text and the dark background still
paint. That is the same signature as the bad frame, and it makes a
render-target/size-state mismatch a leading mechanism rather than a brush or stencil
problem. It also fits the second viewport seen in the bad draw dump:

```
92 draws  vp=[0,0,1368,604]
46 draws  vp=[0,0,1366,602]
```

Two viewports in one frame looked like the concrete thing to chase.

**Resolved: the `1366x602` viewport is not a bug.** It is my own diagnostic. `rust/index.html:254-256`
binds the `n` key to a nudge that injects

```css
#canvas{width:calc(100% - 2px)!important;height:calc(100% - 2px)!important}
```

so `1368x604 -> 1366x602` is exactly the nudge being on. The per-draw dump that showed two
viewports was taken with the nudge active, which means that dump measured a canvas that was
mid-experiment rather than a pristine page. Any run that does not assert `nudged === false`
is suspect.

The residual lead is narrower but still real: the nudge proves a 2px canvas resize is cheap to
induce, and a resize is the one event that changes Slint's logical size. If the bad state can
be entered by pressing `n` on a good page, the mechanism is the resize/render-target path, and
the `300x150` table above becomes the explanation rather than a coincidence. That is a
five-second test on a pinned artifact and it is the correct next action.

## Next steps, in order

1. Pin identity: build once, record `DIAG_STAMP` plus served md5, and refuse to read a
   run whose stamp differs.
2. Get one *valid* bad-state PNG with PIL (`Image.frombytes(..., "raw", "RGBA", 0, -W*4)`),
   and diff it against `ff-sam-GOOD-rgb-sam.png` per channel band.
3. Test the user-reachable trigger on a pinned artifact: fresh load (confirm good) ->
   click "Toggle Blinking" -> click "Toggle Fullscreen" -> exit fullscreen, sampling the
   GL histogram after each step.
4. Instrument the size path, not the paint path: log physical vs logical size and the
   femtovg render-target size at each `resized`/`select_render_target`. The 2px question is
   answered (it is the `n` nudge), so the open question is whether a resize alone flips a
   good page bad.
5. Only then revisit variant C (diagnostics removed). Variant C as drafted did not
   compile, and given (1) it would not have been conclusive anyway.

## Constraints to preserve

Artwork aspect 1923:1075, contain-fit with no cropping, footer below the map and
centred, Atkinson Hyperlegible Mono throughout, footer buttons always visible and
tappable.
