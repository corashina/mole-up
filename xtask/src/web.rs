use std::{fs, path::Path, process::Command};

use wasm_bindgen_cli_support::Bindgen;

use crate::{Result, unused};

const TARGET: &str = "wasm32-unknown-unknown";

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

/// Compiles the crate, writes its JavaScript loader and copies its web/ folder.
///
/// There is no wasm-opt after this. It took 15 seconds, made the download 1% smaller and the game no
/// faster.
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
        // The names of functions are a quarter of the file. Keep them to read a profile or an error.
        .remove_name_section(true)
        .remove_producers_section(true)
        .generate_output()?;
    let emptied = unused::remove(game.wasm_mut());
    println!("dist/{package}: took out {emptied} large functions that the game never runs");
    game.emit(&out)?;

    let wasm = out.join(format!("{package}_bg.wasm"));
    println!(
        "dist/{package}: {} KB of WebAssembly",
        fs::metadata(&wasm)?.len() / 1024
    );
    Ok(())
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
