fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("assets/yami.ico");
        resource.set("FileDescription", "Yami Browser");
        resource.set("ProductName", "Yami Browser");
        resource.set("InternalName", "Yami Browser");
        resource.set("OriginalFilename", "yami-browser.exe");
        resource.compile().expect("failed to embed Yami Browser application icon");
    }
}
