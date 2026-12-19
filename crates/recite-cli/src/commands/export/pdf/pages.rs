//! Bands placed down A4 pages, breaking only where a band lets the next one go.

use super::flow::{Band, Item, Resume};

/// The size of krilla's default page, A4 in points.
const PAGE_WIDTH: f32 = 595.0;
pub(super) const PAGE_HEIGHT: f32 = 842.0;
pub(super) const MARGIN_X: f32 = 66.0;
pub(super) const MARGIN_TOP: f32 = 60.0;
const MARGIN_BOTTOM: f32 = 72.0;
pub(super) const MEASURE: f32 = PAGE_WIDTH - 2.0 * MARGIN_X;
const CONTENT_HEIGHT: f32 = PAGE_HEIGHT - MARGIN_TOP - MARGIN_BOTTOM;

/// A band on a page, `y` below the top margin, with the label it resumes under when it starts
/// the page.
pub(super) struct Placed<'a> {
    pub(super) band: &'a Band,
    pub(super) y: f32,
    pub(super) resume: Option<Resume>,
}

pub(super) fn paginate(items: &[Item]) -> Vec<Vec<Placed<'_>>> {
    let mut pages = vec![Vec::new()];
    let mut y = 0.0;
    let mut gap = 0.0;
    for (index, item) in items.iter().enumerate() {
        let band = match item {
            Item::Gap(height) => {
                gap += height;
                continue;
            }
            Item::Band(band) => band,
        };
        let page_is_empty = pages.last().is_none_or(Vec::is_empty);
        if page_is_empty {
            gap = 0.0;
        }
        let kept = kept_height(&items[index..]);
        let resume_height = band.resume.map_or(0.0, |resume| resume.height);
        // A run too tall for any page breaks where it must.
        let needed = gap
            + if kept + resume_height > CONTENT_HEIGHT {
                band.height
            } else {
                kept
            };
        let breaks = !page_is_empty && y + needed > CONTENT_HEIGHT;
        if breaks {
            pages.push(Vec::new());
            y = 0.0;
            gap = 0.0;
        }
        let resume = if page_is_empty || breaks {
            band.resume
        } else {
            None
        };
        y += gap + resume.map_or(0.0, |resume| resume.height);
        gap = 0.0;
        if let Some(page) = pages.last_mut() {
            page.push(Placed { band, y, resume });
        }
        y += band.height;
    }
    pages
}

/// The height of the first band and every band it keeps on its page, with the gaps between.
fn kept_height(items: &[Item]) -> f32 {
    let mut height = 0.0;
    for item in items {
        match item {
            Item::Gap(gap) => height += gap,
            Item::Band(band) => {
                height += band.height;
                if !band.keep_with_next || height > CONTENT_HEIGHT {
                    break;
                }
            }
        }
    }
    height
}
