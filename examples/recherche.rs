//! Aperçu de la recherche en ligne ; rien n'est ajouté à la bibliothèque.
//! `cargo run --example recherche -- <film|serie|anime|livre|jeu> <titre> [nombre]`

use opus::config;
use opus::modele::Categorie;
use opus::sources::lancer;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage : recherche <film|serie|anime|livre|jeu> <titre> [nombre]";
    let [cat, titre, reste @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    let cat = match cat.as_str() {
        "film" => Categorie::Film,
        "serie" => Categorie::Serie,
        "anime" => Categorie::Anime,
        "livre" => Categorie::Livre,
        "jeu" => Categorie::Jeu,
        _ => return Err(usage.into()),
    };
    let limite = match reste.first() {
        Some(n) => n.parse().map_err(|_| usage)?,
        None => 5,
    };

    let cles = config::lire_cles(&config::chemin()?)?;
    let reponse = lancer(cat, titre.clone(), limite, cles, || {})
        .recv()
        .map_err(|e| e.to_string())?;
    match reponse {
        Err(e) => println!("{cat:?} « {titre} » : {e}"),
        Ok(r) if r.is_empty() => println!("{cat:?} « {titre} » : aucun résultat"),
        Ok(r) => {
            println!("{cat:?} « {titre} » : {} résultat(s)", r.len());
            for o in r {
                println!(
                    "  {} · {} · {} · {} · couverture : {} · description : {} caractères",
                    o.title,
                    o.creator.as_deref().unwrap_or("—"),
                    o.year.as_deref().unwrap_or("—"),
                    o.genre.as_deref().unwrap_or("—"),
                    if o.cover.is_some() { "oui" } else { "non" },
                    o.description.map_or(0, |d| d.chars().count())
                );
            }
        }
    }
    Ok(())
}
