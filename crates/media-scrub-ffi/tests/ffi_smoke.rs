use std::ffi::CStr;

use media_scrub_ffi::{
    ms_free_buffer, ms_last_error, ms_scrub_text, ms_version, MsBuffer, MS_ERR_INVALID_PRESET,
    MS_OK,
};

#[test]
fn ffi_text_and_error_handling() {
    unsafe {
        let ver = CStr::from_ptr(ms_version()).to_str().unwrap();
        assert!(!ver.is_empty());

        let dirty = "Hello\u{200B} FFI!".as_bytes();
        let mut buf = MsBuffer {
            data: std::ptr::null_mut(),
            len: 0,
            report_json: std::ptr::null_mut(),
        };
        let rc = ms_scrub_text(dirty.as_ptr(), dirty.len(), 1, &mut buf);
        assert_eq!(rc, MS_OK);
        let out = std::slice::from_raw_parts(buf.data, buf.len);
        assert_eq!(std::str::from_utf8(out).unwrap(), "Hello FFI!");
        let report = CStr::from_ptr(buf.report_json).to_str().unwrap();
        assert!(report.contains("zero_width"));
        ms_free_buffer(&mut buf);
        assert!(buf.data.is_null());

        // Invalid preset sets ms_last_error
        let rc_bad = ms_scrub_text(dirty.as_ptr(), dirty.len(), 99, &mut buf);
        assert_eq!(rc_bad, MS_ERR_INVALID_PRESET);
        let err = CStr::from_ptr(ms_last_error()).to_str().unwrap();
        assert!(err.contains("99"));
    }
}
