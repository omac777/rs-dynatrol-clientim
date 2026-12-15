# x86_64 Build Report: native + WebAssembly

Date: 2026-12-15 (local -05:00)
Source: <https://github.com/omac777/rs-dynatrol-clientim> @ `9803828`
Commit date: 2026-12-14T23:06:59-05:00 ("Record that the native app works on both Fedora 45 machines")
Working tree at build time: clean (`git status --porcelain` empty for all build inputs)
Both artifacts embed the build stamp `9803828`, so both are traceable to that commit.

Scope of this document: **build only**. Neither artifact was executed, and no tests were run.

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
