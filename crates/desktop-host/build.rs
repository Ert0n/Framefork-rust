fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        cc::Build::new()
            .file("src/x11_helpers.c")
            .warnings(true)
            .compile("frame_x11_helpers");
        println!("cargo:rerun-if-changed=src/x11_helpers.c");

        // Explicitly propagate native static archives to the final executable. This avoids
        // relying on transitive native-link metadata from rquickjs-sys on strict linkers (LLD).
        println!("cargo:rustc-link-lib=static=frame_x11_helpers");
        println!("cargo:rustc-link-lib=static=quickjs");
    }
}
