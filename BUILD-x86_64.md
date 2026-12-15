# x86_64 Build Report: native + WebAssembly

Date: 2026-12-15 (local -05:00)
Source: <https://github.com/omac777/rs-dynatrol-clientim> @ `9803828`
Commit date: 2026-12-14T23:06:59-05:00 ("Record that the native app works on both Fedora 45 machines")
Working tree at build time: clean (`git status --porcelain` empty for all build inputs)
Both artifacts embed the build stamp `9803828`, so both are traceable to that commit.

Scope: the two builds are documented in §4 and §5. §8 records the runtime verification that was
done afterwards, which supersedes the original "build only" scope of this document.

---

## 1. Host and build container

| Item | Value |
| --- | --- |
| Machine | LENOVO 11DT0072US (ThinkCentre) |
| CPU | Intel Core i7-10700T @ 2.00GHz, 8c/16t |
| Memory | 15.3 GiB |
| Host OS | Fedora Linux 45 |
| Build container | Toolbox / Toolbx (`fedora-toolbox-45`), engine podman 6.2.1, rootless |
| Container `PRETTY_NAME` | Fedora Linux 45 (Toolbx Container Image) |
| `VERSION_ID` | 45 |
| `uname -m` | x86_64 |

`/home` is a symlink to `/var/home` inside the container, so `~/wild`, `~/mitts` and
`~/.cargo` resolve identically under either spelling.

Only `x86_64-unknown-linux-gnu` and `wasm32-unknown-unknown` were built. No cross target
(riscv64, aarch64) was attempted.

---

## 2. CLI tool versions used

Crate/library dependencies are deliberately excluded per the scope of this report; the table
covers the command-line tools that drove the two builds.

| Tool | Version | Role |
| --- | --- | --- |
| `mitts` | 0.5.24 (`5f61c1466`) | Native build driver (cache + job planner) |
| `wild` | 0.11.0 non-git-build | Native linker (the actual linker) |
| `rustc` (nightly) | 1.102.0-nightly (`995a63205` 2026-12-14) | Compiler, both targets |
| `rustc` (container default) | 1.102.0-nightly (`65ce8611f` 2026-11-18) | Stale default, see gotcha in §6 |
| `cargo` (nightly) | 1.102.0-nightly (`7eba9fe95` 2026-12-11) | Driven by wasm-pack |
| `rustup` | 1.29.3 (`edbc831ce` 2026-11-02) | Toolchain + target management |
| `clang` | 23.1.6 (Fedora 23.1.6-1.fc45) | Linker driver for native |
| `gcc` | 16.2.1 20261029 (Red Hat 16.2.1-3) | C compilation for build scripts |
| `g++` | 16.2.1 20261029 (Red Hat 16.2.1-3) | C++ (Skia path) |
| `ld.lld` | 23.1.6 | Available, not used |
| `ld` (GNU binutils) | 2.47.20260726 | Present as the GNU fallback |
| `ar` (GNU binutils) | 2.47.20260726 | Archive tool |
| `make` | GNU Make 4.4.1 | Build helper |
| `cmake` | 4.3.0 | Native build of C/C++ deps |
| `ninja` | 1.13.2 | CMake generator |
| `pkg-config` | 2.5.1 | Dev-library discovery |
| `git` | 2.56.1 | Clone + `build.rs` version stamp |
| `wasm-pack` | 0.15.1 | WebAssembly build orchestrator |
| `wasm-bindgen` (CLI) | 0.2.130 | JS shim + `.d.ts` generation |
| `python3` | 3.15.2 | Used only for artifact inspection |

Per standing preference, **clang is the primary compiler/linker driver** while the GNU
toolchain is installed alongside it. `build.rs` derives `DMA_BUILD` from `git rev-parse`,
which is why `git` must be on PATH.

---

## 3. Fedora 45 packages installed for these builds

The toolbox started bare: no C compiler, no linker, no `make`, no `pkg-config`, and zero
`-devel` headers. Installed with `sudo dnf install -y`:

**Compilers and build tooling**

    clang lld llvm gcc gcc-c++ binutils make cmake ninja-build pkgconf-pkg-config perl

**libclang for bindgen** (needed by `skia-bindings`, which uses bindgen + cc + CMake)

    clang-devel llvm-devel

