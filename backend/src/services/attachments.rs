use std::path::PathBuf;

use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::{access, tasks};
use crate::{
    AppError, AppResult,
    config::Config,
    domain::{
        Actor,
        attachment::{Attachment, AttachmentView, safe_extension},
    },
};

/// A destination on disk reserved for an upload that has not been registered yet.
pub struct PendingFile {
    pub id: Uuid,
    pub storage_key: String,
    pub path: PathBuf,
}

pub fn prepare(config: &Config, filename: &str) -> PendingFile {
    let id = Uuid::new_v4();
    let storage_key = match safe_extension(filename) {
        Some(ext) => format!("{id}.{ext}"),
        None => id.to_string(),
    };
    PendingFile {
        path: config.uploads_dir().join(&storage_key),
        id,
        storage_key,
    }
}

pub struct UploadMeta<'a> {
    pub filename: &'a str,
    pub content_type: Option<&'a str>,
    pub size_bytes: i64,
    /// Optional task reference (`PAY-12` or UUID) to attach the file to.
    pub task: Option<&'a str>,
}

/// Records an already-written file. Removes it from disk if registration fails.
pub async fn register(
    db: &PgPool,
    config: &Config,
    actor: &Actor,
    file: PendingFile,
    meta: UploadMeta<'_>,
) -> AppResult<AttachmentView> {
    let result = register_inner(db, config, actor, &file, meta).await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&file.path).await;
    }
    result
}

async fn register_inner(
    db: &PgPool,
    config: &Config,
    actor: &Actor,
    file: &PendingFile,
    meta: UploadMeta<'_>,
) -> AppResult<AttachmentView> {
    let (task_id, project_id) = match meta.task {
        Some(reference) => {
            let task = tasks::resolve(db, reference).await?;
            access::load_project(db, actor, task.project_id).await?;
            (Some(task.id), Some(task.project_id))
        }
        None => (None, None),
    };
    let filename = clean_filename(meta.filename);
    let content_type = meta
        .content_type
        .filter(|c| !c.is_empty() && *c != "application/octet-stream")
        .map(str::to_string)
        .unwrap_or_else(|| guess_content_type(&filename).to_string());

    let attachment: Attachment = sqlx::query_as(
        "INSERT INTO attachments (id, uploader_id, project_id, task_id, filename, content_type, size_bytes, storage_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *",
    )
    .bind(file.id)
    .bind(actor.id())
    .bind(project_id)
    .bind(task_id)
    .bind(filename)
    .bind(content_type)
    .bind(meta.size_bytes)
    .bind(&file.storage_key)
    .fetch_one(db)
    .await?;
    Ok(AttachmentView::from_attachment(&attachment, &config.public_url))
}

/// Stores an in-memory file (used by the MCP `upload_attachment` tool).
pub async fn store_bytes(
    db: &PgPool,
    config: &Config,
    actor: &Actor,
    bytes: &[u8],
    meta: UploadMeta<'_>,
) -> AppResult<AttachmentView> {
    if bytes.is_empty() {
        return Err(AppError::bad_request("file is empty"));
    }
    if bytes.len() > config.max_upload_bytes {
        return Err(AppError::bad_request(format!(
            "file exceeds the {} MB upload limit",
            config.max_upload_bytes / 1024 / 1024
        )));
    }
    let file = prepare(config, meta.filename);
    tokio::fs::write(&file.path, bytes)
        .await
        .map_err(|e| AppError::Internal(e.into()))?;
    register(
        db,
        config,
        actor,
        file,
        UploadMeta {
            size_bytes: bytes.len() as i64,
            ..meta
        },
    )
    .await
}

pub async fn find(db: &PgPool, id: Uuid) -> AppResult<Attachment> {
    sqlx::query_as("SELECT * FROM attachments WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found("file not found"))
}

pub async fn list_for_task(db: &PgPool, public_url: &str, task_id: Uuid) -> AppResult<Vec<AttachmentView>> {
    let rows: Vec<Attachment> =
        sqlx::query_as("SELECT * FROM attachments WHERE task_id = $1 ORDER BY created_at")
            .bind(task_id)
            .fetch_all(db)
            .await?;
    Ok(rows
        .iter()
        .map(|a| AttachmentView::from_attachment(a, public_url))
        .collect())
}

/// Files referenced from a task description become attachments of that task,
/// so uploading first and writing the description later "just works".
pub async fn link_from_markdown<'e>(
    exec: impl PgExecutor<'e>,
    actor: &Actor,
    task_id: Uuid,
    project_id: Uuid,
    markdown: &str,
) -> AppResult<()> {
    let ids = extract_file_ids(markdown);
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE attachments SET task_id = $1, project_id = $2
         WHERE id = ANY($3) AND task_id IS NULL AND uploader_id = $4",
    )
    .bind(task_id)
    .bind(project_id)
    .bind(&ids)
    .bind(actor.id())
    .execute(exec)
    .await?;
    Ok(())
}

pub fn extract_file_ids(markdown: &str) -> Vec<Uuid> {
    const MARKER: &str = "/api/files/";
    let mut ids: Vec<Uuid> = markdown
        .match_indices(MARKER)
        .filter_map(|(i, _)| markdown.get(i + MARKER.len()..i + MARKER.len() + 36))
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

fn clean_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let name: String = base.chars().filter(|c| !c.is_control()).take(200).collect();
    if name.is_empty() { "file".to_string() } else { name }
}

fn guess_content_type(filename: &str) -> &'static str {
    match safe_extension(filename).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("mp4" | "m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("pdf") => "application/pdf",
        Some("md") => "text/markdown",
        Some("txt" | "log") => "text/plain",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_file_links_in_markdown() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let md = format!(
            "why: ![shot](/api/files/{a}) and [log](http://x/api/files/{b}) and again /api/files/{a} /api/files/bad"
        );
        let mut expected = vec![a, b];
        expected.sort();
        assert_eq!(extract_file_ids(&md), expected);
    }

    #[test]
    fn filenames_and_types() {
        assert_eq!(clean_filename("C:\\Users\\x\\shot.png"), "shot.png");
        assert_eq!(clean_filename("  "), "file");
        assert_eq!(guess_content_type("demo.MP4"), "video/mp4");
        assert_eq!(guess_content_type("x.bin"), "application/octet-stream");
    }
}
