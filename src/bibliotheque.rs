//! Règles de la bibliothèque, sans interface : filtres, tris, compteurs, doublons.

use std::collections::HashSet;

use unicode_normalization::UnicodeNormalization;

use crate::modele::{Categorie, Etat, Oeuvre};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tri {
    /// Les plus récemment ajoutées d'abord.
    #[default]
    Ajout,
    Alpha,
    /// Les plus récentes d'abord, sans année à la fin.
    Annee,
}

/// Chaque filtre à `None` (ou texte vide) laisse tout passer.
#[derive(Clone, Default, Debug)]
pub struct Filtres {
    pub categorie: Option<Categorie>,
    pub etat: Option<Etat>,
    pub initiale: Option<char>,
    pub texte: String,
    pub tri: Tri,
}

/// Minuscules, sans accents, espaces réduits : la clé de comparaison des titres.
pub fn normaliser(titre: &str) -> String {
    let sans_accents: String = titre
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
        .replace('œ', "oe")
        .replace('æ', "ae");
    sans_accents
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Première lettre A-Z du titre normalisé (« Élan » → E), sinon rien.
pub fn initiale(titre: &str) -> Option<char> {
    normaliser(titre)
        .chars()
        .next()
        .filter(char::is_ascii_lowercase)
        .map(|c| c.to_ascii_uppercase())
}

fn annee(o: &Oeuvre) -> i32 {
    o.year
        .as_deref()
        .and_then(premiere_annee)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0)
}

fn passe_categorie_etat(o: &Oeuvre, f: &Filtres) -> bool {
    f.categorie.is_none_or(|c| o.cat == c) && f.etat.is_none_or(|e| o.status == e)
}

pub fn filtrer<'a>(oeuvres: &'a [Oeuvre], f: &Filtres) -> Vec<&'a Oeuvre> {
    let texte = normaliser(&f.texte);
    let mut liste: Vec<&Oeuvre> = oeuvres
        .iter()
        .filter(|o| passe_categorie_etat(o, f))
        .filter(|o| f.initiale.is_none_or(|i| initiale(&o.title) == Some(i)))
        .filter(|o| texte.is_empty() || normaliser(&o.title).contains(&texte))
        .collect();
    match f.tri {
        Tri::Ajout => liste.sort_by_key(|o| std::cmp::Reverse(o.added)),
        Tri::Alpha => liste.sort_by_cached_key(|o| (normaliser(&o.title), o.title.clone())),
        Tri::Annee => liste.sort_by_key(|o| std::cmp::Reverse(annee(o))),
    }
    liste
}

/// Nombre d'œuvres de la catégorie (`None` = toutes) qui respectent le filtre d'état en cours.
pub fn compter_categorie(
    oeuvres: &[Oeuvre],
    categorie: Option<Categorie>,
    etat: Option<Etat>,
) -> usize {
    let f = Filtres {
        categorie,
        etat,
        ..Default::default()
    };
    oeuvres
        .iter()
        .filter(|o| passe_categorie_etat(o, &f))
        .count()
}

/// Nombre d'œuvres dans cet état, dans la catégorie sélectionnée (`None` = toutes).
pub fn compter_etat(oeuvres: &[Oeuvre], etat: Etat, categorie: Option<Categorie>) -> usize {
    compter_categorie(oeuvres, categorie, Some(etat))
}

/// Initiales présentes avec les filtres de catégorie et d'état (les autres lettres sont grisées).
pub fn initiales_presentes(oeuvres: &[Oeuvre], f: &Filtres) -> HashSet<char> {
    oeuvres
        .iter()
        .filter(|o| passe_categorie_etat(o, f))
        .filter_map(|o| initiale(&o.title))
        .collect()
}

