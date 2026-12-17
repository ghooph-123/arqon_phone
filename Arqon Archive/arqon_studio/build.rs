fn main() {
    tauri_build::build();

    #[cfg(target_os = "windows")]
    {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("icons/icon.ico");
        resource
            .compile()
            .expect("failed to embed Arqon Studio application icon");
    }
}
