//! Éléments dessinés communs aux écrans : boutons, pastilles, étoiles, champs, couvertures.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Galley, Margin, Painter, Rect, Response, RichText, Role,
    Sense, Shadow, Stroke, StrokeKind, Ui, WidgetInfo, pos2, text::LayoutJob, vec2,
};

use super::theme::{self, ACCENT, ARRONDI, BORDURE, DISCRET, ETEINT, PALE, SURFACE, TEXTE};
use crate::couvertures::{Couverture, Couvertures, Taille};
use crate::modele::Categorie;

/// Lueur néon autour d'un rectangle.
pub fn halo(p: &Painter, rect: Rect, couleur: Color32, flou: u8) {
    let ombre = Shadow {
        offset: [0, 0],
        blur: flou,
        spread: 0,
        color: couleur,
    };
    p.add(ombre.as_shape(rect, ARRONDI));
}

pub fn degrade(p: &Painter, rect: Rect, gauche: Color32, droite: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(rect.left_top(), gauche);
    m.colored_vertex(rect.right_top(), droite);
    m.colored_vertex(rect.right_bottom(), droite);
    m.colored_vertex(rect.left_bottom(), gauche);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Texte mis en forme sur `lignes` lignes au plus, coupé par « … ».
pub fn texte_coupe(
    p: &Painter,
    texte: &str,
    police: FontId,
    couleur: Color32,
    largeur: f32,
    lignes: usize,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple(texte.to_string(), police, couleur, largeur);
    job.wrap.max_rows = lignes;
    job.wrap.break_anywhere = lignes == 1;
    p.layout_job(job)
}

pub fn pastille(p: &Painter, centre: egui::Pos2, couleur: Color32) {
    let r = Rect::from_center_size(centre, vec2(6.0, 6.0));
    halo(p, r, couleur.gamma_multiply(0.7), 8);
    p.circle_filled(centre, 3.5, couleur);
}

/// Contour visible quand l'élément est atteint au clavier.
pub fn contour_focus(ui: &Ui, r: &Response) {
    if r.has_focus() {
        let trait_ = Stroke::new(1.5, ACCENT);
        ui.painter()
            .rect_stroke(r.rect, ARRONDI, trait_, StrokeKind::Outside);
    }
}

pub fn etiquette(ui: &mut Ui, texte: &str) -> Response {
    ui.label(
        RichText::new(texte.to_uppercase())
            .font(theme::semi(10.0))
            .extra_letter_spacing(1.2)
            .color(PALE),
    )
}

#[derive(Clone, Copy, PartialEq)]
pub enum Genre {
    Principal,
    Contour,
    /// Contour qui rougit au survol.
    Suppression,
    /// Bouton plein rouge, pour confirmer.
    Danger,
}

pub fn bouton(ui: &mut Ui, texte: &str, genre: Genre) -> Response {
    bouton_large(ui, texte, genre, 0.0)
}

/// Bouton d'au moins `largeur` points.
pub fn bouton_large(ui: &mut Ui, texte: &str, genre: Genre, largeur: f32) -> Response {
    let plein = match genre {
        Genre::Principal => Some((ACCENT, theme::ACCENT_VIF)),
        Genre::Danger => Some((theme::DANGER, theme::DANGER.gamma_multiply(0.85))),
        _ => None,
    };
    let police = if plein.is_some() {
        theme::semi(13.0)
    } else {
        theme::sans(13.0)
    };
    let g = ui
        .painter()
        .layout_no_wrap(texte.to_string(), police, Color32::PLACEHOLDER);
    let taille = vec2((g.size().x + 28.0).max(largeur), 34.0);
    let (rect, r) = ui.allocate_exact_size(taille, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), texte));
    let actif = r.hovered() || r.has_focus();
    let p = ui.painter();
    let couleur = if let Some((normal, survol)) = plein {
        if ui.is_enabled() {
            let force = if actif { 0.5 } else { 0.3 };
            halo(p, rect, normal.gamma_multiply(force), 18);
        }
        p.rect_filled(rect, ARRONDI, if actif { survol } else { normal });
        theme::SUR_ACCENT
    } else {
        let vif = if genre == Genre::Suppression {
            theme::DANGER
        } else {
            ACCENT
        };
        let bord = Stroke::new(1.0, if actif { vif } else { BORDURE });
        p.rect(rect, ARRONDI, SURFACE, bord, StrokeKind::Inside);
        match (actif, genre) {
            (true, Genre::Suppression) => theme::DANGER,
            (true, _) => TEXTE,
            _ => DISCRET,
        }
    };
    let position = rect.center() - g.size() / 2.0;
    p.galley(position, g, couleur);
    contour_focus(ui, &r);
    r
}

