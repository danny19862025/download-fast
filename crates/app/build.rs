fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint UI failed to compile");

    // Windows: give both executables the Download Fast icon and version details.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../../packaging/windows/downloadfast.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/windows/downloadfast.ico")
            .set("ProductName", "Download Fast")
            .set("FileDescription", "Download Fast download manager")
            .set("CompanyName", "Download Fast contributors")
            .set("LegalCopyright", "MIT License");
        res.compile().expect("cannot embed the Windows icon");
    }
}
