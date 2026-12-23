package mediascrub

/*
#cgo CFLAGS: -I${SRCDIR}/../../crates/media-scrub-ffi/include
#cgo linux LDFLAGS: -L${SRCDIR}/../../target/release -L${SRCDIR}/../../target/debug -lmedia_scrub_ffi -lm -ldl -lpthread
#cgo darwin LDFLAGS: -L${SRCDIR}/../../target/release -L${SRCDIR}/../../target/debug -lmedia_scrub_ffi -lm -lpthread
#cgo windows LDFLAGS: -L${SRCDIR}/../../target/release -L${SRCDIR}/../../target/debug -lmedia_scrub_ffi -lws2_32 -luserenv -lbcrypt
#include <stdlib.h>
#include "media_scrub.h"
*/
import "C"

import (
	"encoding/json"
	"errors"
	"fmt"
	"unsafe"
)

// Preset controls deterministic stripping vs. signal-level watermark attenuation.
type Preset uint8

const (
	PresetMetadata   Preset = C.MS_PRESET_METADATA
	PresetBalanced   Preset = C.MS_PRESET_BALANCED
	PresetAggressive Preset = C.MS_PRESET_AGGRESSIVE
)

type DetectedArtifact struct {
	Category string `json:"category"`
	Detail   string `json:"detail"`
	Count    int    `json:"count"`
}

type Report struct {
	Kind              string             `json:"kind"`
	Preset            string             `json:"preset"`
	InputBytes        int                `json:"input_bytes"`
	OutputBytes       int                `json:"output_bytes"`
	DetectedArtifacts []DetectedArtifact `json:"detected_artifacts"`
	AppliedTransforms []string           `json:"applied_transforms"`
}

// Version returns the underlying media-scrub-ffi version string.
func Version() string {
	return C.GoString(C.ms_version())
}

func lastError(code C.int32_t) error {
	cstr := C.ms_last_error()
	if cstr != nil {
		return fmt.Errorf("media-scrub error (%d): %s", int(code), C.GoString(cstr))
	}
	return fmt.Errorf("media-scrub error (%d)", int(code))
}

func unpackBuffer(buf *C.MsBuffer) ([]byte, Report, error) {
	defer C.ms_free_buffer(buf)

	var out []byte
	if buf.data != nil && buf.len > 0 {
		out = C.GoBytes(unsafe.Pointer(buf.data), C.int(buf.len))
	}
	var report Report
	if buf.report_json != nil {
		if err := json.Unmarshal([]byte(C.GoString(buf.report_json)), &report); err != nil {
			return out, report, err
		}
	}
	return out, report, nil
}

// ScrubText strips invisible Unicode, bidi overrides, tags, and homoglyphs.
func ScrubText(input string, preset Preset) (string, Report, error) {
	var ptr *C.uint8_t
	raw := []byte(input)
	if len(raw) > 0 {
		ptr = (*C.uint8_t)(unsafe.Pointer(&raw[0]))
	}
	var buf C.MsBuffer
	rc := C.ms_scrub_text(ptr, C.size_t(len(raw)), C.uint8_t(preset), &buf)
	if rc != C.MS_OK {
		return "", Report{}, lastError(rc)
	}
	out, rep, err := unpackBuffer(&buf)
	return string(out), rep, err
}

func scrubBinary(
	input []byte,
	preset Preset,
	fn func(*C.uint8_t, C.size_t, C.uint8_t, *C.MsBuffer) C.int32_t,
) ([]byte, Report, error) {
	if len(input) == 0 {
		return nil, Report{}, errors.New("empty media input")
	}
	ptr := (*C.uint8_t)(unsafe.Pointer(&input[0]))
	var buf C.MsBuffer
	rc := fn(ptr, C.size_t(len(input)), C.uint8_t(preset), &buf)
	if rc != C.MS_OK {
		return nil, Report{}, lastError(rc)
	}
	return unpackBuffer(&buf)
}

// ScrubImage strips provenance/EXIF/XMP/C2PA and optionally attenuates invisible watermarks.
func ScrubImage(input []byte, preset Preset) ([]byte, Report, error) {
	return scrubBinary(input, preset, func(p *C.uint8_t, n C.size_t, pr C.uint8_t, out *C.MsBuffer) C.int32_t {
		return C.ms_scrub_image(p, n, pr, out)
	})
}

// ScrubAudio strips audio tags and optionally attenuates spectral watermarks.
func ScrubAudio(input []byte, preset Preset) ([]byte, Report, error) {
	return scrubBinary(input, preset, func(p *C.uint8_t, n C.size_t, pr C.uint8_t, out *C.MsBuffer) C.int32_t {
		return C.ms_scrub_audio(p, n, pr, out)
	})
}

// ScrubVideo strips container/stream metadata and optionally attenuates video + embedded audio.
func ScrubVideo(input []byte, preset Preset) ([]byte, Report, error) {
	return scrubBinary(input, preset, func(p *C.uint8_t, n C.size_t, pr C.uint8_t, out *C.MsBuffer) C.int32_t {
		return C.ms_scrub_video(p, n, pr, out)
	})
}
