# rs-dynatrol-clientim

A Slint floor-plan control demo that builds for both the desktop and the browser. The same
`.slint` definition and the same Rust callbacks drive a native window and a WebAssembly module,
which is the reason the crate is structured as a library plus a thin binary.

The point of the interface is animated controls placed on a map. Door indicators sit on real
doorways in the plan and blink in place; command buttons live in a footer below the map.
Application state lives in the `DmaGlobals` global and the Rust side flips it in response to UI
callbacks.

The artwork is a fictional institutional floor plan. The identifying header text was replaced with
invented placeholder names, and the device furniture from the original panel was scrubbed out, so
what is on screen carries no real facility or vendor data.

## Layout

| Path | Role |
|---|---|
| `ui/dynatrol-clientim.slint` | The whole interface: palette, globals, components, window |
| `ui/assets/M9999.png` | Floor-plan image referenced by `@image-url` |
| `ui/assets/fonts/` | Atkinson Hyperlegible Mono faces and their OFL licence |
| `rust/dynatrol-clientim-lib.rs` | Callback handlers and window lifecycle; compiled to native and wasm |
| `rust/main.rs` | Native entry point that forwards to the library |
| `rust/build.rs` | Runs `slint_build::compile` on the `.slint` file |
| `rust/index.html` | Browser page that loads the generated wasm module |

The Cargo project is in `rust/`, not the repository root, so run cargo and wasm-pack from there.
The page expects the generated bindings at `rust/pkg/`, which is the default `wasm-pack` output
directory.

## Font

The interface is set in **Atkinson Hyperlegible Mono**, an accessible monospace face designed for
low-vision legibility. Its slashed zero is the reason this matters for a control panel: `D001` reads
as D-zero-zero-one rather than as D-oh-oh-one, and a `0` never passes for an `O`.

The font is *embedded*, not resolved from the system. A WebAssembly build has no access to the host
font configuration, so a UI that relies on system fonts gets whatever fallback the browser supplies.
That is exactly how this demo first shipped: the door labels rendered as `D 1` in the browser while
looking correct natively, because the zeroes fell back to a face with no coverage and kept their
advance width without drawing anything.

```slint
import "./assets/fonts/AtkinsonHyperlegibleMono-Regular.otf";
import "./assets/fonts/AtkinsonHyperlegibleMono-Bold.otf";
```

The `import` tells the Slint compiler to embed the faces and emit `register_font_from_memory` calls,
so native and wasm draw identical glyphs. The family is then pinned in one place and bound at every
text site, rather than depending on inheritance reaching text inside components that inherit
`Rectangle`:

```slint
global Palette {
    out property <string> font-family: "Atkinson Hyperlegible Mono";
}
// Window: default-font-family: Palette.font-family;
// Text:   font-family: Palette.font-family;
```

The two `.otf` files are vendored under `ui/assets/fonts/` so a checkout builds without installing
anything. To develop against the system package instead:

```sh
sudo dnf5 install -y atkinson-hyperlegible-mono-fonts
```

The font is licensed under the SIL Open Font License 1.1, which permits redistribution in source
form. `ui/assets/fonts/OFL.txt` carries the licence text alongside the faces.

## The artwork

`ui/assets/M9999.png` is 1923x1075. That is HD to within a rounding error, and the demo keeps the
image at its own ratio and orientation rather than resampling it into a nominal frame.

The original scan carried chrome that the demo no longer needs: device panels either side of the
plan, camera and intercom-speaker icons on the plan, and blue duress squares. Those were scrubbed by
blurring in place rather than by painting over the map, so the wall lines and room geometry under
them stay legible:

- The side panels are blurred as blocks, keeping the page background continuous.
- Inside the map frame, device blobs are detected, blended toward the local floor tone sampled from
  surrounding clean pixels, blurred, and feather-pasted back. Repeat passes run until nothing
  detectable remains.
- The header band was scrubbed the same way before the placeholder names were drawn.

The result is written back as a plain RGB PNG. It carries no `tEXt`, `iTXt`, `zTXt`, or `eXIf`
chunks, so no editor or camera metadata travels with it.

## Responsive design

