//! Ikon dan informasi Properties untuk massbit.exe.

fn main() {
    println!("cargo:rerun-if-changed=assets/massbit.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/massbit.ico")
        .set("CompanyName", "massbimdev")
        .set("ProductName", "Massbit")
        .set("FileDescription", "Massbit, pembersih sampah")
        .set("OriginalFilename", "massbit.exe")
        .set("LegalCopyright", "Copyright (c) 2026 massbimdev");
    if let Err(error) = resource.compile() {
        panic!("gagal menanam informasi aplikasi: {error}");
    }
}
