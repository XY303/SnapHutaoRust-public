fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        let mut res = winresource::WindowsResource::new();
        if let Some(bin) = std::env::var_os("PATH")
            .and_then(|paths| std::env::split_paths(&paths).find(|p| p.join("rc.exe").is_file()))
        {
            res.set_toolkit_path(&bin.to_string_lossy());
        }
        res.set_icon("icons/icon.ico")
            .compile()
            .expect("Windows icon");
    }
}
