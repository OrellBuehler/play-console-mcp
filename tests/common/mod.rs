#![allow(dead_code)]
use play_console_mcp::play::auth::TokenProvider;
use play_console_mcp::play::client::{GooglePlayClient, Http, Urls};
use play_console_mcp::registry::{Ctx, CtxInner, Outcome, Registry};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

pub struct Script(Mutex<VecDeque<(u16, String)>>);

impl Respond for Script {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        match self.0.lock().unwrap().pop_front() {
            Some((status, body)) => ResponseTemplate::new(status).set_body_string(body),
            None => ResponseTemplate::new(599).set_body_string("unscripted request"),
        }
    }
}

pub fn ok(body: Value) -> (u16, String) {
    (200, body.to_string())
}

pub fn empty() -> (u16, String) {
    (200, String::new())
}

pub fn status(code: u16, body: &str) -> (u16, String) {
    (code, body.to_string())
}

pub struct Env {
    pub server: MockServer,
    pub registry: Registry,
}

pub fn ctx_for(server: &MockServer, package: Option<&str>, writes: bool, destructive: bool) -> Ctx {
    let urls = Urls::at_origin(&server.uri());
    let http = Arc::new(Http::default());
    let token = TokenProvider::fixed("tok");
    Ctx::new(CtxInner {
        client: GooglePlayClient::new(token.clone(), http.clone(), urls.publisher)
            .with_upload_base_url(urls.upload),
        reporting: GooglePlayClient::new(token, http, urls.reporting),
        package: package.map(str::to_string),
        developer: None,
        allow_writes: writes,
        allow_destructive: destructive,
    })
}

pub async fn env(
    register: fn(&mut Registry),
    package: Option<&str>,
    writes: bool,
    destructive: bool,
) -> Env {
    let server = MockServer::start().await;
    let mut registry = Registry::new(ctx_for(&server, package, writes, destructive));
    register(&mut registry);
    Env { server, registry }
}

pub async fn default_env(register: fn(&mut Registry)) -> Env {
    env(register, Some("com.acme.app"), true, true).await
}

pub fn names(register: fn(&mut Registry), writes: bool, destructive: bool) -> Vec<&'static str> {
    let urls = Urls::google();
    let http = Arc::new(Http::default());
    let token = TokenProvider::fixed("tok");
    let ctx = Ctx::new(CtxInner {
        client: GooglePlayClient::new(token.clone(), http.clone(), urls.publisher),
        reporting: GooglePlayClient::new(token, http, urls.reporting),
        package: Some("com.acme.app".into()),
        developer: None,
        allow_writes: writes,
        allow_destructive: destructive,
    });
    let mut registry = Registry::new(ctx);
    register(&mut registry);
    registry.names()
}

impl Env {
    pub async fn script(&self, replies: Vec<(u16, String)>) {
        Mock::given(any())
            .respond_with(Script(Mutex::new(replies.into())))
            .mount(&self.server)
            .await;
    }

    pub async fn call(&self, name: &str, args: Value) -> Outcome {
        self.registry.call(name, args.as_object().cloned()).await
    }

    pub async fn requests(&self) -> Vec<Request> {
        self.server.received_requests().await.unwrap()
    }

    pub async fn calls(&self) -> Vec<String> {
        self.requests()
            .await
            .iter()
            .map(|r| format!("{} {}", r.method, r.url.path()))
            .collect()
    }

    pub async fn body(&self, index: usize) -> Value {
        serde_json::from_slice(&self.requests().await[index].body).unwrap()
    }

    pub async fn query(&self, index: usize, key: &str) -> Option<String> {
        self.requests().await[index]
            .url
            .query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    }
}

pub fn parsed(outcome: &Outcome) -> Value {
    serde_json::from_str(&outcome.text).unwrap_or(json!(null))
}

pub fn rsa_pem() -> &'static str {
    static PEM: OnceLock<String> = OnceLock::new();
    PEM.get_or_init(|| {
        let out = std::process::Command::new("openssl")
            .args([
                "genpkey",
                "-algorithm",
                "RSA",
                "-pkeyopt",
                "rsa_keygen_bits:2048",
            ])
            .output()
            .expect("openssl is needed to generate a throwaway test key");
        String::from_utf8(out.stdout).unwrap()
    })
}
