use play_console_mcp::config::Config;
use play_console_mcp::play::auth::TokenProvider;
use play_console_mcp::play::client::{GooglePlayClient, Http, Urls};
use play_console_mcp::registry::{Ctx, CtxInner};
use play_console_mcp::server::{build_registry, PlayServer};
use rmcp::ServiceExt;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    for warning in &config.warnings {
        eprintln!("{warning}");
    }

    let urls = Urls::google();
    let http = Arc::new(Http::default());
    let token = Arc::new(TokenProvider::service_account(
        config.auth.clone(),
        http.clone(),
        &urls.token,
    ));
    let ctx = Ctx::new(CtxInner {
        client: GooglePlayClient::new(token.clone(), http.clone(), urls.publisher)
            .with_upload_base_url(urls.upload),
        reporting: GooglePlayClient::new(token.clone(), http.clone(), urls.reporting),
        custom_app: GooglePlayClient::new(token, http, urls.custom_app)
            .with_upload_base_url(urls.custom_app_upload),
        package: config.package_name,
        developer: config.developer_id,
        allow_writes: config.allow_writes,
        allow_destructive: config.allow_destructive,
    });

    let server = PlayServer::new(build_registry(ctx));
    let result = async {
        let running = server.serve(rmcp::transport::stdio()).await?;
        running.waiting().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    if let Err(e) = result {
        eprintln!("Failed to start play-console-mcp: {e}");
        std::process::exit(1);
    }
}
