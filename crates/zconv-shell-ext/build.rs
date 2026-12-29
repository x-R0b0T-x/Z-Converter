fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let def_path = format!("{}/zconv_shell_ext.def", manifest_dir);
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path);
        println!("cargo:rerun-if-changed=zconv_shell_ext.def");
    }
}
