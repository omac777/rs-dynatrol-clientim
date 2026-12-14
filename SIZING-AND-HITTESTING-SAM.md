# Canvas sizing, DPR, and pointer mapping in the Dynatrol ClientIM wasm build

Evidence base: Slint **v1.19.1** (`slint-mitts-test-sam`, `git describe` = `v1.19.1`),
`i-slint-backend-winit` 1.19.1, **winit 0.30.13** (the version in both `Cargo.lock` files),
and `api/cpp/slint_emscripten.js`.

## Bottom line

| Question | Answer |
| --- | --- |
| Is the scene rendered at 1520 or 1368 logical units? | **1368** (`= buffer / s`, and the observed numbers force `s = 1.0` while dpr = 0.9). §2 |
| Does that break the hit test? | **No.** Pointer and window size divide by the same live `s`, so they are consistent for *any* `s`. §1c |
| Do the `!important` rules offset pointer mapping? | **No.** The inline style winit writes is overridden and read by nothing on either path. §1b, §2 |
| What do the `!important` rules actually buy? | The box stays viewport-sized, which keeps buffer (1368 device px) and box (1520 CSS px = 1368 device px) mapping 1:1, so the frame is crisp and unfilled. They are working as intended. §2 |
| Real defect from the same numbers? | Browser zoom is a no-op for the UI: a 44-unit footer renders 44 screen px at 90% zoom instead of ~40, so the app sits 11% larger than the page around it, and `narrow: self.width < 620px` sees 1368 where CSS sees 1520. §2 |
| Real defect in fullscreen? | Yes, and it is the UA stylesheet, not our `!important`: the canvas is the fullscreen element, the UA pins its box with `!important` (so winit's inline size is ignored there) and applies `object-fit: contain` as a *normal* rule that no author declaration exists to beat → letterboxed bitmap + box-relative `offsetX` = genuine pointer offset and a footer that sits inside the letterbox instead of at the window edge. §3 |

Recommended fix: **§4 option 1 alone** (CSS only, adds `object-fit: fill` and `box-sizing:
border-box`), plus the one-line diagnostic in option 2 to confirm `s`. Nothing else is justified by
the evidence.

## 0. The premise correction: there is no Slint "web backend" here

`internal/backends/web/` does not exist in this tree. It is absent from every tag from
v1.14.0 through v1.19.1 and from the v1.18.0-derived HEAD in the sibling checkout, so it is
not a sparse-checkout artefact — the standalone web backend was folded into the winit backend
upstream. `git ls-tree -d v1.19.1 internal/backends/` lists exactly
`android-activity linuxkms qt selector testing winit`.

Consequences that matter for this bug:

* The wasm build links `i-slint-backend-winit` (`slint-mitts-test-sam/Cargo.toml:93`), so all
  browser sizing and input goes through **winit's own** `platform_impl/web`, not a Slint-owned
  canvas implementation. `Cargo.toml` of the backend selects winit `0.30.2` (resolved 0.30.13):
  `internal/backends/winit/Cargo.toml:100`.
* Slint has a *separate*, newer Emscripten backend (`api/cpp/emscripten.rs` +
  `api/cpp/slint_emscripten.js`) that does implement the page-owned-canvas contract properly.
  It is not reachable from a Rust/wasm-pack build; it is the C++/Emscripten path. Section 4
  uses it as the reference for "what Slint itself considers supported".

So the question "what does the web backend write" resolves to "what does winit write, plus the
one canvas write in Slint's adapter".

## 1. The four mechanisms, with citations

### (a) Backing buffer (`canvas.width/height`) is computed from the real box × dpr

Two writers, one target:

* winit never touches the buffer attributes in the web backend. `grep -n "set_width"
  winit-0.30.13/src/platform_impl/web/` yields only `cursor.rs:561,563` (an offscreen cursor
  atlas canvas). The in-code comment `web_sys/canvas.rs:57` ("resizing the HTMLCanvasElement
  should go through `backend::set_canvas_size`") refers to the CSS box only.
* Slint sets it, in exactly one place, from the size winit reported:
  `internal/backends/winit/winitwindowadapter.rs:1178-1190`

  ```rust
  // Workaround fox winit not sync'ing CSS size of the canvas (the size shown on the browser)
  // with the width/height attribute (the size of the viewport/GL surface)
  // If they're not in sync, the UI would be shown as scaled
  #[cfg(target_arch = "wasm32")]
  if let Some(html_canvas) = ...winit_window.canvas() {
      html_canvas.set_width(physical_size.width);
      html_canvas.set_height(physical_size.height);
  }
  ```

  `physical_size` here is the value that arrived from winit, and winit's value is the
  `devicePixelContentBoxSize` of the real rendered box, i.e. **CSS box × dpr**
  (`winit .../web_sys/resize_scaling.rs:136-150` selects `ResizeObserverBoxOptions::DevicePixelContentBox`
  where supported, and `:227-270` reads `entry.inline_size()/block_size()` from it; where
  unsupported it falls back to `content_rect().to_physical(scale_factor)` at `:231-236`).
  `scale_factor(window) = window.device_pixel_ratio()` (`web_sys/mod.rs:52-54`).

  → Buffer = real box × dpr. Always. Independent of what the inline style says.

### (b) Inline CSS width/height: written by winit, in logical px, from Slint's request

`web_sys/mod.rs:71-85`:

```rust
pub fn set_canvas_size(document, raw, style, new_size: LogicalSize<f64>) {
    if !document.contains(Some(raw)) || style.get("display") == "none" { return; }
    let new_size = fix_canvas_size(style, new_size);
    style.set("width", &format!("{}px", new_size.width));
    style.set("height", &format!("{}px", new_size.height));
}
```

* It writes the **inline style** (`Style::write` = `canvas.style()`, `canvas.rs:548-549`), never
  the attributes. `fix_canvas_size` (`mod.rs:56-69`) adds border+padding only when
  `box-sizing: border-box`.
* Call sites: `window.rs:164-170` (`request_inner_size`), `canvas.rs:124-127` (creation from
  `attr.inner_size`), `canvas.rs:487` (scale-factor change).
* The unit semantics of `request_inner_size`, which decides what the inline number means:

  ```rust
  pub fn request_inner_size(&self, size: Size) -> Option<PhysicalSize<u32>> {
      let size = size.to_logical(self.scale_factor());
      backend::set_canvas_size(canvas.document(), canvas.raw(), canvas.style(), size);
      None   // never reports a size back to Slint
  }
  ```
  (`winit-0.30.13/src/platform_impl/web/window.rs:165-171`)

  `Size::to_logical` is the **identity** for a `Size::Logical` variant
  (`dpi-0.1.2/src/lib.rs:699-704`), and Slint always sends a logical size here
  (`winitwindowadapter.rs:2212`, `winit::dpi::LogicalSize::new(width, height).into()`), so for
  Slint's requests no conversion actually happens: **inline width = Slint's window-item logical
  width, verbatim.** It is only a `Size::Physical` request (the `physical_size_before_scale_factor`
  re-request at `:1795-1797`) that gets divided by dpr.
* So the inline value is a direct read-out of Slint's logical width, and `window.rs:170` returning
  `None` means Slint takes the `pending_requested_size` branch (`:1135`) and learns the real size
  only from the next `ResizeObserver` callback (`:1503-1515` → `resize_event`). That is the entire
  feedback loop, and it is what makes the inline style a reliable diagnostic (§2).

### (c) Pointer mapping: `offsetX/offsetY`, then × dpr, then ÷ Slint's scale factor

`web_sys/event.rs:83-98` — winit uses **`offsetX`/`offsetY`**, not `clientX`/`clientY`:

```rust
LogicalPosition { x: event.offset_x(), y: event.offset_y() }
```

`offsetX/Y` are CSS pixels relative to the **padding edge of the element's own box**, so their
range is `0..box_width`, entirely determined by the rendered box — not by the buffer and not by
the inline style. `clientX/Y` never enters the picture; there is no `getBoundingClientRect()`
subtraction on the pointer path (`canvas.rs:193-205` computes `position()` from the rect, but
that is used for cursor-lock/drag bookkeeping, not for `CursorMoved`).

Then `web_sys/pointer.rs:88,94,130,138,188,229`: `.to_physical(super::scale_factor(&window))` →
device px. Then Slint (`winitwindowadapter.rs:1699`):

```rust
let position = position.to_logical(runtime_window.scale_factor() as f64);
```

→ the coordinate Slint hit-tests against is `offsetX × dpr / s` (max value `B·d/s`, since
`offsetX` tops out at the CSS box `B`), and the window item's logical size is
`buffer / s = B·d / s` (§1a ÷ s). **These are identical for _any_ value of `s`**, not just
`s == dpr`, because the pointer path and the size path both divide by the same live
`runtime_window.scale_factor()`. That is the load-bearing conclusion of this analysis: a stale or
wrong Slint scale factor cannot offset the hit test. Only a *letterboxed* buffer (buffer aspect ≠
box aspect, §3) or a `s` that changes between the resize and the pointer event can do that.

What a wrong `s` *does* change is the logical size the UI is laid out in: logical = `B·d/s`, so
`s = 1` at `d = 0.9` lays the app out in 1368 units for a 1520 CSS px box — 11% fewer logical px
than the page's own CSS geometry implies. That shifts the app's responsive breakpoint (`narrow:
self.width < 620px`, `ui/dynatrol-clientim.slint:149`) and scales every fixed-length control, but
it does not misplace clicks.

Touch: `touch_finger_id.rs` and the same `pointer.rs` conversions; no separate coordinate space.

### (d) Resize and fullscreen

* Resize: `ResizeObserver` (`resize_scaling.rs:136-150`) → `process_entry` → `resize_handler`
  (`event_loop/window_target.rs:555-563`: `set_current_size`, dedupe against `old_size`, send
  `WindowEvent::Resized`) → Slint `resize_event` (`winitwindowadapter.rs:1158-1196`) →
  `self.size.set()`, `WindowEvent::Resized { size: logical }`, `set_window_item_safe_area`,
  buffer attributes. There is **no** `fullscreenchange` listener anywhere: `grep -rn
  "fullscreenchange|webkitfullscreenchange" winit-0.30.13/src/` and the same grep across the Slint
  repo (excluding `target/`) both return nothing. Fullscreen entry/exit is observed only as a
  side effect — the box changes, the `ResizeObserver` fires, and `window_state_event()`
  (`winitwindowadapter.rs:1322`, `:1367-1370`) re-reads `winit_window.fullscreen().is_some()`
  onto `Window::is_fullscreen()`. It is called from the `Resized` arm (`:1522`), the `Occluded`
  arm (`:1825`) and `is_minimized_on_screen()` (`:2026`) — i.e. the app's README statement
  "the backend refreshes `full-screen` on every resize" is accurate, and it is accurate
  *because* there is no real state event.
* Fullscreen is **element** fullscreen on the canvas: `web_sys/fullscreen.rs:9-38` calls
  `requestFullscreen()` on the `HtmlCanvasElement` (with a `webkitRequestFullscreen` fallback),
  and `is_fullscreen` (`:40-64`) compares `document.fullscreenElement` against the canvas. Slint
  reaches it via `Fullscreen::Borderless(None)` (`winitwindowadapter.rs:2235-2238`).

## 2. Why the inline style is 1368 rather than 1520, and whether the scale factor is stale

Model: box `B = 1520`, dpr `d = 0.9`, device px `P = B·d = 1368`, Slint scale factor `s`.

Measured: buffer `1368` = `P` (matches §1a), inline style `1368`, computed box `1520`.

The steady-state model in §1b gives inline = `P / s` exactly (identity on `Size::Logical`), so the
reported numbers solve directly:

* winit writes inline = Slint's requested logical width (identity for `Size::Logical`,
  `dpi-0.1.2/src/lib.rs:699-704`).
* Slint's logical width is `self.size / s` (`winitwindowadapter.rs:1169-1171`), with `self.size =
  P = 1368` from the ResizeObserver.
* inline = `P / s = 1368` **iff `s = 1.0`.** If `s` equalled the dpr, the inline style would read
  1520 and match the box exactly.

So the measurement says the page is running with Slint's scale factor pinned at 1.0 while the
browser reports dpr 0.9, and the two candidate explanations are both worth checking:

1. **`s` really is live but was 1.0 at the last write** — e.g. the window was created at 100%
   zoom (`d = 1`, so `P = B` and every value coincides) and the zoom change to 90% never reached
   Slint. winit can swallow that change: `resize_scaling.rs:200-214` returns early with only a
   `warn!` when the re-evaluated media query still matches, which suppresses both
   `ScaleFactorChanged` and the resize notification.
2. **`s` is 1.0 by construction here.** `round_up_logical` (`preferred_size`, `:656-680`) and
   `physical_size_to_slint` both go through the same property, so no independent path can restore
   `d`.

On the coordinator's staleness question for the normal path, the answer is **no, not cached at
creation**:
`WindowInner::set_scale_factor` (`internal/core/window.rs:2578-2582`) rewrites the scale factor
property on every `ScaleFactorChanged`, dispatched from `winitwindowadapter.rs:1788-1800`, which
winit fires from the `devicePixelRatio` media-query watcher (`resize_scaling.rs:117-134`,
`:200-225`) — that is how browser-zoom changes propagate. Two real caveats:

* `winitwindowadapter.rs:1789` guards the whole arm on `std::env::var("SLINT_SCALE_FACTOR").is_err()`.
  Under wasm `std::env::var` reads the Emscripten environment and is normally unset, so this is
  live in the browser — but it is the one switch that silently freezes `s` while `d` keeps moving.
* `WindowInner::set_const_scale_factor` (`internal/core/window.rs:2584-2591`) *does* make `s`
  permanently immutable; it is emitted by the compiler only when the `const-scale-factor` config
  option is set. `rust/build.rs:1-3` uses plain `slint_build::compile(...)`, so it is not in
  effect here.

**Verdict on the coordinator's headline question:** the `!important` rules do desynchronise the
inline style from the box, but that desync is *inert* for hit-testing, on two independent grounds.
First, the inline style is overridden by the page and nothing on the sizing or pointer path reads
it — §1a reads the ResizeObserver, §1c reads `offsetX/Y`. Second, and more strongly, the pointer
mapping and the window's logical size share the same `d/s` factor (§1c), so they cannot drift
apart. **The `!important` rules are not the cause of a hit-test offset.** What the measurement
does establish is that `s = 1.0` while `d = 0.9`, so the UI is laid out in 1368 logical units
rather than the 1520 the page's CSS geometry implies — a layout/scale discrepancy, and the app's
responsive breakpoints read the wrong number. I could not reproduce live (no browser in this
container: `which firefox chromium chromium-browser` is empty), so the `s = 1.0` inference comes
from inverting the reported 1368 through the cited code rather than from observation; option 2 in
§4 is the one-line check that settles it.

## 3. Element fullscreen plus `position:absolute; inset:0; 100dvh !important`

The Fullscreen spec's UA stylesheet (`fullscreen.spec.whatwg.org`, §5.2, retrieved 2026-12-14):

```css
*|*:not(:root):fullscreen {
  position:fixed !important;
  inset:0 !important;
  margin:0 !important;
  box-sizing:border-box !important;
  min-width:0 !important; max-width:none !important;
  min-height:0 !important; max-height:none !important;
  width:100% !important;  height:100% !important;
  transform:none !important;
  /* intentionally not !important */
  object-fit:contain;
}
```

Cascade order for `!important` is **reversed relative to normal declarations**, so UA-important
beats author-important (css-cascade-5 §6; corroborated by noahliebman.net and stefanjudis.com on
the inversion). Therefore, while the canvas is the fullscreen element:

* our `width:100% !important` / `height:100dvh !important` are **ignored**, and `position:absolute`
  becomes `position:fixed`. The box is the fullscreen viewport, `border-box`.
* `object-fit: contain` is the UA value and is deliberately not `!important`, so it applies unless
  the page sets it (ours does not; `demos-v1.css:49-52` only sets `touch-action`/`outline` on
  `canvas:focus`, and Slint sets only `touchAction`/`outline` — `api/cpp/slint_emscripten.js:43-44`,
  the wasm analogue being `wasm_input_helper.rs:60-63` which styles a hidden `<input>`, not the
  canvas).

That last point is the mechanism for the footer: during a fullscreen *transient*, `B` has already
become the screen box while the buffer can still be the pre-fullscreen `P`. With
`object-fit: contain` the browser letter/pillarboxes the bitmap inside the box, and `offsetX/Y`
remain **box**-relative, so pointer coordinates no longer land on the same bitmap texel: the hit
test shifts by the letterbox offset. In windowed mode the default is `object-fit: fill`, so the
bitmap stretches to the box instead and the `offsetX × d` vs buffer relationship is preserved.

Separately, the UI cannot be "clipped" by the box in the sense of the scene overflowing: Slint
draws into `P` and the browser fits `P` into `B`. The visible artefacts to expect are (i) a
scaled/letterboxed frame during the transient, and (ii) pointer offset during that same window,
both self-correcting once the ResizeObserver round trip completes — plus (iii) a real failure mode
if `has_device_pixel_support()` is false (Safari, `resize_scaling.rs:140-147`, `:231-236`), where
`content_rect()` is rounded through `to_physical` and can settle one pixel off.

Because the canvas is the fullscreen element, the `::-webkit-scrollbar`-free full-bleed result
does hold. But `height: 100dvh` buys nothing in fullscreen (UA wins) and only matters in the
mobile-chrome case, where `dvh` does track the shrinking visual viewport.

## 4. Options to make the window follow the viewport, ranked by risk

Ranked: lowest risk first. Only #1 and #2 change behaviour that is currently wrong.

**1. Make the page-owned contract explicit and stop relying on a stale-inline-style override — LOW risk.**
Keep the box owned by the page, but pin the buffer/object-fit relationship so no transient can
desynchronise them, and assert the invariant instead of trusting it:

```css
#canvas {
  display: block;
  position: fixed;   /* match the fullscreen UA box instead of switching models on entry */
  inset: 0;
  width: 100% !important;
  height: 100dvh !important;
  box-sizing: border-box;   /* winit's fix_canvas_size adds border+padding under border-box */
  object-fit: fill;         /* neutralise the UA's contain: buffer always fills the box */
  outline: none;
  touch-action: none;
}
```

`object-fit: fill` is safe *because* the buffer is re-set from the ResizeObserver on every box
change (§1a); it removes the one transient in which pointer and texels disagree. Zero Rust
change, zero API risk. Also drop `overflow:hidden` reliance on `body` height in favour of the
fixed box.

**2. Verify and guard the `s == d` invariant from Rust — LOW risk, and it is the diagnostic this
bug actually needs.**
The invariant in §1c is `s == dpr`. There is **no public setter** for it in the Rust API:
`slint::Window` exposes `scale_factor()` read-only (`internal/core/api.rs:541`), plus
`size()`/`set_size()` (`:561`, `:567`) and `is_fullscreen()`/`set_fullscreen()` (`:573`, `:578`).
`WindowInner::set_const_scale_factor` (`internal/core/window.rs:2586`) makes `s` permanently
immutable and is exported to C++ (`slint_windowrc_set_const_scale_factor`, `internal/core/window.rs:2985`)
but not to Rust; from Rust the only lever is the build-time `const-scale-factor` compiler option
in `build.rs`, which is a constant and therefore wrong for a page whose dpr changes with browser
zoom. So do not try to pin `s`; log the drift instead, which is also the cheapest way to close the
open question in §2:

```rust
#[cfg(target_arch = "wasm32")]
fn report_size_state(app: &ClientIMMainWindow, why: &str) {
    let d = web_sys::window().unwrap().device_pixel_ratio() as f32;
    let s = app.window().scale_factor();
    let p = app.window().size(); // PhysicalSize, already box * dpr per 1(a)
    note!("{why}: dpr={d} scale_factor={s} physical={}x{} implied_box={}x{}",
          p.width, p.height, (p.width as f32 / d) as i32, (p.height as f32 / d) as i32);
}
```

Call it from `window_state_event`'s consumers that the app can reach — a `Resized`-adjacent hook
such as the existing `rs_request_fullscreen_toggle` callback — and compare `implied_box` with
`canvas.clientWidth/clientHeight` in the page. `s != d` in that output is the only way this build
can mis-map pointers; a mismatch between `implied_box` and `clientWidth` with `s == d` means the
bug is elsewhere (letterboxing, §3). Requiring `web-sys` features `Window` for
`device_pixel_ratio` (`rust/Cargo.toml:26` currently enables only `console`).

**3. Drive the window from the page's own measurement instead of CSS — MEDIUM risk.**
Drop `!important`, let winit's inline style be the single source of truth, and push the viewport
size in from Rust:

```rust
let canvas = web_sys::window().unwrap()
    .document().unwrap().get_element_by_id("canvas").unwrap();
