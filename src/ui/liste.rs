//! Liste centrale : titre, filtres actifs, puis une ligne par œuvre.

use eframe::egui::{
    Align2, Color32, Frame, Margin, Rect, RichText, Role, ScrollArea, Sense, Stroke, Ui,
    WidgetInfo, pos2, vec2,
};

use super::colonnes::nom_tri;
use super::composants::{
    cartouche, contour_focus, couverture, degrade, lien, mini_etoiles, pastille, texte_coupe,
};
use super::theme::{self, BORDURE, BORDURE_DOUCE, DISCRET, PALE, SURFACE, TEXTE};
use super::{App, compte};
use crate::bibliotheque::filtrer;
use crate::couvertures::{Couvertures, Taille};
use crate::modele::{Etat, Oeuvre};

const HAUTEUR: f32 = 88.0;
const ESPACE: f32 = 14.0;

impl App {
    pub(super) fn liste(&mut self, ui: &mut Ui) {
        // Nombre calculé avant l'en-tête, dont un clic peut changer les filtres pour l'image suivante.
        let filtres = self.filtres.clone();
        let trouvees = filtrer(&self.oeuvres, &filtres).len();
        self.titre_liste(ui, trouvees);

        let liste = filtrer(&self.oeuvres, &filtres);
        if liste.is_empty() {
            let texte = if self.oeuvres.is_empty() {
                "Ajoute ta première œuvre avec « Ajouter une œuvre »."
            } else {
                "Aucune œuvre ne correspond aux filtres."
            };
            ui.add_space(90.0);
            ui.vertical_centered(|ui| {
                let titre = RichText::new("Rien à afficher").font(theme::serif(20.0));
                ui.label(titre.color(DISCRET));
                ui.label(RichText::new(texte).color(PALE));
            });
            return;
        }
        let mut cliquee = None;
        let marge = Frame::new().inner_margin(Margin::symmetric(14, 6));
        marge.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().auto_shrink(false).show_rows(
                ui,
                HAUTEUR,
                liste.len(),
                |ui, visibles| {
                    for o in &liste[visibles] {
                        let choisie = self.selection.as_ref() == Some(&o.id);
                        if ligne(ui, &mut self.couvertures, o, choisie) {
                            cliquee = Some(if choisie { None } else { Some(o.id.clone()) });
                        }
                    }
                },
            );
        });
        if let Some(c) = cliquee {
            self.selection = c;
        }
    }

    fn titre_liste(&mut self, ui: &mut Ui, trouvees: usize) {
        let cadre = Frame::new().inner_margin(Margin {
            left: 24,
            right: 24,
            top: 22,
            bottom: 14,
        });
        let r = cadre.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let titre = match self.filtres.categorie {
                None => "Ma collection",
                Some(c) => c.pluriel(),
            };
            ui.label(RichText::new(titre).font(theme::serif(30.0)));
            let tri = nom_tri(self.filtres.tri).to_lowercase();
            let detail = format!("{} · {tri}", compte(trouvees, "œuvre"));
            ui.label(RichText::new(detail).size(12.0).color(DISCRET));
            self.filtres_actifs(ui);
        });
        let bas = r.response.rect;
        ui.painter()
            .hline(bas.x_range(), bas.bottom(), Stroke::new(1.0, BORDURE));
    }

    fn filtres_actifs(&mut self, ui: &mut Ui) {
        let f = &mut self.filtres;
        if f.etat.is_none() && f.initiale.is_none() && f.texte.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(e) = f.etat
                && etiquette_filtre(ui, e.nom())
            {
                f.etat = None;
            }
            if let Some(l) = f.initiale
                && etiquette_filtre(ui, &format!("Initiale {l}"))
            {
                f.initiale = None;
            }
            if !f.texte.is_empty() && etiquette_filtre(ui, &format!("« {} »", f.texte)) {
                f.texte.clear();
            }
        });
    }
}

