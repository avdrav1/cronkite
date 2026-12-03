//! The highlighter: a wide, hard round tip that multiplies the pixels under it by its
//! colour, as a marker's ink darkens the page without hiding what's printed.
//!
//! Over white a stroke is the highlighter's colour; over black it stays black; over any
//! other colour each channel is the product of the two (`a × b / 255`, rounded), so dark
//! text under a highlight stays as dark as it was. Alpha is left as it was: a transparent
//! pixel stays transparent. A colour that isn't opaque highlights partly: the product
//! mixed with the pixel by the colour's alpha.
//!
//! Within a stroke each pixel is multiplied once, from its colour before the stroke, so a
//! stroke that crosses itself or goes back over a word marks it evenly; a second stroke
//! multiplies again and darkens. The tip's disc and that bookkeeping are the hard brush's
//! ([`Brush`]).

use crate::brush::{Brush, Coverage};
use crate::document::Saved;
use crate::geom::Rect;
use crate::{Color, Image};

/// A highlighter: its colour and width in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Highlighter {
    pub color: Color,
    /// At least 1.
    pub width: u32,
}

impl Highlighter {
    /// The disc it draws with: the hard brush's.
    fn tip(&self) -> Brush {
        Brush {
            color: self.color,
            width: self.width,
            soft: false,
        }
    }

    /// Marks the part of a stroke from pixel `a` to pixel `b` (both included), as
    /// [`Brush::segment`] paints: `before` keeps the pixels from before the stroke and
    /// `cover` which ones the stroke has marked. Returns the pixels it may have changed.
    pub(crate) fn segment(
        &self,
        image: &mut Image,
        before: &mut Saved,
        cover: &mut Coverage,
        a: (i64, i64),
        b: (i64, i64),
    ) -> Option<Rect> {
        let color = self.color;
        self.tip()
            .paint(image, before, cover, a, b, |was, _| multiply(was, color))
    }
}

/// `dst` multiplied by `ink`, channel by channel, mixed by `ink`'s alpha; `dst`'s alpha
/// kept.
pub(crate) fn multiply(dst: Color, ink: Color) -> Color {
    let channel = |d: u8, i: u8| {
        let product = d as u32 * i as u32;
        let product = (product + 127) / 255;
        // Mixed by the ink's alpha: all of the product at 255, none of it at 0.
        let a = ink.a as u32;
        ((product * a + d as u32 * (255 - a) + 127) / 255) as u8
    };
    Color::rgba(
        channel(dst.r, ink.r),
        channel(dst.g, ink.g),
        channel(dst.b, ink.b),
        dst.a,
    )
}
