//! Gives the packaged Windows viewer its icon and the product version.
//! Release signing checks the product name and version of every project binary.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    windows_details();
}

#[cfg(windows)]
fn windows_details() {
    const ICON: &str = "../../app/src-tauri/icons/icon.ico";
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var_os("CARGO_FEATURE_VIEWER").is_none() {
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo sets the package version");
    let mut details = tauri_winres::WindowsResource::new();
    details
        .set_icon(ICON)
        .set("ProductName", "Syndocal")
        .set("FileDescription", "Syndocal 3D")
        .set("ProductVersion", &version)
        .set("FileVersion", &version);
    details
        .compile_for(&["syndocal-3d"])
        .expect("Windows icon and version details");
}
