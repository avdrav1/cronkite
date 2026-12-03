//! ETCH-29: the arrow: the line tool's pixels for its shaft, a filled triangle at the end
//! point for its head, the head scaled with the width, Shift's 45° snapping, nothing for a
//! drag of no length, and one undo step.

use image_model::{Color, Document, Image, Kind, Rect, Shape, ShapeTool};

fn arrow(width: u32, from: (i64, i64), to: (i64, i64)) -> Shape {
    shape(Kind::Arrow, width, from, to)
}

fn shape(kind: Kind, width: u32, from: (i64, i64), to: (i64, i64)) -> Shape {
    Shape {
        tool: ShapeTool {
            kind,
            width,
            outline: Color::BLACK,
            fill: Color::WHITE,
        },
        from,
        to,
    }
}

/// The black pixels of `shape` drawn on a white `w`×`h` image.
fn black(w: u32, h: u32, shape: Shape) -> Vec<(u32, u32)> {
    let mut doc = Document::new(Image::new(w, h, Color::WHITE).unwrap());
    doc.shape(shape);
    pixels(doc.image())
}

fn pixels(image: &Image) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for y in 0..image.height() {
        for x in 0..image.width() {
            match image.pixel(x, y).unwrap() {
                Color::BLACK => out.push((x, y)),
                Color::WHITE => {}
                c => panic!("unexpected colour {c:?} at {x},{y}"),
            }
        }
    }
    out
}

fn mask(w: u32, h: u32, shape: Shape) -> Vec<String> {
    let set = black(w, h, shape);
    (0..h)
        .map(|y| {
            (0..w)
                .map(|x| if set.contains(&(x, y)) { '#' } else { '.' })
                .collect()
        })
        .collect()
}

