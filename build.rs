//! Embeds the app icon in the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        #[cfg(windows)]
        {
            let mut resource = winresource::WindowsResource::new();
            resource.set_icon("packaging/icon.ico");
            resource.set("ProductName", "SpaceShooter");
            resource.compile().expect("embed the Windows icon");
        }
    }
}
