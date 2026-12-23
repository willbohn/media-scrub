import media_scrub


def test_scrub_text():
    clean, report = media_scrub.scrub_text("Hello\u200b\u00a0Pyth\u043en!")
    assert clean == "Hello Python!"
    assert report["kind"] == "text"
    cats = {a["category"] for a in report["detected_artifacts"]}
    assert "zero_width" in cats
    assert "homoglyph" in cats
