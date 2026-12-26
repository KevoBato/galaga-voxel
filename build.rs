//! Asks Windows for its current button style in the box that picks
//! `galaga.zip`. For checking, also compiles the old core.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|v| v == value);
    let msvc = is("CARGO_CFG_TARGET_ENV", "msvc");
    #[cfg(feature = "check")]
    compile_core(msvc);
    if msvc && is("CARGO_CFG_TARGET_OS", "windows") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' \
             version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}

#[cfg(feature = "check")]
fn compile_core(msvc: bool) {
    println!("cargo:rerun-if-changed=core");
    let mut core = cc::Build::new();
    core.include("core").opt_level(2).warnings(false).std("c11");
    for file in [
        "glue.c", "gfx/galaga.c", "emu/wsg.c", "emu/noise54.c", "sim/game.c", "sim/sim.c", "sim/main_run.c",
        "sim/sub_run.c", "sim/sub2_run.c", "sim/m51_run.c", "sim/m54_run.c",
    ] {
        core.file(format!("core/{file}"));
    }
    if msvc {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        core.flag(format!("/FI{folder}\\core\\compat.h"));
        core.define("_CRT_SECURE_NO_WARNINGS", None);
    }
    core.compile("galaga_core");
}
