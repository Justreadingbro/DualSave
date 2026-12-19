fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "DualSave");
        res.set("FileDescription", "DualSave - game profile manager");
        res.set("CompanyName", "DualSave contributors");
        res.set("LegalCopyright", "MIT License");
        res.set("OriginalFilename", "dualsave.exe");
        if let Err(err) = res.compile() {
            eprintln!("failed to embed Windows resources: {err}");
            std::process::exit(1);
        }
    }
}
