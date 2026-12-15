use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct Attachment {
    pub id: Uuid,
    pub uploader_id: Uuid,
    pub project_id: Option<Uuid>,
    pub task_id: Option<Uuid>,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub storage_key: String,
    pub created_at: DateTime<Utc>,
}

/// Attachment with ready-to-use links. `markdown` can be pasted into a task
/// description: images render inline, videos become a player in the dashboard.
#[derive(Debug, Clone, Serialize)]
pub struct AttachmentView {
    pub id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub task_id: Option<Uuid>,
    /// Path relative to the server root, e.g. `/api/files/<id>`.
    pub path: String,
    /// Absolute URL built from `A2A_PUBLIC_URL`.
    pub url: String,
    pub markdown: String,
    pub created_at: DateTime<Utc>,
}

impl AttachmentView {
    pub fn from_attachment(a: &Attachment, public_url: &str) -> Self {
        let path = format!("/api/files/{}", a.id);
        let markdown = markdown_for(&a.filename, &a.content_type, &path);
        Self {
            id: a.id,
            filename: a.filename.clone(),
            content_type: a.content_type.clone(),
            size_bytes: a.size_bytes,
            task_id: a.task_id,
            url: format!("{public_url}{path}"),
            path,
            markdown,
            created_at: a.created_at,
        }
    }
}

/// Media kind is carried in the markdown so that the dashboard can render a
/// `<video>` element for `![video: name](...)`.
pub fn markdown_for(filename: &str, content_type: &str, path: &str) -> String {
    let label = filename.replace(['[', ']'], "");
    if content_type.starts_with("image/") {
        format!("![{label}]({path})")
    } else if content_type.starts_with("video/") {
        format!("![video: {label}]({path})")
    } else {
        format!("[{label}]({path})")
    }
}

/// Keeps a safe file extension (used on disk so that range-capable static
/// serving can infer the MIME type).
pub fn safe_extension(filename: &str) -> Option<String> {
    let ext = filename.rsplit_once('.')?.1.to_ascii_lowercase();
    if (1..=8).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        Some(ext)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_by_media_type() {
        assert_eq!(markdown_for("a.png", "image/png", "/f/1"), "![a.png](/f/1)");
        assert_eq!(
            markdown_for("demo.mp4", "video/mp4", "/f/2"),
            "![video: demo.mp4](/f/2)"
        );
        assert_eq!(
            markdown_for("spec.pdf", "application/pdf", "/f/3"),
            "[spec.pdf](/f/3)"
        );
    }

    #[test]
    fn extensions() {
        assert_eq!(safe_extension("Demo.MP4").as_deref(), Some("mp4"));
        assert_eq!(safe_extension("noext"), None);
        assert_eq!(safe_extension("weird.p/ng"), None);
    }
}