**Native graphics / font / windowing dev headers** (Slint 1.19 native backends: winit, glutin,
wayland/x11, EGL/GL, and the font stack)

    fontconfig-devel freetype-devel expat-devel zlib-devel bzip2-devel
    libX11-devel libXcursor-devel libXrandr-devel libXi-devel libXxf86vm-devel
    libxkbcommon-devel wayland-devel wayland-protocols-devel
    mesa-libGL-devel mesa-libEGL-devel libdrm-devel libglvnd-devel

Post-install check: `pkg-config --exists` returned success for `fontconfig`, `freetype2`,
`expat`, `x11`, `wayland-client`, `libdrm`, `egl`, and `gl`.

**Rust targets**

    rustup target add wasm32-unknown-unknown   # for the nightly in use

**Standalone CLI binaries placed in `~/.cargo/bin`**

- `wasm-bindgen` 0.2.130, from the official prebuilt
  `wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz` release asset
- `wasm-pack` 0.15.1, from the official prebuilt
  `wasm-pack-v0.15.1-x86_64-unknown-linux-musl.tar.gz` release asset

Both prebuilt archives were chosen over a source install so the link step stays on the host
toolchain and the install is fast and reproducible.

---

## 4. Native application target (x86_64)

### Invocation

Run from the crate directory, not the repository root:

```sh
cd /var/home/cissy/thinkcenter-vibe-jcode/rs-dynatrol-clientim/rust
mitts +nightly build --release
```

That is the complete command. No `--target` is required, because
`x86_64-unknown-linux-gnu` is the host triple. No linker flags are required either, because
`~/.cargo/config.toml` already supplies them:

```toml
[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=--ld-path=wild"]
```

`mitts` reports the resolved linker pair in its summary, which is the confirmation that both
preferences took effect:

```
toolchain: rustc 1.102.0-nightly (995a63205 2026-12-14) · nightly-x86_64-unknown-linux-gnu
linker: clang (clang version 23.1.6 (Fedora 23.1.6-1.fc45)) with wild (Wild 0.11.0 non-git-build (compatible with GNU linkers))
```

### Result

```
[mitts::stats] compiled=499 cached=0 tainted=0 total=499
release profile completed in 139.10s (499 compiled)
real  2m19.131s
user  16m21.853s
sys   0m44.271s
```

Exit status 0. The 499-unit count reflects a full rebuild, since the toolchain update
invalidated every cached unit.

| Artifact | Path | Bytes |
| --- | --- | --- |
| Native executable | `rust/target/release/rs-dynatrol-clientim` | 36,072,800 |
| Shared library (cdylib) | `rust/target/release/libdynatrol_clientim_lib.so` | 17,774,416 |

`file` on the executable:

```
ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), dynamically linked,
interpreter /lib64/ld-linux-x86-64.so.2, for GNU/Linux 3.2.0, with debug_info, not stripped
```

SHA-256 of the native executable:

```
a3a37fa0f44da6c47c00ea33b96ea3e3f766ba5f38978193cf64e96931f78427  rust/target/release/rs-dynatrol-clientim
```

Link time was 0.14s across 2 linking units, which is the point of routing the link through
`wild` rather than `ld` or `ld.lld`.

---

## 5. WebAssembly application target

### Invocation

```sh
cd /var/home/cissy/thinkcenter-vibe-jcode/rs-dynatrol-clientim/rust
RUSTUP_TOOLCHAIN=nightly wasm-pack build --release --target web -- --locked
```

`mitts` is intentionally not used here. It does not emit the `cdylib` wasm module that
`wasm-bindgen` needs to generate bindings: `--lib --crate-type cdylib` reports a successful
build yet leaves no `.wasm` for the cdylib in `target/wasm32-unknown-unknown/release/`, only
the `.rlib` and the `[[bin]]` module. `wasm-pack` is the tool the repository documents, and it
drives `cargo` directly.

Flag rationale:

- `--target web` produces the ES-module bindings that `rust/index.html` imports, and matches the
  generated bindings path the page expects at `rust/pkg/`.
- `RUSTUP_TOOLCHAIN=nightly` forces the updated nightly. See the gotcha in §6. This matters, it
  is not cosmetic.
- `-- --locked` passes `--locked` through to the underlying `cargo build`, honoring the
  repository's `Cargo.lock`.

