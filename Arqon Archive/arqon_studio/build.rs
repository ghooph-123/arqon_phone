fn main() -> Result<(), Box<dyn std::error::Error>> {
    tauri_build::build();

    #[cfg(target_os = "windows")]
    {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("icons/icon.ico");
        resource.compile()?;
    }
    Ok(())
}
