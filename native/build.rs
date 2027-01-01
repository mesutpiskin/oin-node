fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/sensors.m");
        cc::Build::new()
            .file("src/sensors.m")
            .flag("-fobjc-arc")
            .compile("oin_sensors");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=IOKit");
    }
}
