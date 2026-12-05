use std::path::PathBuf;

/// Plafond de `LEASE_S` et `CLAIM_WAIT_S` (un jour).
pub const MAX_SECONDS: f64 = 86_400.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthMode {
    Tailscale,
    Dev,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bind: String,
    pub web_dir: String,
    pub auth_mode: AuthMode,
    pub allowed_logins: Vec<String>,
    /// Jetons des ouvriers `(nom, jeton)` (`WORKER_TOKENS=nom:jeton,…`) ; vide : routes des
    /// ouvriers fermées (401).
    pub worker_tokens: Vec<(String, String)>,
    /// Fichiers des solutions (`{sha256}.pfsol`).
    pub solutions_dir: PathBuf,
    /// Identifiant de l'abstraction de la `solver_key` courante (`trivial` en développement).
    pub solver_abstraction: String,
    /// Durée d'un bail (s), prolongé par chaque heartbeat.
    pub lease_s: f64,
    /// Attente maximale d'une revendication sans job (s).
    pub claim_wait_s: f64,
}

impl Config {
    /// Lit l'environnement ; défauts de la spec § 9 (jalon 1.1) et § 10 (jalon 1.2). Erreur :
    /// variable illisible (message à afficher au démarrage).
    pub fn from_env() -> Result<Config, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Config, String> {
        let or = |k: &str, d: &str| get(k).unwrap_or_else(|| d.to_string());
        let auth_mode = match get("AUTH_MODE").as_deref().map(str::trim) {
            Some(m) if m.eq_ignore_ascii_case("dev") => AuthMode::Dev,
            _ => AuthMode::Tailscale,
        };
        let allowed_logins = get("ALLOWED_LOGINS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        // En développement, `/data` n'existe pas : dossier temporaire du système.
        let solutions_dir = match get("SOLUTIONS_DIR") {
            Some(d) => PathBuf::from(d),
            None if auth_mode == AuthMode::Dev => {
                std::env::temp_dir().join("poker-solver-solutions")
            }
            None => PathBuf::from("/data/solutions"),
        };
        // Bornes : `Duration::from_secs_f64` ne panique jamais dans un handler et l'intervalle
        // SQL du bail reste lisible (millisecondes).
        let seconds = |k: &str, d: f64, min: f64| -> Result<f64, String> {
            let Some(v) = get(k) else { return Ok(d) };
            match v.trim().parse::<f64>() {
                Ok(x) if (min..=MAX_SECONDS).contains(&x) => Ok(x),
                _ => Err(format!(
                    "{k} : nombre de secondes entre {min} et {MAX_SECONDS} attendu ({v})"
                )),
            }
        };
        Ok(Config {
            database_url: or("DATABASE_URL", "sqlite:///data/app.db"),
            bind: or("BIND", "0.0.0.0:8080"),
            web_dir: or("WEB_DIR", "/app/web"),
            auth_mode,
            allowed_logins,
            worker_tokens: parse_tokens(&get("WORKER_TOKENS").unwrap_or_default())?,
            solutions_dir,
            solver_abstraction: get("SOLVER_ABSTRACTION")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| engine::abstraction::AbstractionConfig::expected_id().into()),
            lease_s: seconds("LEASE_S", 120.0, 1.0)?,
            claim_wait_s: seconds("CLAIM_WAIT_S", 30.0, 0.0)?,
        })
    }
}

/// `nom:jeton,nom:jeton` ; nom et jeton non vides, noms uniques (le jeton peut contenir `:`).
fn parse_tokens(s: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    for entry in s.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let (name, token) = entry
            .split_once(':')
            .map(|(n, t)| (n.trim(), t.trim()))
            .filter(|(n, t)| !n.is_empty() && !t.is_empty())
            .ok_or("WORKER_TOKENS : entrée sans « nom:jeton »")?;
        if out.iter().any(|(n, _)| n == name) {
            return Err(format!("WORKER_TOKENS : ouvrier « {name} » en double"));
        }
        out.push((name.to_string(), token.to_string()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let c = Config::from_lookup(|_| None).unwrap();
        assert_eq!(c.database_url, "sqlite:///data/app.db");
        assert_eq!(c.bind, "0.0.0.0:8080");
        assert_eq!(c.web_dir, "/app/web");
        assert_eq!(c.auth_mode, AuthMode::Tailscale);
        assert!(c.allowed_logins.is_empty());
        assert!(c.worker_tokens.is_empty());
        assert_eq!(c.solutions_dir, PathBuf::from("/data/solutions"));
        assert_eq!(
            c.solver_abstraction,
            engine::abstraction::AbstractionConfig::expected_id()
        );
        assert_eq!((c.lease_s, c.claim_wait_s), (120.0, 30.0));
    }

    #[test]
    fn parses_dev_and_allow_list() {
        let c = Config::from_lookup(|k| match k {
            "AUTH_MODE" => Some("dev".into()),
            "ALLOWED_LOGINS" => Some(" a@b.c, ,d@e.f ".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(c.auth_mode, AuthMode::Dev);
        assert_eq!(c.allowed_logins, ["a@b.c", "d@e.f"]);
        // Développement : dossier des solutions temporaire.
        assert_eq!(
            c.solutions_dir,
            std::env::temp_dir().join("poker-solver-solutions")
        );
    }

    #[test]
    fn parses_worker_settings() {
        let c = Config::from_lookup(|k| match k {
            "WORKER_TOKENS" => Some(" mac:abc:def , pc:xyz,".into()),
            "SOLUTIONS_DIR" => Some("/tmp/s".into()),
            "SOLVER_ABSTRACTION" => Some("trivial".into()),
            "LEASE_S" => Some("1".into()),
            "CLAIM_WAIT_S" => Some("0.5".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(
            c.worker_tokens,
            [
                ("mac".to_string(), "abc:def".to_string()),
                ("pc".to_string(), "xyz".to_string())
            ]
        );
        assert_eq!(c.solutions_dir, PathBuf::from("/tmp/s"));
        assert_eq!(c.solver_abstraction, "trivial");
        assert_eq!((c.lease_s, c.claim_wait_s), (1.0, 0.5));
    }

    #[test]
    fn rejects_bad_worker_settings() {
        for (k, v) in [
            ("WORKER_TOKENS", "mac"),
            ("WORKER_TOKENS", "mac:"),
            ("WORKER_TOKENS", ":jeton"),
            ("WORKER_TOKENS", "mac:a,mac:b"),
            ("LEASE_S", "0"),
            ("LEASE_S", "0.5"),
            ("LEASE_S", "86401"),
            ("LEASE_S", "abc"),
            ("LEASE_S", "NaN"),
            ("CLAIM_WAIT_S", "-1"),
            ("CLAIM_WAIT_S", "inf"),
            ("CLAIM_WAIT_S", "86401"),
        ] {
            let r = Config::from_lookup(|key| (key == k).then(|| v.to_string()));
            assert!(r.is_err(), "{k}={v}");
        }
    }
}
