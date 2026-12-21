use std::{env, fs, path::Path};
fn scan(dir: &Path, code: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(&path, code);
            continue;
        }
        let name = path
            .strip_prefix("dist")
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        let mime = match path.extension().and_then(|s| s.to_str()).unwrap_or("") {
            "js" => "text/javascript",
            "css" => "text/css",
            "html" => "text/html; charset=utf-8",
            "wasm" => "application/wasm",
            "png" => "image/png",
            "svg" => "image/svg+xml",
            "webmanifest" => "application/manifest+json",
            _ => continue,
        };
        code.push_str(&format!(r#""/{name}" => Some(("{mime}",include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/dist/{name}")))),"#));
    }
}
fn main() {
    println!("cargo:rerun-if-changed=dist");
    let mut code =
        String::from("fn asset(path:&str)->Option<(&'static str,&'static [u8])>{match path {");
    if env::var("CARGO_CFG_TARGET_ARCH").unwrap() != "wasm32" && Path::new("dist").exists() {
        scan(Path::new("dist"), &mut code);
    }
    code.push_str("_=>None}}");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("assets.rs"),
        code,
    )
    .unwrap();
}
