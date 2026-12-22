//! Clés des API de recherche, lues hors du dépôt : `%USERPROFILE%\.config\opus\opus.toml`.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Pas de `Debug` : une clé ne doit pas finir dans un journal.
#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Cles {
    pub omdb: String,
    pub rawg: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Fichier {
    cles: Cles,
}

pub fn chemin() -> Result<PathBuf, String> {
    let accueil = std::env::var_os("USERPROFILE").ok_or("variable USERPROFILE absente")?;
    Ok(PathBuf::from(accueil).join(".config/opus/opus.toml"))
}

/// Fichier absent : aucune clé (la recherche dira laquelle manque).
pub fn lire_cles(chemin: &Path) -> Result<Cles, String> {
    match std::fs::read_to_string(chemin) {
        Ok(t) => analyser(&t).map_err(|e| format!("{} : {e}", chemin.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Cles::default()),
        Err(e) => Err(format!("{} : {e}", chemin.display())),
    }
}

fn analyser(texte: &str) -> Result<Cles, String> {
    let texte = texte.trim_start_matches('\u{feff}');
    toml::from_str::<Fichier>(texte)
        .map(|f| f.cles)
        .map_err(|e| {
            // Le message de toml peut recopier la valeur fautive, donc la clé : seule la ligne est donnée.
            let debut = e.span().map_or(0, |s| s.start);
            let ligne = texte.bytes().take(debut).filter(|o| *o == b'\n').count() + 1;
            format!("ligne {ligne} illisible (attendu : nom = \"clé\", avec les guillemets)")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_cles_presentes() {
        let c = analyser("[cles]\nomdb = \"abc\"\n").unwrap();
        assert_eq!(c.omdb, "abc");
        assert_eq!(c.rawg, "");
    }

    #[test]
    fn fichier_absent_donne_aucune_cle() {
        let c = lire_cles(Path::new("dossier-inexistant/opus.toml")).unwrap();
        assert!(c.omdb.is_empty());
    }

    #[test]
    fn une_erreur_ne_montre_pas_la_cle() {
        for ligne in ["omdb = \"12345", "omdb = 12345"] {
            let e = analyser(&format!("[cles]\n{ligne}\n")).err().unwrap();
            assert!(e.starts_with("ligne 2 ") && !e.contains("12345"), "{e}");
        }
    }
}
