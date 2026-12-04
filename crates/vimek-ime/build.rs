fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let def_path = std::path::Path::new(&manifest_dir).join("vimek_ime.def");
    println!("cargo:rerun-if-changed={}", def_path.display());
    println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
    println!("cargo:rerun-if-changed=res/vimek-ime.rc");
    let _ = embed_resource::compile("res/vimek-ime.rc", embed_resource::NONE);
}

