use std::path::{Path, PathBuf};

fn find_quickjs_archive(build_dir: &Path) -> PathBuf {
    let dependency_out = build_dir.join("rquickjs-sys");
    let entries = std::fs::read_dir(&dependency_out)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", dependency_out.display()));

    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry.expect("cannot read rquickjs-sys build directory entry");
        let archive = entry.path().join("out").join("libquickjs.a");
        if archive.is_file() {
            candidates.push(archive);
        }
    }
    candidates.sort();

    candidates.into_iter().next().unwrap_or_else(|| {
        panic!(
            "could not find rquickjs-sys/out/libquickjs.a under {}",
            dependency_out.display()
        )
    })
}

fn main() {
    if !std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        return;
    }

    let out_dir = PathBuf::from(
        std::env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR to build scripts"),
    );

    // Compile the small Xlib macro shim and use exact archive paths in the final link command.
    cc::Build::new()
        .file("src/x11_helpers.c")
        .warnings(true)
        .cargo_metadata(false)
        .compile("frame_x11_helpers");
    println!("cargo:rerun-if-changed=src/x11_helpers.c");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_LINUX_WALLPAPER");

    let x11_archive = out_dir.join("libframe_x11_helpers.a");
    if !x11_archive.is_file() {
        panic!(
            "X11 helper archive was not generated at {}",
            x11_archive.display()
        );
    }
    println!("cargo:rustc-link-arg={}", x11_archive.display());

    if std::env::var_os("CARGO_FEATURE_LINUX_WALLPAPER").is_some() {
        // Cargo's build-script link metadata for this dependency has differed between linkers.
        // Resolve the exact rquickjs-sys archive produced for this build and place it after all
        // Rust rlibs; this avoids relying on -l search order and does not force whole-archive.
        let build_dir = out_dir.ancestors().nth(3).expect(
            "OUT_DIR has the standard Cargo target/<profile>/build/<crate>/<hash>/out layout",
        );
        let quickjs_archive = find_quickjs_archive(build_dir);
        println!(
            "cargo:warning=linking QuickJS archive {}",
            quickjs_archive.display()
        );
        println!("cargo:rustc-link-arg={}", quickjs_archive.display());
    }
}