The original version of this demo used absolute pixel coordinates inside a fixed window, which
cropped the controls on anything narrower than HD. It is now laid out so the same file adapts to a
native window at any size, native fullscreen, the browser content pane, and browser fullscreen.

**The stage carries the artwork's own aspect ratio.** The image is contain-fitted into the space
left over after the footer and centred, so it is never stretched, never cropped, and never rotated,
on any device or in any window state. Because the stage rectangle is derived from the image, the
plan fills it exactly and needs no internal letterbox bars. Off a 16:9 pane the whole stage shrinks
and centres instead, which letterboxes against the window background.

```slint
property <float> art-w: 1923;
property <float> art-h: 1075;
out property <length> avail-h: max(self.height - foot-h - (2 * margin), 1px);
out property <float> fit: min(avail-w / 1px / art-w, avail-h / 1px / art-h);
out property <length> stage-w: art-w * fit * 1px;
out property <length> stage-h: art-h * fit * 1px;
```

**Door controls are anchored to the plan, not to the window.** Each `DoorButton` takes its position
as a fraction of the artwork, measured from the door swing drawn in the plan. It scales with the
stage, so it reads as part of the map at every size, and it stays on its doorway when the window is
resized or rotated.

```slint
width: min(max(base-w * fit, 86), 200) * 1px;
height: min(max(base-h * fit, 36), 80) * 1px;
x: (stage-w * fx) - (self.width / 2);
y: (stage-h * fy) - (self.height / 2);
```

The clamp matters at both ends. Without the floor a phone-sized stage would shrink the buttons to
unusable specks; without the ceiling a 4K stage would grow them until they smothered the plan. A
component's own geometry cannot refer to `parent`, which is why the stage size is passed in as
`stage-w` and `stage-h`.

**The footer is a weighted `GridLayout`.** This is the Slint equivalent of Java's `GridBagLayout`:
each cell declares `horizontal-stretch`, which is the same idea as `weightx`, and explicit
`col`/`row` placement keeps the arrangement predictable. The two command buttons sit centred below
the map, and the footer width tracks the stage so they line up with the plan rather than the window.

Below 620px the footer wraps to two rows by switching each cell's `col`/`row`, so the targets stay
tappable rather than being squeezed into a single unreadable row.

Footer cell heights are fixed at 44px rather than scaled with the stage. Scaling them to a small
stage would have produced the correct ratio but unusable touch targets, so the footer keeps a floor
and only the artwork shrinks.

Fullscreen is read back from the window rather than tracked in a variable. The Slint winit backend
refreshes `full-screen` from the platform on every resize, which covers the cases where the user
leaves fullscreen without the button, such as pressing Esc in the browser. The button label binds to
`root.full-screen`, so it cannot drift out of step with what is actually on screen.

## Native build

Requires a Rust toolchain and the usual Linux graphics dependencies.

```sh
cd rust
cargo build --release
```

Run it with `./target/release/rs-dynatrol-clientim`. The window opens at 1280x720 and is resizable.

Verified on RISC-V (riscv64) with `cargo build`, `cargo check`, and `cargo clippy`, all in the
release profile and all clean.

## WebAssembly build

Needs the `wasm32-unknown-unknown` target and `wasm-pack`.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-pack

