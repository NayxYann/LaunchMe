fn main() {
    // Pas de contexte par défaut : une même phrase a la même traduction partout.
    let config = slint_build::CompilerConfiguration::new()
        .with_default_translation_context(slint_build::DefaultTranslationContext::None)
        .with_bundled_translations(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("lang"));
    slint_build::compile_with_config("ui/app.slint", config)
        .expect("compilation de l'interface Slint");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/launchme.ico");
        res.set("ProductName", "LaunchMe");
        res.set("FileDescription", "LaunchMe");
        res.compile().expect("ressources Windows");
    }
}
