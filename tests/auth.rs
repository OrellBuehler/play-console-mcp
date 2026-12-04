mod common;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use common::rsa_pem;
use play_console_mcp::play::auth::{GoogleAuth, TokenProvider, SCOPES};
use play_console_mcp::play::client::Http;
use ring::signature::{UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn key_json() -> String {
    json!({
        "type": "service_account",
        "client_email": "bot@example.iam.gserviceaccount.com",
        "private_key": rsa_pem(),
        "private_key_id": "key-1",
    })
    .to_string()
}

fn provider(server: &MockServer, auth: GoogleAuth) -> TokenProvider {
    TokenProvider::service_account(
        auth,
        Arc::new(Http::default()),
        &format!("{}/token", server.uri()),
    )
}

fn inline() -> GoogleAuth {
    GoogleAuth {
        service_account_key: Some(key_json()),
        service_account_key_path: None,
    }
}

fn token_reply(token: &str, expires_in: i64) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_string(json!({"access_token": token, "expires_in": expires_in}).to_string())
}

fn decode(part: &str) -> Value {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
}

fn public_key_der() -> Vec<u8> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("openssl")
        .args(["rsa", "-RSAPublicKey_out", "-outform", "DER"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(rsa_pem().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap().stdout
}

#[tokio::test]
async fn signs_an_rs256_assertion_and_exchanges_it_for_an_access_token() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(token_reply("ya29.token", 3600))
        .mount(&server)
        .await;
    let token = provider(&server, inline()).token().await.unwrap();
    assert_eq!(token, "ya29.token");

    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(req.method.as_str(), "POST");
    assert_eq!(
        req.headers.get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    let form: Vec<(String, String)> = url::form_urlencoded::parse(&req.body)
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    assert_eq!(
        form[0],
        (
            "grant_type".into(),
            "urn:ietf:params:oauth:grant-type:jwt-bearer".into()
        )
    );
    let assertion = &form[1].1;
    let parts: Vec<&str> = assertion.split('.').collect();
    assert_eq!(
        decode(parts[0]),
        json!({"alg": "RS256", "typ": "JWT", "kid": "key-1"})
    );
    let claims = decode(parts[1]);
    assert_eq!(claims["iss"], "bot@example.iam.gserviceaccount.com");
    assert_eq!(claims["aud"], "https://oauth2.googleapis.com/token");
    assert_eq!(claims["scope"], SCOPES);
    assert!(SCOPES.contains("androidpublisher") && SCOPES.contains("playdeveloperreporting"));
    assert_eq!(
        claims["exp"].as_i64().unwrap() - claims["iat"].as_i64().unwrap(),
        3600
    );

    let signature = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
    let signed = format!("{}.{}", parts[0], parts[1]);
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public_key_der())
        .verify(signed.as_bytes(), &signature)
        .unwrap();
}

#[tokio::test]
async fn caches_the_token_until_it_is_close_to_expiry() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(token_reply("first", 3600))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(token_reply("second", 3600))
        .mount(&server)
        .await;
    let now = Arc::new(AtomicI64::new(1_000_000_000_000));
    let clock = now.clone();
    let p = TokenProvider::service_account_with_clock(
        inline(),
        Arc::new(Http::default()),
        &format!("{}/token", server.uri()),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    );
    assert_eq!(p.token().await.unwrap(), "first");
    assert_eq!(p.token().await.unwrap(), "first");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    now.fetch_add(3600 * 1000, Ordering::SeqCst);
    assert_eq!(p.token().await.unwrap(), "second");
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn reads_the_key_from_a_file_path_when_no_inline_key_is_given() {
    let dir = std::env::temp_dir().join(format!("play-mcp-auth-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("service-account.json");
    std::fs::write(&file, key_json()).unwrap();
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(token_reply("from-file", 3600))
        .mount(&server)
        .await;
    let auth = GoogleAuth {
        service_account_key: None,
        service_account_key_path: Some(file.to_str().unwrap().into()),
    };
    assert_eq!(provider(&server, auth).token().await.unwrap(), "from-file");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn fails_on_missing_or_malformed_keys() {
    let server = MockServer::start().await;
    let none = provider(&server, GoogleAuth::default())
        .token()
        .await
        .unwrap_err();
    assert_eq!(
        none.to_string(),
        "Error: No Google service account key configured"
    );

    let bad = |key: &str| GoogleAuth {
        service_account_key: Some(key.into()),
        service_account_key_path: None,
    };
    let e = provider(&server, bad("not json"))
        .token()
        .await
        .unwrap_err();
    assert!(e.to_string().contains("not valid JSON"));
    let e = provider(&server, bad(r#"{"client_email":"a@b.c"}"#))
        .token()
        .await
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "Error: Service account key JSON is missing client_email or private_key"
    );
    let e = provider(
        &server,
        bad(r#"{"client_email":"a@b.c","private_key":"k"}"#),
    )
    .token()
    .await
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "TypeError: \"pkcs8\" must be PKCS#8 formatted string"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn surfaces_token_exchange_failures() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(400).set_body_string("invalid_grant"))
        .mount(&server)
        .await;
    let e = provider(&server, inline()).token().await.unwrap_err();
    assert_eq!(
        e.to_string(),
        "Error: Google token exchange failed: 400 Bad Request: invalid_grant"
    );
}

#[tokio::test]
async fn fails_when_the_response_has_no_access_token() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
        .mount(&server)
        .await;
    let e = provider(&server, inline()).token().await.unwrap_err();
    assert_eq!(
        e.to_string(),
        "Error: Google token exchange returned no access_token"
    );
}
