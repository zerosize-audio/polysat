//! `cargo xtask bundle --release` builds the plugin into `target/bundled`, and `bundle-universal`
//! builds it for both kinds of Mac.
//!
//! nice-plug-xtask's own `main` takes the outermost `Cargo.toml` for the workspace, which here is
//! the library's.

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod au;

use std::path::{Path, PathBuf};

use nice_plug_xtask::{Result, build, bundle};

const PACKAGE: &str = "polysat-plugin";
const USAGE: &str = "cargo xtask bundle|bundle-universal [options of cargo build]";

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask is in the workspace");
    std::env::set_current_dir(root)?;
    let mut args = std::env::args().skip(1);
    let command = args.next();
    let args: Vec<String> = args.collect();
    let is_universal = match command.as_deref() {
        Some("bundle") => false,
        Some("bundle-universal") => true,
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    let packages = [PACKAGE.to_owned()];
    if is_universal {
        for target in ["x86_64-apple-darwin", "aarch64-apple-darwin"] {
            build(&packages, &[args.as_slice(), &[format!("--target={target}")]].concat())?;
        }
    } else {
        build(&packages, &args)?;
    }
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    bundle(&target, PACKAGE, &args, is_universal)?;
    #[cfg(target_os = "macos")]
    au::write()?;
    Ok(())
}
