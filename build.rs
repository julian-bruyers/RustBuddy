fn main() {
    println!("cargo:rerun-if-changed=resources/icons/rustbuddy.ico");
    winresource::WindowsResource::new()
        .set_icon("resources/icons/rustbuddy.ico")
        .set("ProductName", "RustBuddy")
        .set("FileDescription", "RustBuddy")
        .set("OriginalFilename", "RustBuddy.exe")
        .compile()
        .expect("Windows resource compiler");
}
