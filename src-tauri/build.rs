fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        println!("cargo:rerun-if-changed=ios/KiwiNativeLogin.m");
        cc::Build::new()
            .file("ios/KiwiNativeLogin.m")
            .flag("-fobjc-arc")
            .compile("kiwi_ios_login");
        println!("cargo:rustc-link-lib=framework=UIKit");
        println!("cargo:rustc-link-lib=framework=WebKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
    tauri_build::build()
}
