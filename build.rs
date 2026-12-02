fn main() {
    println!("cargo:rerun-if-changed=assets/icons/bongocat-wave.ico");

    #[cfg(target_os = "windows")]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icons/bongocat-wave.ico");
        resource.set("ProductName", "BongoCat");
        resource.set("FileDescription", "BongoCat desktop pet");
        resource.set("ProductVersion", "0.1.3");
        resource.set("FileVersion", "0.1.3");
        resource.compile().expect("embed BongoCat Windows icon");
    }
}
