use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use wasm_bindgen_cli_support::Bindgen;

use crate::{Result, unused};

const TARGET: &str = "wasm32-unknown-unknown";

/// What wasm-opt may use. These work in every browser we target. Do not switch to
/// `--all-features`: it writes files that current browsers refuse to load.
const BROWSER_FEATURES: [&str; 8] = [
    "--enable-bulk-memory",
    "--enable-bulk-memory-opt",
    "--enable-multivalue",
    "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int",
    "--enable-reference-types",
    "--enable-sign-ext",
    "--enable-simd",
];

pub fn build_all(root: &Path) -> Result<()> {
    let mut packages = Vec::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let entry = entry?;
        if entry.path().join("web/index.html").is_file() {
            packages.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    packages.sort();
    packages.iter().try_for_each(|package| build(root, package))
}

/// Compiles the crate, writes its JavaScript loader, copies its web/ folder and shrinks the result.
pub fn build(root: &Path, package: &str) -> Result<()> {
    let page = root.join("crates").join(package).join("web");
    if !page.join("index.html").is_file() {
        return Err(format!("{} is missing", page.join("index.html").display()).into());
    }

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(root)
        .args(["build", "--release", "--locked", "--target", TARGET])
        .args(["--package", package, "--lib"])
        .status()?;
    if !status.success() {
        return Err(format!("could not compile {package}").into());
    }

    let out = root.join("dist").join(package);
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    copy_folder(&page, &out)?;

    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |folder| root.join(folder));
    let compiled = target_dir
        .join(TARGET)
        .join("release")
        .join(format!("{package}.wasm"));
    let mut game = Bindgen::new()
        .input_path(compiled)
        .web(true)?
        .typescript(false)
        .omit_default_module_path(false)
        .generate_output()?;
    let emptied = unused::remove(game.wasm_mut());
    println!("dist/{package}: took out {emptied} large functions that the game never runs");
    game.emit(&out)?;

    let wasm = out.join(format!("{package}_bg.wasm"));
    shrink(root, &wasm)?;
    println!(
        "dist/{package}: {} KB of WebAssembly",
        fs::metadata(&wasm)?.len() / 1024
    );
    Ok(())
}

/// Runs wasm-opt, which `npm ci` in tests/web installs. Without it the game works but is larger.
fn shrink(root: &Path, wasm: &Path) -> Result<()> {
    let script: PathBuf = root.join("tests/web/node_modules/binaryen/bin/wasm-opt");
    if !script.is_file() {
        eprintln!(
            "note: wasm-opt not found, so the download is larger. Run `npm ci` in tests/web."
        );
        return Ok(());
    }
    let status = Command::new("node")
        .arg(script)
        // rustc has optimised already. Higher levels take minutes, and the download gets larger.
        .args(["-O1", "--strip-debug", "--strip-producers"])
        .args(BROWSER_FEATURES)
        .arg(wasm)
        .arg("-o")
        .arg(wasm)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err("wasm-opt failed".into())
    }
}

fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
