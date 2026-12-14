# Web build: shape/path pass disappears (audit notes)

Scratch harnesses live in `~/.jcode/scratch/*-sam.py`. Nothing here is a claim about
the native build.

## Status of the tree while this was written

A second process owns `rust/dynatrol-clientim-lib.rs` and `rust/build.rs` and is
editing/rebuilding them concurrently. During one minute the artifact identity was
three different binaries:

| location | md5 |
|---|---|
| `~/.jcode/scratch/ab-sam/A-deployed/dynatrol_clientim_lib_bg.wasm` | `0afceb34c74b14c88d6e01b2443a9cc0` |
| `rust/pkg/dynatrol_clientim_lib_bg.wasm` (after I restored A) | `01d444608264b7c52f8b3399a17b5318` |
| `http://127.0.0.1:8142/dynatrol_clientim_lib_bg.wasm` | `32c4d6c9c4b197c21d7c676b45635ef8` |

I restored `pkg/` to A and left their source untouched. No conclusion below survives
unless the served hash is pinned at measurement time.

## The A/B results so far are not interpretable

`rust/build.rs` (added by the other process) states the reason in its own comment:

> A page reload in Falkon's QtWebEngine hands back the same live module instance
> rather than a new one, so a log captured after a "reload" can describe a binary
> that is no longer on disk.

That matches everything confusing in the log:

- variant B "fixed" rendering once, then failed three controlled runs in a row;
- variant A was good for ~20 s of time-series sampling, then a single-shot probe of
  the *same file* reported `green=0`;
- `Page.reload(ignoreCache=true)` did not change good/bad state.

So "same artifact, different outcome" was partly an artifact-identity illusion. The
`DIAG_STAMP` mechanism in `build.rs` is the right instrument; any future run must
compare the stamp in the page log against the stamp of the build it just made and
discard the run on mismatch.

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
