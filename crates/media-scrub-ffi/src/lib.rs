use std::cell::RefCell;
use std::ffi::{c_char, CString};
use std::ptr;
use std::slice;

use media_scrub_core::{
    scrub_audio, scrub_image, scrub_text, scrub_video, ScrubOptions, ScrubPreset, VERSION,
};

pub const MS_OK: i32 = 0;
pub const MS_ERR_NULL_ARG: i32 = 1;
pub const MS_ERR_INVALID_UTF8: i32 = 2;
pub const MS_ERR_INVALID_PRESET: i32 = 3;
pub const MS_ERR_SCRUB_FAILED: i32 = 4;

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_last_error(msg: impl Into<String>) {
    let s = msg.into().replace('\0', " ");
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = CString::new(s).ok();
    });
}

fn clear_last_error() {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Output buffer populated by ms_scrub_* functions.
/// Callers MUST release it with ms_free_buffer(&buf).
#[repr(C)]
pub struct MsBuffer {
    pub data: *mut u8,
    pub len: usize,
    pub report_json: *mut c_char,
}

impl MsBuffer {
    fn empty() -> Self {
        Self {
            data: ptr::null_mut(),
            len: 0,
            report_json: ptr::null_mut(),
        }
    }
}

fn alloc_buffer(bytes: Vec<u8>, report_json: String) -> MsBuffer {
    let len = bytes.len();
    let boxed = bytes.into_boxed_slice();
    let data = if len == 0 {
        ptr::null_mut()
    } else {
        Box::into_raw(boxed) as *mut u8
    };
    let c_report = CString::new(report_json.replace('\0', " "))
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut());
    MsBuffer {
        data,
        len,
        report_json: c_report,
    }
}

/// Returns a static NUL-terminated library version string (do NOT free).
#[no_mangle]
pub extern "C" fn ms_version() -> *const c_char {
    // Compile-time NUL-terminated version string
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

/// Returns the thread-local last error message, or NULL if none (do NOT free).
#[no_mangle]
pub extern "C" fn ms_last_error() -> *const c_char {
    LAST_ERROR.with(|slot| match slot.borrow().as_ref() {
        Some(cstr) => cstr.as_ptr(),
        None => ptr::null(),
    })
}

/// Scrub UTF-8 text bytes.
/// preset: 0 = metadata, 1 = balanced, 2 = aggressive.
///
/// # Safety
/// `input` must be NULL (only allowed when `input_len == 0`) or point to at least
/// `input_len` readable bytes. `out` must be NULL or point to a writable `MsBuffer`;
/// on success it is filled with allocations that the caller must release with
/// `ms_free_buffer`.
#[no_mangle]
pub unsafe extern "C" fn ms_scrub_text(
    input: *const u8,
    input_len: usize,
    preset: u8,
    out: *mut MsBuffer,
) -> i32 {
    clear_last_error();
    if out.is_null() || (input.is_null() && input_len > 0) {
        set_last_error("null pointer argument");
        return MS_ERR_NULL_ARG;
    }
    *out = MsBuffer::empty();

    let preset = match ScrubPreset::from_u8(preset) {
        Ok(p) => p,
        Err(e) => {
            set_last_error(e.to_string());
            return MS_ERR_INVALID_PRESET;
        }
    };

    let bytes = if input_len == 0 {
        &[][..]
    } else {
        slice::from_raw_parts(input, input_len)
    };
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => {
            set_last_error(format!("invalid UTF-8: {e}"));
            return MS_ERR_INVALID_UTF8;
        }
    };

    let opts = ScrubOptions::with_preset(preset);
    match scrub_text(text, &opts) {
        Ok(res) => {
            let report = serde_json::to_string(&res.report).unwrap_or_else(|_| "{}".to_string());
            *out = alloc_buffer(res.text.into_bytes(), report);
            MS_OK
        }
        Err(e) => {
            set_last_error(e.to_string());
            MS_ERR_SCRUB_FAILED
        }
    }
}

