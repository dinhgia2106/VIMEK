//! Windows icons for the V and E marks (`glyph.rs`), drawn at the exact pixel size Windows asks
//! for, so they stay sharp at every DPI.

use crate::glyph::{self, Tile};
use tiny_skia::Pixmap;
use windows::Win32::Graphics::Gdi::{CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

pub fn render(vietnamese: bool, size: u32, tile: Tile) -> Option<Pixmap> {
    glyph::render(vietnamese, size, tile)
}

/// A Windows icon from a premultiplied RGBA pixmap.
pub fn to_hicon(pixmap: &Pixmap) -> Option<HICON> {
    let (w, h) = (pixmap.width() as i32, pixmap.height() as i32);
    unsafe {
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        // RGBA premultiplied → BGRA premultiplied.
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        for (d, s) in dst.chunks_exact_mut(4).zip(pixmap.data().chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let mask = CreateBitmap(w, h, 1, 1, None);
        let icon_info = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glyph::{DARK, LIGHT};

    fn at(p: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let c = p.pixel(x, y).unwrap().demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }

    #[test]
    fn filled_tile_with_rounded_corners_and_a_contrasting_letter() {
        for size in [16, 20, 24, 32, 48, 256] {
            for v in [true, false] {
                for tile in [DARK, LIGHT] {
                    let p = render(v, size, tile).unwrap();
                    // Rounded: the very corner is transparent, the edge midpoints are tile.
                    assert!(at(&p, 0, 0)[3] < 128, "size {size}");
                    assert_eq!(at(&p, size / 2, 0), tile.background, "size {size}");
                    assert_eq!(at(&p, 0, size / 2), tile.background, "size {size}");
                    // The letter is drawn in its own colour in the middle band.
                    let letter = (0..size)
                        .flat_map(|x| (size / 3..size * 2 / 3).map(move |y| (x, y)))
                        .any(|(x, y)| at(&p, x, y) == tile.letter);
                    assert!(letter, "size {size} vietnamese {v}");
                }
            }
        }
    }

    /// Writes a sheet of every mark to $VIMEK_MARKS_PNG, to look at: `cargo test marks_sheet -- --ignored`.
    #[test]
    #[ignore]
    fn marks_sheet() {
        let Some(path) = std::env::var_os("VIMEK_MARKS_PNG") else { return };
        let sizes = [16u32, 24, 32, 64, 128];
        let width: u32 = sizes.iter().map(|s| s + 16).sum::<u32>() * 2 + 16;
        let mut sheet = Pixmap::new(width, 2 * (128 + 32)).unwrap();
        for (row, (surface, tile)) in [([255u8, 255, 255], DARK), ([32u8, 32, 32], LIGHT)].into_iter().enumerate() {
            let y0 = row as i32 * (128 + 32);
            sheet.fill_rect(
                tiny_skia::Rect::from_xywh(0.0, y0 as f32, width as f32, 160.0).unwrap(),
                &{
                    let mut p = tiny_skia::Paint::default();
                    p.set_color_rgba8(surface[0], surface[1], surface[2], 255);
                    p
                },
                tiny_skia::Transform::identity(),
                None,
            );
            let mut x = 16;
            for v in [true, false] {
                for &s in &sizes {
                    let mark = render(v, s, tile).unwrap();
                    sheet.draw_pixmap(x, y0 + 16, mark.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                    x += s as i32 + 16;
                }
            }
        }
        sheet.save_png(path).unwrap();
    }

    #[test]
    fn tiles_contrast_with_their_surface() {
        assert_eq!(glyph::tile_for(true), LIGHT);
        assert_eq!(glyph::tile_for(false), DARK);
    }
}
