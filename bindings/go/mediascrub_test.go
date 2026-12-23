package mediascrub

import (
	"bytes"
	"image"
	"image/color"
	"image/png"
	"testing"
)

func TestVersionAndScrubText(t *testing.T) {
	if Version() == "" {
		t.Fatal("expected non-empty version")
	}
	dirty := "Hello​ Goо!"
	clean, rep, err := ScrubText(dirty, PresetBalanced)
	if err != nil {
		t.Fatalf("ScrubText failed: %v", err)
	}
	if clean != "Hello Goo!" {
		t.Fatalf("unexpected cleaned text: %q", clean)
	}
	if len(rep.DetectedArtifacts) < 3 {
		t.Fatalf("expected >=3 detected artifact categories, got %+v", rep.DetectedArtifacts)
	}
}

func TestScrubImage(t *testing.T) {
	img := image.NewRGBA(image.Rect(0, 0, 32, 32))
	for y := 0; y < 32; y++ {
		for x := 0; x < 32; x++ {
			img.Set(x, y, color.RGBA{R: uint8(x * 8), G: uint8(y * 8), B: 120, A: 255})
		}
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		t.Fatalf("encode png: %v", err)
	}

	out, rep, err := ScrubImage(buf.Bytes(), PresetBalanced)
	if err != nil {
		t.Fatalf("ScrubImage failed: %v", err)
	}
	if rep.Kind != "image" || len(out) == 0 {
		t.Fatalf("unexpected image scrub result: kind=%s len=%d", rep.Kind, len(out))
	}
	if _, err := png.Decode(bytes.NewReader(out)); err != nil {
		t.Fatalf("scrubbed output is not valid PNG: %v", err)
	}
}