`wasm-opt` is disabled for the release profile by the repository itself, via
`[package.metadata.wasm-pack.profile.release] wasm-opt = false`, because prebuilt `wasm-opt`
binaries are not published for every host. On this x86_64 host it could be re-enabled, which
would shrink the module at the cost of an extra tool.

### Result

```
Finished `release` profile [optimized] target(s) in 1m 07s
[INFO]: Done in 1m 08s
[INFO]: Your wasm pkg is ready to publish at .../rs-dynatrol-clientim/rust/pkg
```

Exit status 0.

| Artifact | Path | Bytes |
| --- | --- | --- |
| Wasm module | `rust/pkg/dynatrol_clientim_lib_bg.wasm` | 7,211,821 |
| JS glue | `rust/pkg/dynatrol_clientim_lib.js` | 102,369 |
| Type declarations | `rust/pkg/dynatrol_clientim_lib.d.ts` | 5,191 |
| Module type declarations | `rust/pkg/dynatrol_clientim_lib_bg.wasm.d.ts` | 4,175 |
| npm package manifest | `rust/pkg/package.json` | 388 |

SHA-256 of the wasm module:

```
d31827a8dc68537d956d7ba12e6ddd0b32247833dc14116c7c3adea4d484c511  rust/pkg/dynatrol_clientim_lib_bg.wasm
```

The module's `producers` custom section independently confirms the toolchain that built it:

```
language     Rust
processed-by rustc 1.102.0-nightly (995a63205 2026-12-14)
processed-by walrus 0.27.3
processed-by wasm-bindgen 0.2.130 (c93b8ae84)
```

`rust/pkg/` is gitignored by the repository (`.gitignore` lists `rust/pkg/`, `rust/pkg-sam/`,
`target/`, and `pkg/`), so the artifacts are build output, not committed sources.

---

## 6. Gotchas found while building

### The container's default toolchain is stale, and `wasm-pack` ignores `+toolchain`

`rustup default` in this toolbox is `nightly-2026-11-19-x86_64-unknown-linux-gnu`, which is
`rustc 1.102.0-nightly (65ce8611f 2026-11-18)`.

`mitts +nightly build` honors `+nightly` and uses the current nightly. `wasm-pack` has no
`+toolchain` argument at all, so it silently falls back to the default. The first `wasm-pack`
run here finished in 0.19s and stamped its module with the 2026-11-18 rustc, i.e. it had not
used the updated toolchain. Setting `RUSTUP_TOOLCHAIN=nightly` fixed it; the rebuilt module
stamps 2026-12-14 and its size changed from 7,220,800 to 7,211,821 bytes.

The reliable rule for this repo: **export `RUSTUP_TOOLCHAIN` rather than passing `+nightly`**
when invoking `wasm-pack`.

A second symptom of the same trap: an incremental `wasm-pack` run after changing only the
toolchain can still report success without recompiling, so a fast "Done in 0.76s" is a signal to
check the `producers` section rather than a result to trust.

### `mitts` will not produce the wasm cdylib

As noted in §5. `mitts` also documents that `cdylib`, `dylib`, and `staticlib` units are never
cached, so they rebuild every time even when everything else is a cache hit.

### A stale registry cache can block `cargo tree --offline`

`cargo tree --offline -i skia-safe` fails with `no match for argument chrono` because the local
index cached an older `chrono`. This does not affect the online builds in §4 and §5; it only
means offline graph queries need `cargo update` of the index first.

---

## 7. Reproducing from scratch

```sh
# 1. Toolchain and targets
rustup update nightly
rustup target add wasm32-unknown-unknown --toolchain nightly

# 2. Native, via mitts with clang + wild from ~/.cargo/config.toml
cd /var/home/cissy/thinkcenter-vibe-jcode/rs-dynatrol-clientim/rust
mitts +nightly clean
mitts +nightly build --release

# 3. WebAssembly, via wasm-pack on the same nightly
rm -rf target/wasm32-unknown-unknown pkg
RUSTUP_TOOLCHAIN=nightly wasm-pack build --release --target web -- --locked

# 4. Confirm the wasm really came from the current nightly
python3 -c "print(open('pkg/dynatrol_clientim_lib_bg.wasm','rb').read().find(b'995a63205') != -1)"
```

