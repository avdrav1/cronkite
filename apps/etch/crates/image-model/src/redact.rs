//! Redacting a rectangle (Image → Redact Selection): its pixels replaced so what was there
//! can't be read again, either pixelated or blacked out.
//!
//! - **Pixelate** splits the rectangle into square blocks from its top-left corner, each
//!   [`block_size`] pixels a side (those at the right and bottom edges cut short), and
//!   makes every pixel of a block the block's average: colour weighted by alpha (a
//!   transparent pixel adds no colour), alpha the mean, each rounded. Nothing of a pixel
//!   but its share of its block's average is left, so the detail is gone; the averages
//!   are still there, which can hint at large shapes. Black hides everything.
//! - **Solid** makes every pixel opaque black.
//!
//! The pixels themselves change, with nothing laid over them: a saved file holds only the
//! redacted bytes. Undo gives the originals back from the step's saved tiles, which live in
//! memory only, as every step's do.

use crate::geom::Rect;
use crate::{Color, Image};

/// How a rectangle is redacted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Redaction {
    /// Square blocks of their average colour.
    Pixelate,
    /// Opaque black.
    Solid,
}

/// A redaction of `rect`: how, and Pixelate's block size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Redact {
    pub rect: Rect,
    pub how: Redaction,
    /// A block's side in pixels (Pixelate's): [`block_size`] of the image.
    pub block: u32,
}

/// Pixelate's block side for an image of `width`×`height`: a hundredth of its longer
/// side, rounded, and at least 8 px, so the blocks stay coarse enough to hide text on any
/// image (8 px up to 849 px, 13 on 1280×720, 38 on 3840×2160).
pub fn block_size(width: u32, height: u32) -> u32 {
    (width.max(height).saturating_add(50) / 100).max(8)
}

impl Redact {
    /// Redacts the rectangle (clipped to `image`); returns the pixels it changed, nothing
    /// when it's off the image.
    pub(crate) fn apply(&self, image: &mut Image) -> Option<Rect> {
        let r = self.rect.intersect(image.bounds())?;
        match self.how {
            Redaction::Solid => image.fill_rect(r, Color::BLACK),
            Redaction::Pixelate => {
                let b = self.block.max(1);
                for y in (r.y..r.bottom()).step_by(b as usize) {
                    for x in (r.x..r.right()).step_by(b as usize) {
                        let block = Rect::new(x, y, b.min(r.right() - x), b.min(r.bottom() - y));
                        let colour = average(image, block);
                        image.fill_rect(block, colour);
                    }
                }
            }
        }
        Some(r)
    }
}

/// The average of `rect`'s pixels: colour weighted by alpha, alpha the mean.
fn average(image: &Image, rect: Rect) -> Color {
    let (mut r, mut g, mut b, mut a) = (0u64, 0u64, 0u64, 0u64);
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let p = image.pixel(x, y).expect("the block is in the image");
            let pa = p.a as u64;
            (r, g, b, a) = (
                r + p.r as u64 * pa,
                g + p.g as u64 * pa,
                b + p.b as u64 * pa,
                a + pa,
            );
        }
    }
    let n = rect.width as u64 * rect.height as u64;
    if a == 0 {
        return Color::TRANSPARENT;
    }
    let channel = |sum: u64| ((sum + a / 2) / a) as u8;
    Color::rgba(channel(r), channel(g), channel(b), ((a + n / 2) / n) as u8)
}
