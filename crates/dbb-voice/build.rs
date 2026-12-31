//! Ce qu'il faut au moteur pour se relier, puis pour s'ouvrir partout. DBB, lui, s'en passe.

use std::env;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_ENGINE").is_none() {
        return;
    }
    // Un Windows neuf n'a pas les bibliothèques C++ de Microsoft : elles vont dans le moteur.
    // Son C++ suit la même règle, dans `.cargo/config.toml`.
    static_vcruntime::metabuild();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        link_macos_version();
    }
}

/// Le moteur demande au système sa version. La fonction qui répond est dans le compilateur
/// d'Apple, et Rust ne la relie pas de lui-même : sans elle, le moteur ne se relie pas dès
/// qu'on vise un macOS plus ancien que celui qui compile.
fn link_macos_version() {
    let folder = Command::new("xcrun")
        .args(["clang", "--print-runtime-dir"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .expect("le dossier du compilateur d'Apple");
    println!("cargo:rustc-link-search=native={}", folder.trim());
    println!("cargo:rustc-link-lib=static:-bundle=clang_rt.osx");
}
