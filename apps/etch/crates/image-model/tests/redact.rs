//! ETCH-31: redacting a rectangle: Pixelate makes each block (sized from the image, at
//! least 8 px) its average colour and Solid makes it opaque black, only inside the
//! rectangle; nothing of the original pixels is left but blocks' averages (Pixelate) or
//! anything at all (Solid); one undo step restores them.

use image_model::{block_size, Color, Document, Image, Rect, Redaction};
use std::time::Instant;

/// A `w`×`h` image of noise: each pixel's channels from a small generator, opaque.
fn noise(w: u32, h: u32, seed: u32) -> Image {
    let mut s = seed.wrapping_mul(2_654_435_761).max(1);
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s & 0xff) as u8
    };
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..w * h {
        data.extend([next(), next(), next(), 255]);
    }
    Image::from_rgba(w, h, data).unwrap()
}

fn px(image: &Image, x: u32, y: u32) -> Color {
    image.pixel(x, y).unwrap()
}

/// The plain average of an opaque block's pixels, rounded.
fn average(image: &Image, r: Rect) -> Color {
    let (mut s, n) = ([0u32; 3], r.width * r.height);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let p = px(image, x, y);
            s[0] += p.r as u32;
            s[1] += p.g as u32;
            s[2] += p.b as u32;
        }
    }
    let c = |v: u32| ((v + n / 2) / n) as u8;
    Color::rgb(c(s[0]), c(s[1]), c(s[2]))
}

#[test]
fn the_block_is_a_hundredth_of_the_longer_side_and_at_least_8() {
    assert_eq!(block_size(400, 300), 8);
    assert_eq!(block_size(849, 10), 8);
    assert_eq!(block_size(1280, 720), 13);
    assert_eq!(block_size(720, 1280), 13);
    assert_eq!(block_size(3840, 2160), 38);
    assert_eq!(block_size(16384, 16384), 164);
}

#[test]
fn pixelate_makes_each_block_its_average_inside_the_rectangle_alone() {
    let original = noise(400, 300, 7);
    let mut doc = Document::new(original.clone());
    // 8-px blocks from (21, 13); the last column and row are cut short (61 = 7×8 + 5).
    let r = Rect::new(21, 13, 61, 29);
    assert_eq!(doc.redact(r, Redaction::Pixelate), Some(r));
    let image = doc.image();
    for by in (r.y..r.bottom()).step_by(8) {
        for bx in (r.x..r.right()).step_by(8) {
            let block = Rect::new(bx, by, 8.min(r.right() - bx), 8.min(r.bottom() - by));
            let want = average(&original, block);
            for y in block.y..block.bottom() {
                for x in block.x..block.right() {
                    assert_eq!(px(image, x, y), want, "{x},{y} in the block at {bx},{by}");
                }
            }
        }
    }
    for y in 0..300 {
        for x in 0..400 {
            if !r.contains(x, y) {
                assert_eq!(px(image, x, y), px(&original, x, y), "{x},{y} outside");
            }
        }
    }
}

#[test]
fn pixelate_leaves_nothing_of_a_pixel_but_its_blocks_average() {
    // Two images that differ in every pixel but whose 8-px blocks average the same:
    // the second is the first with each pair of neighbours' values swapped.
    let a = noise(64, 64, 11);
    let mut swapped = a.data().to_vec();
    for px in swapped.as_chunks_mut::<8>().0 {
        let (l, r) = px.split_at_mut(4);
        l.swap_with_slice(r);
    }
    let b = Image::from_rgba(64, 64, swapped).unwrap();
    assert_ne!(a, b);
    let redact = |image: &Image| {
        let mut doc = Document::new(image.clone());
        doc.redact(Rect::new(0, 0, 64, 64), Redaction::Pixelate);
        doc.image().clone()
    };
    assert_eq!(
        redact(&a),
        redact(&b),
        "the same bytes: no trace of which it was"
    );
}

#[test]
fn solid_makes_it_opaque_black_whatever_was_there() {
    let transparent = Image::new(50, 40, Color::TRANSPARENT).unwrap();
    for (seed, image) in [(1, noise(50, 40, 3)), (2, transparent)] {
        let mut doc = Document::new(image.clone());
        let r = Rect::new(10, 5, 30, 20);
        assert_eq!(doc.redact(r, Redaction::Solid), Some(r), "{seed}");
        for y in 0..40 {
            for x in 0..50 {
                let want = if r.contains(x, y) {
                    Color::BLACK
                } else {
                    px(&image, x, y)
                };
                assert_eq!(px(doc.image(), x, y), want, "{seed}: {x},{y}");
            }
        }
    }
}

#[test]
fn a_blocks_colour_is_weighted_by_alpha() {
    // A block half opaque red, half transparent green: red at half alpha.
    let mut data = Vec::new();
    for _ in 0..8 {
        for x in 0..8 {
            data.extend(if x < 4 {
                [255, 0, 0, 255]
            } else {
                [0, 255, 0, 0]
            });
        }
    }
    let mut doc = Document::new(Image::from_rgba(8, 8, data).unwrap());
    doc.redact(Rect::new(0, 0, 8, 8), Redaction::Pixelate);
    assert_eq!(px(doc.image(), 6, 6), Color::rgba(255, 0, 0, 128));
    // All transparent stays transparent.
    let mut doc = Document::new(Image::new(16, 16, Color::TRANSPARENT).unwrap());
    doc.redact(Rect::new(0, 0, 16, 16), Redaction::Pixelate);
    assert_eq!(px(doc.image(), 3, 3), Color::TRANSPARENT);
}

#[test]
fn a_redaction_is_one_undo_step_and_clips_to_the_image() {
    for how in [Redaction::Pixelate, Redaction::Solid] {
        let original = noise(120, 90, 5);
        let mut doc = Document::new(original.clone());
        let changed = doc.redact(Rect::new(100, 70, 50, 50), how);
        assert_eq!(
            changed,
            Some(Rect::new(100, 70, 20, 20)),
            "{how:?}: clipped"
        );
        let redacted = doc.image().clone();
        assert_ne!(redacted, original);
        doc.undo();
        assert_eq!(
            doc.image(),
            &original,
            "{how:?}: one undo restores every byte"
        );
        doc.redo();
        assert_eq!(doc.image(), &redacted, "{how:?}: redo the same");
        assert_eq!(
            doc.redact(Rect::new(200, 200, 5, 5), how),
            None,
            "off the image"
        );
    }
}

/// An 8K image's whole redaction runs on the UI thread, as Delete does: under 200 ms in a
/// release build (ETCH-15's bound for the selection's operations on 8K).
#[test]
#[ignore = "timing: cargo test --release -p image-model -- --ignored"]
fn redacting_8k_takes_under_200_ms() {
    let image = Image::new(7680, 4320, Color::rgb(30, 160, 220)).unwrap();
    for how in [Redaction::Pixelate, Redaction::Solid] {
        let mut doc = Document::new(image.clone());
        let t = Instant::now();
        doc.redact(image.bounds(), how);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        eprintln!("redact 7680×4320 {how:?}: {ms:.0} ms");
        if !cfg!(debug_assertions) {
            assert!(ms < 200.0, "{how:?}: {ms:.0} ms");
        }
    }
}
