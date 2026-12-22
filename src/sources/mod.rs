//! Recherche en ligne : un module par API, tous rendent des `Resultat`.

mod anilist;
mod omdb;
mod open_library;
mod rawg;
mod tvmaze;

use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

use crate::config::Cles;
use crate::modele::{Categorie, Oeuvre};

#[derive(Clone, PartialEq, Debug)]
pub struct Resultat {
    pub title: String,
    pub creator: Option<String>,
    pub year: Option<String>,
    pub cover: Option<String>,
    pub genre: Option<String>,
    pub description: Option<String>,
}

impl Resultat {
    pub fn en_oeuvre(self, cat: Categorie) -> Oeuvre {
        Oeuvre {
            creator: self.creator,
            year: self.year,
            cover: self.cover,
            genre: self.genre,
            description: self.description,
            ..Oeuvre::nouvelle(cat, &self.title)
        }
    }
}

/// Une recherche sans résultat n'est pas une erreur : c'est une liste vide.
#[derive(Clone, PartialEq, Debug)]
pub enum Erreur {
    HorsLigne,
    /// Nom de la clé manquante dans `opus.toml`.
    CleAbsente(&'static str),
    Service(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Erreur::HorsLigne => write!(f, "connexion impossible, vérifie ton accès à internet"),
            Erreur::CleAbsente(nom) => write!(f, "clé « {nom} » absente de opus.toml"),
            Erreur::Service(message) => write!(f, "{message}"),
        }
    }
}

pub type Reponse = Result<Vec<Resultat>, Erreur>;

/// Cherche dans un thread ; `reveil` est appelé une fois la réponse envoyée (l'interface se redessine).
pub fn lancer(
    cat: Categorie,
    texte: String,
    limite: usize,
    cles: Cles,
    reveil: impl FnOnce() + Send + 'static,
) -> mpsc::Receiver<Reponse> {
    let (envoi, reception) = mpsc::channel();
    std::thread::spawn(move || {
        // L'envoi n'échoue que si la fenêtre de recherche a été fermée entre-temps.
        let _ = envoi.send(rechercher(cat, texte.trim(), limite, &cles));
        reveil();
    });
    reception
}

fn rechercher(cat: Categorie, texte: &str, limite: usize, cles: &Cles) -> Reponse {
    let mut resultats = match cat {
        Categorie::Film => omdb::chercher(texte, limite, cles),
        Categorie::Serie => tvmaze::chercher(texte),
        Categorie::Anime => anilist::chercher(texte, limite),
        Categorie::Livre => open_library::chercher(texte, limite),
        Categorie::Jeu => rawg::chercher(texte, limite, cles),
    }?;
    resultats.truncate(limite);
    Ok(resultats)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

fn obtenir(service: &str, url: &str, parametres: &[(&str, &str)]) -> Result<Value, Erreur> {
    let requete = agent().get(url).query_pairs(parametres.iter().copied());
    lire_reponse(service, requete.call())
}

fn lire_reponse(
    service: &str,
    reponse: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Value, Erreur> {
    let mut reponse = reponse.map_err(|e| erreur_reseau(service, e))?;
    let code = reponse.status().as_u16();
    let corps = reponse
        .body_mut()
        .read_to_string()
        .map_err(|e| erreur_reseau(service, e))?;
    interpreter(service, code, &corps)
}

fn erreur_reseau(service: &str, e: ureq::Error) -> Erreur {
    match e {
        // Certificat refusé (antivirus, proxy, horloge fausse) : le réseau, lui, fonctionne.
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            Erreur::Service(format!("{service} : connexion sécurisée refusée ({e})"))
        }
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => {
            Erreur::HorsLigne
        }
        ureq::Error::Timeout(_) => {
            Erreur::Service(format!("{service} met trop de temps à répondre"))
        }
        e => Erreur::Service(format!("{service} : {e}")),
    }
}

fn interpreter(service: &str, code: u16, corps: &str) -> Result<Value, Erreur> {
    let json = serde_json::from_str::<Value>(corps);
    if (200..300).contains(&code) {
        return json.map_err(|_| Erreur::Service(format!("{service} : réponse illisible")));
    }
    if code == 429 {
        return Err(Erreur::Service(format!(
            "{service} : quota de recherches dépassé"
        )));
    }
    // OMDb écrit `Error`, RAWG `error`, AniList `errors[0].message`.
    let json = json.unwrap_or_default();
    let detail = [
        &json["Error"],
        &json["error"],
        &json["errors"][0]["message"],
    ]
    .into_iter()
    .find_map(texte)
    .map_or(String::new(), |d| format!(" ({d})"));
    Err(Erreur::Service(format!(
        "{service} : erreur {code}{detail}"
    )))
}

fn cle<'a>(nom: &'static str, valeur: &'a str) -> Result<&'a str, Erreur> {
    match valeur.trim() {
        "" => Err(Erreur::CleAbsente(nom)),
        v => Ok(v),
    }
}

/// Texte non vide ; OMDb écrit « N/A » pour une valeur absente.
fn texte(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty() && *t != "N/A")
        .map(String::from)
}

