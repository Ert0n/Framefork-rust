fn main() {
    // Use the target OS instead of cfg-gating the cc reference so the build dependency remains
    // recognized on Windows builds while the Linux-only helper is still compiled conditionally.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        cc::Build::new()
            .file("src/x11_helpers.c")
            .warnings(true)
            .compile("frame_x11_helpers");
        println!("cargo:rerun-if-changed=src/x11_helpers.c");
    }
}