let rect = canvas.dyn_ref::<web_sys::Element>().unwrap().get_bounding_client_rect();
app.window().set_size(slint::LogicalSize::new(rect.width() as f32, rect.height() as f32));
```

`set_size` → `WinitWindowAdapter::set_size` (`winitwindowadapter.rs:2116-2120`) sets
`has_explicit_size`, which permanently suppresses the preferred-size path at `:1910-1913` and the
initial-window-size path at `:766-768`. Then `apply_window_properties` compares its own
`existing_size = self.size / sf` against `window_item.width()` (`:2185`, `:2198-2201`) and finds
them equal — both derive from the same `self.size` — so it issues no further request and the loop
quiesces per event. The net effect is that each observed resize rescales the box by `d/s`: Slint
asks for `Logical(P/s)` where `P` is the box it just measured times `d`, and winit writes that
number verbatim as the CSS box (§1b). Exactly stable only when `s == d`; at `d = 0.9, s = 1` the
canvas would drift to 90% of the viewport per resize and never return to it, which is precisely
what the `!important` rules prevent. Needs `web-sys` features `Element`, `HtmlCanvasElement`
(`rust/Cargo.toml:26` currently enables only `console`).

**4. Adopt the VS Code / SlintPad recipe: `slintAutoResizeToPreferred = "false"` — MEDIUM risk.**
`editors/vscode/src/wasm_preview.ts:122-131` is Slint's own in-production page-owned-canvas
recipe: `canvas.style.width/height = "100%"`, seed the buffer from `offsetWidth/offsetHeight`, and
set `dataset.slintAutoResizeToPreferred = "false"`, then re-assert `min/max/width/height: 100%`
from a `ResizeObserver` on `document.body` (`:133-140`). The flag is read by
`is_preferred_sized_canvas` (`winitwindowadapter.rs:2672-2678`) and disables the
auto-resize-to-preferred branch at `:2288-2300`. Our page already achieves the same effect
accidentally: `canvas_has_explicit_size_set` (`:2681-2698`) returns true because the *computed*
width is non-`auto`, so both adoption paths are skipped. Setting the dataset explicitly is worth
doing for clarity, but it does not change one line of behaviour today. Note the recipe still
relies on `!important`-free inline styles — Slint's own preview works because VS Code's webview
body *is* the viewport and dpr handling goes through the same `s == d` invariant.

**5. Switch to Slint's Emscripten backend — HIGH risk.**
This is where the actually-designed API lives: `slint_emscripten.js:34-35` defines the contract —

```js
// A size in the style attribute means the page lays out the canvas; otherwise Slint sizes it.
const pageSized = canvas.style.width !== "" || canvas.style.height !== "";
...
return pageSized ? 2 : 1;
```

mapping to `CanvasSizing::Page` / `CanvasSizing::Window` (`api/cpp/emscripten.rs:58-77`). Under
`Page` sizing Slint reads `canvas.clientWidth/clientHeight` plus `window.devicePixelRatio`
(`slint_emscripten.js:91-93`, `emscripten.rs:80-84`), sets the buffer to
`css_size.to_physical(scale_factor)` (`emscripten.rs:339-345`) and **never writes CSS sizes back**
(`set_canvas_css_size` is skipped — `emscripten.rs:378`, `:407-419`), so the whole class of
style/box desync in this bug cannot occur. Pointer events use `e.offsetX/e.offsetY` directly
(`slint_emscripten.js:52`). It also has the dpr watcher (`:97-107`). Cost: it is a C++/Emscripten
backend (`--js-library` glue, `api/cpp/CMakeLists.txt`), not a `wasm-pack`/Rust target, so it would
mean rebuilding the packaging pipeline for this app on riscv64 where `wasm-opt` is already
unavailable (`rust/Cargo.toml:20-22`). Not worth it for a hit-test bug.

**6. Do nothing beyond #1 — LOW risk, and defensible.** Per §2 the inline-style mismatch is
overridden and unread; per §1c the pointer path is self-consistent when `s == d`, which is the
default. If clicks land correctly today on a dpr-0.9 screen, the remaining work is the fullscreen
transient in #1, not a redesign.

## 5. Corrections to the current README/comment claims

`rust/index.html:29-34` and `README.md:197-199` say the backend "writes width/height as inline
styles on the canvas to match the component's **preferred size**". Partly wrong: the inline style
is winit's, derived from Slint's *current window logical size* (which is the observed box divided
by Slint's scale factor), not from the component's preferred size
(`platform_impl/web/window.rs:165-171`, `winitwindowadapter.rs:1169-1171`). The component's
preferred size is only used for the initial
request and for the `slintAutoResizeToPreferred` branch
(`winitwindowadapter.rs:2288-2300`), and `preferred-width/height` in
`ui/dynatrol-clientim.slint:142-143` is bypassed on this page because
`canvas_has_explicit_size_set` is true (`:2681-2698`). "This is the same approach the upstream
Slint demos use" is also too strong: `demos/printerdemo/rust/index.html:18-33` applies
`width:100vw !important; height:100vh !important` **only inside** `@media screen and (max-width:
992px) and (orientation: landscape)` — upstream does not own the canvas unconditionally.
