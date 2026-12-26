//! Asks Windows for its current button style in the box that picks `dkong.zip`.
//! The build that checks the game also compiles the arcade machine it is
//! checked against.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "check")]
    original();
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|v| v == value);
    if is("CARGO_CFG_TARGET_ENV", "msvc") && is("CARGO_CFG_TARGET_OS", "windows") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' \
             version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}

#[cfg(feature = "check")]
fn original() {
    println!("cargo:rerun-if-changed=core");
    let mut core = cc::Build::new();
    core.include("core").opt_level(2).warnings(false).std("c11").define("DK_CHECK", None);
    for file in ["glue", "cpurt", "hw", "i8035", "discrete", "audio", "video"] {
        core.file(format!("core/{file}.c"));
    }
    let made = std::fs::read_dir("core/gen").into_iter().flatten().flatten().map(|f| f.path());
    let made: Vec<_> = made.filter(|f| f.extension().is_some_and(|e| e == "c")).collect();
    if !made.is_empty() {
        core.define("DK_RECOMPILED", None).files(made);
    }
    core.compile("dkong_core");
}
