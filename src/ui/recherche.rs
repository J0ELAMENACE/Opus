//! Ajout par recherche en ligne : résultats cochables et ajout groupé.

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::{
    Align, ComboBox, Frame, Key, Layout, Margin, Rect, RichText, Role, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::composants::{
    Genre, bouton, choix, contour_focus, couverture, etiquette, lien, saisie, texte_coupe,
};
use super::formulaire::{Formulaire, pied};
use super::theme::{self, BORDURE, DANGER, DISCRET, PALE, SURFACE, TEXTE};
use super::{App, Fenetre, compte, fenetre};
use crate::bibliotheque::{ajouter, est_doublon};
use crate::config;
use crate::couvertures::{Couvertures, Taille};
use crate::modele::{Categorie, Oeuvre};
use crate::sources::{self, Erreur, Reponse, Resultat};

pub(super) enum Phase {
    Attente,
    EnCours(Receiver<Reponse>),
    Finie(Reponse),
}

pub struct Recherche {
    pub(super) cat: Categorie,
    pub(super) texte: String,
    pub(super) limite: usize,
    pub(super) phase: Phase,
    pub(super) cochees: BTreeSet<usize>,
    pub(super) viser_texte: bool,
}

enum Suite {
    Garder,
    Fermer,
    Manuelle,
    Ajouter,
}

impl Recherche {
    fn relever(&mut self) {
        let Phase::EnCours(r) = &self.phase else {
            return;
        };
        let reponse = match r.try_recv() {
            Ok(reponse) => reponse,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(Erreur::Service("la recherche s'est arrêtée".into()))
            }
        };
        self.phase = Phase::Finie(reponse);
    }
}

impl App {
    pub(super) fn ouvrir_recherche(&mut self) {
        self.fenetre = Some(Fenetre::Recherche(Recherche {
            cat: self.filtres.categorie.unwrap_or(Categorie::Film),
            texte: String::new(),
            limite: 5,
            phase: Phase::Attente,
            cochees: BTreeSet::new(),
            viser_texte: true,
        }));
    }

    fn chercher(&mut self, r: &mut Recherche) {
        if r.texte.trim().is_empty() {
            return;
        }
        r.cochees.clear();
        // Relues à chaque recherche : une clé ajoutée au fichier sert sans relancer Opus.
        let cles = config::chemin().and_then(|c| config::lire_cles(&c));
        r.phase = match cles {
            Err(e) => Phase::Finie(Err(Erreur::Service(e))),
            Ok(cles) => {
                let ctx = self.ctx.clone();
                let reveil = move || ctx.request_repaint();
                let texte = r.texte.clone();
                Phase::EnCours(sources::lancer(r.cat, texte, r.limite, cles, reveil))
            }
        };
    }

