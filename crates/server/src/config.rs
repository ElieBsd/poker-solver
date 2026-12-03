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
}

impl Config {
    /// Lit l'environnement ; défauts de la spec § 9.
    pub fn from_env() -> Config {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Config {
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
        Config {
            database_url: or("DATABASE_URL", "sqlite:///data/app.db"),
            bind: or("BIND", "0.0.0.0:8080"),
            web_dir: or("WEB_DIR", "/app/web"),
            auth_mode,
            allowed_logins,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let c = Config::from_lookup(|_| None);
        assert_eq!(c.database_url, "sqlite:///data/app.db");
        assert_eq!(c.bind, "0.0.0.0:8080");
        assert_eq!(c.web_dir, "/app/web");
        assert_eq!(c.auth_mode, AuthMode::Tailscale);
        assert!(c.allowed_logins.is_empty());
    }

    #[test]
    fn parses_dev_and_allow_list() {
        let c = Config::from_lookup(|k| match k {
            "AUTH_MODE" => Some("dev".into()),
            "ALLOWED_LOGINS" => Some(" a@b.c, ,d@e.f ".into()),
            _ => None,
        });
        assert_eq!(c.auth_mode, AuthMode::Dev);
        assert_eq!(c.allowed_logins, ["a@b.c", "d@e.f"]);
    }
}
