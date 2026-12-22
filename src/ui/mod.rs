//! Interface egui : l'application, ses actions et la disposition des écrans.
//! Les règles (filtres, doublons, notes) sont dans `bibliotheque` et `modele`.

mod colonnes;
mod composants;
mod fiche;
mod formulaire;
mod liste;
mod recherche;
mod theme;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, Frame, Id, Key, Layout, Margin, Modal,
    ModalResponse, Modifiers, Panel, Rect, RichText, Stroke, Ui, vec2,
};

use crate::bibliotheque::Filtres;
use crate::couvertures::Couvertures;
use crate::modele::{Categorie, Etat, Oeuvre};
use crate::stockage::{self, Stockage};
use composants::{Genre, bouton, degrade, halo};
use formulaire::Formulaire;
use theme::{ACCENT, BORDURE, DANGER, DISCRET, FOND, PALE, PANNEAU, SURFACE_2, TEXTE};

const ICONE: &[u8] = include_bytes!("../../assets/icone.svg");
const LOGO: &[u8] = include_bytes!("../../assets/logo-mark.svg");

/// Sous cette largeur, la fiche s'ouvre en fenêtre centrale.
const LARGEUR_FICHE: f32 = 960.0;
const LARGEUR_CONFORT: f32 = 1100.0;
const DUREE_MESSAGE: Duration = Duration::from_secs(4);

/// Ouvre la bibliothèque de `chemin`, ou celle de l'utilisateur.
pub fn lancer(chemin: Option<PathBuf>) -> Result<(), String> {
    let stockage = match chemin {
        Some(c) => Stockage::nouveau(c),
        None => Stockage::par_defaut()?,
    };
    let (rgba, cote, _) = rendre_svg(ICONE, 256)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Opus")
            .with_icon(egui::IconData {
                rgba,
                width: cote,
                height: cote,
            })
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([800.0, 600.0]),
        // Taille et position de la fenêtre, à côté de la bibliothèque.
        persistence_path: Some(stockage.chemin().with_file_name("fenetre.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "Opus",
        options,
        Box::new(|cc| Ok(Box::new(App::nouveau(&cc.egui_ctx, stockage)?))),
    )
    .map_err(|e| e.to_string())
}

/// Rend un SVG en RGBA non prémultiplié ; donne aussi largeur et hauteur.
fn rendre_svg(svg: &[u8], largeur: u32) -> Result<(Vec<u8>, u32, u32), String> {
    let arbre = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default())
        .map_err(|e| format!("image SVG : {e}"))?;
    let echelle = largeur as f32 / arbre.size().width();
    let hauteur = (arbre.size().height() * echelle).ceil() as u32;
    let mut image =
        resvg::tiny_skia::Pixmap::new(largeur, hauteur).ok_or("image SVG : taille nulle")?;
    resvg::render(
        &arbre,
        resvg::tiny_skia::Transform::from_scale(echelle, echelle),
        &mut image.as_mut(),
    );
    let rgba = image
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Ok((rgba, largeur, hauteur))
}

enum Fenetre {
    Recherche(recherche::Recherche),
    Formulaire(Box<Formulaire>),
    Suppression,
}

/// Dialogue de Windows demandé, ouvert une fois l'image dessinée.
enum Dialogue {
    Importer,
    Exporter,
}

struct App {
    stockage: Stockage,
    /// Toujours identique au fichier : une modification n'est gardée que si elle a pu être écrite.
    oeuvres: Vec<Oeuvre>,
    /// Fichier illisible : rien n'est affiché ni écrit.
    illisible: Option<String>,
    couvertures: Couvertures,
    logo: egui::TextureHandle,
    filtres: Filtres,
    /// Identifiant de l'œuvre affichée dans la fiche.
    selection: Option<String>,
    fenetre: Option<Fenetre>,
    dialogue: Option<Dialogue>,
    /// Texte et heure de disparition. Pas l'horloge d'egui, figée pendant un dialogue de Windows.
    message: Option<(String, Instant)>,
    viser_filtre: bool,
    ctx: egui::Context,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.dessiner(ui);
        if let Some(d) = self.dialogue.take() {
            self.ouvrir_dialogue(d, frame);
        }
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        FOND.to_normalized_gamma_f32()
    }

    /// Seule la fenêtre est mémorisée, pas l'état interne d'egui.
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

