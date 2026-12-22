//! Animés : AniList (GraphQL), sans clé.

use serde_json::{Value, json};

use super::{Reponse, Resultat, agent, lire_reponse, liste, sans_balises, texte};

const REQUETE: &str = "query($s:String,$n:Int){Page(perPage:$n){\
media(search:$s,type:ANIME,sort:POPULARITY_DESC){title{romaji english}startDate{year}\
genres coverImage{extraLarge large}description(asHtml:false)}}}";

pub fn chercher(recherche: &str, limite: usize) -> Reponse {
    let corps = json!({"query": REQUETE, "variables": {"s": recherche, "n": limite}});
    let reponse = agent()
        .post("https://graphql.anilist.co")
        .header("Content-Type", "application/json")
        .send(corps.to_string());
    Ok(lire(&lire_reponse("AniList", reponse)?))
}

fn lire(v: &Value) -> Vec<Resultat> {
    liste(&v["data"]["Page"]["media"])
        .iter()
        .filter_map(|m| {
            let couverture = &m["coverImage"];
            Some(Resultat {
                title: texte(&m["title"]["english"]).or_else(|| texte(&m["title"]["romaji"]))?,
                creator: None,
                year: m["startDate"]["year"].as_i64().map(|a| a.to_string()),
                cover: texte(&couverture["extraLarge"]).or_else(|| texte(&couverture["large"])),
                genre: texte(&m["genres"][0]),
                description: sans_balises(&m["description"]),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn lit_une_reponse() {
        let r = super::lire(
            &serde_json::from_str(include_str!("../../tests/fixtures/anilist.json")).unwrap(),
        );
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].title, "Cowboy Bebop");
        assert_eq!(r[0].year.as_deref(), Some("1998"));
        assert_eq!(r[0].genre.as_deref(), Some("Action"));
        assert_eq!(
            r[0].cover.as_deref(),
            Some("https://exemple.invalid/xl.png")
        );
        assert_eq!(r[0].description.as_deref(), Some("Résumé de test."));
        // Sans titre anglais, le titre romaji.
        assert_eq!(r[1].title, "Cowboy Bebop: Yoseatsume Blues");
        assert_eq!(r[1].year, None);
    }
}
