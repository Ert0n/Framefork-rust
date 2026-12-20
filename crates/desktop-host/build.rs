fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        let out_dir = std::env::var("OUT_DIR").expect("Cargo provides OUT_DIR to build scripts");

        // Compile the small Xlib macro shim, but take control of link ordering below. Arch's
        // LLD toolchain needs the native archives after Rust rlibs that reference their symbols.
        cc::Build::new()
            .file("src/x11_helpers.c")
            .warnings(true)
            .cargo_metadata(false)
            .compile("frame_x11_helpers");
        println!("cargo:rerun-if-changed=src/x11_helpers.c");
        println!("cargo:rerun-if-env-changed=CARGO_FEATURE_LINUX_WALLPAPER");
        println!("cargo:rustc-link-search=native={out_dir}");

        // These arguments are appended to the final executable/test link line, after dependent
        // Rust rlibs. Whole-archive ensures C/QuickJS symbols are not dropped by --as-needed.
        println!("cargo:rustc-link-arg=-Wl,--whole-archive");
        println!("cargo:rustc-link-arg=-lframe_x11_helpers");
        println!("cargo:rustc-link-arg=-Wl,--no-whole-archive");

        if std::env::var_os("CARGO_FEATURE_LINUX_WALLPAPER").is_some() {
            println!("cargo:rustc-link-arg=-Wl,--whole-archive");
            println!("cargo:rustc-link-arg=-lquickjs");
            println!("cargo:rustc-link-arg=-Wl,--no-whole-archive");
        }
    }
}
