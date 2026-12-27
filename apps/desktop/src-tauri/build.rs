fn main() {
    // The unoptimized embedded-catalog deserializers need more than the PE
    // linker's small default main-thread stack. Scope this to the tested GNU
    // debug executable; release artifacts and other toolchains stay unchanged.
    if std::env::var("PROFILE").as_deref() == Ok("debug")
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        println!("cargo:rustc-link-arg=--stack=8388608");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=windows-app-manifest.xml");
        let windows = tauri_build::WindowsAttributes::new()
            .app_manifest(include_str!("windows-app-manifest.xml"));
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
            .expect("failed to run Tauri build script");
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            // Tauri links its generated resource object to bins only. The lib
            // unit-test harness opts into that same object with a cfg(test) link.
            let out_dir = std::env::var("OUT_DIR").expect("missing Cargo OUT_DIR");
            println!("cargo:rustc-link-search=native={out_dir}");
        }
    } else {
        tauri_build::build()
    }
}