/// Même titre normalisé et même année dans la même catégorie, en ignorant l'œuvre `sauf_id` (celle qu'on modifie).
/// Sans année d'un côté, rien ne distingue les deux œuvres : c'est un doublon.
pub fn est_doublon(
    oeuvres: &[Oeuvre],
    titre: &str,
    annee: Option<&str>,
    cat: Categorie,
    sauf_id: Option<&str>,
) -> bool {
    let cle = normaliser(titre);
    let debut = annee.and_then(premiere_annee);
    oeuvres.iter().any(|o| {
        let autre = o.year.as_deref().and_then(premiere_annee);
        o.cat == cat
            && Some(o.id.as_str()) != sauf_id
            && (debut.is_none() || autre.is_none() || debut == autre)
            && normaliser(&o.title) == cle
    })
}

/// « 2017–2020 » compte comme 2017, « vers 1984 » comme 1984.
fn premiere_annee(texte: &str) -> Option<&str> {
    texte
        .split(|c: char| !c.is_ascii_digit())
        .find(|nombre| nombre.len() == 4)
}

/// Ajoute en tête les nouvelles œuvres qui ne sont pas des doublons (entre elles comprises).
/// Rend la nouvelle bibliothèque et le nombre de doublons ignorés.
pub fn ajouter(oeuvres: &[Oeuvre], nouvelles: Vec<Oeuvre>) -> (Vec<Oeuvre>, usize) {
    let total = nouvelles.len();
    let mut gardees: Vec<Oeuvre> = Vec::new();
    for o in nouvelles {
        let annee = o.year.as_deref();
        if ![oeuvres, &gardees]
            .iter()
            .any(|l| est_doublon(l, &o.title, annee, o.cat, None))
        {
            gardees.push(o);
        }
    }
    let ignorees = total - gardees.len();
    gardees.extend_from_slice(oeuvres);
    (gardees, ignorees)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oeuvre(
        id: &str,
        cat: Categorie,
        titre: &str,
        etat: Etat,
        annee: Option<&str>,
        ajout: i64,
    ) -> Oeuvre {
        Oeuvre {
            id: id.into(),
            cat,
            title: titre.into(),
            creator: None,
            year: annee.map(Into::into),
            cover: None,
            genre: None,
            description: None,
            note: None,
            status: etat,
            rating: 0.0,
            added: ajout,
            autres: Default::default(),
        }
    }

    fn jeu_de_test() -> Vec<Oeuvre> {
        use Categorie::*;
        use Etat::*;
        vec![
            oeuvre("1", Film, "Dune", Termine, Some("2021"), 10),
            oeuvre("2", Film, "Arrival", AFaire, Some("2016"), 30),
            oeuvre("3", Jeu, "Élan des Étoiles", EnCours, None, 20),
            oeuvre("4", Livre, "dune", AFaire, Some("1965"), 40),
            oeuvre("5", Serie, "1899", Abandonne, Some("2022"), 5),
        ]
    }

    fn ids(l: &[&Oeuvre]) -> Vec<String> {
        l.iter().map(|o| o.id.clone()).collect()
    }

    #[test]
    fn normalisation_des_titres() {
        assert_eq!(normaliser("  Élan   des ÉTOILES "), "elan des etoiles");
        assert_eq!(initiale("Élan"), Some('E'));
        assert_eq!(initiale("1899"), None);
        assert_eq!(normaliser("Œdipe"), normaliser("oedipe"));
    }

    #[test]
    fn tris() {
        let o = jeu_de_test();
        let mut f = Filtres::default();
        assert_eq!(ids(&filtrer(&o, &f)), ["4", "2", "3", "1", "5"]);
        f.tri = Tri::Alpha;
        assert_eq!(ids(&filtrer(&o, &f)), ["5", "2", "1", "4", "3"]);
        f.tri = Tri::Annee;
        assert_eq!(ids(&filtrer(&o, &f)), ["5", "1", "2", "4", "3"]);
    }

    #[test]
    fn filtres_combines() {
        let o = jeu_de_test();
        let f = Filtres {
            categorie: Some(Categorie::Film),
            etat: Some(Etat::AFaire),
            ..Default::default()
        };
        assert_eq!(ids(&filtrer(&o, &f)), ["2"]);
        let f = Filtres {
            initiale: Some('E'),
            ..Default::default()
        };
        assert_eq!(ids(&filtrer(&o, &f)), ["3"]);
        let f = Filtres {
            texte: "DUNE".into(),
            ..Default::default()
        };
        assert_eq!(ids(&filtrer(&o, &f)), ["4", "1"]);
        let f = Filtres {
            texte: "etoiles".into(),
            ..Default::default()
        };
        assert_eq!(ids(&filtrer(&o, &f)), ["3"]);
    }

    #[test]
    fn compteurs_contextuels() {
        let o = jeu_de_test();
        assert_eq!(compter_categorie(&o, None, None), 5);
        assert_eq!(compter_categorie(&o, Some(Categorie::Film), None), 2);
        assert_eq!(compter_categorie(&o, None, Some(Etat::AFaire)), 2);
        assert_eq!(compter_etat(&o, Etat::AFaire, Some(Categorie::Livre)), 1);
    }

    #[test]
    fn initiales_selon_les_filtres() {
        let o = jeu_de_test();
        let f = Filtres {
            categorie: Some(Categorie::Film),
            ..Default::default()
        };
        assert_eq!(initiales_presentes(&o, &f), HashSet::from(['A', 'D']));
    }

    #[test]
    fn doublons() {
        let o = jeu_de_test();
        assert!(est_doublon(&o, "  DUNE ", None, Categorie::Film, None));
        assert!(!est_doublon(&o, "Dune", None, Categorie::Jeu, None));
        // En modification, l'œuvre elle-même ne compte pas.
        assert!(!est_doublon(&o, "Dune", None, Categorie::Film, Some("1")));
        assert!(est_doublon(
            &o,
            "elan des etoiles",
            None,
            Categorie::Jeu,
            None
        ));
    }

    #[test]
    fn l_annee_distingue_deux_oeuvres_du_meme_titre() {
        let film = |id, annee| oeuvre(id, Categorie::Film, "Dune", Etat::AFaire, annee, 1);
        let o = [film("1", Some("1984"))];
        let doublon = |annee| est_doublon(&o, "dune", annee, Categorie::Film, None);
        assert!(!doublon(Some("2021")));
        assert!(doublon(Some("1984")));
        assert!(doublon(Some("1984–1985")));
        assert!(doublon(None));
        let sans_annee = [film("2", None)];
        assert!(est_doublon(
            &sans_annee,
            "Dune",
            Some("2021"),
            Categorie::Film,
            None
        ));

        let nouvelles = vec![
            film("a", Some("2021")),
            film("b", Some("2021")),
            film("c", Some("1984")),
        ];
        let (resultat, ignorees) = ajouter(&o, nouvelles);
        assert_eq!((resultat.len(), ignorees), (2, 2));
    }

    #[test]
    fn l_annee_se_lit_dans_un_texte() {
        let film = |id, annee| oeuvre(id, Categorie::Film, "Dune", Etat::AFaire, Some(annee), 1);
        let o = [
            film("1", "vers 1984"),
            film("2", "2017–2020"),
            film("3", "2018"),
        ];
        let doublon = |annee| est_doublon(&o, "Dune", Some(annee), Categorie::Film, None);
        assert!(!doublon("vers 2000"));
        assert!(doublon("1984"));
        // Sans année lisible, rien ne distingue les deux œuvres.
        assert!(doublon("inconnue"));
        let f = Filtres {
            tri: Tri::Annee,
            ..Default::default()
        };
        assert_eq!(ids(&filtrer(&o, &f)), ["3", "2", "1"]);
    }

    #[test]
    fn ajout_groupe_ignore_les_doublons() {
        let o = jeu_de_test();
        let nouvelles = vec![
            oeuvre("a", Categorie::Film, "Sicario", Etat::AFaire, None, 50),
            oeuvre("b", Categorie::Film, "dune", Etat::AFaire, None, 50),
            oeuvre("c", Categorie::Film, "SICARIO", Etat::AFaire, None, 50),
        ];
        let (resultat, ignorees) = ajouter(&o, nouvelles);
        assert_eq!(ignorees, 2);
        assert_eq!(resultat.len(), 6);
        assert_eq!(resultat[0].id, "a");
    }
}
