//! Couvertures : téléchargées en arrière-plan, réduites, puis gardées sur le disque pour l'affichage hors ligne.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use eframe::egui;
use image::DynamicImage;

/// Téléchargements simultanés.
const OUVRIERS: usize = 6;
/// Certains sites rendent une image d'un pixel au lieu d'une erreur.
const COTE_MIN: u32 = 10;
const POIDS_MAX: u64 = 30 * 1024 * 1024;
/// Une petite image compressée peut se déplier en centaines de mégaoctets.
const COTE_MAX: u32 = 10_000;
const MEMOIRE_MAX: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Taille {
    /// Pour la liste : peu de mémoire par œuvre.
    Vignette,
    /// Pour la fiche ; c'est aussi la taille gardée sur le disque.
    Grande,
}

impl Taille {
    /// Largeur et hauteur maximales ; la largeur laisse passer les images en paysage de RAWG.
    fn limites(self) -> (u32, u32) {
        match self {
            Taille::Vignette => (256, 144),
            Taille::Grande => (1280, 720),
        }
    }
}

pub enum Couverture {
    EnCours,
    Prete(egui::TextureHandle),
    /// L'interface affiche l'icône de la catégorie. Contient la raison.
    Absente(String),
}

type Cle = (String, Taille);

pub struct Couvertures {
    ctx: egui::Context,
    demandes: mpsc::Sender<Cle>,
    reponses: mpsc::Receiver<(Cle, Result<egui::ColorImage, String>)>,
    // shortcut: demandes servies dans l'ordre, à inverser si un défilement rapide fait attendre les lignes visibles.
    // shortcut: rien n'est oublié avant la fermeture (échecs compris), à revoir si la mémoire ou les reprises gênent.
    connues: HashMap<Cle, Couverture>,
}

