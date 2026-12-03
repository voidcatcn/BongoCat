fn main() {
    println!("cargo:rerun-if-changed=assets/icons/bongocat-wave.ico");

    #[cfg(target_os = "windows")]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icons/bongocat-wave.ico");
        resource.set("ProductName", "BongoCat");
        resource.set("FileDescription", "BongoCat desktop pet");
        let version = env!("CARGO_PKG_VERSION");
        resource.set("ProductVersion", version);
        resource.set("FileVersion", version);
        resource.compile().expect("embed BongoCat Windows icon");
    }
}
