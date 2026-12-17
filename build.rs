//! Gives the Windows program file its icon and name. Does nothing elsewhere.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/fizz-control.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    winresource::WindowsResource::new()
        .set_icon("assets/icon/fizz-control.ico")
        .set("ProductName", "Fizz control")
        .set("FileDescription", "Fizz control")
        .compile_for("fizz-control")
        .expect("couldn't add the icon to the Windows program");
}
