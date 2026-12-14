mod common;
use play_console_mcp::play::auth::TokenProvider;
use play_console_mcp::play::client::{GooglePlayClient, Http, Query, Urls};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use wiremock::matchers::{any, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn setup() -> (MockServer, GooglePlayClient) {
    let server = MockServer::start().await;
    let urls = Urls::at_origin(&server.uri());
    let client = GooglePlayClient::new(
        TokenProvider::fixed("tok"),
        Arc::new(Http::default()),
        urls.publisher,
    )
    .with_upload_base_url(urls.upload);
    (server, client)
}

#[tokio::test]
async fn prefixes_the_base_url_and_sends_the_bearer_token() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"tracks":[]}"#))
        .mount(&server)
        .await;
    let res = client
        .get("/applications/com.acme.app/edits/1/tracks", Query::new())
        .await
        .unwrap();
    assert_eq!(res, json!({"tracks": []}));
    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(
        req.url.path(),
        "/androidpublisher/v3/applications/com.acme.app/edits/1/tracks"
    );
    assert_eq!(req.headers.get("authorization").unwrap(), "Bearer tok");
    assert_eq!(req.headers.get("accept").unwrap(), "application/json");
}

#[tokio::test]
async fn skips_unset_params_joins_arrays_and_stringifies_the_rest() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
        .mount(&server)
        .await;
    client
        .get(
            "/x",
            Query::new()
                .add("a", None::<String>)
                .add("b", vec!["p".to_string(), "q".to_string()])
                .add("c", 5i64)
                .add("d", true)
                .add("e", Vec::<String>::new())
                .add("f", 0.25f64)
                .add("g", "a b&c"),
        )
        .await
        .unwrap();
    let req = &server.received_requests().await.unwrap()[0];
    let pairs: Vec<(String, String)> = req
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
    assert_eq!(
        pairs,
        [
            pair("b", "p,q"),
            pair("c", "5"),
            pair("d", "true"),
            pair("f", "0.25"),
            pair("g", "a b&c")
        ]
    );
    assert!(req.url.query().unwrap().contains("g=a+b%26c"));
}

#[tokio::test]
async fn post_sends_a_json_body_with_a_content_type_and_supports_query_params() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
        .mount(&server)
        .await;
    client
        .post(
            "/edits/1:commit",
            None,
            Query::new().add("changesNotSentForReview", true),
        )
        .await
        .unwrap();
    client
        .post("/edits", Some(&json!({"a": 1})), Query::new())
        .await
        .unwrap();
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs[0].url.query(), Some("changesNotSentForReview=true"));
    assert_eq!(reqs[0].method.as_str(), "POST");
    assert!(reqs[0].body.is_empty());
    assert!(reqs[0].headers.get("content-type").is_none());
    assert_eq!(reqs[0].headers.get("content-length").unwrap(), "0");
    assert_eq!(reqs[1].body, br#"{"a":1}"#);
    assert_eq!(
        reqs[1].headers.get("content-type").unwrap(),
        "application/json"
    );
}

#[tokio::test]
async fn put_and_patch_send_the_body_and_return_the_parsed_response() {
    let (server, client) = setup().await;
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"track":"production"}"#))
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"title":"Acme"}"#))
        .mount(&server)
        .await;
    let put = client
        .put(
            "/tracks/production",
            &json!({"track": "production"}),
            Query::new(),
        )
        .await
        .unwrap();
    assert_eq!(put["track"], "production");
    let patch = client
        .patch("/listings/en-US", &json!({"title": "Acme"}), Query::new())
        .await
        .unwrap();
    assert_eq!(patch["title"], "Acme");
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs[1].body, br#"{"title":"Acme"}"#);
}