impl App {
    fn nouveau(ctx: &egui::Context, stockage: Stockage) -> Result<App, String> {
        theme::installer(ctx);
        let (rgba, largeur, hauteur) = rendre_svg(LOGO, 232)?;
        let image =
            egui::ColorImage::from_rgba_unmultiplied([largeur as usize, hauteur as usize], &rgba);
        let (oeuvres, illisible) = match stockage.charger() {
            Ok(o) => (o, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let covers = stockage.chemin().with_file_name("covers");
        Ok(App {
            couvertures: Couvertures::nouveau(covers, ctx.clone()),
            logo: ctx.load_texture("logo", image, egui::TextureOptions::LINEAR),
            stockage,
            oeuvres,
            illisible,
            filtres: Filtres::default(),
            selection: None,
            fenetre: None,
            dialogue: None,
            message: None,
            viser_filtre: false,
            ctx: ctx.clone(),
        })
    }

    fn dessiner(&mut self, ui: &mut Ui) {
        if let Some(e) = &self.illisible {
            ecran_illisible(ui, e);
            return;
        }
        self.raccourcis();
        let largeur = ui.available_width();
        let etroit = largeur < LARGEUR_CONFORT;
        Panel::top("entete")
            .exact_size(64.0)
            .frame(Frame::new().fill(FOND))
            .show(ui, |ui| self.entete(ui, largeur));
        let colonne = Frame::new()
            .fill(FOND)
            .inner_margin(Margin::symmetric(14, 0));
        Panel::left("categories")
            .resizable(false)
            .exact_size(if etroit { 168.0 } else { 206.0 })
            .frame(colonne)
            .show(ui, |ui| self.categories(ui));
        Panel::left("filtres")
            .resizable(false)
            .exact_size(if etroit { 176.0 } else { 200.0 })
            .frame(colonne)
            .show(ui, |ui| self.colonne_filtres(ui));
        let fiche_a_droite = largeur >= LARGEUR_FICHE;
        if fiche_a_droite && self.choisie().is_some() {
            Panel::right("fiche")
                .resizable(false)
                .exact_size(if etroit { 280.0 } else { 320.0 })
                .frame(Frame::new().fill(PANNEAU))
                .show(ui, |ui| self.fiche(ui));
        }
        CentralPanel::default()
            .frame(Frame::new().fill(FOND))
            .show(ui, |ui| self.liste(ui));

        self.fenetres(fiche_a_droite);
        self.afficher_message();
    }

    fn raccourcis(&mut self) {
        let touche = |t| self.ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, t));
        let (ajouter, filtrer) = (touche(Key::N), touche(Key::F));
        if self.fenetre.is_some() {
            return;
        }
        if ajouter {
            self.ouvrir_recherche();
        }
        if filtrer {
            self.viser_filtre = true;
            // Fiche ouverte par-dessus la liste : elle cacherait le filtre.
            if self.ctx.content_rect().width() < LARGEUR_FICHE {
                self.selection = None;
            }
        }
    }

