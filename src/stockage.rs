//! Lecture et écriture de la bibliothèque : un fichier JSON,
//! écrit de façon atomique pour qu'un arrêt brutal ne puisse pas le vider.

use std::fs;
use std::path::{Path, PathBuf};

use crate::modele::Oeuvre;

pub struct Stockage {
    chemin: PathBuf,
}

/// Résultat d'un import : la bibliothèque fusionnée et ce qui s'est passé.
#[derive(Debug)]
pub struct Import {
    pub oeuvres: Vec<Oeuvre>,
    pub ajoutees: usize,
    pub invalides: usize,
}

impl Stockage {
    pub fn nouveau(chemin: impl Into<PathBuf>) -> Self {
        Stockage {
            chemin: chemin.into(),
        }
    }

    /// `%APPDATA%\opus\opus-data.json`.
    pub fn par_defaut() -> Result<Self, String> {
        let appdata = std::env::var_os("APPDATA").ok_or("variable APPDATA absente")?;
        Ok(Self::nouveau(
            PathBuf::from(appdata).join("opus").join("opus-data.json"),
        ))
    }

    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    /// Fichier absent : bibliothèque vide, sauf si sa copie `.bak` existe encore.
    /// En cas d'erreur, l'appelant ne doit rien écrire.
    pub fn charger(&self) -> Result<Vec<Oeuvre>, String> {
        let texte = match fs::read_to_string(&self.chemin) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let bak = self.chemin.with_extension("json.bak");
                if bak.exists() {
                    return Err(format!(
                        "{} est introuvable, mais sa copie {} existe",
                        self.chemin.display(),
                        bak.display()
                    ));
                }
                return Ok(Vec::new());
            }
            Err(e) => return Err(format!("lecture de {} : {e}", self.chemin.display())),
        };
        serde_json::from_str(sans_bom(&texte))
            .map_err(|e| format!("{} est illisible : {e}", self.chemin.display()))
    }

    /// Écrit dans un fichier temporaire, garde l'ancienne version en `.bak`, puis remplace.
    pub fn enregistrer(&self, oeuvres: &[Oeuvre]) -> Result<(), String> {
        if let Some(dossier) = self.chemin.parent() {
            fs::create_dir_all(dossier)
                .map_err(|e| format!("dossier {} : {e}", dossier.display()))?;
        }
        let temporaire = self.chemin.with_extension("json.tmp");
        ecrire_json(&temporaire, oeuvres)?;
        // Ne pas remplacer la dernière bonne copie par un fichier illisible.
        let actuel_lisible = fs::read_to_string(&self.chemin)
            .is_ok_and(|t| serde_json::from_str::<serde_json::Value>(sans_bom(&t)).is_ok());
        if actuel_lisible {
            fs::copy(&self.chemin, self.chemin.with_extension("json.bak"))
                .map_err(|e| format!("copie de sauvegarde : {e}"))?;
        }
        fs::rename(&temporaire, &self.chemin).map_err(|e| format!("remplacement du fichier : {e}"))
    }
}

/// Passe par un fichier temporaire : un échec laisse intacte la sauvegarde qu'on voulait remplacer.
pub fn exporter(oeuvres: &[Oeuvre], chemin: &Path) -> Result<(), String> {
    let temporaire = chemin.with_extension("json.tmp");
    ecrire_json(&temporaire, oeuvres)?;
    fs::rename(&temporaire, chemin).map_err(|e| {
        let _ = fs::remove_file(&temporaire);
        format!("écriture de {} : {e}", chemin.display())
    })
}

/// Ajoute les œuvres valides du fichier dont l'id n'existe pas encore (en tête).
pub fn importer(existantes: &[Oeuvre], chemin: &Path) -> Result<Import, String> {
    let texte = fs::read_to_string(chemin).map_err(|e| format!("lecture : {e}"))?;
    let brutes: Vec<serde_json::Value> = serde_json::from_str(sans_bom(&texte))
        .map_err(|_| "fichier invalide : une liste d'œuvres est attendue".to_string())?;
    let mut ids: std::collections::HashSet<String> =
        existantes.iter().map(|o| o.id.clone()).collect();
    let mut nouvelles = Vec::new();
    let mut invalides = 0;
    for brute in brutes {
        match serde_json::from_value::<Oeuvre>(brute) {
            Ok(o) if o.valider().is_ok() => {
                if ids.insert(o.id.clone()) {
                    nouvelles.push(o);
                }
            }
            _ => invalides += 1,
        }
    }
    let ajoutees = nouvelles.len();
    nouvelles.extend_from_slice(existantes);
    Ok(Import {
        oeuvres: nouvelles,
        ajoutees,
        invalides,
    })
}

/// Écrit puis force l'écriture sur le disque, pour que le renommage qui suit ne publie pas un fichier vide.
fn ecrire_json(chemin: &Path, oeuvres: &[Oeuvre]) -> Result<(), String> {
    use std::io::Write;
    let texte = serde_json::to_string_pretty(oeuvres).map_err(|e| e.to_string())?;
    let erreur = |e: std::io::Error| format!("écriture de {} : {e}", chemin.display());
    let mut f = fs::File::create(chemin).map_err(erreur)?;
    f.write_all(texte.as_bytes()).map_err(erreur)?;
    f.sync_all().map_err(erreur)
}