Step 4 should print `True`. If it prints `False`, the build used the stale default toolchain.

---

## 8. Runtime verification of the WebAssembly build

The wasm module built in §5 (`d31827a8`, 7,211,821 bytes) was served from the crate directory and
loaded in a real browser. The native binary in §4 was confirmed working separately by the author
on both Fedora 45 machines, see commit `9803828`.

### Serving it

The repository ships no wasm dev server that works here, so a 20-line stdlib server was used
outside the repo at `../serve-wasm.py`. It exists only to add the one header the module needs:

    Content-Type: application/wasm

Python's `http.server` serves `.wasm` as `application/octet-stream`, which makes
`WebAssembly.instantiateStreaming` reject the module. It also sets `Cache-Control: no-store` on
`.wasm`, `.js` and `.html`, because a cached module silently invalidates every measurement taken
against it. Run it from `rust/`:

    python3 ../serve-wasm.py --port 8000 --bind 127.0.0.1 .

The page prints its own module hash as `[m........]` in the diagnostics overlay, so a screenshot
is self-identifying. `?diag=1` shows the overlay; `d` toggles it.

### Turning the diagnostics off

The overlay was marked `TEMPORARY DIAGNOSTIC` throughout and was covering the scene. With the wasm
build now confirmed working, it is hidden by default rather than deleted, so the instrumentation is
still available if a browser-specific problem reappears. Changes are confined to `rust/index.html`
and need no rebuild, because the overlay is host-page code, not Slint:

| Control | Effect |
| --- | --- |
| (default) | Overlay hidden |
| `d` | Toggle the overlay for the rest of the session |
| `?diag=1` | Start with the overlay visible; combines with the existing `?nowrap` |

Collection continues while hidden, so pressing `d` mid-session restores recent history instead of
an empty panel. `paint()` returns early when hidden, so the DOM write is skipped.

The `Toggle Blinking` and `fullscreen toggle` buttons are **not** diagnostics and were left alone.
They are Slint elements (`ui/dynatrol-clientim.slint:297` and `:309`). The whole application UI is
rendered into the single canvas by Slint's web backend; the only DOM on the page is the test
harness (`#spinner`, `#canvas`, `#dbg`, `#nudge`). That is why this toggle has to live in the page
script and cannot be expressed in `.slint`.

Verified with a jsdom harness driving the real inline script: 12 assertions covering the default
hidden state, both `d` transitions, history retention across a hide, `?diag=1`, `?diag=0`, and
`?nowrap&diag=1`, plus a regression check that `n` still nudges. `node --check` passes on the
extracted script.

### Result: works on Chromium

| Item | Value |
| --- | --- |
| Browser | Chromium 157.0.8103.78, Flathub flatpak `org.chromium.Chromium`, branch `stable`, system install |
| Not | the Fedora `chromium` RPM, which is not installed (`rpm -q chromium` is empty) |
| URL | `http://127.0.0.1:8000/` |
| Module tag | `[md31827a8]`, matching `sha256sum pkg/dynatrol_clientim_lib_bg.wasm` |
| URL, also verified | `https://davidmarceau.ca/hidden/rs-dynatrol-clientim/rust/index.html`, the author's web server. The served module matched the local file byte for byte (`d31827a8`, 7,211,821 bytes), and that server already sends `application/wasm`, so the MIME gotcha under *Serving it* did not apply there. |
| Outcome | Renders correctly. Fullscreen enter/exit, `Toggle Blinking`, and door indicators all behave as on native. |

Evidence, in `docs-evidence/`:

| File | Shows |
| --- | --- |
| `chromium-x86_64-wasm-working-2026-12-15.png` | First success capture, telemetry overlay visible |
| `chromium-x86_64-wasm-diags-on-2026-12-15.png` | `?diag=1`, overlay shown after interaction |
| `chromium-x86_64-wasm-diags-off-2026-12-15.png` | Same URL, overlay hidden by pressing `d` |
| `ab-chromium-vs-firefox-remote-2026-12-15.png` | Side by side on the deployed site after the CSS fix below: Chromium correct, Firefox still wrong |
| `firefox-remote-100pct-zoom-2026-12-15.png` | Firefox on the deployed site with its per-site zoom corrected to 100% |
| `firefox-remote-telemetry-2026-12-15.png` | The Firefox overlay readout behind the Firefox subsection below |

