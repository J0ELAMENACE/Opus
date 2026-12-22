//! Séries : TVMaze, sans clé. L'API rend 10 résultats au plus.

use serde_json::Value;

use super::{Reponse, Resultat, annee, liste, obtenir, sans_balises, texte};

pub fn chercher(recherche: &str) -> Reponse {
    let v = obtenir(
        "TVMaze",
        "https://api.tvmaze.com/search/shows",
        &[("q", recherche)],
    )?;
    Ok(lire(&v))
}

fn lire(v: &Value) -> Vec<Resultat> {
    liste(v)
        .iter()
        .map(|r| &r["show"])
        .filter_map(|s| {
            Some(Resultat {
                title: texte(&s["name"])?,
                creator: None,
                year: annee(&s["premiered"]),
                cover: texte(&s["image"]["original"]).or_else(|| texte(&s["image"]["medium"])),
                genre: texte(&s["genres"][0]),
                description: sans_balises(&s["summary"]),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn lit_une_reponse() {
        let r = super::lire(
            &serde_json::from_str(include_str!("../../tests/fixtures/tvmaze.json")).unwrap(),
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].title, "Dark");
        assert_eq!(r[0].year.as_deref(), Some("2017"));
        assert_eq!(r[0].genre.as_deref(), Some("Drama"));
        assert!(r[0].cover.as_deref().unwrap().contains("original"));
        assert_eq!(r[0].description.as_deref(), Some("Résumé de test."));
        assert_eq!(
            (&r[1].year, &r[1].cover, &r[1].genre),
            (&None, &None, &None)
        );
    }
}