/// Scrub image bytes (PNG, JPEG, WebP, GIF, BMP, TIFF).
///
/// # Safety
/// `input` must be NULL or point to at least `input_len` readable bytes. `out` must
/// be NULL or point to a writable `MsBuffer`; on success it is filled with
/// allocations that the caller must release with `ms_free_buffer`.
#[no_mangle]
pub unsafe extern "C" fn ms_scrub_image(
    input: *const u8,
    input_len: usize,
    preset: u8,
    out: *mut MsBuffer,
) -> i32 {
    scrub_binary_impl(input, input_len, preset, out, |bytes, opts| {
        scrub_image(bytes, opts)
    })
}

/// Scrub standalone audio bytes (WAV, MP3, FLAC, OGG, M4A).
///
/// # Safety
/// `input` must be NULL or point to at least `input_len` readable bytes. `out` must
/// be NULL or point to a writable `MsBuffer`; on success it is filled with
/// allocations that the caller must release with `ms_free_buffer`.
#[no_mangle]
pub unsafe extern "C" fn ms_scrub_audio(
    input: *const u8,
    input_len: usize,
    preset: u8,
    out: *mut MsBuffer,
) -> i32 {
    scrub_binary_impl(input, input_len, preset, out, |bytes, opts| {
        scrub_audio(bytes, None, opts)
    })
}

/// Scrub video bytes including embedded audio (MP4, MOV, MKV, WebM).
///
/// # Safety
/// `input` must be NULL or point to at least `input_len` readable bytes. `out` must
/// be NULL or point to a writable `MsBuffer`; on success it is filled with
/// allocations that the caller must release with `ms_free_buffer`.
#[no_mangle]
pub unsafe extern "C" fn ms_scrub_video(
    input: *const u8,
    input_len: usize,
    preset: u8,
    out: *mut MsBuffer,
) -> i32 {
    scrub_binary_impl(input, input_len, preset, out, |bytes, opts| {
        scrub_video(bytes, None, opts)
    })
}

unsafe fn scrub_binary_impl<F>(
    input: *const u8,
    input_len: usize,
    preset: u8,
    out: *mut MsBuffer,
    f: F,
) -> i32
where
    F: FnOnce(
        &[u8],
        &ScrubOptions,
    ) -> Result<media_scrub_core::BinaryScrubResult, media_scrub_core::ScrubError>,
{
    clear_last_error();
    if out.is_null() || input.is_null() || input_len == 0 {
        set_last_error("null or empty input buffer");
        return MS_ERR_NULL_ARG;
    }
    *out = MsBuffer::empty();

    let preset = match ScrubPreset::from_u8(preset) {
        Ok(p) => p,
        Err(e) => {
            set_last_error(e.to_string());
            return MS_ERR_INVALID_PRESET;
        }
    };

    let bytes = slice::from_raw_parts(input, input_len);
    let opts = ScrubOptions::with_preset(preset);
    match f(bytes, &opts) {
        Ok(res) => {
            let report = serde_json::to_string(&res.report).unwrap_or_else(|_| "{}".to_string());
            *out = alloc_buffer(res.bytes, report);
            MS_OK
        }
        Err(e) => {
            set_last_error(e.to_string());
            MS_ERR_SCRUB_FAILED
        }
    }
}

/// Release memory allocated inside an MsBuffer returned by ms_scrub_*.
///
/// # Safety
/// `buf` must be NULL or point to a writable `MsBuffer` previously filled by an
/// `ms_scrub_*` function (or zeroed), and it must not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn ms_free_buffer(buf: *mut MsBuffer) {
    if buf.is_null() {
        return;
    }
    let b = &mut *buf;
    if !b.data.is_null() && b.len > 0 {
        let slice_ptr = ptr::slice_from_raw_parts_mut(b.data, b.len);
        drop(Box::from_raw(slice_ptr));
    }
    if !b.report_json.is_null() {
        drop(CString::from_raw(b.report_json));
    }
    b.data = ptr::null_mut();
    b.len = 0;
    b.report_json = ptr::null_mut();
}

/// Release a heap-allocated C string returned by this library.
///
/// # Safety
/// `s` must be NULL or a pointer returned by this library via `CString::into_raw`
/// that has not already been freed.
#[no_mangle]
pub unsafe extern "C" fn ms_free_string(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

#[allow(dead_code)]
fn _version_check() -> &'static str {
    VERSION
}
