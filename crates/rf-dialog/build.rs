// The commit this DLL was built from, written to dialog.log (which DLL an app loaded).
// Git runs with --no-optional-locks so `git status` doesn't rewrite .git/index; HEAD and the
// branch ref are watched instead of the index (watching the index rebuilt this on every build).
fn main() {
    #[cfg(windows)]
    version_resource("rustyfiles Open and Save dialogs", "rustyfiles_dialog.dll");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("--no-optional-locks")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let hash = git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    println!("cargo:rustc-env=RUSTYFILES_COMMIT={hash}{}", if dirty { "+" } else { "" });
    if let Some(dir) = git(&["rev-parse", "--git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
    }
    // only files that exist: Cargo counts a missing one as changed on every build
    if let Some(common) = git(&["rev-parse", "--git-common-dir"]) {
        let branch = git(&["symbolic-ref", "-q", "HEAD"]);
        for f in std::iter::once("packed-refs".to_string()).chain(branch) {
            let path = format!("{common}/{f}");
            if std::path::Path::new(&path).exists() {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
}

/// The version resource (Properties > Details, and what code signing checks: every signed file names the product and its version).
/// Written into OUT_DIR with the crate's version, as rf-app does for rustyfiles.exe.
#[cfg(windows)]
fn version_resource(description: &str, file: &str) {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ver = std::env::var("CARGO_PKG_VERSION").unwrap();
    let n: Vec<u32> = ver.split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    let commas = format!("{},{},{},0", n.first().unwrap_or(&0), n.get(1).unwrap_or(&0), n.get(2).unwrap_or(&0));
    let rc = format!(
        "1 VERSIONINFO\nFILEVERSION {commas}\nPRODUCTVERSION {commas}\nFILEOS 0x40004\nFILETYPE {kind}\nBEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904B0\"\n    BEGIN\n      VALUE \"CompanyName\", \"Gelen Medya\"\n      VALUE \"FileDescription\", \"{description}\"\n      VALUE \"ProductName\", \"rustyfiles\"\n      VALUE \"FileVersion\", \"{ver}\"\n      VALUE \"ProductVersion\", \"{ver}\"\n      VALUE \"OriginalFilename\", \"{file}\"\n      VALUE \"LegalCopyright\", \"MIT License\"\n    END\n  END\n  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x0409, 0x04B0\n  END\nEND\n",
        kind = if file.ends_with(".dll") { "0x2" } else { "0x1" },
    );
    let path = out.join("version.rc");
    std::fs::write(&path, rc).expect("write version.rc");
    // (the DLL only: `compile` also linked it into rustyfiles.exe, which depends on this crate and has a version resource of its own,
    // and the two collided: LNK1123)
    embed_resource::compile_for_cdylib(&path, embed_resource::NONE).manifest_optional().expect("embed the version resource");
}
