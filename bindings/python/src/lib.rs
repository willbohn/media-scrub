use media_scrub_core::{
    scrub_audio as core_scrub_audio, scrub_image as core_scrub_image,
    scrub_text as core_scrub_text, scrub_video as core_scrub_video, ScrubOptions, ScrubPreset,
    VERSION,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

fn parse_opts(preset: &str, normalize_homoglyphs: bool) -> PyResult<ScrubOptions> {
    let p: ScrubPreset = preset
        .parse()
        .map_err(|e: media_scrub_core::ScrubError| PyValueError::new_err(e.to_string()))?;
    let mut opts = ScrubOptions::with_preset(p);
    opts.normalize_homoglyphs = normalize_homoglyphs;
    Ok(opts)
}

#[pyfunction]
#[pyo3(signature = (text, preset="balanced", normalize_homoglyphs=true))]
fn scrub_text(text: &str, preset: &str, normalize_homoglyphs: bool) -> PyResult<(String, String)> {
    let opts = parse_opts(preset, normalize_homoglyphs)?;
    let res = core_scrub_text(text, &opts).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok((res.text, report_json))
}

#[pyfunction]
#[pyo3(signature = (data, preset="balanced"))]
fn scrub_image<'py>(
    py: Python<'py>,
    data: &[u8],
    preset: &str,
) -> PyResult<(Bound<'py, PyBytes>, String)> {
    let opts = parse_opts(preset, true)?;
    let res = core_scrub_image(data, &opts).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok((PyBytes::new_bound(py, &res.bytes), report_json))
}

#[pyfunction]
#[pyo3(signature = (data, preset="balanced", filename=None))]
fn scrub_audio<'py>(
    py: Python<'py>,
    data: &[u8],
    preset: &str,
    filename: Option<&str>,
) -> PyResult<(Bound<'py, PyBytes>, String)> {
    let opts = parse_opts(preset, true)?;
    let res = core_scrub_audio(data, filename, &opts)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok((PyBytes::new_bound(py, &res.bytes), report_json))
}

#[pyfunction]
#[pyo3(signature = (data, preset="balanced", filename=None))]
fn scrub_video<'py>(
    py: Python<'py>,
    data: &[u8],
    preset: &str,
    filename: Option<&str>,
) -> PyResult<(Bound<'py, PyBytes>, String)> {
    let opts = parse_opts(preset, true)?;
    let res = core_scrub_video(data, filename, &opts)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let report_json =
        serde_json::to_string(&res.report).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok((PyBytes::new_bound(py, &res.bytes), report_json))
}

#[pyfunction]
fn version() -> &'static str {
    VERSION
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(scrub_text, m)?)?;
    m.add_function(wrap_pyfunction!(scrub_image, m)?)?;
    m.add_function(wrap_pyfunction!(scrub_audio, m)?)?;
    m.add_function(wrap_pyfunction!(scrub_video, m)?)?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    Ok(())
}