    fn entete(&mut self, ui: &mut Ui, largeur: f32) {
        let rect = ui.max_rect();
        let mut m = egui::Mesh::default();
        let haut = Color32::from_rgb(0x0B, 0x0D, 0x11);
        m.colored_vertex(rect.left_top(), haut);
        m.colored_vertex(rect.right_top(), haut);
        m.colored_vertex(rect.right_bottom(), FOND);
        m.colored_vertex(rect.left_bottom(), FOND);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        ui.painter().add(m);

        let logo = Rect::from_min_size(rect.min + vec2(20.0, 18.0), vec2(58.0, 27.0));
        egui::Image::new(&self.logo).paint_at(ui, logo);
        let texte = rect.min + vec2(86.0, 15.0);
        ui.painter()
            .text(texte, Align2::LEFT_TOP, "Opus", theme::serif(23.0), TEXTE);
        self.spectre(
            ui,
            Rect::from_min_size(rect.min + vec2(87.0, 46.0), vec2(46.0, 2.0)),
        );

        let droite = rect.shrink2(vec2(20.0, 15.0));
        let disposition = Layout::right_to_left(Align::Center);
        let zone = egui::UiBuilder::new().max_rect(droite).layout(disposition);
        ui.scope_builder(zone, |ui| {
            if bouton(ui, "+ Ajouter une œuvre", Genre::Principal)
                .on_hover_text("Ctrl+N")
                .clicked()
            {
                self.ouvrir_recherche();
            }
            ui.add_space(4.0);
            if bouton(ui, "Importer", Genre::Contour)
                .on_hover_text("Ajouter les œuvres d'une sauvegarde JSON")
                .clicked()
            {
                self.dialogue = Some(Dialogue::Importer);
            }
            if bouton(ui, "Exporter", Genre::Contour)
                .on_hover_text("Enregistrer une copie de la bibliothèque")
                .clicked()
            {
                self.dialogue = Some(Dialogue::Exporter);
            }
            if largeur >= LARGEUR_FICHE {
                ui.add_space(6.0);
                let total = compte(self.oeuvres.len(), "œuvre");
                ui.label(RichText::new(total).size(12.0).color(DISCRET));
            }
        });
    }

    fn spectre(&self, ui: &Ui, rect: Rect) {
        use Categorie::*;
        let p = ui.painter();
        halo(p, rect, ACCENT.gamma_multiply(0.6), 8);
        let couleurs = [Film, Serie, Livre, Jeu, Anime].map(theme::couleur_categorie);
        let pas = rect.width() / 4.0;
        for (i, c) in couleurs.windows(2).enumerate() {
            let min = rect.min + vec2(i as f32 * pas, 0.0);
            degrade(
                p,
                Rect::from_min_size(min, vec2(pas, rect.height())),
                c[0],
                c[1],
            );
        }
    }

    fn fenetres(&mut self, fiche_a_droite: bool) {
        // Sortie de `self` le temps du dessin, remise sauf si elle demande à se fermer.
        match self.fenetre.take() {
            Some(Fenetre::Recherche(r)) => self.fenetre_recherche(r),
            Some(Fenetre::Formulaire(f)) => self.fenetre_formulaire(f),
            Some(Fenetre::Suppression) => self.fenetre_suppression(),
            None if !fiche_a_droite && self.choisie().is_some() => {
                let r = fenetre(&self.ctx.clone(), "fiche", 360.0, |ui| {
                    let hauteur = ui.ctx().content_rect().height() * 0.88;
                    ui.set_height(hauteur.min(720.0));
                    self.fiche(ui);
                });
                // Un bouton de la fiche peut avoir ouvert une autre fenêtre.
                if r.should_close() && self.fenetre.is_none() {
                    self.selection = None;
                }
            }
            None => {
                let echap = |i: &mut egui::InputState| i.consume_key(Modifiers::NONE, Key::Escape);
                if self.selection.is_some() && self.ctx.input_mut(echap) {
                    self.selection = None;
                }
            }
        }
    }

