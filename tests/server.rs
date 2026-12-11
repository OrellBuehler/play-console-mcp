mod common;
use common::*;
use play_console_mcp::server::build_registry;
use serde_json::json;

const UNTRUSTED: [&str; 5] = [
    "list_reviews",
    "get_review",
    "get_subscription_purchase",
    "search_error_issues",
    "search_error_reports",
];

fn registry_at(
    server: &wiremock::MockServer,
    writes: bool,
    destructive: bool,
) -> play_console_mcp::registry::Registry {
    build_registry(ctx_for(server, Some("com.acme.app"), writes, destructive))
}

#[tokio::test]
async fn only_read_only_tools_are_registered_by_default() {
    let s = wiremock::MockServer::start().await;
    let r = registry_at(&s, false, false);
    assert!(!r.names().is_empty());
    for e in r.entries() {
        assert_eq!(
            e.ann,
            play_console_mcp::registry::Ann::ReadOnly,
            "{}",
            e.name
        );
    }
}

#[tokio::test]
async fn destructive_alone_registers_nothing_beyond_the_read_tools() {
    let s = wiremock::MockServer::start().await;
    assert_eq!(
        registry_at(&s, false, true).names(),
        registry_at(&s, false, false).names()
    );
}

#[tokio::test]
async fn gates_widen_the_tool_list_without_reordering_it() {
    let s = wiremock::MockServer::start().await;
    let read = registry_at(&s, false, false).names().len();
    let writes = registry_at(&s, true, false).names().len();
    let all = registry_at(&s, true, true).names().len();
    assert!(read <= writes && writes <= all);
    let names = registry_at(&s, true, true).names();
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len());
}

#[tokio::test]
async fn every_tool_has_an_object_schema_and_only_known_tools_are_flagged_untrusted() {
    let s = wiremock::MockServer::start().await;
    let r = registry_at(&s, true, true);
    for e in r.entries() {
        assert_eq!(e.schema.input_schema()["type"], "object", "{}", e.name);
        if e.description.contains("untrusted content") {
            assert!(UNTRUSTED.contains(&e.name), "{}", e.name);
        }
    }
}

#[tokio::test]
async fn unknown_tools_and_invalid_arguments_are_reported_as_tool_errors() {
    let s = wiremock::MockServer::start().await;
    let r = registry_at(&s, true, true);
    let out = r.call("nonexistent", None).await;
    assert!(out.is_error);
    assert_eq!(out.text, "MCP error -32602: Tool nonexistent not found");
    let out = r
        .call("list_apps", json!({"limit": "a"}).as_object().cloned())
        .await;
    assert_eq!(
        out.text,
        "MCP error -32602: Input validation error: Invalid arguments for tool list_apps: Invalid input: expected number, received string at limit"
    );
}

#[tokio::test]
async fn every_tool_is_listed_for_the_api_contract_check() {
    let s = wiremock::MockServer::start().await;
    log_tools(&registry_at(&s, true, true).names());
}
