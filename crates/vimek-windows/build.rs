//! Embeds the icon, manifest and version information. The icon is drawn here from the same
//! geometry the program uses (`src/glyph.rs`), so there is no image file to keep in step.

#[path = "../vimek-desktop/src/glyph.rs"]
#[allow(dead_code)]
mod glyph;

use std::path::Path;

/// An .ico file holding one PNG image per size (supported since Windows Vista).
fn write_ico(path: &Path, sizes: &[u32]) {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| glyph::render(true, s, glyph::DARK).expect("icon").encode_png().expect("png"))
        .collect();
    let mut ico = Vec::new();
    ico.extend([0u8, 0, 1, 0]);
    ico.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&size, png) in sizes.iter().zip(&images) {
        let dim = if size >= 256 { 0 } else { size as u8 };
        ico.extend([dim, dim, 0, 0]);
        ico.extend(1u16.to_le_bytes()); // planes
        ico.extend(32u16.to_le_bytes()); // bits per pixel
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &images {
        ico.extend(png);
    }
    std::fs::write(path, ico).expect("write icon");
}

fn main() {
    println!("cargo:rerun-if-changed=../vimek-desktop/src/glyph.rs");
    println!("cargo:rerun-if-changed=res/vimek.rc");
    println!("cargo:rerun-if-changed=res/vimek.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    write_ico(&out.join("vimek.ico"), &[16, 20, 24, 32, 40, 48, 64, 128, 256]);
    // The resource script names its files relative to itself: compile a copy next to them.
    std::fs::copy("res/vimek.manifest", out.join("vimek.manifest")).unwrap();
    std::fs::copy("res/vimek.rc", out.join("vimek.rc")).unwrap();
    embed_resource::compile(out.join("vimek.rc"), embed_resource::NONE).manifest_optional().unwrap();
}
