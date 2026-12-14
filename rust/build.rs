use std::hash::{Hash, Hasher};
use std::process::Command;

/// Build version, printed on every log line as `[b...]`.
///
/// A page reload in Falkon's QtWebEngine hands back the same live module rather than a new
/// instance, so a log captured after a "reload" can describe a binary that is no longer on disk.
/// That happened here: the rendering notifier had been deleted from source, which pins the render
/// counter to zero, yet a supposedly fresh run logged it climbing to 500.
///
/// Two identities are used. This is the source-side one, the commit the build came from. The page
/// separately hashes the wasm bytes it fetched, which is the binary-side one. They catch different
/// faults: a stale commit means the browser is running an old module instance, while a wasm hash
/// that does not match `sha256sum` on disk means the server or cache delivered an outdated file.
///
/// Uncommitted work gets a `-d<h>` suffix derived from the source bytes. Without it, two different
/// dirty states would print the same version, which is precisely the ambiguity that invalidates a
/// measurement.
fn version() -> String {
    match git_commit() {
        Some(commit) if !dirty() => commit,
        Some(commit) => format!("{commit}-d{}", source_hash()),
        // No repository or no commits yet: fall back to hashing the sources, which still names the
        // code and stays stable between identical builds.
        None => format!("s{}", source_hash()),
    }
}

/// Short HEAD commit, or `None` when git cannot answer.
fn git_commit() -> Option<String> {
    let out = git(&["rev-parse", "--short=7", "HEAD"])?;
    let s = out.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// True when tracked content relevant to the build differs from HEAD.
fn dirty() -> bool {
    match git(&[
        "status",
        "--porcelain",
        "--",
        "dynatrol-clientim-lib.rs",
        "main.rs",
        "index.html",
        "build.rs",
        "Cargo.toml",
        "../ui",
    ]) {
        Some(status) => !status.trim().is_empty(),
        // If git cannot say, assume dirty: an over-specific version is harmless, a
        // under-specific one silently merges two different builds.
        None => true,
    }
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    if out.status.success() {
        String::from_utf8(out.stdout).ok()
    } else {
        None
    }
}

/// Hash of the inputs that produce the UI, so an uncommitted state still has a distinct name.
fn source_hash() -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for path in [
        "../ui/dynatrol-clientim.slint",
        "dynatrol-clientim-lib.rs",
        "main.rs",
        "index.html",
        "Cargo.toml",
    ] {
        match std::fs::read(path) {
            Ok(bytes) => bytes.hash(&mut hasher),
            // A missing input still has to change the hash, otherwise a renamed file would look
            // like an unchanged build.
            Err(_) => path.hash(&mut hasher),
        }
    }
    format!("{:08x}", (hasher.finish() & 0xffff_ffff) as u32)
}

/// Ask cargo to rerun the build script when HEAD moves, not only when a file is edited.
///
/// Otherwise a commit would leave the embedded version stale, and the version would stop meaning
/// what it claims to mean.
fn watch_head() {
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-changed=../.git/packed-refs");
    if let Ok(head) = std::fs::read_to_string("../.git/HEAD") {
        if let Some(r) = head.trim().strip_prefix("ref: ") {
            println!("cargo:rerun-if-changed=../.git/{r}");
        }
    }
}

fn main() {
    println!("cargo:rustc-env=DMA_BUILD={}", version());
    watch_head();
    println!("cargo:rerun-if-changed=../ui/dynatrol-clientim.slint");
    println!("cargo:rerun-if-changed=dynatrol-clientim-lib.rs");
    println!("cargo:rerun-if-changed=main.rs");
    println!("cargo:rerun-if-changed=index.html");
    println!("cargo:rerun-if-changed=Cargo.toml");
    slint_build::compile("../ui/dynatrol-clientim.slint").unwrap();
}
