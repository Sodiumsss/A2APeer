use base64::{Engine, engine::general_purpose::STANDARD};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Ctx, ToolDef, parse, to_value, tool};
use crate::{
    AppError, AppResult,
    services::attachments::{self, UploadMeta},
};

#[derive(Debug, Deserialize, JsonSchema)]
struct UploadArgs {
    /// File name including extension, e.g. `checkout-bug.png` or `demo.mp4`.
    filename: String,
    /// File content, base64-encoded.
    content_base64: String,
    /// MIME type; guessed from the extension when omitted.
    content_type: Option<String>,
    /// Task key or id to attach the file to right away.
    task: Option<String>,
}

pub fn definitions() -> Vec<ToolDef> {
    vec![tool::<UploadArgs>(
        "upload_attachment",
        "Upload attachment",
        "Upload an image, video or document. Returns a `markdown` snippet to embed in a task description or message \
         (images render inline, videos as a player) and an absolute `url`.",
        false,
    )]
}

pub async fn call(ctx: &Ctx<'_>, name: &str, args: &Value) -> Option<AppResult<Value>> {
    match name {
        "upload_attachment" => Some(upload(ctx, args).await),
        _ => None,
    }
}

async fn upload(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: UploadArgs = parse(args)?;
    // Tolerate data URLs and line-wrapped base64.
    let raw = a
        .content_base64
        .split_once("base64,")
        .map_or(a.content_base64.as_str(), |(_, b)| b);
    let cleaned: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = STANDARD
        .decode(cleaned)
        .map_err(|e| AppError::bad_request(format!("content_base64 is not valid base64: {e}")))?;
    let meta = UploadMeta {
        filename: &a.filename,
        content_type: a.content_type.as_deref(),
        size_bytes: bytes.len() as i64,
        task: a.task.as_deref(),
    };
    to_value(attachments::store_bytes(&ctx.state.db, &ctx.state.config, ctx.actor, &bytes, meta).await?)
}
