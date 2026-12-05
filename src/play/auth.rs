use crate::error::{Error, Result};
use crate::play::client::{Http, TOKEN_URL};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::{RsaKeyPair, RSA_PKCS1_SHA256};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

pub const SCOPES: &str = "https://www.googleapis.com/auth/androidpublisher https://www.googleapis.com/auth/playdeveloperreporting";

#[derive(Clone, Debug, Default)]
pub struct GoogleAuth {
    pub service_account_key: Option<String>,
    pub service_account_key_path: Option<String>,
}

struct ServiceAccountKey {
    client_email: String,
    private_key: String,
    private_key_id: Option<String>,
}

#[derive(Default)]
struct State {
    cached: Option<(String, i64)>,
    key: Option<Arc<ServiceAccountKey>>,
}

enum Source {
    Fixed(String),
    ServiceAccount {
        auth: GoogleAuth,
        http: Arc<Http>,
        token_url: String,
        now_ms: Arc<dyn Fn() -> i64 + Send + Sync>,
        state: Mutex<State>,
    },
}

pub struct TokenProvider(Source);

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl TokenProvider {
    pub fn fixed(token: &str) -> Arc<Self> {
        Arc::new(Self(Source::Fixed(token.to_string())))
    }

    pub fn service_account(auth: GoogleAuth, http: Arc<Http>, token_url: &str) -> Self {
        Self::service_account_with_clock(auth, http, token_url, Arc::new(system_now_ms))
    }

    pub fn service_account_with_clock(
        auth: GoogleAuth,
        http: Arc<Http>,
        token_url: &str,
        now_ms: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self(Source::ServiceAccount {
            auth,
            http,
            token_url: token_url.to_string(),
            now_ms,
            state: Mutex::new(State::default()),
        })
    }

    pub async fn token(&self) -> Result<String> {
        match &self.0 {
            Source::Fixed(t) => Ok(t.clone()),
            Source::ServiceAccount {
                auth,
                http,
                token_url,
                now_ms,
                state,
            } => {
                let now = now_ms() / 1000;
                let mut st = state.lock().await;
                if let Some((token, expires_at)) = &st.cached {
                    if *expires_at > now + 60 {
                        return Ok(token.clone());
                    }
                }
                let key = match &st.key {
                    Some(k) => k.clone(),
                    None => {
                        let k = Arc::new(load_key(auth).await?);
                        st.key = Some(k.clone());
                        k
                    }
                };
                let assertion = sign_assertion(&key, now)?;
                let body = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer")
                    .append_pair("assertion", &assertion)
                    .finish();
                let res = http
                    .client()
                    .post(token_url)
                    .timeout(Duration::from_millis(30000))
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .body(body)
                    .send()
                    .await
                    .map_err(transport_error)?;
                let status = res.status();
                let text = res.text().await.map_err(transport_error)?;
                if !status.is_success() {
                    return Err(Error::new(format!(
                        "Google token exchange failed: {} {}: {}",
                        status.as_u16(),
                        status.canonical_reason().unwrap_or(""),
                        text
                    )));
                }
                let json: Value = serde_json::from_str(&text)
                    .map_err(|e| Error::named("SyntaxError", e.to_string()))?;
                let access = json
                    .get("access_token")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| Error::new("Google token exchange returned no access_token"))?
                    .to_string();
                let expires_in = json
                    .get("expires_in")
                    .and_then(Value::as_f64)
                    .unwrap_or(3600.0) as i64;
                st.cached = Some((access.clone(), now + expires_in));
                Ok(access)
            }
        }
    }
}

fn transport_error(e: reqwest::Error) -> Error {
    if e.is_timeout() {
        Error::named("TimeoutError", "The operation was aborted due to timeout")
    } else {
        Error::named("TypeError", "fetch failed")
    }
}

async fn load_key(auth: &GoogleAuth) -> Result<ServiceAccountKey> {
    let raw = match (&auth.service_account_key, &auth.service_account_key_path) {
        (Some(k), _) if !k.trim().is_empty() => k.clone(),
        (_, Some(p)) if !p.is_empty() => crate::play::fs::read_text(p).await?,
        _ => return Err(Error::new("No Google service account key configured")),
    };
    let parsed: Value = serde_json::from_str(&raw).map_err(|e| {
        Error::new(format!(
            "Service account key is not valid JSON: SyntaxError: {e}"
        ))
    })?;
    let field = |name: &str| {
        parsed
            .get(name)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    match (field("client_email"), field("private_key")) {
        (Some(client_email), Some(private_key)) => Ok(ServiceAccountKey {
            client_email,
            private_key,
            private_key_id: field("private_key_id"),
        }),
        _ => Err(Error::new(
            "Service account key JSON is missing client_email or private_key",
        )),
    }
}

fn import_pkcs8(pem: &str) -> Result<RsaKeyPair> {
    const BEGIN: &str = "-----BEGIN PRIVATE KEY-----";
    const END: &str = "-----END PRIVATE KEY-----";
    let (Some(start), Some(end)) = (pem.find(BEGIN), pem.find(END)) else {
        return Err(Error::named(
            "TypeError",
            "\"pkcs8\" must be PKCS#8 formatted string",
        ));
    };
    let body: String = pem[start + BEGIN.len()..end]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let der = STANDARD
        .decode(body)
        .map_err(|_| Error::named("TypeError", "Invalid character"))?;
    RsaKeyPair::from_pkcs8(&der)
        .map_err(|e| Error::named("TypeError", format!("Invalid PKCS#8 private key: {e}")))
}

fn sign_assertion(key: &ServiceAccountKey, now: i64) -> Result<String> {
    let pair = import_pkcs8(&key.private_key)?;
    let mut header = json!({"alg": "RS256", "typ": "JWT"});
    if let Some(kid) = &key.private_key_id {
        header["kid"] = json!(kid);
    }
    let payload = json!({
        "scope": SCOPES,
        "iss": key.client_email,
        "aud": TOKEN_URL,
        "iat": now,
        "exp": now + 3600,
    });
    let signing_input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(payload.to_string())
    );
    let mut sig = vec![0u8; pair.public().modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signing_input.as_bytes(),
        &mut sig,
    )
    .map_err(|_| Error::new("JWT signing failed"))?;
    Ok(format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(sig)))
}