/// Whether point `p` lies in the triangle `t` or on its edges.
fn inside(t: [(f64, f64); 3], p: (f64, f64)) -> bool {
    let cross =
        |a: (f64, f64), b: (f64, f64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let d = [cross(t[0], t[1]), cross(t[1], t[2]), cross(t[2], t[0])];
    let eps = 1e-9;
    d.iter().all(|&v| v >= -eps) || d.iter().all(|&v| v <= eps)
}

#[test]
fn a_thin_arrow_is_a_line_and_a_filled_head() {
    // Width 1: the head is 10 long and 10 wide, its tip at (14, 5), its base at x = 4
    // from y = 0 to 10; the shaft runs from (1, 5) to the base.
    assert_eq!(
        mask(16, 11, arrow(1, (1, 5), (14, 5))),
        [
            "....#...........",
            "....###.........",
            "....#####.......",
            "....#######.....",
            "....#########...",
            ".##############.",
            "....#########...",
            "....#######.....",
            "....#####.......",
            "....###.........",
            "....#...........",
        ]
    );
}

#[test]
fn the_shaft_is_the_line_tools_pixels_and_the_rest_is_the_head() {
    for (width, from, to) in [
        (1, (5, 40), (70, 12)),
        (3, (60, 70), (8, 9)),
        (5, (10, 10), (75, 75)),
        (7, (40, 75), (40, 5)),
    ] {
        let a = arrow(width, from, to);
        let [tip, base, c1, c2] = a.head().expect("an arrow with a length has a head");
        let base_px = (base.0.round() as i64, base.1.round() as i64);
        let drawn = black(80, 80, a);
        let line = black(80, 80, shape(Kind::Line, width, from, base_px));
        for p in &line {
            assert!(
                drawn.contains(p),
                "{width} {from:?}: the shaft's {p:?} drawn"
            );
        }
        for &(x, y) in drawn.iter().filter(|p| !line.contains(p)) {
            assert!(
                inside([tip, c1, c2], (x as f64, y as f64)) || (x as f64, y as f64) == tip,
                "{width} {from:?}->{to:?}: {x},{y} is neither the shaft's nor in the head"
            );
        }
        assert!(
            drawn.contains(&(to.0 as u32, to.1 as u32)),
            "the tip is drawn"
        );
        // The whole head is filled: every pixel centre inside it is black.
        for y in 0..80u32 {
            for x in 0..80u32 {
                if inside([tip, c1, c2], (x as f64, y as f64)) {
                    assert!(
                        drawn.contains(&(x, y)),
                        "{width}: {x},{y} in the head, filled"
                    );
                }
            }
        }
    }
}

#[test]
fn the_head_grows_with_the_width_and_never_outgrows_the_arrow() {
    let size = |width, to: (i64, i64)| {
        let [tip, base, c1, c2] = arrow(width, (0, 0), to).head().unwrap();
        let long = (tip.0 - base.0).hypot(tip.1 - base.1);
        let wide = (c1.0 - c2.0).hypot(c1.1 - c2.1);
        ((long * 1e6).round() / 1e6, (wide * 1e6).round() / 1e6)
    };
    assert_eq!(size(1, (100, 0)), (10.0, 10.0));
    assert_eq!(size(3, (0, 100)), (18.0, 18.0));
    assert_eq!(size(5, (60, 80)), (26.0, 26.0));
    // Shorter than its head: the head is the whole arrow.
    assert_eq!(size(5, (12, 0)), (12.0, 12.0));
}

#[test]
fn a_wide_shafts_end_stays_inside_the_head() {
    // Pointing right at x = 50: nothing drawn past the tip's column, nor around the base.
    let drawn = black(70, 41, arrow(9, (5, 20), (50, 20)));
    assert!(drawn.iter().all(|&(x, _)| x <= 50), "nothing past the tip");
    assert!(drawn.contains(&(50, 20)));
}

#[test]
fn shift_keeps_an_arrow_to_eight_directions() {
    let tool = arrow(1, (0, 0), (0, 0)).tool;
    assert_eq!(tool.at((0.5, 0.5), (10.5, 3.5), true).to, (10, 0));
    assert_eq!(tool.at((0.5, 0.5), (2.5, -9.5), true).to, (0, -10));
    assert_eq!(tool.at((0.5, 0.5), (9.5, 8.5), true).to, (9, 9));
    assert_eq!(tool.at((0.5, 0.5), (9.5, 8.5), false).to, (9, 8));
}

#[test]
fn a_drag_of_no_length_draws_nothing() {
    let mut doc = Document::new(Image::new(20, 20, Color::WHITE).unwrap());
    assert_eq!(doc.shape(arrow(5, (10, 10), (10, 10))), None);
    assert!(pixels(doc.image()).is_empty());
    assert!(arrow(5, (10, 10), (10, 10)).head().is_none());
    assert!(arrow(5, (10, 10), (10, 10))
        .rects(Rect::new(0, 0, 20, 20))
        .is_empty());
}

#[test]
fn an_arrow_previews_as_it_lands_and_undoes_in_one_step() {
    let a = arrow(4, (10, 60), (70, 15));
    let mut doc = Document::new(Image::new(80, 80, Color::WHITE).unwrap());
    let before = doc.image().clone();
    // The preview's rectangles cover exactly the pixels landing paints, once each.
    let mut preview = Vec::new();
    for (r, c) in a.rects(before.bounds()) {
        assert_eq!(c, Color::BLACK);
        for y in r.y..r.bottom() {
            preview.extend((r.x..r.right()).map(|x| (x, y)));
        }
    }
    preview.sort_by_key(|&(x, y)| (y, x));
    let changed = doc.shape(a).unwrap();
    assert_eq!(pixels(doc.image()), preview);
    for (x, y) in pixels(doc.image()) {
        assert!(changed.contains(x, y), "{x},{y} outside {changed:?}");
    }
    let landed = doc.image().clone();
    doc.undo();
    assert_eq!(doc.image(), &before, "one undo takes it all back");
    doc.redo();
    assert_eq!(doc.image(), &landed);
}

#[test]
fn an_arrow_off_the_edge_clips() {
    let drawn = black(30, 30, arrow(3, (-20, 15), (40, 15)));
    assert!(!drawn.is_empty());
    assert!(drawn.iter().all(|&(x, y)| x < 30 && y < 30));
}
