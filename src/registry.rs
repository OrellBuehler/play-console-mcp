use crate::error::{Error, Result};
use crate::play::client::GooglePlayClient;
use crate::play::format::{resolve_developer, resolve_package, stringify};
use crate::schema::S;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::future::Future;
use std::ops::Deref;
use std::pin::Pin;
use std::sync::Arc;

pub struct CtxInner {
    pub client: GooglePlayClient,
    pub reporting: GooglePlayClient,
    pub custom_app: GooglePlayClient,
    pub package: Option<String>,
    pub developer: Option<String>,
    pub allow_writes: bool,
    pub allow_destructive: bool,
}

#[derive(Clone)]
pub struct Ctx(Arc<CtxInner>);

impl Ctx {
    pub fn new(inner: CtxInner) -> Self {
        Self(Arc::new(inner))
    }

    pub fn package(&self, args: &Args) -> Result<String> {
        resolve_package(args.str("package_name"), self.package.as_deref())
    }

    pub fn developer(&self, args: &Args) -> Result<String> {
        resolve_developer(args.str("developer_id"), self.developer.as_deref())
    }
}

impl Deref for Ctx {
    type Target = CtxInner;
    fn deref(&self) -> &CtxInner {
        &self.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Args(pub Map<String, Value>);

impl Args {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Value::as_str)
    }

    pub fn req(&self, key: &str) -> &str {
        self.str(key).unwrap_or("")
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.0.get(key).and_then(Value::as_bool)
    }

    pub fn f64(&self, key: &str) -> Option<f64> {
        self.0.get(key).and_then(Value::as_f64)
    }

    pub fn i64(&self, key: &str) -> Option<i64> {
        self.0.get(key).and_then(Value::as_i64)
    }

    pub fn strings(&self, key: &str) -> Option<Vec<String>> {
        self.0.get(key).and_then(Value::as_array).map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
    }

    pub fn parse<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_value(Value::Object(self.0.clone()))
            .map_err(|e| Error::named("TypeError", e.to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ann {
    ReadOnly,
    Additive,
    Destructive,
}

impl Ann {
    pub fn to_tool(self) -> rmcp::model::ToolAnnotations {
        let base = rmcp::model::ToolAnnotations::new().open_world(true);
        match self {
            Ann::ReadOnly => base.read_only(true),
            Ann::Additive => base.read_only(false).destructive(false).idempotent(false),
            Ann::Destructive => base.read_only(false).destructive(true).idempotent(true),
        }
    }
}

pub type Handler =
    Arc<dyn Fn(Ctx, Args) -> Pin<Box<dyn Future<Output = Result<Value>> + Send>> + Send + Sync>;

pub struct Entry {
    pub name: &'static str,
    pub description: String,
    pub schema: S,
    pub ann: Ann,
    pub handler: Handler,
}

pub struct Outcome {
    pub text: String,
    pub is_error: bool,
}

pub struct Registry {
    pub ctx: Ctx,
    entries: Vec<Entry>,
    index: HashMap<&'static str, usize>,
}

impl Registry {
    pub fn new(ctx: Ctx) -> Self {
        Self {
            ctx,
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }

    pub fn tool<F, Fut>(
        &mut self,
        name: &'static str,
        description: impl Into<String>,
        schema: S,
        ann: Ann,
        handler: F,
    ) where
        F: Fn(Ctx, Args) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value>> + Send + 'static,
    {
        let handler: Handler = Arc::new(move |c, a| Box::pin(handler(c, a)));
        self.index.insert(name, self.entries.len());
        self.entries.push(Entry {
            name,
            description: description.into(),
            schema,
            ann,
            handler,
        });
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.entries.iter().map(|e| e.name).collect()
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.index.get(name).map(|i| &self.entries[*i])
    }

    pub async fn call(&self, name: &str, arguments: Option<Map<String, Value>>) -> Outcome {
        let Some(entry) = self.entry(name) else {
            return Outcome {
                text: format!("MCP error -32602: Tool {name} not found"),
                is_error: true,
            };
        };
        let raw = Value::Object(arguments.unwrap_or_default());
        let parsed = match entry.schema.parse(Some(&raw)) {
            Ok(Value::Object(m)) => Args(m),
            Ok(_) => Args::default(),
            Err(msg) => {
                return Outcome {
                    text: format!(
                        "MCP error -32602: Input validation error: Invalid arguments for tool {name}: {msg}"
                    ),
                    is_error: true,
                }
            }
        };
        match (entry.handler)(self.ctx.clone(), parsed).await {
            Ok(v) => Outcome {
                text: stringify(&v),
                is_error: false,
            },
            Err(e) => Outcome {
                text: e.to_string(),
                is_error: true,
            },
        }
    }
}
