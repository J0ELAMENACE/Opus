//! Aperçu des couvertures de la vraie bibliothèque (lecture seule), gardées dans un dossier temporaire.
//! Relancer la commande montre la lecture depuis le disque. N'affiche que des chiffres et des noms de sites.
//! `cargo run --example couvertures [nombre]`

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use opus::couvertures::{Couverture, Couvertures, Taille};
use opus::stockage::Stockage;

fn main() -> Result<(), String> {
    let nombre = match std::env::args().nth(1) {
        Some(n) => n.parse().map_err(|_| "usage : couvertures [nombre]")?,
        None => usize::MAX,
    };
    let oeuvres = Stockage::par_defaut()?.charger()?;
    let urls: Vec<&str> = oeuvres
        .iter()
        .filter_map(|o| o.cover.as_deref())
        .take(nombre)
        .collect();
    let dossier = std::env::temp_dir().join("opus-apercu-couvertures");
    let fichiers = || std::fs::read_dir(&dossier).map_or(0, |d| d.count());
    println!(
        "{} œuvres, {} couvertures demandées",
        oeuvres.len(),
        urls.len()
    );
    println!(
        "Dossier : {} ({} déjà gardées)",
        dossier.display(),
        fichiers()
    );

    let mut couvertures = Couvertures::nouveau(dossier.clone(), Default::default());
    let debut = Instant::now();
    // `filter().count()` et non `any()`, qui s'arrêterait à la première et demanderait les couvertures une par une.
    while urls
        .iter()
        .filter(|u| {
            matches!(
                couvertures.obtenir(u, Taille::Vignette),
                Couverture::EnCours
            )
        })
        .count()
        > 0
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    let duree = debut.elapsed();

    let (mut pretes, mut memoire) = (0, 0);
    let mut echecs: BTreeMap<String, usize> = BTreeMap::new();
    for u in &urls {
        match couvertures.obtenir(u, Taille::Vignette) {
            Couverture::Prete(t) => {
                pretes += 1;
                memoire += t.byte_size();
            }
            Couverture::Absente(e) => {
                let site = u.split('/').nth(2).unwrap_or("?");
                *echecs.entry(format!("{site} : {e}")).or_default() += 1;
            }
            Couverture::EnCours => {}
        }
    }
    let poids: u64 = std::fs::read_dir(&dossier)
        .into_iter()
        .flatten()
        .filter_map(|f| f.ok()?.metadata().ok())
        .map(|m| m.len())
        .sum();
    println!("\n{pretes} prêtes en {:.1} s", duree.as_secs_f32());
    println!("Mémoire des vignettes : {:.1} Mo", memoire as f32 / 1e6);
    println!(
        "Sur le disque : {} fichiers, {:.1} Mo",
        fichiers(),
        poids as f32 / 1e6
    );
    println!(
        "Sans couverture (icône de catégorie à la place) : {}",
        urls.len() - pretes
    );
    for (raison, n) in echecs {
        println!("  {n} × {raison}");
    }
    Ok(())
}
