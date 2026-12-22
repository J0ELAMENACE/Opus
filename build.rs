//! Icône et description de l'exe, vues dans l'Explorateur et la barre des tâches.

fn main() {
    println!("cargo:rerun-if-changed=assets/icone.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new()
            .set_icon("assets/icone.ico")
            .set("ProductName", "Opus")
            .set("FileDescription", "Opus")
            .compile()
            .expect("icône de l'exe");
    }
}
