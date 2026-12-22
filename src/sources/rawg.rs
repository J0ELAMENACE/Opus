//! Jeux : RAWG. La recherche ne donne ni créateur ni description.

use serde_json::Value;

use super::{Reponse, Resultat, annee, cle, liste, obtenir, texte};
use crate::config::Cles;

pub fn chercher(recherche: &str, limite: usize, cles: &Cles) -> Reponse {
    let limite = limite.to_string();
    let parametres = [
        ("key", cle("rawg", &cles.rawg)?),
        ("search", recherche),
        ("page_size", &limite),
    ];
    let v = obtenir("RAWG", "https://api.rawg.io/api/games", &parametres)?;
    Ok(lire(&v))
}

fn lire(v: &Value) -> Vec<Resultat> {
    liste(&v["results"])
        .iter()
        .filter_map(|j| {
            Some(Resultat {
                title: texte(&j["name"])?,
                creator: None,
                year: annee(&j["released"]),
                cover: texte(&j["background_image"]),
                genre: texte(&j["genres"][0]["name"]),
                description: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn lit_une_reponse() {
        let r = super::lire(
            &serde_json::from_str(include_str!("../../tests/fixtures/rawg.json")).unwrap(),
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].title, "Jeu inventé");
        assert_eq!(r[0].year.as_deref(), Some("2017"));
        assert_eq!(r[0].genre.as_deref(), Some("Adventure"));
        assert_eq!(
            r[0].cover.as_deref(),
            Some("https://exemple.invalid/jeu.jpg")
        );
        assert_eq!(
            (&r[1].year, &r[1].cover, &r[1].genre),
            (&None, &None, &None)
        );
    }
}