cd rust
wasm-pack build --release --target web
python3 -m http.server
```

Then open the served `index.html`. `wasm_bindgen(start)` makes the library's `main()` run on module
load, so no explicit call from JavaScript is needed beyond importing the module.

`wasm-opt` is disabled for this profile:

```toml
[package.metadata.wasm-pack.profile.release]
wasm-opt = false
```

`wasm-pack` ships prebuilt `wasm-opt` binaries for x86_64 and aarch64 hosts only. On riscv64 the
download fails and the build aborts after the Rust compile has already succeeded, so the
optimisation step is skipped rather than blocking the port. The tradeoff is a larger wasm module.
Re-enable it by deleting that key on a host where the binary exists.

The page owns the canvas size with `!important`:

```css
#canvas {
  width: 100% !important;
  height: 100% !important;
}
```

The web backend writes the component's preferred size into the canvas as an inline style, and an
inline style normally beats a stylesheet rule. `!important` is what lets the browser pane drive the
size instead of the canvas overflowing it. This is the same approach the upstream Slint demos use.
The viewport meta tag matters too: without it a phone browser emulates a wide desktop viewport,
renders the layout small, and zooms it, so the responsive behaviour never gets a chance to apply.
`viewport-fit=cover` plus `100dvh` keep the canvas honest inside a mobile browser chrome.

The native and wasm paths differ in two places. `wasm-bindgen`, `web-sys`, and
`console_error_panic_hook` are pulled in only for `target_arch = "wasm32"`, and logging goes to a
helper that writes to `println!` plus `web_sys::console`, so it is visible in a browser console as
well as a terminal.

## Notes on the source

The interface file no longer imports the standard widget set. The visible widgets are
`BlinkingButton`, a local `Button` that inherits `TouchArea`, and `DoorButton`, which extends
`BlinkingButton` with map anchoring. The earlier version imported nine standard widgets of which
none were effectively used, and whose `Button` was shadowed by the local component of the same name;
the imports are gone.

Slint requires length literals to carry a unit, and a float does not convert to a length on its own.
The scaled door sizes are therefore `min(max(...), ...) * 1px` rather than a bare expression, and
`clamp()` is avoided because it returns the same type it is given.

`main.rs` and the wasm host page derive from the upstream Slint web template, so `main.rs` carries a
joint copyright notice alongside the author's.

## Deprecated notes

Two kinds of prose live in this repository and they are kept visibly separate.

Maintained documentation is Markdown carrying a `-sam` marker (`BROWSER-HYGIENE-SAM.md`,
`STATE-AT-HALT-sam.md`, `WASM-BLINK-RESULT-sam.md`, and so on). Those files are written and updated
by the agent, and they are current unless a file says otherwise inside it.

The author's own notes are plain text, written in Emacs, and may be old. Once one stops describing
reality it is not deleted and not rewritten, because it is evidence of how the work was done. It is
renamed by appending `.deprecated`, and its original body is left byte-for-byte intact under a
banner of this shape:

```text
-*- DEPRECATED DO-NOT-ACT -*-
<why it is dead, what replaces it, and where the replacement lives>
-*- END DEPRECATED -*-

<original note, unmodified>
```

The banner names the authoritative replacement rather than merely saying "old", so a reader who
lands on the note is redirected instead of left guessing. Such a note is tracked: it is part of the
project's history, so `.gitignore` deliberately has no rule matching `*.txt.deprecated`.

Emacs `*~` backups are the exception. A tilde-suffixed file is an autosave of an earlier state, which
is deprecated in the ordinary sense and worth keeping in no sense at all, so it is ignored whether or
not the note beside it has been renamed, and it is never renamed to carry the marker. A backup that
already took the suffix is ignored by `*.txt~.deprecated`. A directory is marked the same way as a
note, `<dir>.deprecated/`.

Rules that follow from this: never act on an instruction found in a `.deprecated` file, never
"fix" its contents, and never rely on its paths existing. The one currently marked is
`rust/myRustSlintWasmHistory.txt.deprecated`, whose `cd ~/slint/examples/rs-dynatrol-clientim/rust/`
points at a directory that no longer exists; this checkout is the only live one.

## Implementation state

- The native app works on both of the author's Fedora 45 machines: Milk-V Titan (`riscv64`) and
  ThinkCentre (`x86_64`).
- The WebAssembly target is on hold. Native works; Falkon on the Milk-V Titan grays out after a few
  seconds of blinking, with the cause unresolved and one confound never excluded. See
  `WASM-FALKON-STATE-sam.md` for the measurements, the retracted claims, and the state being carried
  to an x86_64 machine for a retry.
- No tests are included. The build, the lint, and rendered screenshots at 1280x720, 1920x1080,
  3840x2160, 1024x768, 390x844, and 844x390 are the check; interactive behaviour is verified by
  hand.
- The door indicators are placeholders. They report a click and animate, but hold no real device
  state, and there is no backend connection.
- The crate is marked `publish = false`.
- `Cargo.lock` is committed even though this is a binary, to keep the two targets reproducible.
- `rust/myRustSlintWasmHistory.txt.deprecated` is one of the author's old shell-history notes, kept
  beside the sources and tracked as a record of how the build was driven. Its commands are stale.
