// Embeds the app icon in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=assets/json.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/json.ico");
        res.compile().expect("failed to embed the Windows resources");
    }
}
