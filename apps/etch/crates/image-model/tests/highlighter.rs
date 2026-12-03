//! ETCH-30: the highlighter: multiplies what's under it by its colour (white becomes the
//! colour, black stays black, a colour becomes the product), once a stroke however often
//! the stroke crosses a pixel, again with a second stroke; alpha unchanged; one undo step.

use image_model::{Color, Document, Highlighter, Image};

const YELLOW: Color = Color::rgb(255, 242, 0);

fn marker(color: Color, width: u32) -> Highlighter {
    Highlighter { color, width }
}

fn stroke(doc: &mut Document, h: Highlighter, points: &[(f64, f64)]) {
    doc.begin_stroke(h, points[0]);
    for &p in &points[1..] {
        doc.extend_stroke(p);
    }
    doc.end_stroke();
}

/// `a × b / 255`, rounded: what multiplying a channel gives.
fn product(a: u8, b: u8) -> u8 {
    ((a as u32 * b as u32 + 127) / 255) as u8
}

fn px(doc: &Document, x: u32, y: u32) -> Color {
    doc.image().pixel(x, y).unwrap()
}

#[test]
fn over_white_it_is_its_colour() {
    let mut doc = Document::new(Image::new(60, 30, Color::WHITE).unwrap());
    stroke(&mut doc, marker(YELLOW, 10), &[(5.5, 15.5), (55.5, 15.5)]);
    assert_eq!(px(&doc, 30, 15), YELLOW);
    assert_eq!(px(&doc, 30, 11), YELLOW, "the tip's width: 10 px");
    assert_eq!(px(&doc, 30, 3), Color::WHITE, "outside the tip");
}

#[test]
fn over_black_it_stays_black_and_over_a_colour_it_is_the_product() {
    let teal = Color::rgb(0, 128, 128);
    let grey = Color::rgb(100, 100, 100);
    let mut image = Image::new(30, 30, Color::BLACK).unwrap();
    let mut doc = Document::new(image.clone());
    stroke(&mut doc, marker(YELLOW, 12), &[(15.5, 2.5), (15.5, 27.5)]);
    assert_eq!(px(&doc, 15, 15), Color::BLACK, "black stays black");
    for base in [teal, grey] {
        image = Image::new(30, 30, base).unwrap();
        doc = Document::new(image);
        stroke(&mut doc, marker(YELLOW, 12), &[(15.5, 2.5), (15.5, 27.5)]);
        let want = Color::rgb(
            product(base.r, YELLOW.r),
            product(base.g, YELLOW.g),
            product(base.b, YELLOW.b),
        );
        assert_eq!(px(&doc, 15, 15), want, "{base:?}");
    }
}

#[test]
fn a_stroke_crossing_itself_darkens_no_pixel_twice_and_a_second_stroke_does() {
    let mut doc = Document::new(Image::new(60, 60, Color::rgb(200, 200, 200)).unwrap());
    // Across, back over itself, and down through the crossing.
    let path = [
        (5.5, 30.5),
        (55.5, 30.5),
        (5.5, 30.5),
        (30.5, 30.5),
        (30.5, 5.5),
        (30.5, 55.5),
    ];
    stroke(&mut doc, marker(YELLOW, 8), &path);
    let once = Color::rgb(
        product(200, YELLOW.r),
        product(200, YELLOW.g),
        product(200, YELLOW.b),
    );
    for (x, y) in [(30, 30), (10, 30), (50, 30), (30, 10), (30, 50)] {
        assert_eq!(px(&doc, x, y), once, "{x},{y}: marked once");
    }
    // Every pixel the stroke changed holds the same colour: marked exactly once.
    for y in 0..60 {
        for x in 0..60 {
            let c = px(&doc, x, y);
            assert!(
                c == once || c == Color::rgb(200, 200, 200),
                "{x},{y}: {c:?}"
            );
        }
    }
    // A second stroke over the crossing multiplies again.
    stroke(&mut doc, marker(YELLOW, 8), &[(20.5, 30.5), (40.5, 30.5)]);
    let twice = Color::rgb(
        product(once.r, YELLOW.r),
        product(once.g, YELLOW.g),
        product(once.b, YELLOW.b),
    );
    assert_eq!(px(&doc, 30, 30), twice);
    assert!(
        twice.g < once.g,
        "darker (yellow has no blue: its green shows it)"
    );
}

#[test]
fn alpha_is_unchanged() {
    let half = Color::rgba(255, 255, 255, 128);
    let mut image = Image::new(40, 20, half).unwrap();
    // A transparent pixel stays transparent.
    image = {
        let mut doc = Document::new(image);
        doc.clear(image_model::Rect::new(0, 0, 10, 20));
        doc.image().clone()
    };
    let mut doc = Document::new(image);
    stroke(&mut doc, marker(YELLOW, 10), &[(2.5, 10.5), (37.5, 10.5)]);
    assert_eq!(px(&doc, 25, 10), Color::rgba(255, 242, 0, 128));
    assert_eq!(px(&doc, 5, 10).a, 0);
}

#[test]
fn a_translucent_colour_highlights_partly() {
    let ink = Color::rgba(255, 0, 0, 128);
    let mut doc = Document::new(Image::new(30, 30, Color::WHITE).unwrap());
    stroke(&mut doc, marker(ink, 10), &[(15.5, 5.5), (15.5, 25.5)]);
    // Half of the product (red) and half of white: green and blue about half.
    let c = px(&doc, 15, 15);
    assert_eq!((c.r, c.a), (255, 255));
    assert!((126..=128).contains(&c.g) && c.g == c.b, "{c:?}");
}

#[test]
fn a_stroke_is_one_undo_step_and_redoes_the_same() {
    let start = Image::new(80, 40, Color::rgb(30, 160, 220)).unwrap();
    let mut doc = Document::new(start.clone());
    stroke(
        &mut doc,
        marker(YELLOW, 14),
        &[(5.5, 20.5), (40.5, 8.5), (75.5, 30.5), (10.5, 25.5)],
    );
    let marked = doc.image().clone();
    assert_ne!(marked, start);
    doc.undo();
    assert_eq!(doc.image(), &start, "one undo takes the whole stroke back");
    doc.redo();
    assert_eq!(doc.image(), &marked, "redo replays it to the same pixels");
}
