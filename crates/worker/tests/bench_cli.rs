//! `worker bench r4` en sous-processus (spec 1.2 § 13.6) : rapport complet écrit, et code de
//! sortie non nul (3) quand l'arbre GTO Wizard est en « ÉCHEC », pour qu'un script de campagne
//! s'arrête.

use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("worker-bench-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// R4 minuscule (abstraction triviale, 6 bb, budgets de quelques secondes, contrôle sauté par le
/// budget) : le verdict GTO Wizard du rapport commande le code de sortie.
#[test]
#[cfg_attr(debug_assertions, ignore = "release")]
fn r4_exit_code_follows_gtow_verdict() {
    let dir = temp_dir("r4");
    let out = dir.join("r4.json");
    let o = Command::new(env!("CARGO_BIN_EXE_worker"))
        .args(["--data-dir"])
        .arg(&dir)
        .args([
            "bench",
            "r4",
            "--abstraction",
            "trivial",
            "--depths",
            "6",
            "--threads",
            "1",
            "--rate-seconds",
            "0.2",
            "--first-check",
            "2000",
            "--max-seconds",
            "1",
            "--eval-samples",
            "2000",
            "--check-depth",
            "6",
            "--check-ram-mb",
            "1",
            "--gtow-max-seconds",
            "1",
            "--machine",
            "test",
            "--out",
        ])
        .arg(&out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&o.stdout);
    let stderr = String::from_utf8_lossy(&o.stderr);
    let r: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(r["complete"], true, "{r}");
    assert_eq!(r["abstraction_check"]["flops"][0]["skipped"], true);
    assert!(stdout.contains("Rapport partiel tenu à jour"), "{stdout}");
    match r["gtow_10bb"]["verdict"].as_str().unwrap() {
        "conforme" => assert_eq!(o.status.code(), Some(0), "{stderr}"),
        "ÉCHEC" => {
            assert_eq!(o.status.code(), Some(3), "{stderr}");
            assert!(stderr.contains("ÉCHEC de l'arbre GTO Wizard"), "{stderr}");
        }
        v => panic!("verdict {v}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}
