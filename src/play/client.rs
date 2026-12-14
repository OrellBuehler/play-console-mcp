use crate::error::{Error, Result};
use crate::play::auth::TokenProvider;
use reqwest::Method;
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub const PUBLISHER_BASE_URL: &str = "https://androidpublisher.googleapis.com/androidpublisher/v3";
pub const PUBLISHER_UPLOAD_BASE_URL: &str =
    "https://androidpublisher.googleapis.com/upload/androidpublisher/v3";
pub const REPORTING_BASE_URL: &str = "https://playdeveloperreporting.googleapis.com/v1beta1";
pub const CUSTOM_APP_BASE_URL: &str = "https://playcustomapp.googleapis.com/playcustomapp/v1";
pub const CUSTOM_APP_UPLOAD_BASE_URL: &str =
    "https://playcustomapp.googleapis.com/upload/playcustomapp/v1";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

#[derive(Clone, Debug)]
pub struct Urls {
    pub publisher: String,
    pub upload: String,
    pub reporting: String,
    pub custom_app: String,
    pub custom_app_upload: String,
    pub token: String,
}

impl Urls {
    pub fn google() -> Self {
        Self {
            publisher: PUBLISHER_BASE_URL.into(),
            upload: PUBLISHER_UPLOAD_BASE_URL.into(),
            reporting: REPORTING_BASE_URL.into(),
            custom_app: CUSTOM_APP_BASE_URL.into(),
            custom_app_upload: CUSTOM_APP_UPLOAD_BASE_URL.into(),
            token: TOKEN_URL.into(),
        }
    }

    pub fn at_origin(origin: &str) -> Self {
        let o = origin.trim_end_matches('/');
        Self {
            publisher: format!("{o}/androidpublisher/v3"),
            upload: format!("{o}/upload/androidpublisher/v3"),
            reporting: format!("{o}/v1beta1"),
            custom_app: format!("{o}/playcustomapp/v1"),
            custom_app_upload: format!("{o}/upload/playcustomapp/v1"),
            token: format!("{o}/token"),
        }
    }
}

#[derive(Default)]
pub struct Http(OnceLock<reqwest::Client>);

impl Http {
    pub fn client(&self) -> &reqwest::Client {
        self.0.get_or_init(|| {
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            reqwest::Client::builder().build().expect("http client")
        })
    }
}

#[derive(Clone, Default, Debug)]
pub struct Query(Vec<(String, String)>);

pub trait ToParam {
    fn to_param(&self) -> Option<String>;
}

impl ToParam for &str {
    fn to_param(&self) -> Option<String> {
        Some((*self).to_string())
    }
}
impl ToParam for String {
    fn to_param(&self) -> Option<String> {
        Some(self.clone())
    }
}
impl ToParam for bool {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for i64 {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for usize {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for f64 {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for Vec<String> {
    fn to_param(&self) -> Option<String> {
        (!self.is_empty()).then(|| self.join(","))
    }
}
impl<T: ToParam> ToParam for Option<T> {
    fn to_param(&self) -> Option<String> {
        self.as_ref().and_then(ToParam::to_param)
    }
}
impl<T: ToParam + ?Sized> ToParam for &T {
    fn to_param(&self) -> Option<String> {
        (**self).to_param()
    }
}
impl ToParam for Value {
    fn to_param(&self) -> Option<String> {
        match self {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            Value::Bool(b) => Some(b.to_string()),
            Value::Number(n) => Some(n.to_string()),
            Value::Array(items) => {
                let parts: Vec<String> = items.iter().filter_map(ToParam::to_param).collect();
                (!parts.is_empty()).then(|| parts.join(","))
            }
            Value::Object(_) => Some("[object Object]".into()),
        }
    }
}

impl Query {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(mut self, key: &str, value: impl ToParam) -> Self {
        if let Some(v) = value.to_param() {
            self.0.retain(|(k, _)| k != key);
            self.0.push((key.to_string(), v));
        }
        self
    }
}

#[derive(Clone)]
pub struct GooglePlayClient {
    token: Arc<TokenProvider>,
    http: Arc<Http>,
    pub base_url: String,
    pub upload_base_url: String,
    pub timeout_ms: u64,
}

impl GooglePlayClient {
    pub fn new(token: Arc<TokenProvider>, http: Arc<Http>, base_url: impl Into<String>) -> Self {
        Self {
            token,
            http,
            base_url: base_url.into(),
            upload_base_url: PUBLISHER_UPLOAD_BASE_URL.into(),
            timeout_ms: 30000,
        }
    }

    pub fn with_upload_base_url(mut self, url: impl Into<String>) -> Self {
        self.upload_base_url = url.into();
        self
    }

    pub fn with_timeout_ms(mut self, ms: u64) -> Self {
        self.timeout_ms = ms;
        self
    }

    fn build_url(&self, path: &str, params: &Query) -> Result<String> {
        let raw = if path.starts_with("http") {
            path.to_string()
        } else {
            format!("{}{}", self.base_url, path)
        };
        let mut url = url::Url::parse(&raw)
            .map_err(|e| Error::named("TypeError", format!("Invalid URL: {e}")))?;
        if !params.0.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in &params.0 {
                pairs.append_pair(k, v);
            }
        }
        Ok(url.to_string())
    }

