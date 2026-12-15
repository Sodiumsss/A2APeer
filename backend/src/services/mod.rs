//! Use-cases. Every rule about *who may do what* lives here, so the REST API
//! and the MCP server cannot drift apart.

pub mod access;
pub mod attachments;
pub mod collab;
pub mod dashboard;
pub mod projects;
pub mod sql;
pub mod tasks;
pub mod tokens;
pub mod users;

use crate::{AppError, AppResult};

/// Trims a required text field and enforces a maximum length.
pub(crate) fn required_text(field: &str, value: &str, max_chars: usize) -> AppResult<String> {
    let v = value.trim();
    if v.is_empty() {
        return Err(AppError::bad_request(format!("{field} must not be empty")));
    }
    if v.chars().count() > max_chars {
        return Err(AppError::bad_request(format!(
            "{field} must be at most {max_chars} characters"
        )));
    }
    Ok(v.to_string())
}
