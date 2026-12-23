use crate::{
    scrub_audio, scrub_image, scrub_text, scrub_video, BundleItem, BundleOutputItem, BundleResult,
    MediaKind, ScrubError, ScrubOptions,
};

/// Scrub a mixed bundle of text, images, standalone audio, and video in one call.
pub fn scrub_bundle(
    items: Vec<BundleItem>,
    opts: &ScrubOptions,
) -> Result<BundleResult, ScrubError> {
    let mut out_items = Vec::with_capacity(items.len());
    let mut reports = Vec::with_capacity(items.len());

    for item in items {
        match item {
            BundleItem::Text { id, content } => {
                let res = scrub_text(&content, opts)?;
                reports.push(res.report.clone());
                out_items.push(BundleOutputItem::Text { id, result: res });
            }
            BundleItem::Image {
                id,
                filename,
                bytes,
            } => {
                let res = scrub_image(&bytes, opts)?;
                reports.push(res.report.clone());
                out_items.push(BundleOutputItem::Binary {
                    id,
                    kind: MediaKind::Image,
                    filename,
                    result: res,
                });
            }
            BundleItem::Audio {
                id,
                filename,
                bytes,
            } => {
                let res = scrub_audio(&bytes, filename.as_deref(), opts)?;
                reports.push(res.report.clone());
                out_items.push(BundleOutputItem::Binary {
                    id,
                    kind: MediaKind::Audio,
                    filename,
                    result: res,
                });
            }
            BundleItem::Video {
                id,
                filename,
                bytes,
            } => {
                let res = scrub_video(&bytes, filename.as_deref(), opts)?;
                reports.push(res.report.clone());
                out_items.push(BundleOutputItem::Binary {
                    id,
                    kind: MediaKind::Video,
                    filename,
                    result: res,
                });
            }
        }
    }

    Ok(BundleResult {
        items: out_items,
        reports,
    })
}
