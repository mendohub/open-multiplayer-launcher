fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/main.slint", config).expect("invalid UI");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("icon.ico")
            .set("ProductName", "Open Multiplayer Launcher")
            .set("FileDescription", "Open Multiplayer Launcher")
            .compile()
            .expect("failed to embed the icon");
    }
}
