use media_scrub_core::{
    scrub_audio as core_scrub_audio, scrub_image as core_scrub_image,
    scrub_text as core_scrub_text, scrub_video as core_scrub_video, ScrubOptions, ScrubPreset,
    VERSION,
};
use napi::bindgen_prelude::*;
use napi_derive::napi;

#[napi(object)]
pub struct TextResult {
    pub text: String,
    pub report_json: String,
}

#[napi(object)]
pub struct BinaryResult {
    pub data: Buffer,
    pub mime_type: String,
    pub report_json: String,
}

fn parse_opts(preset: Option<String>, normalize_homoglyphs: Option<bool>) -> Result<ScrubOptions> {
    let p: ScrubPreset = preset
        .as_deref()
        .unwrap_or("balanced")
        .parse()
        .map_err(|e: media_scrub_core::ScrubError| Error::from_reason(e.to_string()))?;
    let mut opts = ScrubOptions::with_preset(p);
    if let Some(norm) = normalize_homoglyphs {
        opts.normalize_homoglyphs = norm;
    }
    Ok(opts)
}

#[napi]
pub fn version() -> String {
    VERSION.to_string()
}

#[napi]
pub fn scrub_text(
    text: String,
    preset: Option<String>,
    normalize_homoglyphs: Option<bool>,
) -> Result<TextResult> {
    let opts = parse_opts(preset, normalize_homoglyphs)?;
    let res = core_scrub_text(&text, &opts).map_err(|e| Error::from_reason(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(TextResult {
        text: res.text,
        report_json,
    })
}

#[napi]
pub fn scrub_image(data: Buffer, preset: Option<String>) -> Result<BinaryResult> {
    let opts = parse_opts(preset, None)?;
    let res = core_scrub_image(&data, &opts).map_err(|e| Error::from_reason(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(BinaryResult {
        data: Buffer::from(res.bytes),
        mime_type: res.mime_type,
        report_json,
    })
}

#[napi]
pub fn scrub_audio(
    data: Buffer,
    preset: Option<String>,
    filename: Option<String>,
) -> Result<BinaryResult> {
    let opts = parse_opts(preset, None)?;
    let res = core_scrub_audio(&data, filename.as_deref(), &opts)
        .map_err(|e| Error::from_reason(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(BinaryResult {
        data: Buffer::from(res.bytes),
        mime_type: res.mime_type,
        report_json,
    })
}

#[napi]
pub fn scrub_video(
    data: Buffer,
    preset: Option<String>,
    filename: Option<String>,
) -> Result<BinaryResult> {
    let opts = parse_opts(preset, None)?;
    let res = core_scrub_video(&data, filename.as_deref(), &opts)
        .map_err(|e| Error::from_reason(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(BinaryResult {
        data: Buffer::from(res.bytes),
        mime_type: res.mime_type,
        report_json,
    })
}