#[tokio::test]
async fn upload_posts_bytes_to_the_upload_host_with_the_given_content_type() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"image":{"id":"img-1"}}"#))
        .mount(&server)
        .await;
    let res = client
        .upload(
            "/applications/com.acme.app/edits/1/listings/en-US/icon",
            vec![1, 2, 3],
            "image/png",
            Query::new(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(res["image"]["id"], "img-1");
    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(
        req.url.path(),
        "/upload/androidpublisher/v3/applications/com.acme.app/edits/1/listings/en-US/icon"
    );
    assert_eq!(req.url.query(), Some("uploadType=media"));
    assert_eq!(req.method.as_str(), "POST");
    assert_eq!(req.body, [1, 2, 3]);
    assert_eq!(req.headers.get("content-type").unwrap(), "image/png");
}

#[tokio::test]
async fn upload_reports_its_own_timeout_instead_of_the_client_default() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(500)))
        .mount(&server)
        .await;
    let e = client
        .upload(
            "/x",
            vec![1],
            "application/octet-stream",
            Query::new(),
            Some(50),
        )
        .await
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "Error: Google Play request timed out after 50ms"
    );
}

#[tokio::test]
async fn rewraps_request_timeouts_with_a_friendly_message() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(500)))
        .mount(&server)
        .await;
    let client = client.with_timeout_ms(50);
    let e = client.get("/x", Query::new()).await.unwrap_err();
    assert_eq!(
        e.to_string(),
        "Error: Google Play request timed out after 50ms"
    );
}

#[tokio::test]
async fn tolerates_an_empty_response_body_except_for_get() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    assert_eq!(
        client
            .post("/edits/1:validate", None, Query::new())
            .await
            .unwrap(),
        json!({})
    );
    let e = client.get("/x", Query::new()).await.unwrap_err();
    assert_eq!(e.to_string(), "SyntaxError: Unexpected end of JSON input");
}

#[tokio::test]
async fn del_issues_a_delete_and_ignores_the_body() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path(
            "/androidpublisher/v3/applications/com.acme.app/edits/1",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string("ignored"))
        .mount(&server)
        .await;
    client
        .del("/applications/com.acme.app/edits/1", Query::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn throws_with_status_status_text_and_body_on_non_2xx() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(403).set_body_string("The caller does not have permission"),
        )
        .mount(&server)
        .await;
    let e = client.get("/x", Query::new()).await.unwrap_err();
    assert_eq!(
        e.to_string(),
        "Error: 403 Forbidden: The caller does not have permission"
    );
}

#[tokio::test]
async fn reports_connection_failures_like_a_failed_fetch() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let urls = Urls::at_origin(&format!("http://{}", listener.local_addr().unwrap()));
    drop(listener);
    let client = GooglePlayClient::new(
        TokenProvider::fixed("tok"),
        Arc::new(Http::default()),
        urls.publisher,
    );
    let e = client.get("/x", Query::new()).await.unwrap_err();
    assert_eq!(e.to_string(), "TypeError: fetch failed");
}

#[test]
fn urls_default_to_google_and_can_be_pointed_at_a_mock_origin() {
    let g = Urls::google();
    assert_eq!(
        g.publisher,
        "https://androidpublisher.googleapis.com/androidpublisher/v3"
    );
    assert_eq!(
        g.upload,
        "https://androidpublisher.googleapis.com/upload/androidpublisher/v3"
    );
    assert_eq!(
        g.reporting,
        "https://playdeveloperreporting.googleapis.com/v1beta1"
    );
    assert_eq!(
        g.custom_app,
        "https://playcustomapp.googleapis.com/playcustomapp/v1"
    );
    assert_eq!(
        g.custom_app_upload,
        "https://playcustomapp.googleapis.com/upload/playcustomapp/v1"
    );
    assert_eq!(g.token, "https://oauth2.googleapis.com/token");
    let m = Urls::at_origin("http://127.0.0.1:9/");
    assert_eq!(m.publisher, "http://127.0.0.1:9/androidpublisher/v3");
    assert_eq!(m.token, "http://127.0.0.1:9/token");
}
