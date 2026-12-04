use crate::error::{Error, Result};
use crate::schema::normalize;
use serde_json::Value;

pub fn stringify(data: &Value) -> String {
    match data {
        Value::String(s) => s.clone(),
        other => serde_json::to_string(&normalize(other)).unwrap_or_default(),
    }
}

pub fn resolve_package(package_name: Option<&str>, default: Option<&str>) -> Result<String> {
    let pkg = first_trimmed(package_name, default);
    if pkg.is_empty() {
        return Err(Error::new(
            "No package name given. Pass package_name (e.g. 'com.acme.app') or set GOOGLE_PLAY_PACKAGE_NAME.",
        ));
    }
    Ok(pkg)
}

pub fn resolve_developer(developer_id: Option<&str>, default: Option<&str>) -> Result<String> {
    let id = first_trimmed(developer_id, default);
    if id.is_empty() {
        return Err(Error::new(
            "No developer account ID given. Pass developer_id or set GOOGLE_PLAY_DEVELOPER_ID. It is the number in the Play Console URL: play.google.com/console/developers/<id>.",
        ));
    }
    Ok(id)
}

fn first_trimmed(a: Option<&str>, b: Option<&str>) -> String {
    let a = a.unwrap_or("").trim();
    if !a.is_empty() {
        return a.to_string();
    }
    b.unwrap_or("").trim().to_string()
}

pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stringify_passes_strings_through_unquoted() {
        assert_eq!(stringify(&json!("plain text")), "plain text");
        assert_eq!(stringify(&json!({"a": 1})), r#"{"a":1}"#);
        assert_eq!(stringify(&json!({"a": 1.0})), r#"{"a":1}"#);
    }

    #[test]
    fn resolve_package_prefers_the_explicit_argument() {
        assert_eq!(
            resolve_package(Some("com.acme.app"), Some("com.default.app")).unwrap(),
            "com.acme.app"
        );
        assert_eq!(
            resolve_package(None, Some("com.default.app")).unwrap(),
            "com.default.app"
        );
        assert_eq!(
            resolve_package(Some("  "), Some("com.default.app")).unwrap(),
            "com.default.app"
        );
    }

    #[test]
    fn resolve_package_errors_when_neither_is_set() {
        let e = resolve_package(None, None).unwrap_err();
        assert!(e.to_string().contains("No package name given"));
    }

    #[test]
    fn resolve_developer_errors_when_neither_is_set() {
        assert_eq!(resolve_developer(Some(" 7 "), None).unwrap(), "7");
        assert!(resolve_developer(None, None)
            .unwrap_err()
            .to_string()
            .contains("No developer account ID given"));
    }

    #[test]
    fn encodes_like_encode_uri_component() {
        assert_eq!(encode_uri_component("a b/c:d"), "a%20b%2Fc%3Ad");
        assert_eq!(encode_uri_component("it's(ok)*~!"), "it's(ok)*~!");
        assert_eq!(encode_uri_component("ä"), "%C3%A4");
    }
}
