use crate::play::auth::GoogleAuth;

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub auth: GoogleAuth,
    pub package_name: Option<String>,
    pub developer_id: Option<String>,
    pub allow_writes: bool,
    pub allow_destructive: bool,
    pub warnings: Vec<String>,
}

fn trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn enabled(value: Option<String>) -> bool {
    matches!(
        value.unwrap_or_default().trim().to_lowercase().as_str(),
        "1" | "true" | "yes"
    )
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let key = get("GOOGLE_SERVICE_ACCOUNT_KEY");
        let key_path = trimmed(get("GOOGLE_SERVICE_ACCOUNT_KEY_PATH"));
        let allow_writes = enabled(get("GOOGLE_PLAY_ALLOW_WRITES"));
        let allow_destructive = enabled(get("GOOGLE_PLAY_ALLOW_DESTRUCTIVE"));

        if key.as_deref().map(str::trim).unwrap_or("").is_empty() && key_path.is_none() {
            return Err("One of GOOGLE_SERVICE_ACCOUNT_KEY / GOOGLE_SERVICE_ACCOUNT_KEY_PATH is required. Create a service account under Google Play Console > Setup > API access, grant it app permissions, and download its JSON key.".into());
        }

        let mut warnings = Vec::new();
        if allow_destructive && !allow_writes {
            warnings.push("GOOGLE_PLAY_ALLOW_DESTRUCTIVE has no effect without GOOGLE_PLAY_ALLOW_WRITES: the server is running read-only.".into());
        }

        Ok(Self {
            auth: GoogleAuth {
                service_account_key: key,
                service_account_key_path: key_path,
            },
            package_name: trimmed(get("GOOGLE_PLAY_PACKAGE_NAME")),
            developer_id: trimmed(get("GOOGLE_PLAY_DEVELOPER_ID")),
            allow_writes,
            allow_destructive,
            warnings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| map.get(k).cloned())
    }

    const KEY_PATH: (&str, &str) = (
        "GOOGLE_SERVICE_ACCOUNT_KEY_PATH",
        "/tmp/service-account.json",
    );

    #[test]
    fn fails_when_no_service_account_key_is_configured() {
        let e = load(&[]).unwrap_err();
        assert!(e.starts_with(
            "One of GOOGLE_SERVICE_ACCOUNT_KEY / GOOGLE_SERVICE_ACCOUNT_KEY_PATH is required."
        ));
        assert!(load(&[
            ("GOOGLE_SERVICE_ACCOUNT_KEY", "  "),
            ("GOOGLE_SERVICE_ACCOUNT_KEY_PATH", " ")
        ])
        .is_err());
    }

    #[test]
    fn accepts_an_inline_key_or_a_path() {
        assert!(load(&[("GOOGLE_SERVICE_ACCOUNT_KEY", "{}")]).is_ok());
        let c = load(&[KEY_PATH, ("GOOGLE_PLAY_PACKAGE_NAME", " com.acme.app ")]).unwrap();
        assert_eq!(c.package_name.as_deref(), Some("com.acme.app"));
        assert_eq!(
            c.auth.service_account_key_path.as_deref(),
            Some("/tmp/service-account.json")
        );
    }

    #[test]
    fn reads_the_developer_id_and_leaves_unset_values_empty() {
        let c = load(&[KEY_PATH, ("GOOGLE_PLAY_DEVELOPER_ID", " 123 ")]).unwrap();
        assert_eq!(c.developer_id.as_deref(), Some("123"));
        assert_eq!(c.package_name, None);
    }

    #[test]
    fn flags_default_to_off_and_accept_1_true_yes() {
        let c = load(&[KEY_PATH]).unwrap();
        assert!(!c.allow_writes && !c.allow_destructive);
        for v in ["1", "true", "TRUE", "yes", " Yes "] {
            let c = load(&[
                KEY_PATH,
                ("GOOGLE_PLAY_ALLOW_WRITES", v),
                ("GOOGLE_PLAY_ALLOW_DESTRUCTIVE", v),
            ])
            .unwrap();
            assert!(c.allow_writes && c.allow_destructive, "{v}");
        }
        for v in ["0", "no", "", "2"] {
            let c = load(&[KEY_PATH, ("GOOGLE_PLAY_ALLOW_WRITES", v)]).unwrap();
            assert!(!c.allow_writes, "{v}");
        }
    }

    #[test]
    fn warns_when_destructive_is_set_without_writes() {
        let c = load(&[KEY_PATH, ("GOOGLE_PLAY_ALLOW_DESTRUCTIVE", "true")]).unwrap();
        assert!(!c.allow_writes);
        assert!(c.warnings[0].contains("GOOGLE_PLAY_ALLOW_WRITES"));
        let c = load(&[
            KEY_PATH,
            ("GOOGLE_PLAY_ALLOW_WRITES", "1"),
            ("GOOGLE_PLAY_ALLOW_DESTRUCTIVE", "1"),
        ])
        .unwrap();
        assert!(c.warnings.is_empty());
    }
}
