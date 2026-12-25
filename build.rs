fn main() {
    // Embed icon.ico into the exe so Windows shows it in the taskbar and shortcuts
    #[cfg(target_os = "windows")]
    {
        embed_resource::compile("resources/resource.rc", embed_resource::NONE);
    }
}