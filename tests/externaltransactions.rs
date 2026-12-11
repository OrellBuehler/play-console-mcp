mod common;
use common::*;
use play_console_mcp::tools::externaltransactions::register;
use serde_json::json;

const APP: &str = "/androidpublisher/v3/applications/com.acme.app";

#[tokio::test]
async fn get_external_transaction_reads_the_transaction_by_id() {
    let e = default_env(register).await;
    e.script(vec![ok(
        json!({"externalTransactionId": "tx-1", "transactionState": "TRANSACTION_REPORTED"}),
    )])
    .await;
    let res = e
        .call(
            "get_external_transaction",
            json!({"external_transaction_id": "tx-1"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [format!("GET {APP}/externalTransactions/tx-1")]
    );
    assert_eq!(parsed(&res)["transactionState"], "TRANSACTION_REPORTED");
}

#[tokio::test]
async fn create_external_transaction_posts_the_transaction_with_its_id_as_query() {
    let e = default_env(register).await;
    e.script(vec![ok(json!({"externalTransactionId": "tx-1"}))])
        .await;
    let transaction = json!({
        "originalPreTaxAmount": {"priceMicros": "9990000", "currency": "EUR"},
        "originalTaxAmount": {"priceMicros": "790000", "currency": "EUR"},
        "transactionTime": "2026-12-01T10:00:00Z",
        "userTaxAddress": {"regionCode": "DE"},
        "oneTimeTransaction": {"externalTransactionToken": "etok"},
    });
    let res = e
        .call(
            "create_external_transaction",
            json!({"external_transaction_id": "tx-1", "transaction": transaction}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [format!("POST {APP}/externalTransactions")]
    );
    assert_eq!(
        e.query(0, "externalTransactionId").await.as_deref(),
        Some("tx-1")
    );
    assert_eq!(e.body(0).await, transaction);
    assert_eq!(parsed(&res)["externalTransactionId"], "tx-1");
}

#[tokio::test]
async fn refund_external_transaction_sends_a_full_or_a_partial_refund() {
    let e = default_env(register).await;
    e.script(vec![
        ok(json!({})),
        ok(json!({"transactionState": "TRANSACTION_REPORTED"})),
    ])
    .await;
    e.call(
        "refund_external_transaction",
        json!({"external_transaction_id": "tx-1", "refund_time": "2026-12-05T14:30:00Z"}),
    )
    .await;
    let res = e
        .call(
            "refund_external_transaction",
            json!({
                "external_transaction_id": "tx-1",
                "refund_time": "2026-12-05T14:30:00Z",
                "partial_refund": {
                    "refund_id": "r-1",
                    "refund_pre_tax_amount": {"price_micros": "4990000", "currency": "EUR"},
                },
            }),
        )
        .await;
    assert_eq!(
        e.calls().await,
        [
            format!("POST {APP}/externalTransactions/tx-1:refund"),
            format!("POST {APP}/externalTransactions/tx-1:refund"),
        ]
    );
    assert_eq!(
        e.body(0).await,
        json!({"refundTime": "2026-12-05T14:30:00Z", "fullRefund": {}})
    );
    assert_eq!(
        e.body(1).await,
        json!({
            "refundTime": "2026-12-05T14:30:00Z",
            "partialRefund": {
                "refundId": "r-1",
                "refundPreTaxAmount": {"priceMicros": "4990000", "currency": "EUR"},
            },
        })
    );
    assert_eq!(parsed(&res)["transactionState"], "TRANSACTION_REPORTED");
}

#[test]
fn registers_create_with_writes_and_refund_with_writes_and_destructive() {
    assert_eq!(names(register, false, false), ["get_external_transaction"]);
    assert_eq!(names(register, false, true), ["get_external_transaction"]);
    assert_eq!(
        names(register, true, false),
        ["get_external_transaction", "create_external_transaction"]
    );
    assert_eq!(
        names(register, true, true),
        [
            "get_external_transaction",
            "create_external_transaction",
            "refund_external_transaction"
        ]
    );
}
