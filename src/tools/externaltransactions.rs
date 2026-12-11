use crate::prelude::*;

fn id_arg() -> S {
    string().describe("External transaction ID, 1-63 characters of a-z, A-Z, 0-9, _ and -. As chosen when the transaction was reported with create_external_transaction. Must not contain personal data such as emails.")
}

fn transaction_path(pkg: &str, id: &str) -> String {
    format!(
        "/applications/{}/externalTransactions/{}",
        enc(pkg),
        enc(id)
    )
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_external_transaction",
        "Get a transaction that was reported to Google Play for alternative billing or external offers (EEA, user choice billing). Returns externalTransactionId, transactionState (TRANSACTION_REPORTED or TRANSACTION_CANCELED), transactionTime, createTime, originalPreTaxAmount and originalTaxAmount, currentPreTaxAmount and currentTaxAmount (after refunds), userTaxAddress, the oneTimeTransaction or recurringTransaction details and testPurchase for test transactions.",
        object(vec![("external_transaction_id", id_arg()), ("package_name", package_arg())]),
        Ann::ReadOnly,
        get_external_transaction,
    );

    if !r.ctx.allow_writes {
        return;
    }

    r.tool(
        "create_external_transaction",
        "Report a transaction that was made outside Google Play Billing (alternative billing, user choice billing or external offers) to Google Play, so the service fee can be computed. The transaction ID must be unique across the app's transactions and cannot be reused. A reported transaction cannot be deleted, only refunded with refund_external_transaction. Returns the created transaction with its transactionState and createTime.",
        object(vec![
            ("external_transaction_id", id_arg().describe("ID to give the transaction: 1-63 characters of a-z, A-Z, 0-9, _ and -, unique across all transactions of the app. Must not contain personal data such as emails.")),
            ("transaction", resource_arg("The ExternalTransaction in Google's format without the output-only fields: {originalPreTaxAmount:{priceMicros:'9990000',currency:'EUR'}, originalTaxAmount:{priceMicros:'790000',currency:'EUR'}, transactionTime:'2026-12-01T10:00:00Z', userTaxAddress:{regionCode:'DE'}} plus exactly one of oneTimeTransaction {externalTransactionToken} or recurringTransaction {externalTransactionToken (first payment only), initialExternalTransactionId (later payments), externalSubscription {subscriptionType:'RECURRING'|'PREPAID'}}. Optional: externalOfferDetails, externalContentLinkDetails, transactionProgramCode. priceMicros is the price in millionths of the currency unit, as a string.")),
            ("package_name", package_arg()),
        ]),
        Ann::Additive,
        create_external_transaction,
    );

    if !r.ctx.allow_destructive {
        return;
    }

    r.tool(
        "refund_external_transaction",
        "Report a full or partial refund of an external transaction to Google Play, which adjusts the service fee. This only records the refund with Google: the money must be returned to the customer through your own payment provider. Cannot be undone. Without partial_refund the whole remaining amount is refunded. Check the amounts with get_external_transaction first. Returns the updated transaction.",
        object(vec![
            ("external_transaction_id", id_arg()),
            ("refund_time", string().describe("When the refund happened, RFC 3339, e.g. '2026-12-05T14:30:00Z'")),
            ("partial_refund", object(vec![
                ("refund_id", string().describe("Unique ID of this partial refund within the transaction. Cannot be reused once the refund succeeded.")),
                ("refund_pre_tax_amount", object(vec![
                    ("price_micros", string().describe("Amount in millionths of the currency unit, as a string, e.g. '4990000' for 4.99")),
                    ("currency", string().describe("ISO 4217 currency code, e.g. 'EUR'")),
                ]).describe("Pre-tax amount to refund, less than the remaining pre-tax amount of the transaction")),
            ]).optional().describe("Refund only part of the transaction. Omit for a full refund of the remaining amount.")),
            ("package_name", package_arg()),
        ]),
        Ann::Destructive,
        refund_external_transaction,
    );
}

async fn get_external_transaction(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .get(
            &transaction_path(&pkg, a.req("external_transaction_id")),
            Query::new(),
        )
        .await
}

async fn create_external_transaction(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    c.client
        .post(
            &format!("/applications/{}/externalTransactions", enc(&pkg)),
            a.get("transaction"),
            Query::new().add("externalTransactionId", a.get("external_transaction_id")),
        )
        .await
}

async fn refund_external_transaction(c: Ctx, a: Args) -> Result<Value> {
    let pkg = c.package(&a)?;
    let mut body = json!({"refundTime": a.req("refund_time")});
    match a.get("partial_refund") {
        Some(partial) => {
            let amount = &partial["refund_pre_tax_amount"];
            body["partialRefund"] = json!({
                "refundId": partial["refund_id"],
                "refundPreTaxAmount": {
                    "priceMicros": amount["price_micros"],
                    "currency": amount["currency"],
                },
            });
        }
        None => body["fullRefund"] = json!({}),
    }
    c.client
        .post(
            &format!(
                "{}:refund",
                transaction_path(&pkg, a.req("external_transaction_id"))
            ),
            Some(&body),
            Query::new(),
        )
        .await
}
