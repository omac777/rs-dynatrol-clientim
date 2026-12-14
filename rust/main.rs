// SPDX-FileCopyrightText: Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-FileCopyrightText: Copyright (c) 2025 David Marceau
// SPDX-License-Identifier: MIT

//! Native binary entry point.
//!
//! The same `main` is reused by the WebAssembly build, so the real work lives in the
//! library crate and this binary only forwards to it.
//!
//! Derived from the upstream Slint web template, hence the joint copyright notice.

fn main() {
    if let Err(e) = dynatrol_clientim_lib::main() {
        eprintln!("rs-dynatrol-clientim: {e}");
        std::process::exit(1);
    }
}
