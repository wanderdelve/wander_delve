// The build stamp the server's and the app's build scripts give their programs, as
// WANDERDELVE_BUILD: the package's version, then `+` and the git commit, with `.dirty` after it
// where there are uncommitted changes, or `+unknown` outside git. Each build script includes this
// file. It runs again as the commit or the staged files change.

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for watched in [".git/HEAD", ".git/index"] {
        let path = root.join(watched);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let commit = match git(&["rev-parse", "--short=7", "HEAD"]) {
        Some(commit) => {
            let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
            if dirty { format!("{commit}.dirty") } else { commit }
        }
        None => "unknown".to_string(),
    };
    println!(
        "cargo:rustc-env=WANDERDELVE_BUILD={}+{commit}",
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
    );
}
