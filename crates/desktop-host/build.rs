fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        let out_dir = std::env::var("OUT_DIR").expect("Cargo provides OUT_DIR to build scripts");

        // Compile the small Xlib macro shim, and take control of link ordering. Arch's LLD
        // requires native archives after Rust rlibs that reference their symbols.
        cc::Build::new()
            .file("src/x11_helpers.c")
            .warnings(true)
            .cargo_metadata(false)
            .compile("frame_x11_helpers");
        println!("cargo:rerun-if-changed=src/x11_helpers.c");
        println!("cargo:rerun-if-env-changed=CARGO_FEATURE_LINUX_WALLPAPER");
        println!("cargo:rustc-link-search=native={out_dir}");

        // Append normal static library references after dependent Rust rlibs. Do not use
        // whole-archive: rquickjs-sys already bundles some QuickJS objects into its rlib.
        println!("cargo:rustc-link-arg=-lframe_x11_helpers");
        if std::env::var_os("CARGO_FEATURE_LINUX_WALLPAPER").is_some() {
            // rustc's link command switches back to -Bdynamic before its final link args.
            // Force the QuickJS archive to be searched statically, then restore dynamic mode.
            println!("cargo:rustc-link-arg=-Wl,-Bstatic");
            println!("cargo:rustc-link-arg=-lquickjs");
            println!("cargo:rustc-link-arg=-Wl,-Bdynamic");
        }
    }
}
