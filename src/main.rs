// En release, pas de fenêtre de console à l'ouverture.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    // Argument facultatif : une autre bibliothèque, par exemple une copie pour essayer.
    let chemin = std::env::args_os().nth(1).map(Into::into);
    match opus::ui::lancer(chemin) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Opus : {e}");
            // Sans console, l'erreur doit se voir quelque part.
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Opus")
                .set_description(format!("Opus n'a pas pu démarrer.\n\n{e}"))
                .show();
            std::process::ExitCode::FAILURE
        }
    }
}
