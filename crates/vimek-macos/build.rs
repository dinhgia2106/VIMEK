//! Compiles the thin Objective-C Apple SDK bridge when targeting macOS.
//! On non-macOS targets, this build script is a no-op so cross-platform unit tests run locally.

fn main() {
    let files = [
        "native/vimek_bridge.h",
        "native/app_tray.m",
        "native/event_tap.m",
        "native/ax_system.m",
        "native/popup.m",
        "native/net_security.m",
    ];
    for file in files {
        println!("cargo:rerun-if-changed={file}");
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    #[cfg(target_os = "macos")]
    {
        let mut build = cc::Build::new();
        build
            .file("native/app_tray.m")
            .file("native/event_tap.m")
            .file("native/ax_system.m")
            .file("native/popup.m")
            .file("native/net_security.m")
            .include("native")
            .flag("-fobjc-arc")
            .flag("-mmacosx-version-min=12.0")
            .warnings(true);
        build.compile("vimek_macos_native");

        for framework in [
            "Cocoa",
            "CoreGraphics",
            "CoreFoundation",
            "Carbon",
            "ApplicationServices",
            "AudioToolbox",
            "Security",
            "Foundation",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