/// Petite croix ou lien sans cadre.
pub fn lien(ui: &mut Ui, texte: &str, nom: &str, couleur: Color32) -> Response {
    let taille = if texte == "×" { 18.0 } else { 12.0 };
    let g =
        ui.painter()
            .layout_no_wrap(texte.to_string(), theme::sans(taille), Color32::PLACEHOLDER);
    let (rect, r) = ui.allocate_exact_size(g.size() + vec2(8.0, 4.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), nom));
    let c = if r.hovered() { TEXTE } else { couleur };
    let position = rect.center() - g.size() / 2.0;
    ui.painter().galley(position, g, c);
    contour_focus(ui, &r);
    r
}

/// Ligne des colonnes de gauche : pastille, nom, nombre.
pub fn entree(
    ui: &mut Ui,
    texte: &str,
    couleur: Color32,
    point: Option<Color32>,
    nombre: Option<usize>,
    choisie: bool,
) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, choisie, texte));
    let p = ui.painter();
    if choisie {
        degrade(p, rect, couleur.gamma_multiply(0.18), Color32::TRANSPARENT);
        let bord = Rect::from_min_size(rect.min, vec2(2.0, rect.height()));
        p.rect_filled(bord, 0.0, couleur);
    } else if r.hovered() {
        p.rect_filled(rect, ARRONDI, SURFACE);
    }
    let mut x = rect.left() + 12.0;
    if let Some(c) = point {
        pastille(p, pos2(x + 3.5, rect.center().y), c);
        x += 17.0;
    }
    let c = if choisie || r.hovered() {
        TEXTE
    } else {
        DISCRET
    };
    p.text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        texte,
        theme::sans(13.0),
        c,
    );
    if let Some(n) = nombre {
        p.text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            n,
            theme::sans(11.0),
            PALE,
        );
    }
    contour_focus(ui, &r);
    r
}

/// Choix parmi plusieurs, avec pastille de couleur (catégorie ou état).
pub fn choix(ui: &mut Ui, texte: &str, couleur: Color32, choisi: bool, largeur: f32) -> Response {
    let g = ui
        .painter()
        .layout_no_wrap(texte.to_string(), theme::sans(12.0), Color32::PLACEHOLDER);
    let taille = vec2((g.size().x + 35.0).max(largeur), 30.0);
    let (rect, r) = ui.allocate_exact_size(taille, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, choisi, texte));
    let p = ui.painter();
    if choisi {
        halo(p, rect, couleur.gamma_multiply(0.22), 14);
        p.rect_filled(rect, ARRONDI, theme::PANNEAU);
        p.rect_filled(rect, ARRONDI, couleur.gamma_multiply(0.12));
    }
    let bord = if choisi || r.hovered() {
        couleur
    } else {
        BORDURE
    };
    p.rect_stroke(rect, ARRONDI, Stroke::new(1.0, bord), StrokeKind::Inside);
    pastille(p, pos2(rect.left() + 13.5, rect.center().y), couleur);
    let c = match (choisi, r.hovered()) {
        (true, _) => couleur,
        (_, true) => TEXTE,
        _ => DISCRET,
    };
    let position = pos2(rect.left() + 24.0, rect.center().y - g.size().y / 2.0);
    p.galley(position, g, c);
    contour_focus(ui, &r);
    r
}

/// Encadré coloré non cliquable (état dans la liste, genre dans la fiche).
pub fn cartouche(p: &Painter, rect: Rect, texte: &str, couleur: Color32) {
    let bord = Stroke::new(1.0, couleur.gamma_multiply(0.35));
    let fond = couleur.gamma_multiply(0.12);
    p.rect(rect, 3, fond, bord, StrokeKind::Inside);
    let g = texte_coupe(p, texte, theme::sans(11.0), couleur, rect.width() - 8.0, 1);
    p.galley(rect.center() - g.size() / 2.0, g, couleur);
}

/// Dessinée, car les polices embarquées n'ont pas « ★ ».
fn etoile(p: &Painter, centre: egui::Pos2, rayon: f32, couleur: Color32) {
    let points: Vec<egui::Pos2> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { rayon } else { rayon * 0.42 };
            let angle = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
            centre + r * egui::Vec2::angled(angle)
        })
        .collect();
    let mut m = egui::Mesh::default();
    m.colored_vertex(centre, couleur);
    for (i, point) in (0u32..).zip(&points) {
        m.colored_vertex(*point, couleur);
        m.add_triangle(0, i + 1, (i + 1) % 10 + 1);
    }
    p.add(m);
    // Le contour lisse les bords, crénelés dans un maillage.
    p.add(egui::Shape::closed_line(points, Stroke::new(1.0, couleur)));
}

