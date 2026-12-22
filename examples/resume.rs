//! Aperçu en console : lit la vraie bibliothèque et n'affiche que des chiffres.
//! `cargo run --example resume [chemin]` (par défaut %APPDATA%\opus\opus-data.json).

use opus::modele::{Categorie, Etat, Oeuvre};

fn main() -> Result<(), String> {
    let chemin = match std::env::args().nth(1) {
        Some(c) => std::path::PathBuf::from(c),
        None => std::path::PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA absente")?)
            .join("opus")
            .join("opus-data.json"),
    };
    let texte =
        std::fs::read_to_string(&chemin).map_err(|e| format!("{}: {e}", chemin.display()))?;
    let brutes: Vec<serde_json::Value> =
        serde_json::from_str(texte.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;

    let ajout_en_texte = brutes.iter().filter(|v| v["added"].is_string()).count();
    let (mut oeuvres, mut illisibles) = (Vec::new(), 0);
    for v in brutes {
        match serde_json::from_value::<Oeuvre>(v) {
            Ok(o) => oeuvres.push(o),
            Err(_) => illisibles += 1,
        }
    }
    let invalides = oeuvres.iter().filter(|o| o.valider().is_err()).count();

    println!("Fichier : {}", chemin.display());
    println!(
        "{} œuvres lues, {illisibles} illisibles, {invalides} invalides",
        oeuvres.len()
    );
    println!("Dates d'ajout écrites en texte : {ajout_en_texte}");
    println!("\nPar catégorie :");
    for c in Categorie::TOUTES {
        let n = oeuvres.iter().filter(|o| o.cat == c).count();
        println!("  {:<10} {n:>4}", format!("{c:?}"));
    }
    println!("\nPar état :");
    for e in Etat::TOUS {
        let n = oeuvres.iter().filter(|o| o.status == e).count();
        println!("  {:<10} {n:>4}", format!("{e:?}"));
    }
    let notees = oeuvres.iter().filter(|o| o.rating > 0.0).count();
    let notees_hors_termine = oeuvres
        .iter()
        .filter(|o| o.rating > 0.0 && o.status != Etat::Termine)
        .count();
    println!("\nNotées : {notees} (dont hors « terminé » : {notees_hors_termine})");
    Ok(())
}
