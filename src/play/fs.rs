use crate::error::{Error, Result};
use std::io::ErrorKind;

pub async fn read_file(path: &str) -> Result<Vec<u8>> {
    tokio::fs::read(path).await.map_err(|e| {
        let (code, text) = match e.kind() {
            ErrorKind::NotFound => ("ENOENT", "no such file or directory"),
            ErrorKind::PermissionDenied => ("EACCES", "permission denied"),
            _ if e.raw_os_error() == Some(21) => ("EISDIR", "illegal operation on a directory"),
            _ => return Error::new(e.to_string()),
        };
        if code == "EISDIR" {
            Error::new(format!("{code}: {text}, read"))
        } else {
            Error::new(format!("{code}: {text}, open '{path}'"))
        }
    })
}

pub async fn read_text(path: &str) -> Result<String> {
    Ok(String::from_utf8_lossy(&read_file(path).await?).into_owned())
}