    pub(super) fn fenetre_recherche(&mut self, mut r: Recherche) {
        r.relever();
        let mut suite = Suite::Garder;
        let reponse = fenetre(&self.ctx.clone(), "recherche", 560.0, |ui| {
            let marge = Frame::new().inner_margin(Margin::symmetric(22, 14));
            marge.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ajouter une œuvre").font(theme::serif(22.0)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if lien(ui, "×", "Fermer", PALE).clicked() {
                            suite = Suite::Fermer;
                        }
                    });
                });
                ui.add_space(6.0);
                self.demande(ui, &mut r);
                ui.add_space(8.0);
                let hauteur = ui.ctx().content_rect().height() * 0.88 - 260.0;
                ScrollArea::vertical()
                    .max_height(hauteur.max(150.0))
                    .show(ui, |ui| self.reponse(ui, &mut r));
            });
            pied(ui, |ui| {
                let n = r.cochees.len();
                if n > 0 {
                    let texte = format!("Ajouter la sélection ({n})");
                    if bouton(ui, &texte, Genre::Principal).clicked() {
                        suite = Suite::Ajouter;
                    }
                }
                if bouton(ui, "Saisie manuelle", Genre::Contour).clicked() {
                    suite = Suite::Manuelle;
                }
            });
        });
        // Un clic à côté ne ferme pas : il ferait perdre les résultats cochés.
        if reponse.should_close() && !reponse.backdrop_response.clicked() {
            suite = Suite::Fermer;
        }
        self.fenetre = match suite {
            Suite::Fermer => None,
            Suite::Manuelle => {
                let f = Formulaire::nouveau(r.cat, &r.texte);
                Some(Fenetre::Formulaire(Box::new(f)))
            }
            Suite::Ajouter if self.ajouter_cochees(&r) => None,
            Suite::Ajouter | Suite::Garder => Some(Fenetre::Recherche(r)),
        };
    }

    fn demande(&mut self, ui: &mut Ui, r: &mut Recherche) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for c in Categorie::TOUTES {
                let couleur = theme::couleur_categorie(c);
                if choix(ui, c.pluriel(), couleur, r.cat == c, 0.0).clicked() && r.cat != c {
                    r.cat = c;
                    r.phase = Phase::Attente;
                    r.cochees.clear();
                }
            }
        });
        ui.add_space(10.0);
        let nom = etiquette(ui, "Titre à rechercher");
        let en_cours = matches!(r.phase, Phase::EnCours(_));
        ui.horizontal(|ui| {
            let mut partir = false;
            let place = vec2(ui.available_width() - 160.0, 34.0);
            ui.allocate_ui(place, |ui| {
                let champ = saisie(ui, &mut r.texte, "Titre…", 1).labelled_by(nom.id);
                if std::mem::take(&mut r.viser_texte) {
                    champ.request_focus();
                }
                partir = champ.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
            ComboBox::from_id_salt("limite")
                .selected_text(r.limite.to_string())
                .width(60.0)
                .show_ui(ui, |ui| {
                    for n in [5, 10, 15, 20] {
                        ui.selectable_value(&mut r.limite, n, n.to_string());
                    }
                })
                .response
                .on_hover_text("Nombre de résultats");
            ui.add_enabled_ui(!en_cours, |ui| {
                partir |= bouton(ui, "Chercher", Genre::Principal).clicked();
            });
            if partir && !en_cours {
                self.chercher(r);
            }
        });
    }

    fn reponse(&mut self, ui: &mut Ui, r: &mut Recherche) {
        let resultats = match &r.phase {
            Phase::Attente => {
                return note(
                    ui,
                    "Choisis une catégorie, tape un titre, puis Entrée.",
                    None,
                );
            }
            Phase::EnCours(_) => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| ui.spinner());
                ui.add_space(40.0);
                return;
            }
            Phase::Finie(Err(e)) => {
                let texte = format!("{}.", majuscule(&e.to_string()));
                return note(ui, &texte, Some("Tu peux passer par la saisie manuelle."));
            }
            Phase::Finie(Ok(l)) if l.is_empty() => {
                let aide = "Essaie un autre titre, ou passe par la saisie manuelle.";
                return note(ui, "Aucun résultat.", Some(aide));
            }
            Phase::Finie(Ok(l)) => l,
        };
        ui.horizontal(|ui| {
            let tout = r.cochees.len() == resultats.len();
            let texte = if tout {
                "Tout désélectionner"
            } else {
                "Tout sélectionner"
            };
            if lien(ui, texte, texte, DISCRET).clicked() {
                r.cochees = if tout {
                    BTreeSet::new()
                } else {
                    (0..resultats.len()).collect()
                };
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let n = compte(resultats.len(), "résultat");
                ui.label(RichText::new(n).size(11.0).color(PALE));
            });
        });
        for (i, resultat) in resultats.iter().enumerate() {
            let cochee = r.cochees.contains(&i);
            let deja = est_doublon(
                &self.oeuvres,
                &resultat.title,
                resultat.year.as_deref(),
                r.cat,
                None,
            );
            if ligne(ui, &mut self.couvertures, resultat, r.cat, cochee, deja)
                && !r.cochees.remove(&i)
            {
                r.cochees.insert(i);
            }
        }
    }

    /// Vrai si la fenêtre peut se fermer.
    fn ajouter_cochees(&mut self, r: &Recherche) -> bool {
        let Phase::Finie(Ok(resultats)) = &r.phase else {
            return false;
        };
        let choisies: Vec<Oeuvre> = r
            .cochees
            .iter()
            .map(|i| resultats[*i].clone().en_oeuvre(r.cat))
            .collect();
        let (nouvelles, ignorees) = ajouter(&self.oeuvres, choisies);
        let ajoutees = nouvelles.len() - self.oeuvres.len();
        if ajoutees == 0 {
            self.dire("Déjà dans ta bibliothèque, rien à ajouter.");
            return false;
        }
        // Titre lu dans la nouvelle liste : la première cochée peut être un doublon.
        let titre = nouvelles.first().map(|o| o.title.clone());
        if !self.enregistrer(nouvelles) {
            return false;
        }
        let mut texte = match (ajoutees, titre) {
            (1, Some(t)) => format!("« {t} » ajouté"),
            (n, _) => format!("{n} œuvres ajoutées"),
        };
        if ignorees > 0 {
            let s = if ignorees > 1 { "s" } else { "" };
            texte += &format!(" ({ignorees} doublon{s} ignoré{s})");
        }
        self.dire(texte);
        true
    }
}

fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next()
        .map_or(String::new(), |p| p.to_uppercase().chain(c).collect())
}

fn note(ui: &mut Ui, texte: &str, aide: Option<&str>) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(texte).color(DISCRET));
        if let Some(a) = aide {
            ui.label(RichText::new(a).color(PALE));
        }
    });
    ui.add_space(40.0);
}

/// Un résultat ; vrai si on vient de cliquer dessus.
fn ligne(
    ui: &mut Ui,
    couvertures: &mut Couvertures,
    r: &Resultat,
    cat: Categorie,
    cochee: bool,
    deja: bool,
) -> bool {
    let (rect, reponse) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::click());
    reponse.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, cochee, &r.title));
    if !ui.is_rect_visible(rect) {
        return reponse.clicked();
    }
    let p = ui.painter();
    let couleur = theme::couleur_categorie(cat);
    let (fond, bord) = match (cochee, reponse.hovered()) {
        (true, _) => (couleur.gamma_multiply(0.08), couleur),
        (_, true) => (SURFACE, BORDURE),
        _ => (theme::PANNEAU, theme::BORDURE_DOUCE),
    };
    let trait_ = Stroke::new(1.0, bord);
    p.rect(rect, theme::ARRONDI, fond, trait_, StrokeKind::Inside);

    let case = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(16.0, 16.0));
    if cochee {
        p.rect_filled(case, 3, couleur);
        let coche = [vec2(-4.0, 0.0), vec2(-1.0, 3.0), vec2(4.0, -3.0)];
        let coche = coche.map(|v| case.center() + v).to_vec();
        p.line(coche, Stroke::new(2.0, theme::SUR_ACCENT));
    } else {
        p.rect_stroke(case, 3, Stroke::new(1.0, PALE), StrokeKind::Inside);
    }
    let image = Rect::from_min_size(rect.min + vec2(38.0, 10.0), vec2(40.0, 60.0));
    // shortcut: les couvertures des résultats restent dans le cache même sans ajout (~70 Ko), à purger s'il grossit.
    let url = r.cover.as_deref();
    couverture(p, couvertures, image, url, &r.title, cat, Taille::Vignette);

    let x = image.right() + 12.0;
    let place = rect.right() - 10.0 - x;
    let titre = texte_coupe(p, &r.title, theme::serif_moyen(15.0), TEXTE, place, 1);
    let mut infos: Vec<&str> = [&r.creator, &r.year, &r.genre]
        .into_iter()
        .filter_map(|t| t.as_deref())
        .collect();
    if deja {
        infos.insert(0, "Déjà dans ta bibliothèque");
    }
    let c = if deja { DANGER } else { PALE };
    let infos = texte_coupe(p, &infos.join(" · "), theme::sans(12.0), c, place, 1);
    let description = r.description.as_deref().unwrap_or("");
    let description = texte_coupe(p, description, theme::sans(11.0), DISCRET, place, 2);
    let mut y = rect.top() + 8.0;
    for g in [titre, infos, description] {
        let hauteur = g.size().y;
        p.galley(pos2(x, y), g, TEXTE);
        y += hauteur + 1.0;
    }
    contour_focus(ui, &reponse);
    reponse.clicked()
}
