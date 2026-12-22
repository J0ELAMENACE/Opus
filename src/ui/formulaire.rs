//! Saisie manuelle et modification d'une œuvre.

use std::time::Instant;

use eframe::egui::{Align, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui, vec2};

use super::composants::{Genre, bouton, champ, choix, etiquette, etoiles, lien};
use super::theme::{self, BORDURE, DANGER, PALE};
use super::{App, Fenetre, fenetre};
use crate::bibliotheque::{est_doublon, normaliser};
use crate::modele::{Categorie, Etat, Oeuvre};

#[derive(Default)]
struct Champs {
    titre: String,
    createur: String,
    annee: String,
    genre: String,
    couverture: String,
    description: String,
    note: String,
}

pub struct Formulaire {
    /// L'œuvre telle qu'elle était à l'ouverture.
    origine: Oeuvre,
    /// Distingue les ouvertures : sinon Ctrl+Z ramènerait le texte d'une autre œuvre.
    ouverture: Instant,
    /// L'œuvre modifiée, ou une œuvre neuve : porte l'identifiant, la date et les champs inconnus.
    base: Oeuvre,
    nouvelle: bool,
    champs: Champs,
    erreur: Option<String>,
    viser_titre: bool,
}

impl Formulaire {
    pub fn nouveau(cat: Categorie, titre: &str) -> Formulaire {
        Formulaire {
            nouvelle: true,
            viser_titre: true,
            ..Formulaire::modifier(&Oeuvre::nouvelle(cat, titre))
        }
    }

    pub fn modifier(o: &Oeuvre) -> Formulaire {
        let t = |v: &Option<String>| v.clone().unwrap_or_default();
        Formulaire {
            champs: Champs {
                titre: o.title.clone(),
                createur: t(&o.creator),
                annee: t(&o.year),
                genre: t(&o.genre),
                couverture: t(&o.cover),
                description: t(&o.description),
                note: t(&o.note),
            },
            origine: o.clone(),
            ouverture: Instant::now(),
            base: o.clone(),
            nouvelle: false,
            erreur: None,
            viser_titre: false,
        }
    }

    fn oeuvre(&self) -> Oeuvre {
        let c = &self.champs;
        let t = |v: &str| Some(v.trim().to_string()).filter(|v| !v.is_empty());
        Oeuvre {
            title: c.titre.trim().to_string(),
            creator: t(&c.createur),
            year: t(&c.annee),
            genre: t(&c.genre),
            cover: t(&c.couverture),
            description: t(&c.description),
            note: t(&c.note),
            ..self.base.avec_etat(self.base.status)
        }
    }

    fn est_modifie(&self) -> bool {
        self.oeuvre() != Formulaire::modifier(&self.origine).oeuvre()
    }

    fn contenu(&mut self, ui: &mut Ui) {
        etiquette(ui, "Catégorie");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for c in Categorie::TOUTES {
                let choisie = self.base.cat == c;
                let couleur = theme::couleur_categorie(c);
                if choix(ui, c.pluriel(), couleur, choisie, 0.0).clicked() {
                    self.base.cat = c;
                    self.erreur = None;
                }
            }
        });
        ui.add_space(10.0);
        let c = &mut self.champs;
        let titre = champ(ui, "Titre *", &mut c.titre, "Titre…", 1);
        if std::mem::take(&mut self.viser_titre) {
            titre.request_focus();
        }
        if titre.changed() {
            self.erreur = None;
        }
        ui.columns(2, |cols| {
            let createur = self.base.cat.createur();
            champ(&mut cols[0], createur, &mut c.createur, "", 1);
            champ(&mut cols[1], "Année", &mut c.annee, "2024", 1);
            champ(&mut cols[0], "Genre", &mut c.genre, "Drame, RPG…", 1);
            let aide = "https://…";
            champ(
                &mut cols[1],
                "Adresse de la couverture",
                &mut c.couverture,
                aide,
                1,
            );
        });
        etiquette(ui, "État");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for e in Etat::TOUS {
                let choisi = self.base.status == e;
                if choix(ui, e.nom(), theme::couleur_etat(e), choisi, 0.0).clicked() {
                    self.base.status = e;
                }
            }
        });
        ui.add_space(10.0);
        if self.base.status == Etat::Termine {
            etiquette(ui, "Ma note");
            if let Some(n) = etoiles(ui, self.base.rating) {
                self.base.rating = n;
            }
            ui.add_space(8.0);
        }
        champ(ui, "Description", &mut c.description, "", 3);
        let aide = "Recommandé par… / contexte…";
        champ(ui, "Note personnelle", &mut c.note, aide, 2);
    }
}