    fn fenetre_suppression(&mut self) {
        let Some(o) = self.choisie().cloned() else {
            return;
        };
        let mut garder = true;
        let r = fenetre(&self.ctx.clone(), "suppression", 400.0, |ui| {
            Frame::new().inner_margin(22).show(ui, |ui| {
                ui.label(RichText::new("Supprimer cette œuvre ?").font(theme::serif(22.0)));
                ui.add_space(8.0);
                let texte = format!("« {} » sera retirée de ta bibliothèque.", o.title);
                ui.label(RichText::new(texte).color(DISCRET));
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if bouton(ui, "Supprimer", Genre::Danger).clicked() {
                        garder = !self.supprimer(&o);
                    }
                    if bouton(ui, "Annuler", Genre::Contour).clicked() {
                        garder = false;
                    }
                });
            });
        });
        if garder && !r.should_close() {
            self.fenetre = Some(Fenetre::Suppression);
        }
    }

    fn afficher_message(&mut self) {
        let Some((texte, fin)) = &self.message else {
            return;
        };
        let reste = fin.saturating_duration_since(Instant::now());
        if reste.is_zero() {
            self.message = None;
            return;
        }
        self.ctx.request_repaint_after(reste);
        egui::Area::new(Id::unique("message"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-22.0, -22.0))
            .show(&self.ctx, |ui| {
                let cadre = Frame::new()
                    .fill(SURFACE_2)
                    .stroke(Stroke::new(1.0, BORDURE))
                    .corner_radius(theme::ARRONDI)
                    .inner_margin(Margin::symmetric(16, 11));
                let r = cadre.show(ui, |ui| {
                    ui.set_max_width(420.0);
                    ui.label(texte);
                });
                let bord = r.response.rect;
                let bord = Rect::from_min_size(bord.min, vec2(2.0, bord.height()));
                ui.painter().rect_filled(bord, 0.0, ACCENT);
            });
    }

    // ── Actions ──

    fn choisie(&self) -> Option<&Oeuvre> {
        let id = self.selection.as_ref()?;
        self.oeuvres.iter().find(|o| o.id == *id)
    }

    fn dire(&mut self, texte: impl Into<String>) {
        self.message = Some((texte.into(), Instant::now() + DUREE_MESSAGE));
        self.ctx.request_repaint();
    }

    /// Remplace la bibliothèque, en mémoire et sur le disque. Rend `false`, avec un message, si rien n'a changé.
    fn enregistrer(&mut self, nouvelles: Vec<Oeuvre>) -> bool {
        // Une autre fenêtre a pu écrire entre-temps : ne pas effacer ses changements.
        if self.stockage.chemin().exists() {
            match self.stockage.charger() {
                Ok(disque) if disque == self.oeuvres => {
                    // Rien à écrire : le `.bak` garde la dernière version différente.
                    if nouvelles == self.oeuvres {
                        return true;
                    }
                }
                Ok(disque) => {
                    self.oeuvres = disque;
                    self.dire("La bibliothèque a changé en dehors de cette fenêtre. Elle est rechargée : recommence.");
                    return false;
                }
                Err(e) => {
                    self.dire(format!("Rien n'a été enregistré : {e}"));
                    return false;
                }
            }
        }
        if let Err(e) = self.stockage.enregistrer(&nouvelles) {
            self.dire(format!("Rien n'a été enregistré : {e}"));
            return false;
        }
        self.oeuvres = nouvelles;
        true
    }

    /// Remplace l'œuvre de même identifiant, ou l'ajoute en tête.
    fn poser(&mut self, o: Oeuvre) -> bool {
        let mut nouvelles = self.oeuvres.clone();
        match nouvelles.iter_mut().find(|x| x.id == o.id) {
            Some(x) => *x = o,
            None => nouvelles.insert(0, o),
        }
        self.enregistrer(nouvelles)
    }

    fn changer_etat(&mut self, o: &Oeuvre, etat: Etat) {
        self.poser(o.avec_etat(etat));
    }

    fn supprimer(&mut self, o: &Oeuvre) -> bool {
        let restantes = self.oeuvres.iter().filter(|x| x.id != o.id);
        if !self.enregistrer(restantes.cloned().collect()) {
            return false;
        }
        self.selection = None;
        self.dire(format!("« {} » supprimé", o.title));
        true
    }

    fn ouvrir_dialogue(&mut self, d: Dialogue, parent: &eframe::Frame) {
        let boite = rfd::FileDialog::new()
            .set_parent(parent)
            .add_filter("Sauvegarde Opus", &["json"]);
        match d {
            Dialogue::Importer => {
                if let Some(c) = boite.pick_file() {
                    self.importer(&c);
                }
            }
            Dialogue::Exporter => {
                let date = chrono::Local::now().format("%Y-%m-%d");
                let nom = format!("opus-backup-{date}.json");
                if let Some(c) = boite.set_file_name(nom).save_file() {
                    self.exporter(&c);
                }
            }
        }
    }

    fn importer(&mut self, chemin: &Path) {
        let import = match stockage::importer(&self.oeuvres, chemin) {
            Ok(i) => i,
            Err(e) => return self.dire(format!("Import impossible : {e}")),
        };
        if import.ajoutees > 0 && !self.enregistrer(import.oeuvres) {
            return;
        }
        let mut texte = match import.ajoutees {
            0 => "Aucune nouvelle œuvre à importer".to_string(),
            1 => "1 œuvre importée".to_string(),
            n => format!("{n} œuvres importées"),
        };
        if import.invalides > 0 {
            texte += &format!(" ({} illisibles, ignorées)", import.invalides);
        }
        self.dire(texte);
    }

    fn exporter(&mut self, chemin: &Path) {
        match stockage::exporter(&self.oeuvres, chemin) {
            Ok(()) => {
                let n = self.oeuvres.len();
                let s = if n > 1 { "s" } else { "" };
                self.dire(format!("{n} œuvre{s} exportée{s}"));
            }
            Err(e) => self.dire(format!("Export impossible : {e}")),
        }
    }
}