/// Année en tête d'une date (« 2017-12-01 », « 1990–1995 »).
fn annee(v: &Value) -> Option<String> {
    texte(v).map(|t| t.chars().take(4).collect())
}

/// Description sans balises HTML, sur une seule ligne.
fn sans_balises(v: &Value) -> Option<String> {
    let brut = v.as_str()?;
    let mut propre = String::new();
    let mut reste = brut;
    while let Some((avant, balise)) = reste.split_once('<') {
        let Some((_, apres)) = balise.split_once('>') else {
            break;
        };
        propre.push_str(avant);
        if balise.starts_with("br") || balise.starts_with("/p") {
            propre.push(' ');
        }
        reste = apres;
    }
    propre.push_str(reste);
    let propre = propre
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    let mots: Vec<&str> = propre.split_whitespace().collect();
    Some(mots.join(" ")).filter(|t| !t.is_empty())
}

fn liste(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn les_codes_http_deviennent_des_messages() {
        let message = |code, corps| interpreter("X", code, corps).unwrap_err().to_string();
        assert!(interpreter("X", 200, "{}").is_ok());
        assert_eq!(message(200, "<html>"), "X : réponse illisible");
        assert_eq!(message(429, "{}"), "X : quota de recherches dépassé");
        assert_eq!(message(502, "<html>"), "X : erreur 502");
        assert_eq!(
            message(401, r#"{"Error":"Invalid"}"#),
            "X : erreur 401 (Invalid)"
        );
        assert_eq!(
            message(400, r#"{"errors":[{"message":"Bad"}]}"#),
            "X : erreur 400 (Bad)"
        );
    }

    #[test]
    fn hors_ligne_n_est_pas_un_certificat_refuse() {
        let io = |genre| erreur_reseau("X", ureq::Error::Io(std::io::Error::from(genre)));
        assert_eq!(
            erreur_reseau("X", ureq::Error::HostNotFound),
            Erreur::HorsLigne
        );
        assert_eq!(io(std::io::ErrorKind::ConnectionRefused), Erreur::HorsLigne);
        assert!(matches!(
            io(std::io::ErrorKind::InvalidData),
            Erreur::Service(_)
        ));
    }

    #[test]
    fn une_cle_absente_est_nommee_sans_appel_reseau() {
        for (cat, nom) in [(Categorie::Film, "omdb"), (Categorie::Jeu, "rawg")] {
            let r = lancer(cat, "x".into(), 5, Cles::default(), || {});
            assert_eq!(r.recv().unwrap(), Err(Erreur::CleAbsente(nom)));
        }
    }

    #[test]
    fn nettoie_les_descriptions() {
        let n = |t: &str| sans_balises(&json!(t));
        assert_eq!(
            n("<p>Un <b>test</b> &amp; fin</p>").unwrap(),
            "Un test & fin"
        );
        assert_eq!(n("a < b").unwrap(), "a < b");
        assert_eq!(
            n("<p>Un.</p><p>Deux.<br>Trois.</p>").unwrap(),
            "Un. Deux. Trois."
        );
        assert_eq!(n("<p></p>"), None);
    }

    #[test]
    fn na_et_vide_sont_absents() {
        assert_eq!(texte(&json!("N/A")), None);
        assert_eq!(texte(&json!(" ")), None);
        assert_eq!(annee(&json!("1990–1995")).unwrap(), "1990");
    }
}
