//! Une œuvre de la bibliothèque, au format JSON (noms de champs en anglais).

use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Categorie {
    #[serde(rename = "movie")]
    Film,
    #[serde(rename = "series")]
    Serie,
    #[serde(rename = "anime")]
    Anime,
    #[serde(rename = "book")]
    Livre,
    #[serde(rename = "game")]
    Jeu,
}

impl Categorie {
    pub const TOUTES: [Categorie; 5] = [
        Categorie::Film,
        Categorie::Serie,
        Categorie::Anime,
        Categorie::Livre,
        Categorie::Jeu,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Categorie::Film => "Film",
            Categorie::Serie => "Série",
            Categorie::Anime => "Animé",
            Categorie::Livre => "Livre",
            Categorie::Jeu => "Jeu",
        }
    }

    pub fn pluriel(self) -> &'static str {
        match self {
            Categorie::Film => "Films",
            Categorie::Serie => "Séries",
            Categorie::Anime => "Animés",
            Categorie::Livre => "Livres",
            Categorie::Jeu => "Jeux",
        }
    }

    /// Nom du champ `creator` pour cette catégorie.
    pub fn createur(self) -> &'static str {
        match self {
            Categorie::Film => "Réalisateur",
            Categorie::Serie => "Créateur",
            Categorie::Anime | Categorie::Jeu => "Studio",
            Categorie::Livre => "Auteur",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Etat {
    #[default]
    #[serde(rename = "todo")]
    AFaire,
    #[serde(rename = "doing")]
    EnCours,
    #[serde(rename = "done")]
    Termine,
    #[serde(rename = "dropped")]
    Abandonne,
}

impl Etat {
    pub const TOUS: [Etat; 4] = [Etat::AFaire, Etat::EnCours, Etat::Termine, Etat::Abandonne];

    pub fn nom(self) -> &'static str {
        match self {
            Etat::AFaire => "À faire",
            Etat::EnCours => "En cours",
            Etat::Termine => "Terminé",
            Etat::Abandonne => "Abandonné",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Oeuvre {
    pub id: String,
    pub cat: Categorie,
    pub title: String,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub year: Option<String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub status: Etat,
    /// 0 à 5 par demi-étoile ; n'a de sens que pour une œuvre terminée.
    #[serde(default, serialize_with = "entier_si_possible")]
    pub rating: f32,
    /// Date d'ajout en millisecondes. D'anciens fichiers l'ont en texte.
    #[serde(deserialize_with = "nombre_ou_texte")]
    pub added: i64,
    /// Champs inconnus, gardés tels quels pour ne rien perdre à la réécriture.
    #[serde(flatten)]
    pub autres: serde_json::Map<String, serde_json::Value>,
}

impl Oeuvre {
    /// Œuvre à faire, ajoutée maintenant, avec un identifiant neuf.
    pub fn nouvelle(cat: Categorie, titre: &str) -> Oeuvre {
        static SUITE: AtomicU32 = AtomicU32::new(0);
        let maintenant = chrono::Utc::now().timestamp_millis();
        // Le compteur distingue les œuvres d'un ajout groupé, créées dans la même milliseconde.
        let suite = SUITE.fetch_add(1, Ordering::Relaxed);
        Oeuvre {
            id: format!("{maintenant:x}-{:x}-{suite:x}", std::process::id()),
            cat,
            title: titre.trim().to_string(),
            creator: None,
            year: None,
            cover: None,
            genre: None,
            description: None,
            note: None,
            status: Etat::AFaire,
            rating: 0.0,
            added: maintenant,
            autres: Default::default(),
        }
    }

    /// Catégorie et état sont garantis par les types.
    pub fn valider(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("identifiant vide".into());
        }
        if self.title.trim().is_empty() {
            return Err("titre vide".into());
        }
        if !(0.0..=5.0).contains(&self.rating) || self.rating * 2.0 % 1.0 != 0.0 {
            return Err(format!(
                "note {} : 0 à 5 par demi-étoile attendu",
                self.rating
            ));
        }
        Ok(())
    }

    /// Change l'état ; la note est remise à 0 si l'œuvre n'est plus terminée.
    pub fn avec_etat(&self, etat: Etat) -> Oeuvre {
        Oeuvre {
            status: etat,
            rating: if etat == Etat::Termine {
                self.rating
            } else {
                0.0
            },
            ..self.clone()
        }
    }
}

/// `4` et non `4.0` : les notes entières restent écrites sans virgule. Hors bornes, la valeur est gardée.
fn entier_si_possible<S: Serializer>(note: &f32, s: S) -> Result<S::Ok, S::Error> {
    if note.fract() == 0.0 && (0.0..=5.0).contains(note) {
        s.serialize_u8(*note as u8)
    } else {
        s.serialize_f32(*note)
    }
}

fn nombre_ou_texte<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Brut {
        Nombre(i64),
        Flottant(f64),
        Texte(String),
    }
    match Brut::deserialize(d)? {
        Brut::Nombre(n) => Ok(n),
        Brut::Flottant(f) => Ok(f as i64),
        Brut::Texte(t) => t
            .trim()
            .parse()
            .map_err(|_| serde::de::Error::custom(format!("date d'ajout illisible : {t:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lire(json: &str) -> Oeuvre {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn lit_une_oeuvre_complete() {
        let o = lire(
            r#"{"title":"Dune","creator":null,"year":"2021","cover":"https://x/y.jpg","genre":"SF",
                "description":"Desc","cat":"movie","id":"abc","status":"done","rating":4,"added":1781515200187}"#,
        );
        assert_eq!(o.cat, Categorie::Film);
        assert_eq!(o.status, Etat::Termine);
        assert_eq!(o.creator, None);
        assert_eq!(o.rating, 4.0);
        assert_eq!(o.added, 1781515200187);
    }

    #[test]
    fn accepte_une_date_d_ajout_en_texte() {
        let o = lire(r#"{"id":"a","cat":"game","title":"T","added":"1776780457235"}"#);
        assert_eq!(o.added, 1776780457235);
    }

    #[test]
    fn champs_absents_par_defaut() {
        let o = lire(r#"{"id":"a","cat":"book","title":"T","added":1}"#);
        assert_eq!(o.status, Etat::AFaire);
        assert_eq!(o.rating, 0.0);
        assert_eq!(o.note, None);
    }

    #[test]
    fn refuse_categorie_ou_etat_inconnus() {
        assert!(
            serde_json::from_str::<Oeuvre>(r#"{"id":"a","cat":"podcast","title":"T","added":1}"#)
                .is_err()
        );
        assert!(
            serde_json::from_str::<Oeuvre>(
                r#"{"id":"a","cat":"book","title":"T","status":"lu","added":1}"#
            )
            .is_err()
        );
    }

    #[test]
    fn garde_les_champs_inconnus() {
        let o = lire(r#"{"id":"a","cat":"book","title":"T","added":1,"futur":{"x":1}}"#);
        let v = serde_json::to_value(&o).unwrap();
        assert_eq!(v["futur"]["x"], 1);
        assert_eq!(v["cat"], "book");
        assert_eq!(v["status"], "todo");
    }

    #[test]
    fn les_notes_entieres_s_ecrivent_sans_virgule() {
        let ecrite = |rating| {
            let o = Oeuvre {
                rating,
                ..Oeuvre::nouvelle(Categorie::Film, "Dune")
            };
            serde_json::to_value(&o).unwrap()["rating"].to_string()
        };
        assert_eq!(ecrite(4.0), "4");
        assert_eq!(ecrite(4.5), "4.5");
        // Hors bornes : à ne pas déformer en réécrivant le fichier.
        assert_eq!(ecrite(-1.0), "-1.0");
        assert_eq!(ecrite(300.0), "300.0");
        let texte = r#"{"id":"a","cat":"book","title":"T","status":"done","rating":4.5,"added":1}"#;
        assert_eq!(lire(texte).rating, 4.5);
    }

    #[test]
    fn deux_nouvelles_oeuvres_ont_des_identifiants_differents() {
        let (a, b) = (
            Oeuvre::nouvelle(Categorie::Film, " Dune "),
            Oeuvre::nouvelle(Categorie::Film, "Dune"),
        );
        assert_eq!(a.title, "Dune");
        assert_ne!(a.id, b.id);
        assert!(a.valider().is_ok());
    }

    #[test]
    fn validation() {
        let ok = lire(r#"{"id":"a","cat":"book","title":"T","added":1}"#);
        assert!(ok.valider().is_ok());
        assert!(
            Oeuvre {
                id: "  ".into(),
                ..ok.clone()
            }
            .valider()
            .is_err()
        );
        assert!(
            Oeuvre {
                title: "".into(),
                ..ok.clone()
            }
            .valider()
            .is_err()
        );
        for (note, valide) in [
            (0.5, true),
            (5.0, true),
            (5.5, false),
            (-0.5, false),
            (3.7, false),
        ] {
            let o = Oeuvre {
                rating: note,
                ..ok.clone()
            };
            assert_eq!(o.valider().is_ok(), valide, "{note}");
        }
    }

    #[test]
    fn la_note_disparait_hors_de_termine() {
        let o = lire(r#"{"id":"a","cat":"book","title":"T","status":"done","rating":5,"added":1}"#);
        assert_eq!(o.avec_etat(Etat::EnCours).rating, 0.0);
        assert_eq!(o.avec_etat(Etat::Termine).rating, 5.0);
    }
}