/// Filtre actif avec sa croix ; vrai si on l'enlève.
fn etiquette_filtre(ui: &mut Ui, texte: &str) -> bool {
    Frame::new()
        .stroke(Stroke::new(1.0, BORDURE))
        .corner_radius(3)
        .inner_margin(Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(texte).size(11.0).color(DISCRET));
            lien(ui, "×", &format!("Enlever le filtre {texte}"), PALE).clicked()
        })
        .inner
}

fn ligne(ui: &mut Ui, couvertures: &mut Couvertures, o: &Oeuvre, choisie: bool) -> bool {
    let largeur = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(vec2(largeur, HAUTEUR), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, choisie, &o.title));
    let p = ui.painter();
    let couleur = theme::couleur_categorie(o.cat);
    if choisie {
        let voile = couleur.gamma_multiply(0.16);
        degrade(p, rect, voile, Color32::TRANSPARENT);
        let bord = Rect::from_min_size(rect.min, vec2(2.0, rect.height()));
        p.rect_filled(bord, 0.0, couleur);
    } else if r.hovered() {
        p.rect_filled(rect, theme::ARRONDI, SURFACE);
    }
    p.hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, BORDURE_DOUCE),
    );

    let image = Rect::from_min_size(rect.min + vec2(12.0, 8.0), vec2(48.0, 72.0));
    let url = o.cover.as_deref();
    couverture(
        p,
        couvertures,
        image,
        url,
        &o.title,
        o.cat,
        Taille::Vignette,
    );

    // Colonnes de droite à gauche ; les moins utiles disparaissent quand la place manque.
    let y = rect.center().y;
    let mut droite = rect.right() - 10.0;
    let mut colonne = |l: f32| {
        droite -= l;
        let x = droite;
        droite -= ESPACE;
        x
    };
    if largeur > 520.0 {
        let x = colonne(66.0);
        if o.status == Etat::Termine && o.rating > 0.0 {
            mini_etoiles(p, pos2(x, y), o.rating);
        }
    }
    let x = colonne(84.0);
    let boite = Rect::from_min_size(pos2(x, y - 12.0), vec2(84.0, 24.0));
    cartouche(p, boite, o.status.nom(), theme::couleur_etat(o.status));
    if largeur > 640.0 {
        let x = colonne(66.0);
        pastille(p, pos2(x + 3.5, y), couleur);
        let gauche = pos2(x + 14.0, y);
        p.text(
            gauche,
            Align2::LEFT_CENTER,
            o.cat.nom(),
            theme::sans(12.0),
            DISCRET,
        );
    }
    let x = colonne(36.0);
    let annee = o.year.as_deref().unwrap_or("");
    let annee = texte_coupe(p, annee, theme::sans(13.0), DISCRET, 40.0, 1);
    p.galley(pos2(x, y - annee.size().y / 2.0), annee, DISCRET);

    let gauche = image.right() + ESPACE;
    let place = (droite - gauche).max(40.0);
    let titre = texte_coupe(p, &o.title, theme::serif_moyen(15.0), TEXTE, place, 1);
    let infos: Vec<&str> = [&o.creator, &o.genre]
        .into_iter()
        .filter_map(|t| t.as_deref())
        .collect();
    let infos = if infos.is_empty() {
        "—".to_string()
    } else {
        infos.join(" · ")
    };
    let infos = texte_coupe(p, &infos, theme::sans(12.0), PALE, place, 1);
    let haut = y - (titre.size().y + 4.0 + infos.size().y) / 2.0;
    let sous = haut + titre.size().y + 4.0;
    let coupe = titre.elided;
    p.galley(pos2(gauche, haut), titre, TEXTE);
    p.galley(pos2(gauche, sous), infos, PALE);
    contour_focus(ui, &r);
    let clic = r.clicked();
    if coupe {
        r.on_hover_text(&o.title);
    }
    clic
}
