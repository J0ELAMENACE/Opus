//! Livres : Open Library, sans clé, limité aux œuvres qui ont une édition française.
//! Pas de description dans la recherche, et des sujets trop fantaisistes pour servir de genre.

use serde_json::Value;

use super::{Reponse, Resultat, liste, obtenir, texte};

pub fn chercher(recherche: &str, limite: usize) -> Reponse {
    let limite = limite.to_string();
    let requete = format!("{} language:fre", sans_syntaxe(recherche));
    let parametres = [
        ("q", requete.as_str()),
        ("lang", "fr"),
        ("limit", &limite),
        (
            "fields",
            "key,title,author_name,first_publish_year,cover_i,editions",
        ),
    ];
    let url = "https://openlibrary.org/search.json";
    Ok(lire(&obtenir("Open Library", url, &parametres)?))
}

/// La recherche suit la syntaxe Solr : « Dune: Messiah » y chercherait un champ « Dune ».
fn sans_syntaxe(recherche: &str) -> String {
    recherche.replace(|c| r#":"()[]{}^~*?!/\+-&|"#.contains(c), " ")
}

fn lire(v: &Value) -> Vec<Resultat> {
    liste(&v["docs"])
        .iter()
        .filter_map(|l| {
            // L'édition trouvée porte le titre et la couverture en français.
            let edition = &l["editions"]["docs"][0];
            Some(Resultat {
                title: texte(&edition["title"]).or_else(|| texte(&l["title"]))?,
                creator: texte(&l["author_name"][0]),
                year: l["first_publish_year"].as_i64().map(|a| a.to_string()),
                cover: edition["cover_i"]
                    .as_i64()
                    .or_else(|| l["cover_i"].as_i64())
                    .map(|id| format!("https://covers.openlibrary.org/b/id/{id}-L.jpg")),
                genre: None,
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
            &serde_json::from_str(include_str!("../../tests/fixtures/open_library.json")).unwrap(),
        );
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].title, "Le Messie de Dune");
        assert_eq!(r[0].creator.as_deref(), Some("Frank Herbert"));
        assert_eq!(r[0].year.as_deref(), Some("1969"));
        let couverture = |id| format!("https://covers.openlibrary.org/b/id/{id}-L.jpg");
        assert_eq!(r[0].cover, Some(couverture(2)));
        // Édition sans couverture : celle de l'œuvre.
        assert_eq!(r[1].cover, Some(couverture(3)));
        assert_eq!(r[2].title, "Sans édition ni couverture");
        assert_eq!(
            (&r[2].creator, &r[2].year, &r[2].cover),
            (&None, &None, &None)
        );
    }

    #[test]
    fn retire_la_syntaxe_de_recherche() {
        assert_eq!(super::sans_syntaxe("Dune: (tome 1)"), "Dune   tome 1 ");
        assert_eq!(super::sans_syntaxe("l'étranger"), "l'étranger");
    }
}
