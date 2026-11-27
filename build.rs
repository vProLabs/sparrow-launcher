use std::process::Command;

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out_dir = std::env::var("OUT_DIR").unwrap();

    let mut res = winres::WindowsResource::new();
    res.set_windres_path("x86_64-w64-mingw32-windres");
    res.set_ar_path("x86_64-w64-mingw32-ar");

    let icon_path = std::path::Path::new(&manifest_dir)
        .join("assets/icons/windows/sparrow-launcher.ico");
    res.set_icon(icon_path.to_str().unwrap());
    res.set("FileDescription", "Sparrow Launcher");
    res.set("ProductName", "Sparrow Launcher");
    res.set("CompanyName", "vProLabs");
    res.set("LegalCopyright", "Copyright (c) vProLabs");
    res.set("OriginalFilename", "sparrow-launcher.exe");
    res.set("InternalName", "sparrow-launcher");
    res.set("FileVersion", "0.1.0.0");
    res.set("ProductVersion", "0.1.0.0");

    let rc_path = std::path::Path::new(&out_dir).join("resource.rc");
    if let Err(err) = res.write_resource_file(&rc_path) {
        panic!("failed to write Windows resource file: {err}");
    }

    let obj_path = std::path::Path::new(&out_dir).join("resource.o");
    let status = Command::new("x86_64-w64-mingw32-windres")
        .arg("-I")
        .arg(&manifest_dir)
        .arg(rc_path.to_str().unwrap())
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(obj_path.to_str().unwrap())
        .status()
        .expect("failed to run windres");
    if !status.success() {
        panic!("windres failed to compile resource file");
    }

    println!("cargo:rustc-link-arg={}", obj_path.display());
}
