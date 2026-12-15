use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{HeaderValue, Request, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use uuid::Uuid;

use crate::{
    AppError, AppResult, AppState,
    domain::{Actor, attachment::AttachmentView},
    services::attachments::{self, UploadMeta},
};

pub fn routes(max_upload_bytes: usize) -> Router<AppState> {
    Router::new()
        // Multipart overhead on top of the file itself.
        .route(
            "/files",
            post(upload).layer(DefaultBodyLimit::max(max_upload_bytes + 1024 * 1024)),
        )
        .route("/files/{id}", get(download))
}

/// `multipart/form-data` with a `file` part and an optional `task` part (`PAY-12` or UUID).
/// The `file` part must come last so the task reference is known when it streams in.
async fn upload(
    State(state): State<AppState>,
    actor: Actor,
    mut multipart: Multipart,
) -> AppResult<(StatusCode, Json<AttachmentView>)> {
    let mut task: Option<String> = None;
    while let Some(mut field) = multipart.next_field().await.map_err(bad_multipart)? {
        match field.name() {
            Some("task") => {
                let value = field.text().await.map_err(bad_multipart)?;
                task = Some(value).filter(|v| !v.trim().is_empty());
            }
            Some("file") => {
                let filename = field.file_name().unwrap_or("file").to_string();
                let content_type = field.content_type().map(str::to_string);
                let pending = attachments::prepare(&state.config, &filename);
                let mut out = tokio::fs::File::create(&pending.path)
                    .await
                    .map_err(|e| AppError::Internal(e.into()))?;
                let mut size: usize = 0;
                let write_result: AppResult<()> = async {
                    while let Some(chunk) = field.chunk().await.map_err(bad_multipart)? {
                        size += chunk.len();
                        if size > state.config.max_upload_bytes {
                            return Err(AppError::bad_request(format!(
                                "file exceeds the {} MB upload limit",
                                state.config.max_upload_bytes / 1024 / 1024
                            )));
                        }
                        out.write_all(&chunk)
                            .await
                            .map_err(|e| AppError::Internal(e.into()))?;
                    }
                    out.flush().await.map_err(|e| AppError::Internal(e.into()))?;
                    Ok(())
                }
                .await;
                if let Err(e) = write_result {
                    let _ = tokio::fs::remove_file(&pending.path).await;
                    return Err(e);
                }
                let meta = UploadMeta {
                    filename: &filename,
                    content_type: content_type.as_deref(),
                    size_bytes: size as i64,
                    task: task.as_deref(),
                };
                let view = attachments::register(&state.db, &state.config, &actor, pending, meta).await?;
                return Ok((StatusCode::CREATED, Json(view)));
            }
            _ => {}
        }
    }
    Err(AppError::bad_request("multipart body must contain a 'file' part"))
}

/// Files are served by unguessable id (capability URL) so that `<img>` and
/// `<video>` tags in rendered Markdown work without auth headers. Range
/// requests are supported for video seeking.
async fn download(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    req: Request<Body>,
) -> AppResult<Response> {
    let attachment = attachments::find(&state.db, id).await?;
    let path = state.config.uploads_dir().join(&attachment.storage_key);
    let mime: mime::Mime = attachment
        .content_type
        .parse()
        .unwrap_or(mime::APPLICATION_OCTET_STREAM);
    let Ok(res) = ServeFile::new_with_mime(&path, &mime).oneshot(req).await;
    let mut res = res.into_response();
    let disposition = format!(
        "inline; filename*=UTF-8''{}",
        percent_encode(&attachment.filename)
    );
    if let Ok(v) = HeaderValue::from_str(&disposition) {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );
    Ok(res)
}

fn bad_multipart(e: axum::extract::multipart::MultipartError) -> AppError {
    AppError::bad_request(format!("invalid multipart body: {e}"))
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