### Deploying to a real web server needs one CSS override

The first deployment to a real web server rendered in Chromium at the wrong size: the UI came in far
narrower than the pane, with a horizontal scrollbar under it. It was not a wasm problem, and the
Chromium confirmation above did not cover it, because that page was served bare from `rust/`.

`index.html` links Slint's shared demo stylesheet:

```html
<link rel="stylesheet" href="https://slint.dev/css/demos-v1.css">
```

That sheet carries its own layout rules, including:

```css
body { max-width: 1100px; min-height: 100vh; text-align: center; }
```

The page's own `html, body { height: 100% }` rule sets neither `max-width` nor `min-height`, so nothing
overrode the sheet. `#canvas` is sized from the body box, and the body box was capped at 1100 CSS px
wide no matter how wide the window was. The fix is now in `rust/index.html`, and it also makes `body`
the positioned ancestor so `#canvas` sizes to the body box rather than the viewport:

```css
html,
body {
  margin: 0;
  padding: 0;
  height: 100%;
  overflow: hidden;
  background: #101010;
  position: relative;
  max-width: none;
  min-height: 0;
}
```

After this, Chromium on the deployed site is fully confirmed: full pane width, no scrollbars, overlay
hidden by default and toggled with `d`.

### The sizing invariant holds on Chromium

`SIZING-AND-HITTESTING-SAM.md` §(a) requires the backing buffer to equal the rendered CSS box
times the device pixel ratio. The Chromium telemetry satisfies it exactly in both layout modes:

| Mode | box (CSS px) | dpr | expected `box x dpr` | actual buffer | `box/buf` | `1/dpr` |
| --- | --- | --- | --- | --- | --- | --- |
| `fit=contain` | 1756x988 | 1.09375 | 1921x1081 | 1921x1081 | 0.914, 0.914 | 0.9143 |
| `fit=fill` | 1757x837 | 1.09375 | 1922x915 | 1922x915 | 0.914, 0.915 | 0.9143 |

One fullscreen row reads `buf=1921x1046` against `box=1756x988`, which does not match. That row is
mid-transition: 1046 corresponds to the taller pre-fullscreen box, and the following
`fullscreenchange+600` row settles to the correct 1921x1081. It is a snapshot taken during the
resize, not a violation.

### Reading the telemetry correctly

The overlay exposes two unrelated frame counters, and confusing them produces false conclusions:

- `PULSE raf=` is the **page's own** free-running `requestAnimationFrame` loop
  (`index.html`, `let frames = 0`). It only proves the browser compositor is alive. It says
  nothing about Slint.
- `raf=req/fired/cancel/pend` is a **wrapper around `requestAnimationFrame`** and therefore counts
  what **Slint/winit** requests. This is the measure of the app.
- `draws=` counts `drawArrays`/`drawElements` calls on the captured GL context, so it measures
  geometry actually submitted.

**A frozen `draws=` is not by itself evidence of a stall.** An idle scene legitimately stops
requesting frames, and the last two polls of the first Chromium capture show exactly that: `draws`
flat at 72798 while the page counter climbs 2494 to 2614. The discriminator is the request ratio:

| Capture | `req/fired` | Interpretation |
| --- | --- | --- |
| Chromium | 1397/1391, later 535/532 | Slint drove real frames, then went idle cleanly |
| Firefox, early capture | 2/1 | Sampled in a hidden tab, so throttling explains it; see below |
| Firefox, deployed capture | 3/2 with `draws=98` | Slint requested frames and drew a full scene in each |

While active, Chromium submits a constant ~50 draw calls per fired frame (3250 draws over 65
frames), which is the whole scene repainting each frame.

### Firefox: a measured browser-side mismatch

Firefox was reinstalled in the container (`firefox` 162.0, RPM from the Fedora updates repository) to
settle the question this section previously left open. The wasm artifact was not rebuilt for it:
Firefox runs the same `d31827a8` bytes Chromium runs successfully, verified by SHA-256 against the
served copy, on the same host page, the same server, and the same `application/wasm` response. Firefox
still does not render the app correctly, and the overlay now says why, in numbers.

The finding is a contradiction inside Firefox itself. Read from the live page on the deployed site:

