//! Compiles the C game core, and asks Windows for its current button style
//! in the box that picks `galaga.zip`.
fn main() {
    println!("cargo:rerun-if-changed=core");
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|v| v == value);
    let mut core = cc::Build::new();
    core.include("core").opt_level(2).warnings(false).std("c11");
    for file in [
        "glue.c", "gfx/galaga.c", "emu/wsg.c", "emu/noise54.c", "sim/game.c", "sim/sim.c", "sim/main_run.c",
        "sim/sub_run.c", "sim/sub2_run.c", "sim/m51_run.c", "sim/m54_run.c",
    ] {
        core.file(format!("core/{file}"));
    }
    let msvc = is("CARGO_CFG_TARGET_ENV", "msvc");
    if msvc {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        core.flag(format!("/FI{folder}\\core\\compat.h"));
        core.define("_CRT_SECURE_NO_WARNINGS", None);
    }
    core.compile("galaga_core");
    if msvc && is("CARGO_CFG_TARGET_OS", "windows") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' \
             version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
