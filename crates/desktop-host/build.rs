fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        cc::Build::new()
            .file("src/x11_helpers.c")
            .warnings(true)
            .compile("frame_x11_helpers");
        println!("cargo:rerun-if-changed=src/x11_helpers.c");
        println!("cargo:rustc-link-lib=static=frame_x11_helpers");

        // QuickJS is only a dependency of the optional Linux scene runner, not of the
        // standalone X11 host library/tests. Propagate its archive only when that feature
        // is enabled, otherwise host-only tests have no rquickjs native search path.
        if std::env::var_os("CARGO_FEATURE_LINUX_WALLPAPER").is_some() {
            println!("cargo:rustc-link-lib=static=quickjs");
        }
    }
}
