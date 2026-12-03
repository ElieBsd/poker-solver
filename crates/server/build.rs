use std::path::Path;
use std::process::Command;

// Hash git court pour ENGINE_VERSION. Ne doit jamais faire échouer la build
// (pas de .git ni de binaire git dans l'image Docker) : repli sur "unknown".
fn main() {
    println!("cargo:rerun-if-env-changed=GIT_HASH");
    let hash = std::env::var("GIT_HASH")
        .ok()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .or_else(git_short_hash)
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=ENGINE_GIT_HASH={hash}");

    // Relance quand HEAD ou la branche courante bougent (si le dépôt existe).
    let git_dir = Path::new("../../.git");
    if git_dir.is_dir() {
        println!("cargo:rerun-if-changed=../../.git/HEAD");
        if let Ok(head) = std::fs::read_to_string(git_dir.join("HEAD"))
            && let Some(r) = head.trim().strip_prefix("ref: ")
        {
            println!("cargo:rerun-if-changed=../../.git/{r}");
        }
    }
}

fn git_short_hash() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!s.is_empty()).then_some(s)
}
