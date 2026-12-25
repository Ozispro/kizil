// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
include!("gec.rs");
fn main() {
    println!("cargo:rerun-if-changed=gec.rs");
    lazy("cargo:rustc-link-arg-examples")
}
