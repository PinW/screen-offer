fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/monitor.ico");
        res.set("FileDescription", "Screen Offer");
        res.set("ProductName", "Screen Offer");
        res.compile().expect("Failed to compile Windows resources");
    }
}