/// Un fichier enregistré par le Bloc-notes peut commencer par une marque d'ordre des octets.
fn sans_bom(texte: &str) -> &str {
    texte.trim_start_matches('\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/bibliotheque.json");

    /// Dossier temporaire propre à chaque test.
    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("opus-test-{}-{nom}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fichier_absent_donne_une_bibliotheque_vide() {
        let s = Stockage::nouveau(dossier("absent").join("opus-data.json"));
        assert!(s.charger().unwrap().is_empty());
    }

    #[test]
    fn fichier_absent_avec_un_bak_est_une_erreur() {
        let d = dossier("absent-bak");
        fs::write(d.join("opus-data.json.bak"), FIXTURE).unwrap();
        let s = Stockage::nouveau(d.join("opus-data.json"));
        assert!(s.charger().unwrap_err().contains("opus-data.json.bak"));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    }

    #[test]
    fn un_export_rate_laisse_l_ancienne_sauvegarde() {
        let d = dossier("export-rate");
        let cible = d.join("sauvegarde.json");
        fs::write(&cible, "ancienne").unwrap();
        // Un dossier à la place du fichier temporaire fait échouer l'écriture.
        fs::create_dir(d.join("sauvegarde.json.tmp")).unwrap();
        assert!(exporter(&[], &cible).is_err());
        assert_eq!(fs::read_to_string(&cible).unwrap(), "ancienne");
    }

    #[test]
    fn aller_retour_sans_perte() {
        let d = dossier("aller-retour");
        let source = d.join("source.json");
        fs::write(&source, FIXTURE).unwrap();
        let oeuvres = Stockage::nouveau(&source).charger().unwrap();
        assert_eq!(oeuvres.len(), 4);

        let s = Stockage::nouveau(d.join("sous-dossier").join("opus-data.json"));
        s.enregistrer(&oeuvres).unwrap();
        assert_eq!(s.charger().unwrap(), oeuvres);
    }

    #[test]
    fn fichier_corrompu_est_une_erreur_et_reste_intact() {
        let d = dossier("corrompu");
        let chemin = d.join("opus-data.json");
        fs::write(&chemin, "[{\"id\":").unwrap();
        assert!(Stockage::nouveau(&chemin).charger().is_err());
        assert_eq!(fs::read_to_string(&chemin).unwrap(), "[{\"id\":");
    }

    #[test]
    fn enregistrer_garde_la_version_precedente_en_bak() {
        let d = dossier("bak");
        let s = Stockage::nouveau(d.join("opus-data.json"));
        let mut oeuvres: Vec<Oeuvre> = serde_json::from_str(FIXTURE).unwrap();
        s.enregistrer(&oeuvres).unwrap();
        oeuvres.pop();
        s.enregistrer(&oeuvres).unwrap();
        let bak: Vec<Oeuvre> =
            serde_json::from_str(&fs::read_to_string(d.join("opus-data.json.bak")).unwrap())
                .unwrap();
        assert_eq!(bak.len(), 4);
        assert_eq!(s.charger().unwrap().len(), 3);
        assert!(!d.join("opus-data.json.tmp").exists());
    }

    #[test]
    fn import_fusionne_par_id_et_ignore_les_invalides() {
        let d = dossier("import");
        let existantes: Vec<Oeuvre> = serde_json::from_str(FIXTURE).unwrap();
        let fichier = d.join("sauvegarde.json");
        fs::write(
            &fichier,
            r#"[
              {"id":"f1","cat":"movie","title":"Déjà là","added":1},
              {"id":"n1","cat":"book","title":"Nouveau","added":2},
              {"id":"n2","cat":"podcast","title":"Catégorie inconnue","added":3},
              {"id":"n3","cat":"game","title":"  ","added":4},
              {"id":"n1","cat":"book","title":"Doublon d'id dans le fichier","added":5}
            ]"#,
        )
        .unwrap();
        let r = importer(&existantes, &fichier).unwrap();
        assert_eq!(r.ajoutees, 1);
        assert_eq!(r.invalides, 2);
        assert_eq!(r.oeuvres.len(), 5);
        assert_eq!(r.oeuvres[0].id, "n1");
    }

    #[test]
    fn bak_non_remplace_par_un_fichier_illisible() {
        let d = dossier("bak-illisible");
        let s = Stockage::nouveau(d.join("opus-data.json"));
        let oeuvres: Vec<Oeuvre> = serde_json::from_str(FIXTURE).unwrap();
        s.enregistrer(&oeuvres).unwrap();
        s.enregistrer(&oeuvres).unwrap();
        fs::write(d.join("opus-data.json"), "abîmé").unwrap();
        s.enregistrer(&oeuvres[..1]).unwrap();
        let bak: Vec<Oeuvre> =
            serde_json::from_str(&fs::read_to_string(d.join("opus-data.json.bak")).unwrap())
                .unwrap();
        assert_eq!(bak.len(), 4);
    }

    #[test]
    fn lit_un_fichier_avec_bom() {
        let d = dossier("bom");
        let chemin = d.join("opus-data.json");
        fs::write(&chemin, format!("\u{feff}{FIXTURE}")).unwrap();
        assert_eq!(Stockage::nouveau(&chemin).charger().unwrap().len(), 4);
    }

    #[test]
    fn import_refuse_un_fichier_qui_n_est_pas_une_liste() {
        let d = dossier("import-objet");
        let fichier = d.join("x.json");
        fs::write(&fichier, r#"{"id":"a"}"#).unwrap();
        assert!(importer(&[], &fichier).is_err());
    }

    /// Vérification sur les vraies données : `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn lit_la_vraie_bibliotheque() {
        let s = Stockage::par_defaut().unwrap();
        let oeuvres = s.charger().unwrap();
        assert!(!oeuvres.is_empty());
        assert!(oeuvres.iter().all(|o| o.valider().is_ok()));
        println!(
            "{} œuvres lues dans {}",
            oeuvres.len(),
            s.chemin().display()
        );
    }
}
