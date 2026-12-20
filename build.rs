fn main() {
    catalogs();
    println!("cargo:rerun-if-changed=dist/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::path::Path::new("dist/app.ico").exists()
    {
        winresource::WindowsResource::new()
            .set_icon("dist/app.ico")
            .set("FileDescription", "spacelibre SSH")
            .set("ProductName", "spacelibre SSH")
            .compile()
            .expect("Windows 资源编译失败");
    }
}

fn catalogs() {
    use std::{collections::BTreeMap as Map, fs, path::PathBuf};
    type Dictionary = Map<String, String>;
    let read = |path: &str| -> Dictionary {
        println!("cargo:rerun-if-changed={path}");
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };
    println!("cargo:rerun-if-changed=src");
    let source = fs::read_dir("src")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect::<String>();
    let english = read("ui/locales/en.json");
    let mut native = Map::new();
    // Ship the same per-language modules as the browser build. Requests never
    // become filesystem paths, even when a WebView asks for an unknown locale.
    let mut modules =
        String::from("fn locale_module(path: &str) -> Option<&'static [u8]> { match path {\n");
    for tag in read("ui/languages.json").into_keys() {
        assert!(tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        modules.push_str(&format!(r#""/locales/{tag}.js" => Some(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/dist/locales/{tag}.js"))),"#));
        let mut dict = read(&format!("ui/locales/{tag}.json"));
        assert!(dict.keys().eq(english.keys()), "Mismatched locale {tag}");
        dict.retain(|key, _| source.contains(&format!("{key:?}")));
        native.insert(tag, dict);
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    modules.push_str("_ => None } }");
    fs::write(out.join("locales.rs"), modules).unwrap();
    fs::write(
        out.join("native.json"),
        serde_json::to_vec(&native).unwrap(),
    )
    .unwrap();
}
