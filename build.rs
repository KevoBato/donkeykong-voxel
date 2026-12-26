//! Compiles the C game core, with the recompiled program if
//! `tools/recompile.py` has made it, and asks Windows for its current button
//! style in the box that picks `dkong.zip`.
fn main() {
    println!("cargo:rerun-if-changed=core");
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|v| v == value);
    let mut core = cc::Build::new();
    core.include("core").opt_level(2).warnings(false).std("c11");
    for file in ["glue", "cpurt", "hw", "i8035", "discrete", "audio", "video"] {
        core.file(format!("core/{file}.c"));
    }
    let made = std::fs::read_dir("core/gen").into_iter().flatten().flatten().map(|f| f.path());
    let made: Vec<_> = made.filter(|f| f.extension().is_some_and(|e| e == "c")).collect();
    // A public build must not have it: it comes from the ROM.
    if !made.is_empty() && std::env::var_os("DK_NO_RECOMPILED").is_none() {
        core.define("DK_RECOMPILED", None).files(made);
    }
    println!("cargo:rerun-if-env-changed=DK_NO_RECOMPILED");
    let msvc = is("CARGO_CFG_TARGET_ENV", "msvc");
    core.compile("dkong_core");
    if msvc && is("CARGO_CFG_TARGET_OS", "windows") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' \
             version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
