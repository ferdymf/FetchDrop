fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "FetchDrop")
            .set(
                "FileDescription",
                "FetchDrop - Universal Social Media Downloader",
            )
            .set("CompanyName", "FetchDrop")
            .set("LegalCopyright", "Copyright (c) FetchDrop");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon/metadata: {err}");
        }
    }
}
