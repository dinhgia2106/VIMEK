//! VIMEK's V and E marks: the letter filled on a rounded tile. Shared by build scripts
//! (executable/bundle icons) and desktop apps (tray/menu bar icon, window icon, control panel),
//! so every mark is drawn from the same geometry. Depends only on tiny-skia.

use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

/// Letter outlines in a 64-unit box (VIMEK's own geometry).
pub const V: [(f32, f32); 7] = [
    (14., 13.),
    (23., 13.),
    (32., 40.),
    (41., 13.),
    (50., 13.),
    (36., 51.),
    (28., 51.),
];
pub const E: [(f32, f32); 12] = [
    (17., 13.),
    (48., 13.),
    (48., 20.),
    (25., 20.),
    (25., 29.),
    (45., 29.),
    (45., 36.),
    (25., 36.),
    (25., 44.),
    (48., 44.),
    (48., 51.),
    (17., 51.),
];

/// Tile and letter colours, RGBA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub background: [u8; 4],
    pub letter: [u8; 4],
}

/// White letter on a dark tile: for light surroundings.
pub const DARK: Tile = Tile {
    background: [28, 32, 39, 255],
    letter: [255, 255, 255, 255],
};
/// Dark letter on a light tile: for dark surroundings.
pub const LIGHT: Tile = Tile {
    background: [243, 244, 247, 255],
    letter: [28, 32, 39, 255],
};

/// The tile that stands out on a dark (`true`) or light surface.
pub fn tile_for(dark_surface: bool) -> Tile {
    if dark_surface {
        LIGHT
    } else {
        DARK
    }
}

fn rounded_square(size: f32, radius: f32) -> Option<tiny_skia::Path> {
    // A cubic with this handle length approximates a quarter circle.
    const K: f32 = 0.552_284_8;
    let (s, r, k) = (size, radius, radius * K);
    let mut pb = PathBuilder::new();
    pb.move_to(r, 0.0);
    pb.line_to(s - r, 0.0);
    pb.cubic_to(s - r + k, 0.0, s, r - k, s, r);
    pb.line_to(s, s - r);
    pb.cubic_to(s, s - r + k, s - r + k, s, s - r, s);
    pb.line_to(r, s);
    pb.cubic_to(r - k, s, 0.0, s - r + k, 0.0, s - r);
    pb.line_to(0.0, r);
    pb.cubic_to(0.0, r - k, r - k, 0.0, r, 0.0);
    pb.close();
    pb.finish()
}

/// The mark as a `size`x`size` premultiplied RGBA image.
pub fn render(vietnamese: bool, size: u32, tile: Tile) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(size, size)?;
    let s = size as f32;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    let [r, g, b, a] = tile.background;
    paint.set_color_rgba8(r, g, b, a);
    let square = rounded_square(s, s * 0.22)?;
    pixmap.fill_path(&square, &paint, FillRule::Winding, Transform::identity(), None);

    let points: &[(f32, f32)] = if vietnamese { &V } else { &E };
    let mut pb = PathBuilder::new();
    pb.move_to(points[0].0, points[0].1);
    for &(x, y) in &points[1..] {
        pb.line_to(x, y);
    }
    pb.close();
    let letter = pb.finish()?;
    // The letter spans 13..51 (38 units) and is centred on 32: give it 62% of the tile.
    let scale = s * 0.62 / 38.0;
    let transform = Transform::from_translate(-32.0, -32.0)
        .post_scale(scale, scale)
        .post_translate(s / 2.0, s / 2.0);
    let [r, g, b, a] = tile.letter;
    paint.set_color_rgba8(r, g, b, a);
    pixmap.fill_path(&letter, &paint, FillRule::Winding, transform, None);
    Some(pixmap)
}

/// Straight (not premultiplied) RGBA bytes of a pixmap.
pub fn straight_rgba(pixmap: &Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

/// Renders the mark directly to PNG bytes for icon/bundle generation.
pub fn render_png(vietnamese: bool, size: u32, tile: Tile) -> Option<Vec<u8>> {
    render(vietnamese, size, tile)?.encode_png().ok()
}
