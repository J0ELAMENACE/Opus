//! Films : OMDb. La recherche ne donne que titre, année et affiche ; le détail vient par `imdbID`.

use serde_json::Value;

use super::{Erreur, Reponse, Resultat, annee, cle, liste, obtenir, texte};
use crate::config::Cles;

const URL: &str = "https://www.omdbapi.com/";
const PAR_PAGE: usize = 10;

pub fn chercher(recherche: &str, limite: usize, cles: &Cles) -> Reponse {
    let cle = cle("omdb", &cles.omdb)?;
    assembler(
        limite,
        |page| {
            let page = page.to_string();
            let parametres = [
                ("apikey", cle),
                ("s", recherche),
                ("type", "movie"),
                ("page", &page),
            ];
            lire_recherche(&obtenir("OMDb", URL, &parametres)?)
        },
        |id| lire_film(&obtenir("OMDb", URL, &[("apikey", cle), ("i", id)]).ok()?),
    )
}

/// Enchaîne les pages, puis demande tous les détails en même temps.
fn assembler(
    limite: usize,
    lire_page: impl Fn(usize) -> Result<Vec<Value>, Erreur>,
    lire_detail: impl Fn(&str) -> Option<Resultat> + Sync,
) -> Reponse {
    let mut films = Vec::new();
    for page in 1..=limite.div_ceil(PAR_PAGE) {
        let trouves = match lire_page(page) {
            Ok(t) => t,
            Err(e) if films.is_empty() => return Err(e),
            // Mieux vaut les pages déjà reçues qu'une erreur.
            Err(_) => break,
        };
        let derniere = trouves.len() < PAR_PAGE;
        films.extend(trouves);
        if derniere {
            break;
        }
    }
    films.truncate(limite);
    let lire_detail = &lire_detail;
    Ok(std::thread::scope(|s| {
        let appels: Vec<_> = films
            .iter()
            .map(|film| s.spawn(move || lire_detail(film["imdbID"].as_str()?)))
            .collect();
        // Un détail qui échoue laisse le film avec les seules informations de la recherche.
        films
            .iter()
            .zip(appels)
            .filter_map(|(film, appel)| appel.join().ok().flatten().or_else(|| lire_film(film)))
            .collect()
    }))
}

/// OMDb répond 200 même en cas d'échec, avec `Response: "False"`.
fn lire_recherche(v: &Value) -> Result<Vec<Value>, Erreur> {
    match v["Error"].as_str() {
        None => Ok(liste(&v["Search"]).to_vec()),
        Some("Movie not found!") => Ok(Vec::new()),
        Some("Too many results.") => Err(Erreur::Service(
            "OMDb : trop de résultats, précise le titre".into(),
        )),
        Some(e) => Err(Erreur::Service(format!("OMDb : {e}"))),
    }
}

fn lire_film(v: &Value) -> Option<Resultat> {
    Some(Resultat {
        title: texte(&v["Title"])?,
        creator: texte(&v["Director"]),
        year: annee(&v["Year"]),
        cover: texte(&v["Poster"]),
        genre: texte(&v["Genre"]).and_then(|g| g.split(',').next().map(String::from)),
        description: texte(&v["Plot"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../tests/fixtures/omdb.json")).unwrap()
    }

    #[test]
    fn lit_la_recherche_puis_le_detail() {
        let f = fixture();
        let films = lire_recherche(&f["recherche"]).unwrap();
        assert_eq!(films.len(), 2);
        // Sans détail : titre, année et affiche seulement.
        let court = lire_film(&films[1]).unwrap();
        assert_eq!((court.year.as_deref(), court.cover), (Some("1998"), None));

        let r = lire_film(&f["detail"]).unwrap();
        assert_eq!(r.title, "Film inventé");
        assert_eq!(r.creator.as_deref(), Some("Une Réalisatrice"));
        assert_eq!(r.genre.as_deref(), Some("Drama"));
        assert_eq!(r.description, None);
    }

    #[test]
    fn distingue_vide_et_erreur() {
        let r = |e: &str| lire_recherche(&json!({"Response": "False", "Error": e}));
        assert_eq!(r("Movie not found!"), Ok(vec![]));
        assert!(r("Too many results.").is_err());
        // Un détail en erreur n'a pas de titre : on retombe sur la recherche.
        assert_eq!(lire_film(&json!({"Response": "False", "Error": "x"})), None);
    }

    #[test]
    fn enchaine_les_pages_et_garde_les_films_sans_detail() {
        let page = |n: usize| -> Vec<Value> {
            (0..PAR_PAGE)
                .map(|i| json!({"Title": format!("F{n}-{i}"), "imdbID": format!("{n}-{i}")}))
                .collect()
        };
        // Seul le premier film a un détail.
        let detail = |id: &str| (id == "1-0").then(|| lire_film(&fixture()["detail"]).unwrap());

        let r = assembler(15, |n| Ok(page(n)), detail).unwrap();
        assert_eq!(r.len(), 15);
        assert_eq!(r[0].title, "Film inventé");
        assert_eq!(
            (r[1].title.as_str(), r[14].title.as_str()),
            ("F1-1", "F2-4")
        );

        let panne = |n| {
            if n == 1 {
                Ok(page(1))
            } else {
                Err(Erreur::HorsLigne)
            }
        };
        assert_eq!(assembler(20, panne, detail).unwrap().len(), 10);
        assert_eq!(
            assembler(5, |_| Err(Erreur::HorsLigne), detail),
            Err(Erreur::HorsLigne)
        );
    }
}