| | Chromium (works) | Firefox (does not) |
| --- | --- | --- |
| CSS box / inner window reported by the page | `1757x837` | `1760x873` |
| `devicePixelRatio` reported by the page | `1.09375` | `2` |
| Canvas backing buffer, read from the element | `1922x915` | `1920x952` |
| `box x dpr` | `1921x915`, matches the buffer | `3520x1746`, the buffer is not that |

The invariant from section (a) of `SIZING-AND-HITTESTING-SAM.md` is `buffer == box * devicePixelRatio`.
Chromium honours it exactly. Firefox reports a device pixel ratio of 2 while handing out a backing
buffer of 1920x952 for a 1760x873 CSS box, which is a ratio of about 1.09, not 2. Firefox's compositor
appears to be delivering a buffer sized for a ratio it no longer claims, while the page is still told
the ratio is 2.

That one mismatch accounts for the picture. Slint reads `devicePixelRatio` as 2, so it lays the UI out
for a surface twice as large as the pixels it will actually get, and renders into a 1920 wide backing
store at a 1:1 pixel scale. The content lands at roughly half the CSS width Firefox gave it, and is
displayed at its physical pixel dimensions instead of its CSS dimensions, so the UI reads as a narrow
clipped panel with dead space beside it.

**The app is running normally inside Firefox**, so this is not the frame starvation the earlier
capture suggested:

```
raf = 3 / 2 / c1 / p1      draws = 98        size = 1920 x 952
```

Two fired callbacks producing about 49 draws each matches Chromium's steady ~50 draw calls per frame
while a scene is animating, so Slint submits a full scene in every frame Firefox delivers. The GL
context reads `ok`, not `lost`. The page's independent browser loop counter keeps climbing, so the
browser is producing frames. The `p1` (pending 1) is an artifact of the instrumentation rather than a
stalled frame: in `rust/index.html`, `cancelAnimationFrame` increments `cancel` but never decrements
`pend`, so a single cancelled hand-off leaves a permanent `p1` on the display.

**Zoom was a red herring, but a real one.** Firefox had a per-site zoom of 160% remembered for
`davidmarceau.ca` in `content-prefs.sqlite` against origin id 11. 160% is not on Firefox's Ctrl+Plus
keyboard ladder (110, 120, 140, 150, 170, 180, 200, 250), but it is reachable by Ctrl+scroll, whose
continuous steps are `1.1 * 1.05^n`. The 1760 CSS box at 160% zoom divides out to exactly 1100, which
is the `slint.dev` stylesheet's `max-width` from two subsections back: a body capped at 1100 px viewed
at 160% zoom is precisely what that measurement looks like. Clearing the zoom to 100% is necessary,
and was not sufficient. Firefox still reports DPR 2 against a 1.09 buffer.

**How this differs from the earlier Firefox capture.** The first one, kept as
`firefox-x86_64-wasm-unconfirmed-2026-12-15.png`, showed `req/fired` 2/1 and `draws=50` frozen, and was
deliberately not treated as evidence. Two of its three polls fell inside a `hidden=true` window (t37.03
to t42.25), and a background tab throttles `requestAnimationFrame` to roughly zero, so a frozen
`draws=` there is expected rather than diagnostic. Its geometry did not add up either: a 1920 wide
buffer at `dpr=2.4` implies an 800 px CSS box, but the overlay reported 1472, which is the same zoom
confusion as above. The deployed capture replaces it: the tab was focused, the zoom was corrected
first, and `3/2` with 98 draws is internally consistent.

**Where the boundary sits.** This is recorded as a Firefox-side sizing discrepancy, not as an app
defect. The evidence for that framing is that identical bytes, an identical host page, an identical
server and an identical response render correctly in Chromium, and that Firefox's own reported numbers
disagree with each other. What remains unexplained is why Firefox's reported `devicePixelRatio` and the
buffer it delivers disagree in this Wayland session, which is a Firefox investigation rather than a
change to this repo. Until that is settled, Chromium is the confirmed browser for the wasm build and
Firefox is not working, with the reason measured rather than assumed.

Firefox was removed from the container once the measurement was taken, so the container is back to the
toolchain plus `node` it was built with. `~/.mozilla` and `~/.cache/mozilla` were left in place: they
are host owned data under `/var/home/cissy`, not container state, and removing them would have deleted
the author's real Firefox profile.
