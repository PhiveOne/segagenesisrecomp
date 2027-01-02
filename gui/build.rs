// Gives the .exe its icon, and says what to do when the toolkit it carries has not been made.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/toolkit.zip");
    if !std::path::Path::new("assets/toolkit.zip").is_file() {
        panic!("assets/toolkit.zip is missing: run  python tools/make_toolkit.py  first");
    }
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new().set_icon("assets/icon.ico").set("ProductName", "NativeMD").set("FileDescription", "NativeMD").compile().unwrap();
    }
}