impl Couvertures {
    pub fn nouveau(dossier: PathBuf, ctx: egui::Context) -> Self {
        let (demandes, a_faire) = mpsc::channel::<Cle>();
        let (envoi, reponses) = mpsc::channel();
        let a_faire = Arc::new(Mutex::new(a_faire));
        let agent = agent();
        for _ in 0..OUVRIERS {
            let (a_faire, envoi) = (a_faire.clone(), envoi.clone());
            let (agent, dossier, ctx) = (agent.clone(), dossier.clone(), ctx.clone());
            std::thread::spawn(move || {
                // Le verrou n'est tenu que le temps de prendre une demande. Fin quand `Couvertures` est détruit.
                while let Ok(cle) = {
                    let file = a_faire.lock().unwrap();
                    file.recv()
                } {
                    // Un décodeur qui panique sur une image malformée ne doit pas arrêter l'ouvrier.
                    let image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        charger(&dossier, &cle.0, cle.1, |url| telecharger(&agent, url))
                    }))
                    .unwrap_or_else(|_| Err("image impossible à lire".into()));
                    if envoi.send((cle, image)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Couvertures {
            ctx,
            demandes,
            reponses,
            connues: HashMap::new(),
        }
    }

    /// Rend l'état de la couverture ; la première demande lance le chargement. Ne bloque jamais.
    pub fn obtenir(&mut self, url: &str, taille: Taille) -> &Couverture {
        for (cle, image) in self.reponses.try_iter() {
            let couverture = match image {
                Ok(i) => Couverture::Prete(self.ctx.load_texture(
                    cle.0.clone(),
                    i,
                    egui::TextureOptions::LINEAR,
                )),
                Err(e) => Couverture::Absente(e),
            };
            self.connues.insert(cle, couverture);
        }
        self.connues
            .entry((url.to_string(), taille))
            .or_insert_with_key(|cle| match self.demandes.send(cle.clone()) {
                Ok(()) => Couverture::EnCours,
                Err(e) => Couverture::Absente(e.to_string()),
            })
    }
}

/// Depuis le disque si possible, sinon par `telecharger`, puis réduite à la taille demandée.
fn charger(
    dossier: &Path,
    url: &str,
    taille: Taille,
    telecharger: impl FnOnce(&str) -> Result<Vec<u8>, String>,
) -> Result<egui::ColorImage, String> {
    let fichier = dossier.join(format!("{:016x}.jpg", empreinte(url)));
    let en_cache = fs::read(&fichier)
        .ok()
        .and_then(|octets| decoder(&octets).ok());
    let grande = match en_cache {
        Some(image) => image,
        None => {
            let octets = telecharger(url)?;
            let image = decoder(&octets)?;
            if image.width() < COTE_MIN || image.height() < COTE_MIN {
                return Err("image vide".into());
            }
            let image = reduire(image, Taille::Grande);
            // Un disque plein ne doit pas empêcher d'afficher : elle sera retéléchargée.
            let _ = garder(&image, &fichier, taille);
            image
        }
    };
    let image = reduire(grande, taille).into_rgb8();
    let dimensions = [image.width() as usize, image.height() as usize];
    Ok(egui::ColorImage::from_rgb(dimensions, image.as_raw()))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

fn telecharger(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut reponse = agent.get(url).call().map_err(|e| e.to_string())?;
    let corps = reponse.body_mut().with_config().limit(POIDS_MAX);
    corps.read_to_vec().map_err(|e| e.to_string())
}

fn decoder(octets: &[u8]) -> Result<DynamicImage, String> {
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(COTE_MAX);
    limites.max_image_height = Some(COTE_MAX);
    limites.max_alloc = Some(MEMOIRE_MAX);
    let mut lecteur = image::ImageReader::new(std::io::Cursor::new(octets))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    lecteur.limits(limites);
    lecteur.decode().map_err(|e| e.to_string())
}

fn reduire(image: DynamicImage, taille: Taille) -> DynamicImage {
    let (largeur, hauteur) = taille.limites();
    if image.width() <= largeur && image.height() <= hauteur {
        return image;
    }
    image.resize(largeur, hauteur, image::imageops::FilterType::CatmullRom)
}

/// Écrit à côté puis renomme : un arrêt brutal ne laisse pas d'image tronquée.
fn garder(image: &DynamicImage, fichier: &Path, taille: Taille) -> Result<(), String> {
    // La vignette et la grande peuvent être téléchargées en même temps : un temporaire chacune.
    let temporaire = fichier.with_extension(format!("{taille:?}.tmp"));
    if let Some(dossier) = fichier.parent() {
        fs::create_dir_all(dossier).map_err(|e| e.to_string())?;
    }
    image
        .to_rgb8()
        .save_with_format(&temporaire, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    fs::rename(&temporaire, fichier).map_err(|e| e.to_string())
}

/// FNV-1a : contrairement au hachage de la bibliothèque standard, stable d'une version de Rust à l'autre.
fn empreinte(url: &str) -> u64 {
    url.bytes().fold(0xcbf29ce484222325, |h, o| {
        (h ^ o as u64).wrapping_mul(0x100000001b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("opus-couv-{}-{nom}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn png(largeur: u32, hauteur: u32) -> Vec<u8> {
        let mut octets = std::io::Cursor::new(Vec::new());
        DynamicImage::new_rgba8(largeur, hauteur)
            .write_to(&mut octets, image::ImageFormat::Png)
            .unwrap();
        octets.into_inner()
    }

    fn interdit(_: &str) -> Result<Vec<u8>, String> {
        Err("hors ligne".into())
    }

    #[test]
    fn telecharge_une_fois_puis_lit_le_disque() {
        let d = dossier("cache");
        let i = charger(&d, "u", Taille::Vignette, |_| Ok(png(1000, 1500))).unwrap();
        assert_eq!(i.resolution(), [96, 144]);
        // Hors ligne, la grande vient du fichier gardé.
        let i = charger(&d, "u", Taille::Grande, interdit).unwrap();
        assert_eq!(i.resolution(), [480, 720]);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        assert!(charger(&d, "autre", Taille::Grande, interdit).is_err());
        assert!(charger(&d, "vide", Taille::Grande, |_| Ok(png(1, 1))).is_err());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    }

    #[test]
    fn une_petite_image_n_est_pas_agrandie() {
        let i = charger(&dossier("petite"), "u", Taille::Grande, |_| Ok(png(50, 70))).unwrap();
        assert_eq!(i.resolution(), [50, 70]);
    }

    #[test]
    fn un_fichier_abime_est_retelecharge_et_une_page_web_refusee() {
        let d = dossier("abime");
        charger(&d, "u", Taille::Grande, |_| Ok(png(10, 10))).unwrap();
        let fichier = fs::read_dir(&d).unwrap().next().unwrap().unwrap().path();
        fs::write(&fichier, "abîmé").unwrap();
        assert!(charger(&d, "u", Taille::Grande, |_| Ok(b"<html>".to_vec())).is_err());
        assert!(charger(&d, "u", Taille::Grande, |_| Ok(png(10, 10))).is_ok());
        assert!(charger(&d, "u", Taille::Grande, interdit).is_ok());
    }

    #[test]
    fn obtenir_rend_la_texture_ou_la_raison_de_l_absence() {
        let d = dossier("obtenir");
        charger(&d, "gardée", Taille::Grande, |_| Ok(png(20, 30))).unwrap();
        let mut c = Couvertures::nouveau(d, egui::Context::default());
        let mut attendre = |url: &str| {
            assert!(matches!(
                c.obtenir(url, Taille::Vignette),
                Couverture::EnCours
            ));
            for _ in 0..500 {
                match c.obtenir(url, Taille::Vignette) {
                    Couverture::EnCours => std::thread::sleep(Duration::from_millis(10)),
                    Couverture::Prete(t) => return Ok(t.resolution()),
                    Couverture::Absente(e) => return Err(e.clone()),
                }
            }
            panic!("toujours en cours");
        };
        assert_eq!(attendre("gardée"), Ok([20, 30]));
        assert!(attendre("pas une adresse").is_err());
    }

    #[test]
    fn une_image_demesuree_est_refusee() {
        let d = dossier("demesuree");
        let r = charger(&d, "u", Taille::Grande, |_| Ok(png(COTE_MAX + 1, 10)));
        assert!(r.is_err());
        assert!(!d.exists());
    }

    #[test]
    fn une_adresse_http_est_refusee() {
        let e = telecharger(&agent(), "http://127.0.0.1:9/x.jpg").unwrap_err();
        assert!(e.contains("https only"), "{e}");
    }

    #[test]
    fn l_empreinte_ne_change_pas() {
        // Valeur de référence FNV-1a 64 : la changer viderait le cache de fait.
        assert_eq!(empreinte("a"), 0xaf63dc4c8601ec8c);
    }
}
