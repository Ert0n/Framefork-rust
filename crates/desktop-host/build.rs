fn main() {
    #[cfg(target_os = "linux")]
    {
        cc::Build::new()
            .file("src/x11_helpers.c")
            .warnings(true)
            .compile("frame_x11_helpers");
        println!("cargo:rerun-if-changed=src/x11_helpers.c");
    }
}
