//! Renders VIMEK's V brand mark into an Apple `.iconset` directory and InputMethodKit icon PNG
//! from the shared geometry in `vimek_desktop::glyph`.

use std::path::PathBuf;
use vimek_desktop::glyph::{self, DARK};

fn main() {
    let Some(out_arg) = std::env::args().nth(1) else {
        eprintln!("usage: vimek-render-icons <output-dir>");
        std::process::exit(2);
    };
    let out_dir = PathBuf::from(out_arg);
    let iconset = out_dir.join("VIMEK.iconset");
    std::fs::create_dir_all(&iconset).expect("create iconset dir");

    let entries = [
        ("icon_16x16.png", 16u32),
        ("icon_16x16@2x.png", 32),
        ("icon_32x32.png", 32),
        ("icon_32x32@2x.png", 64),
        ("icon_128x128.png", 128),
        ("icon_128x128@2x.png", 256),
        ("icon_256x256.png", 256),
        ("icon_256x256@2x.png", 512),
        ("icon_512x512.png", 512),
        ("icon_512x512@2x.png", 1024),
    ];

    for (name, size) in entries {
        let png = glyph::render_png(true, size, DARK).expect("render icon");
        std::fs::write(iconset.join(name), png).expect("write iconset png");
    }

    let imk_png = glyph::render_png(true, 36, DARK).expect("render imk icon");
    std::fs::write(out_dir.join("VIMEK-imk.png"), imk_png).expect("write imk icon");
}
