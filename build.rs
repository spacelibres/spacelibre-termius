fn main() {
    println!("cargo:rerun-if-changed=dist/app.ico");
    if std::path::Path::new("dist/app.ico").exists() {
        winresource::WindowsResource::new()
            .set_icon("dist/app.ico")
            .set("FileDescription", "spacelibre SSH")
            .set("ProductName", "spacelibre SSH")
            .compile()
            .expect("Windows 资源编译失败");
    }
}