/// « 1 œuvre », « 3 œuvres ».
fn compte(n: usize, mot: &str) -> String {
    format!("{n} {mot}{}", if n > 1 { "s" } else { "" })
}

fn fenetre<T>(
    ctx: &egui::Context,
    nom: &str,
    largeur: f32,
    contenu: impl FnOnce(&mut Ui) -> T,
) -> ModalResponse<T> {
    let cadre = Frame::new()
        .fill(PANNEAU)
        .stroke(Stroke::new(1.0, BORDURE))
        .corner_radius(6)
        .shadow(egui::Shadow {
            offset: [0, 0],
            blur: 60,
            spread: 0,
            color: ACCENT.gamma_multiply(0.1),
        });
    Modal::new(Id::unique(nom.to_string()))
        .backdrop_color(Color32::from_black_alpha(204))
        .frame(cadre)
        .show(ctx, |ui| {
            ui.set_width(largeur);
            // Sinon les zones défilantes se calent sur la hauteur de l'image précédente.
            ui.set_max_height(ctx.content_rect().height() * 0.92);
            contenu(ui)
        })
}

fn ecran_illisible(ui: &mut Ui, erreur: &str) {
    CentralPanel::default()
        .frame(Frame::new().fill(FOND).inner_margin(60))
        .show(ui, |ui| {
            let titre = RichText::new("Ta bibliothèque est illisible").font(theme::serif(28.0));
            ui.label(titre.color(DANGER));
            ui.add_space(12.0);
            ui.label(
                "Opus n'y a pas touché et n'écrira rien tant que le fichier n'est pas réparé.",
            );
            ui.label(RichText::new(erreur).color(DISCRET));
            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "La version précédente est à côté, avec l'extension « .json.bak ». \
                     Pour la reprendre : ferme Opus, garde une copie du fichier abîmé s'il est encore là, \
                     puis renomme le « .bak » en « opus-data.json ».",
                )
                .color(PALE),
            );
        });
}

#[cfg(test)]
mod tests;
