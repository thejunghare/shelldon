//! `ait update`: gets the latest version, builds it and starts it.

use std::path::Path;
use std::process::Command;

use super::{Failure, Outcome};

pub(super) fn run(root: &Path) -> Outcome {
    println!("→ Updating {}", root.display());
    let pulled = Command::new("git").arg("-C").arg(root).args(["pull", "--ff-only"]).status()?;
    if !pulled.success() {
        let folder = root.display();
        return Err(Failure(format!("Couldn't update cleanly. Check: git -C \"{folder}\" status")));
    }
    if !Command::new(root.join("install.sh")).arg("--quiet").status()?.success() {
        return Err(Failure::silent()); // it said what's wrong
    }
    // The new program replaces the daemon, not this old one.
    if !Command::new(root.join("bin/ait")).arg("refresh").status()?.success() {
        return Err(Failure::silent());
    }
    println!("Updated and restarted. Open a new tab to load the new plugin.");
    Ok(())
}