impl App {
    pub(super) fn fenetre_formulaire(&mut self, mut f: Box<Formulaire>) {
        let mut garder = true;
        let r = fenetre(&self.ctx.clone(), "formulaire", 560.0, |ui| {
            let marge = Frame::new().inner_margin(Margin::symmetric(22, 14));
            marge.show(ui, |ui| {
                ui.horizontal(|ui| {
                    let titre = if f.nouvelle {
                        "Saisie manuelle"
                    } else {
                        "Modifier"
                    };
                    ui.label(RichText::new(titre).font(theme::serif(22.0)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        garder &= !lien(ui, "×", "Fermer", PALE).clicked();
                    });
                });
                ui.add_space(6.0);
                let hauteur = ui.ctx().content_rect().height() * 0.88 - 130.0;
                ScrollArea::vertical()
                    .max_height(hauteur)
                    .show(ui, |ui| ui.push_id(f.ouverture, |ui| f.contenu(ui)));
            });
            pied(ui, |ui| {
                let pret = !f.champs.titre.trim().is_empty();
                ui.add_enabled_ui(pret, |ui| {
                    if bouton(ui, "Enregistrer", Genre::Principal).clicked() {
                        garder = !self.valider_formulaire(&mut f);
                    }
                });
                garder &= !bouton(ui, "Annuler", Genre::Contour).clicked();
                if let Some(e) = &f.erreur {
                    ui.label(RichText::new(e).size(12.0).color(DANGER));
                }
            });
        });
        // Ni un clic à côté ni Échap ne jettent une saisie ; Annuler et × le font.
        let ferme = r.should_close() && !f.est_modifie();
        if garder && !ferme {
            self.fenetre = Some(Fenetre::Formulaire(f));
        }
    }

    /// Vrai si l'œuvre est enregistrée ; sinon la fenêtre reste ouverte avec la saisie.
    fn valider_formulaire(&mut self, f: &mut Formulaire) -> bool {
        let o = f.oeuvre();
        let actuelle = self.oeuvres.iter().find(|x| x.id == o.id);
        if !f.nouvelle && actuelle != Some(&f.origine) {
            f.erreur = Some("Œuvre modifiée ailleurs : annule et rouvre-la.".into());
            return false;
        }
        // Un doublon déjà présent (import) doit rester modifiable.
        let change = f.nouvelle
            || o.cat != f.origine.cat
            || o.year != Formulaire::modifier(&f.origine).oeuvre().year
            || normaliser(&o.title) != normaliser(&f.origine.title);
        let annee = o.year.as_deref();
        if change && est_doublon(&self.oeuvres, &o.title, annee, o.cat, Some(&o.id)) {
            f.erreur = Some("Déjà présente. Autre œuvre ? Précise l'année.".into());
            return false;
        }
        let (id, titre) = (o.id.clone(), o.title.clone());
        if !self.poser(o) {
            return false;
        }
        self.selection = Some(id);
        self.dire(if f.nouvelle {
            format!("« {titre} » ajouté")
        } else {
            "Modifié".into()
        });
        true
    }
}

/// Bas de fenêtre, boutons alignés à droite.
pub(super) fn pied(ui: &mut Ui, contenu: impl FnOnce(&mut Ui)) {
    let haut = ui.cursor().min.y;
    let largeur = ui.max_rect().x_range();
    ui.painter().hline(largeur, haut, Stroke::new(1.0, BORDURE));
    let marge = Frame::new().inner_margin(Margin::symmetric(22, 12));
    marge.show(ui, |ui| {
        let taille = vec2(ui.available_width(), 34.0);
        ui.allocate_ui_with_layout(taille, Layout::right_to_left(Align::Center), contenu);
    });
}
