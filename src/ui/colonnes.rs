//! Colonnes de gauche : catégories avec chiffres, puis recherche, état, tri et initiale.

use eframe::egui::{Align2, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

use super::App;
use super::composants::{contour_focus, entree, etiquette, halo, lien, saisie};
use super::theme::{self, ACCENT, DANGER, DISCRET, ETEINT, PALE, SUR_ACCENT, SURFACE, TEXTE};
use crate::bibliotheque::{Tri, compter_categorie, compter_etat, initiales_presentes};
use crate::modele::{Categorie, Etat};

pub fn nom_tri(t: Tri) -> &'static str {
    match t {
        Tri::Ajout => "Récemment ajoutés",
        Tri::Alpha => "Alphabétique",
        Tri::Annee => "Année",
    }
}

impl App {
    pub(super) fn categories(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(22.0);
            etiquette(ui, "Catégories");
            ui.add_space(8.0);
            let etat = self.filtres.etat;
            for c in std::iter::once(None).chain(Categorie::TOUTES.map(Some)) {
                let choisie = self.filtres.categorie == c;
                let n = compter_categorie(&self.oeuvres, c, etat);
                let (nom, couleur, point) = match c {
                    None => ("Toutes", ACCENT, DISCRET),
                    Some(c) => {
                        let couleur = theme::couleur_categorie(c);
                        (c.pluriel(), couleur, couleur)
                    }
                };
                if entree(ui, nom, couleur, Some(point), Some(n), choisie).clicked() {
                    self.filtres.categorie = if choisie { None } else { c };
                    self.filtres.initiale = None;
                }
            }
            ui.add_space(24.0);
            let largeur = (ui.available_width() - 6.0) / 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (etat, nom) in [(Etat::EnCours, "EN COURS"), (Etat::Termine, "TERMINÉES")] {
                    let n = compter_etat(&self.oeuvres, etat, None);
                    let (rect, _) = ui.allocate_exact_size(vec2(largeur, 56.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, theme::ARRONDI, SURFACE);
                    let gauche = rect.min + vec2(10.0, 8.0);
                    p.text(gauche, Align2::LEFT_TOP, n, theme::serif(20.0), TEXTE);
                    let bas = pos2(gauche.x, rect.bottom() - 9.0);
                    p.text(bas, Align2::LEFT_BOTTOM, nom, theme::sans(10.0), PALE);
                }
            });
        });
    }

    pub(super) fn colonne_filtres(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(22.0);
            let nom = etiquette(ui, "Recherche");
            ui.add_space(8.0);
            let r = saisie(ui, &mut self.filtres.texte, "Titre… (Ctrl+F)", 1).labelled_by(nom.id);
            if std::mem::take(&mut self.viser_filtre) {
                r.request_focus();
            }
            if r.changed() {
                self.filtres.initiale = None;
            }
            if !self.filtres.texte.is_empty()
                && lien(ui, "Effacer", "Effacer la recherche", PALE).clicked()
            {
                self.filtres.texte.clear();
            }

            ui.add_space(22.0);
            etiquette(ui, "État");
            ui.add_space(8.0);
            for e in Etat::TOUS {
                let choisi = self.filtres.etat == Some(e);
                let couleur = theme::couleur_etat(e);
                let n = compter_etat(&self.oeuvres, e, self.filtres.categorie);
                if entree(ui, e.nom(), couleur, Some(couleur), Some(n), choisi).clicked() {
                    self.filtres.etat = if choisi { None } else { Some(e) };
                    self.filtres.initiale = None;
                }
            }

            ui.add_space(22.0);
            etiquette(ui, "Tri");
            ui.add_space(8.0);
            for t in [Tri::Ajout, Tri::Alpha, Tri::Annee] {
                let choisi = self.filtres.tri == t;
                if entree(ui, nom_tri(t), ACCENT, None, None, choisi).clicked() {
                    self.filtres.tri = t;
                }
            }

            ui.add_space(22.0);
            etiquette(ui, "Initiale");
            ui.add_space(8.0);
            self.initiales(ui);
            ui.add_space(22.0);
        });
    }

    fn initiales(&mut self, ui: &mut Ui) {
        let presentes = initiales_presentes(&self.oeuvres, &self.filtres);
        let cote = ((ui.available_width() - 5.0 * 3.0) / 6.0).floor();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
            for l in 'A'..='Z' {
                let existe = presentes.contains(&l);
                let choisie = self.filtres.initiale == Some(l);
                let sens = if existe {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (rect, r) = ui.allocate_exact_size(vec2(cote, 24.0), sens);
                let nom = format!("Initiale {l}");
                r.widget_info(|| WidgetInfo::selected(Role::Button, existe, choisie, &nom));
                let vive = choisie || (existe && r.hovered());
                let p = ui.painter();
                if vive {
                    halo(p, rect, ACCENT.gamma_multiply(0.4), 10);
                    p.rect_filled(rect, 3, ACCENT);
                }
                let c = match (vive, existe) {
                    (true, _) => SUR_ACCENT,
                    (_, true) => DISCRET,
                    _ => ETEINT,
                };
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    l,
                    theme::sans(11.0),
                    c,
                );
                contour_focus(ui, &r);
                if r.clicked() {
                    self.filtres.initiale = if choisie { None } else { Some(l) };
                }
            }
        });
        if self.filtres.initiale.is_some() {
            ui.add_space(4.0);
            if lien(ui, "Toutes les lettres", "Toutes les lettres", DANGER).clicked() {
                self.filtres.initiale = None;
            }
        }
    }
}
