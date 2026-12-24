//! Project commands. Run `cargo xtask` for the list.

mod serve;
mod unused;
mod web;

use std::{env, error::Error, path::Path, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HELP: &str = "\
cargo xtask web [CRATE]           build one browser crate into dist/CRATE (default: wars_app)
cargo xtask web --all             build every crate that has a web/index.html
cargo xtask serve [CRATE] [PORT]  serve dist/CRATE on this computer (default port: 8080)";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask has no parent folder")?;
    match args {
        ["web"] => web::build(root, "wars_app"),
        ["web", "--all"] => web::build_all(root),
        ["web", package] => web::build(root, package),
        ["serve"] => serve::serve(&root.join("dist/wars_app"), 8080),
        ["serve", package] => serve::serve(&root.join("dist").join(package), 8080),
        ["serve", package, port] => serve::serve(&root.join("dist").join(package), port.parse()?),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}
