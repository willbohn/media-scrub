use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Multipart, Query};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use media_scrub_core::{
    scrub_audio, scrub_bundle, scrub_image, scrub_text, scrub_video, BundleItem, BundleOutputItem,
    MediaKind, ScrubError, ScrubOptions, ScrubPreset, ScrubReport, VERSION,
};
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

const MAX_BODY_BYTES: usize = 100 * 1024 * 1024; // 100 MiB

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

#[derive(Debug, Deserialize)]
struct TextRequest {
    text: String,
    #[serde(default)]
    preset: Option<String>,
    #[serde(default)]
    normalize_homoglyphs: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct BinaryQuery {
    #[serde(default)]
    preset: Option<String>,
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    jpeg_quality: Option<u8>,
}

#[derive(Debug, Serialize)]
struct BundleItemResponse {
    id: String,
    kind: MediaKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    data_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mime_type: Option<String>,
    report: ScrubReport,
}

#[derive(Debug, Serialize)]
struct BundleResponse {
    items: Vec<BundleItemResponse>,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(ErrorBody { error: self.1 })).into_response()
    }
}

impl From<ScrubError> for ApiError {
    fn from(err: ScrubError) -> Self {
        let code = match err {
            ScrubError::InvalidPreset(_)
            | ScrubError::UnsupportedFormat(_)
            | ScrubError::InvalidInput(_) => StatusCode::BAD_REQUEST,
            ScrubError::FfmpegNotFound(_) => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError(code, err.to_string())
    }
}

/// Build the Axum router for the media-scrub HTTP API.
pub fn build_router() -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/v1/scrub/text", post(handle_scrub_text))
        .route("/v1/scrub/image", post(handle_scrub_image))
        .route("/v1/scrub/audio", post(handle_scrub_audio))
        .route("/v1/scrub/video", post(handle_scrub_video))
        .route("/v1/scrub/bundle", post(handle_scrub_bundle))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: VERSION,
    })
}

fn parse_preset(raw: Option<&str>) -> Result<ScrubPreset, ApiError> {
    match raw {
        None => Ok(ScrubPreset::Balanced),
        Some(s) => s.parse::<ScrubPreset>().map_err(ApiError::from),
    }
}

async fn handle_scrub_text(
    Json(req): Json<TextRequest>,
) -> Result<Json<media_scrub_core::TextScrubResult>, ApiError> {
    let mut opts = ScrubOptions::with_preset(parse_preset(req.preset.as_deref())?);
    if let Some(norm) = req.normalize_homoglyphs {
        opts.normalize_homoglyphs = norm;
    }
    let res = scrub_text(&req.text, &opts)?;
    Ok(Json(res))
}

async fn handle_scrub_image(
    Query(q): Query<BinaryQuery>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let mut opts = ScrubOptions::with_preset(parse_preset(q.preset.as_deref())?);
    opts.jpeg_quality = q.jpeg_quality;
    let res = tokio::task::spawn_blocking(move || scrub_image(&body, &opts))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(binary_response(res))
}

async fn handle_scrub_audio(
    Query(q): Query<BinaryQuery>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let opts = ScrubOptions::with_preset(parse_preset(q.preset.as_deref())?);
    let hint = q.filename;
    let res = tokio::task::spawn_blocking(move || scrub_audio(&body, hint.as_deref(), &opts))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(binary_response(res))
}

async fn handle_scrub_video(
    Query(q): Query<BinaryQuery>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let opts = ScrubOptions::with_preset(parse_preset(q.preset.as_deref())?);
    let hint = q.filename;
    let res = tokio::task::spawn_blocking(move || scrub_video(&body, hint.as_deref(), &opts))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(binary_response(res))
}

async fn handle_scrub_bundle(mut multipart: Multipart) -> Result<Json<BundleResponse>, ApiError> {
    let mut preset = ScrubPreset::Balanced;
    let mut items = Vec::new();
    let mut idx = 0usize;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("multipart error: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        let filename = field.file_name().map(|s| s.to_string());
        let content_type = field.content_type().map(|s| s.to_string());

        if name == "preset" {
            let txt = field
                .text()
                .await
                .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
            preset = parse_preset(Some(&txt))?;
            continue;
        }

        if name == "text" || name.starts_with("text_") {
            let content = field
                .text()
                .await
                .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
            items.push(BundleItem::Text {
                id: format!("item_{idx}"),
                content,
            });
            idx += 1;
            continue;
        }

        let data = field
            .bytes()
            .await
            .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?
            .to_vec();

        let kind_hint = name.to_ascii_lowercase();
        let ct = content_type.as_deref().unwrap_or("").to_ascii_lowercase();

        if kind_hint.starts_with("image") || ct.starts_with("image/") {
            items.push(BundleItem::Image {
                id: format!("item_{idx}"),
                filename,
                bytes: data,
            });
        } else if kind_hint.starts_with("audio") || ct.starts_with("audio/") {
            items.push(BundleItem::Audio {
                id: format!("item_{idx}"),
                filename,
                bytes: data,
            });
        } else if kind_hint.starts_with("video") || ct.starts_with("video/") {
            items.push(BundleItem::Video {
                id: format!("item_{idx}"),
                filename,
                bytes: data,
            });
        } else {
            return Err(ApiError(
                StatusCode::BAD_REQUEST,
                format!("unrecognized multipart field '{name}' (use text, image, audio, or video)"),
            ));
        }
        idx += 1;
    }

    let opts = ScrubOptions::with_preset(preset);
    let result = tokio::task::spawn_blocking(move || scrub_bundle(items, &opts))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;

    let out = result
        .items
        .into_iter()
        .map(|item| match item {
            BundleOutputItem::Text { id, result } => BundleItemResponse {
                id,
                kind: MediaKind::Text,
                filename: None,
                text: Some(result.text),
                data_base64: None,
                mime_type: Some("text/plain; charset=utf-8".to_string()),
                report: result.report,
            },
            BundleOutputItem::Binary {
                id,
                kind,
                filename,
                result,
            } => BundleItemResponse {
                id,
                kind,
                filename,
                text: None,
                data_base64: Some(BASE64.encode(&result.bytes)),
                mime_type: Some(result.mime_type),
                report: result.report,
            },
        })
        .collect();

    Ok(Json(BundleResponse { items: out }))
}

fn binary_response(res: media_scrub_core::BinaryScrubResult) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(ct) = HeaderValue::from_str(&res.mime_type) {
        headers.insert(header::CONTENT_TYPE, ct);
    }
    if let Ok(report_json) = serde_json::to_string(&res.report) {
        if let Ok(val) = HeaderValue::from_str(&report_json) {
            headers.insert("x-media-scrub-report", val);
        }
    }
    (StatusCode::OK, headers, res.bytes).into_response()
}