/// Part gauche (0 à 1) d'une étoile, par-dessus l'étoile vide.
fn etoile_partielle(p: &Painter, centre: egui::Pos2, rayon: f32, part: f32, couleur: Color32) {
    if part <= 0.0 {
        return;
    }
    // Un point de marge pour le contour.
    let mut zone = Rect::from_center_size(centre, egui::Vec2::splat(2.0 * rayon + 2.0));
    zone.set_width(zone.width() * part.min(1.0));
    etoile(&p.with_clip_rect(zone), centre, rayon, couleur);
}

/// Cinq étoiles, chacune cliquable par moitié. Rend la nouvelle note ; recliquer la note actuelle la retire.
pub fn etoiles(ui: &mut Ui, note: f32) -> Option<f32> {
    let mut nouvelle = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut survolee = None;
        let debut = ui.cursor().min;
        for demi in 1..=10u8 {
            let n = f32::from(demi) / 2.0;
            let (_, r) = ui.allocate_exact_size(vec2(14.0, 26.0), Sense::click());
            let nom = format!("Note {n} sur 5").replace('.', ",");
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, n <= note, &nom));
            contour_focus(ui, &r);
            if r.hovered() {
                survolee = Some(n);
            }
            if r.clicked() {
                nouvelle = Some(if n == note { 0.0 } else { n });
            }
        }
        let p = ui.painter();
        for i in 0..5u8 {
            let i = f32::from(i);
            let centre = debut + vec2(14.0 + i * 28.0, 13.0);
            etoile(p, centre, 10.0, ETEINT);
            etoile_partielle(p, centre, 10.0, survolee.unwrap_or(0.0) - i, PALE);
            if note > i {
                let coeur = Rect::from_center_size(centre, vec2(8.0, 8.0));
                halo(p, coeur, ACCENT.gamma_multiply(0.35), 14);
                etoile_partielle(p, centre, 10.0, note - i, ACCENT);
            }
        }
        let montree = survolee.unwrap_or(note);
        if montree > 0.0 {
            ui.add_space(8.0);
            let texte = format!("{montree} / 5").replace('.', ",");
            ui.label(RichText::new(texte).size(12.0).color(DISCRET));
        }
    });
    nouvelle
}

pub fn mini_etoiles(p: &Painter, gauche: egui::Pos2, note: f32) {
    for i in 0..5u8 {
        let i = f32::from(i);
        let centre = gauche + vec2(6.0 + i * 13.0, 0.0);
        etoile(p, centre, 5.5, ETEINT);
        etoile_partielle(p, centre, 5.5, note - i, ACCENT);
    }
}

/// Zone de saisie ; `lignes` > 1 donne un texte long.
pub fn saisie(ui: &mut Ui, valeur: &mut String, aide: &str, lignes: usize) -> Response {
    let zone = if lignes > 1 {
        egui::TextEdit::multiline(valeur).desired_rows(lignes)
    } else {
        egui::TextEdit::singleline(valeur)
    };
    let cadre = Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDURE))
        .corner_radius(ARRONDI)
        .inner_margin(Margin::symmetric(10, 8));
    let r = ui.add(
        zone.frame(cadre)
            .hint_text(RichText::new(aide).color(PALE))
            .desired_width(ui.available_width()),
    );
    if r.has_focus() {
        let trait_ = Stroke::new(1.0, ACCENT);
        ui.painter()
            .rect_stroke(r.rect, ARRONDI, trait_, StrokeKind::Inside);
    }
    r
}

/// Étiquette et zone de saisie.
pub fn champ(ui: &mut Ui, nom: &str, valeur: &mut String, aide: &str, lignes: usize) -> Response {
    ui.vertical(|ui| {
        let nom = etiquette(ui, nom);
        let r = saisie(ui, valeur, aide, lignes).labelled_by(nom.id);
        ui.add_space(8.0);
        r
    })
    .inner
}

/// Couverture recadrée pour remplir `rect`, ou l'initiale sur un dégradé de la catégorie.
pub fn couverture(
    p: &Painter,
    couvertures: &mut Couvertures,
    rect: Rect,
    url: Option<&str>,
    titre: &str,
    cat: Categorie,
    taille: Taille,
) {
    if let Some(Couverture::Prete(t)) = url.map(|u| couvertures.obtenir(u, taille)) {
        let image = t.resolution_vec2();
        let echelle = (rect.width() / image.x).max(rect.height() / image.y);
        let visible = rect.size() / (image * echelle);
        let uv = Rect::from_center_size(pos2(0.5, 0.5), visible);
        p.image(t.id(), rect, uv, Color32::WHITE);
        return;
    }
    let couleur = theme::couleur_categorie(cat);
    degrade(p, rect, couleur.gamma_multiply(0.55), SURFACE);
    let initiale: String = titre.chars().take(1).flat_map(char::to_uppercase).collect();
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        initiale,
        theme::serif(rect.height() * 0.22),
        TEXTE.gamma_multiply(0.75),
    );
}
