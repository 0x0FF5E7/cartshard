//! Puts the icon in the `.exe`, where Windows looks for it. On any other target, it does nothing.

use std::error::Error;
use std::process::Command;
use std::{env, fs, path::Path};

const ICON: &str = "../../assets/cartshard.ico";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    // The tool comes with the linker of this target. See packaging/build.sh.
    if env::var("TARGET")? != "x86_64-pc-windows-gnu" {
        return Ok(());
    }
    let out = env::var("OUT_DIR")?;
    let (script, object) = (
        Path::new(&out).join("icon.rc"),
        Path::new(&out).join("icon.o"),
    );
    let icon = fs::canonicalize(ICON)?;
    fs::write(&script, format!("1 ICON \"{}\"\n", icon.display()))?;
    let made = Command::new("x86_64-w64-mingw32-windres")
        .arg(&script)
        .arg(&object)
        .status()?;
    if !made.success() {
        return Err("windres could not make the icon".into());
    }
    println!("cargo:rustc-link-arg-bins={}", object.display());
    Ok(())
}