    async fn request(
        &self,
        method: Method,
        url: String,
        body: Option<Vec<u8>>,
        content_type: Option<&str>,
        timeout_ms: u64,
    ) -> Result<String> {
        let token = self.token.token().await?;
        let mut req = self
            .http
            .client()
            .request(method.clone(), &url)
            .timeout(Duration::from_millis(timeout_ms))
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/json");
        if let Some(ct) = content_type {
            req = req.header("Content-Type", ct);
        }
        match body {
            Some(b) => req = req.body(b),
            None if method == Method::POST => req = req.header(reqwest::header::CONTENT_LENGTH, 0),
            None => {}
        }
        let timed_out = || {
            Error::new(format!(
                "Google Play request timed out after {timeout_ms}ms"
            ))
        };
        let res = req.send().await.map_err(|e| {
            if e.is_timeout() {
                timed_out()
            } else {
                Error::named("TypeError", "fetch failed")
            }
        })?;
        let status = res.status();
        let text = res.text().await.map_err(|e| {
            if e.is_timeout() {
                timed_out()
            } else {
                Error::named("TypeError", "terminated")
            }
        })?;
        if !status.is_success() {
            return Err(Error::new(format!(
                "{} {}: {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or(""),
                text
            )));
        }
        Ok(text)
    }

    fn parse(text: &str) -> Result<Value> {
        serde_json::from_str::<Value>(text)
            .map(|v| crate::schema::normalize(&v))
            .map_err(|e| Error::named("SyntaxError", e.to_string()))
    }

    fn parse_maybe_empty(text: &str) -> Result<Value> {
        if text.is_empty() {
            return Ok(Value::Object(Default::default()));
        }
        Self::parse(text)
    }

    pub async fn get(&self, path: &str, params: Query) -> Result<Value> {
        let url = self.build_url(path, &params)?;
        let text = self
            .request(Method::GET, url, None, None, self.timeout_ms)
            .await?;
        if text.is_empty() {
            return Err(Error::named("SyntaxError", "Unexpected end of JSON input"));
        }
        Self::parse(&text)
    }

    pub async fn post(&self, path: &str, body: Option<&Value>, params: Query) -> Result<Value> {
        let url = self.build_url(path, &params)?;
        let (bytes, ct) = encode(body);
        let text = self
            .request(Method::POST, url, bytes, ct, self.timeout_ms)
            .await?;
        Self::parse_maybe_empty(&text)
    }

    pub async fn put(&self, path: &str, body: &Value, params: Query) -> Result<Value> {
        let url = self.build_url(path, &params)?;
        let (bytes, ct) = encode(Some(body));
        let text = self
            .request(Method::PUT, url, bytes, ct, self.timeout_ms)
            .await?;
        Self::parse_maybe_empty(&text)
    }

    pub async fn patch(&self, path: &str, body: &Value, params: Query) -> Result<Value> {
        let url = self.build_url(path, &params)?;
        let (bytes, ct) = encode(Some(body));
        let text = self
            .request(Method::PATCH, url, bytes, ct, self.timeout_ms)
            .await?;
        Self::parse_maybe_empty(&text)
    }

    pub async fn del(&self, path: &str, params: Query) -> Result<()> {
        let url = self.build_url(path, &params)?;
        self.request(Method::DELETE, url, None, None, self.timeout_ms)
            .await?;
        Ok(())
    }

    pub async fn upload(
        &self,
        path: &str,
        bytes: Vec<u8>,
        content_type: &str,
        params: Query,
        timeout_ms: Option<u64>,
    ) -> Result<Value> {
        let params = params.add("uploadType", "media");
        let url = self.build_url(&format!("{}{}", self.upload_base_url, path), &params)?;
        let text = self
            .request(
                Method::POST,
                url,
                Some(bytes),
                Some(content_type),
                timeout_ms.unwrap_or(self.timeout_ms),
            )
            .await?;
        Self::parse_maybe_empty(&text)
    }

    pub async fn upload_with_metadata(
        &self,
        path: &str,
        metadata: &Value,
        bytes: Vec<u8>,
        content_type: &str,
        params: Query,
        timeout_ms: Option<u64>,
    ) -> Result<Value> {
        let params = params.add("uploadType", "multipart");
        let url = self.build_url(&format!("{}{}", self.upload_base_url, path), &params)?;
        let mut n = 0u32;
        let boundary = loop {
            let candidate = format!("play-console-mcp-boundary-{n}");
            if !contains(&bytes, candidate.as_bytes()) {
                break candidate;
            }
            n += 1;
        };
        let meta = serde_json::to_vec(&crate::schema::normalize(metadata)).unwrap_or_default();
        let mut body =
            format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n")
                .into_bytes();
        body.extend_from_slice(&meta);
        body.extend_from_slice(
            format!("\r\n--{boundary}\r\nContent-Type: {content_type}\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let text = self
            .request(
                Method::POST,
                url,
                Some(body),
                Some(&format!("multipart/related; boundary={boundary}")),
                timeout_ms.unwrap_or(self.timeout_ms),
            )
            .await?;
        Self::parse_maybe_empty(&text)
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn encode(body: Option<&Value>) -> (Option<Vec<u8>>, Option<&'static str>) {
    match body {
        None => (None, None),
        Some(v) => (
            Some(serde_json::to_vec(&crate::schema::normalize(v)).unwrap_or_default()),
            Some("application/json"),
        ),
    }
}
