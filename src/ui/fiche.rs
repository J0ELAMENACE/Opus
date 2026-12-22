//! Fiche d'une œuvre : détail, état, note, modification et suppression.

use eframe::egui::{
    Align, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder, vec2,
};

use super::composants::{
    Genre, bouton_large, cartouche, choix, couverture, etiquette, etoiles, halo, lien,
};
use super::theme::{self, BORDURE, DISCRET, PALE};
use super::{App, Fenetre, formulaire::Formulaire};
use crate::couvertures::Taille;
use crate::modele::{Etat, Oeuvre};

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// « 21 décembre 2026 », à l'heure locale.
pub(super) fn date_longue(ms: i64) -> Option<String> {
    use chrono::Datelike;
    let d = chrono::DateTime::from_timestamp_millis(ms)?.with_timezone(&chrono::Local);
    let jour = match d.day() {
        1 => "1er".to_string(),
        j => j.to_string(),
    };
    Some(format!("{jour} {} {}", MOIS[d.month0() as usize], d.year()))
}

impl App {
    pub(super) fn fiche(&mut self, ui: &mut Ui) {
        let Some(o) = self.choisie().cloned() else {
            return;
        };
        ScrollArea::vertical()
            .id_salt(&o.id)
            .auto_shrink(false)
            .show(ui, |ui| {
                Frame::new().inner_margin(Margin::same(20)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        etiquette(ui, "Fiche de l'œuvre");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if lien(ui, "×", "Fermer la fiche", PALE).clicked() {
                                self.selection = None;
                            }
                        });
                    });
                    ui.add_space(12.0);
                    self.fiche_couverture(ui, &o);
                    ui.label(RichText::new(&o.title).font(theme::serif(24.0)));
                    let infos: Vec<&str> = [&o.creator, &o.year]
                        .into_iter()
                        .filter_map(|t| t.as_deref())
                        .collect();
                    if !infos.is_empty() {
                        ui.label(RichText::new(infos.join(" · ")).color(DISCRET));
                    }
                    ui.add_space(8.0);
                    cartouches(ui, &o);
                    ui.add_space(14.0);
                    self.fiche_etat(ui, &o);
                    fiche_textes(ui, &o);
                    self.fiche_boutons(ui, &o);
                });
            });
    }

    fn fiche_couverture(&mut self, ui: &mut Ui, o: &Oeuvre) {
        let zone = vec2(ui.available_width(), 258.0);
        let (zone, _) = ui.allocate_exact_size(zone, Sense::hover());
        let haut = zone.center_top() + vec2(0.0, 120.0);
        let rect = Rect::from_center_size(haut, vec2(160.0, 240.0));
        let couleur = theme::couleur_categorie(o.cat);
        let p = ui.painter();
        halo(p, rect, couleur.gamma_multiply(0.35), 40);
        let url = o.cover.as_deref();
        couverture(
            p,
            &mut self.couvertures,
            rect,
            url,
            &o.title,
            o.cat,
            Taille::Grande,
        );
    }

    fn fiche_etat(&mut self, ui: &mut Ui, o: &Oeuvre) {
        etiquette(ui, "État");
        let largeur = (ui.available_width() - 6.0) / 2.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for e in Etat::TOUS {
                let choisi = o.status == e;
                let couleur = theme::couleur_etat(e);
                // Arrondi vers le bas, sinon le deuxième bouton passe à la ligne.
                if choix(ui, e.nom(), couleur, choisi, largeur.floor()).clicked() && !choisi {
                    self.changer_etat(o, e);
                }
            }
        });
        ui.add_space(12.0);
        if o.status == Etat::Termine {
            etiquette(ui, "Ma note");
            if let Some(n) = etoiles(ui, o.rating) {
                self.poser(Oeuvre {
                    rating: n,
                    ..o.clone()
                });
            }
            ui.add_space(12.0);
        }
    }

    fn fiche_boutons(&mut self, ui: &mut Ui, o: &Oeuvre) {
        ui.add_space(8.0);
        let largeur = ((ui.available_width() - 8.0) / 2.0).floor();
        ui.horizontal(|ui| {
            if bouton_large(ui, "Modifier", Genre::Contour, largeur).clicked() {
                self.fenetre = Some(Fenetre::Formulaire(Box::new(Formulaire::modifier(o))));
            }
            if bouton_large(ui, "Supprimer", Genre::Suppression, largeur).clicked() {
                self.fenetre = Some(Fenetre::Suppression);
            }
        });
    }
}

fn cartouches(ui: &mut Ui, o: &Oeuvre) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let genre = o.genre.as_deref().map(|g| (g, DISCRET));
        let cat = (o.cat.nom(), theme::couleur_categorie(o.cat));
        for (texte, couleur) in std::iter::once(cat).chain(genre) {
            let g = ui
                .painter()
                .layout_no_wrap(texte.to_string(), theme::sans(11.0), couleur);
            let largeur = (g.size().x + 18.0).min(ui.max_rect().width());
            let (rect, _) = ui.allocate_exact_size(vec2(largeur, 23.0), Sense::hover());
            cartouche(ui.painter(), rect, texte, couleur);
        }
    });
}

fn fiche_textes(ui: &mut Ui, o: &Oeuvre) {
    if let Some(d) = &o.description {
        etiquette(ui, "Description");
        ui.label(RichText::new(d).color(DISCRET).line_height(Some(20.0)));
        ui.add_space(12.0);
    }
    if let Some(n) = &o.note {
        etiquette(ui, "Note personnelle");
        let gauche = ui.cursor().min;
        let zone = Rect::from_min_size(
            gauche + vec2(14.0, 2.0),
            vec2(ui.available_width() - 14.0, 0.0),
        );
        let r = ui.scope_builder(UiBuilder::new().max_rect(zone), |ui| {
            let texte = RichText::new(n).font(theme::serif_italique(13.0));
            ui.label(texte.color(DISCRET).line_height(Some(20.0)));
        });
        let y = r.response.rect.y_range();
        ui.painter().vline(gauche.x + 1.0, y, (2.0, BORDURE));
        ui.add_space(12.0);
    }
    if let Some(d) = date_longue(o.added) {
        etiquette(ui, "Ajouté le");
        ui.label(RichText::new(d).color(DISCRET));
    }
}
