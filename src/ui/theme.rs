//! Couleurs, polices et style : les valeurs de `maquette/opus.html`.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke,
};

use crate::modele::{Categorie, Etat};

pub const FOND: Color32 = Color32::from_rgb(0x05, 0x06, 0x08);
pub const SURFACE: Color32 = Color32::from_rgb(0x0C, 0x0E, 0x12);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x13, 0x16, 0x1C);
pub const PANNEAU: Color32 = Color32::from_rgb(0x08, 0x09, 0x0C);
pub const BORDURE: Color32 = Color32::from_rgb(0x1F, 0x23, 0x2B);
pub const BORDURE_DOUCE: Color32 = Color32::from_rgb(0x14, 0x17, 0x1D);
pub const TEXTE: Color32 = Color32::from_rgb(0xF4, 0xF1, 0xEC);
pub const DISCRET: Color32 = Color32::from_rgb(0x9B, 0xA1, 0xAC);
/// Un peu plus clair que la maquette (#5F6571), trop peu lisible en petit sur fond noir.
pub const PALE: Color32 = Color32::from_rgb(0x7C, 0x83, 0x90);
pub const ETEINT: Color32 = Color32::from_rgb(0x2C, 0x30, 0x39);
pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x1F);
pub const ACCENT_VIF: Color32 = Color32::from_rgb(0xFF, 0xA2, 0x4D);
pub const SUR_ACCENT: Color32 = Color32::from_rgb(0x0A, 0x06, 0x03);
pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x4E);

pub const ARRONDI: u8 = 4;

pub fn couleur_categorie(c: Categorie) -> Color32 {
    match c {
        Categorie::Film => Color32::from_rgb(0xFF, 0x3B, 0x4E),
        Categorie::Serie => Color32::from_rgb(0xFF, 0x8A, 0x1F),
        Categorie::Anime => Color32::from_rgb(0xFF, 0x4F, 0xD8),
        Categorie::Livre => Color32::from_rgb(0xF2, 0xC9, 0x4C),
        Categorie::Jeu => Color32::from_rgb(0x2E, 0xE6, 0xF0),
    }
}

pub fn couleur_etat(e: Etat) -> Color32 {
    match e {
        Etat::AFaire => Color32::from_rgb(0x8A, 0x93, 0xA6),
        Etat::EnCours => Color32::from_rgb(0x3D, 0x8B, 0xFF),
        Etat::Termine => Color32::from_rgb(0x39, 0xE5, 0x8C),
        Etat::Abandonne => Color32::from_rgb(0x9A, 0x7F, 0x8E),
    }
}

pub fn sans(taille: f32) -> FontId {
    FontId::proportional(taille)
}

pub fn semi(taille: f32) -> FontId {
    FontId::new(taille, FontFamily::Name("semi".into()))
}

pub fn serif(taille: f32) -> FontId {
    FontId::new(taille, FontFamily::Name("serif".into()))
}

pub fn serif_moyen(taille: f32) -> FontId {
    FontId::new(taille, FontFamily::Name("serif-moyen".into()))
}

pub fn serif_italique(taille: f32) -> FontId {
    FontId::new(taille, FontFamily::Name("serif-italique".into()))
}

fn polices() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    // Les polices d'egui restent en secours pour les symboles (étoiles, flèches).
    let secours = f.families[&FontFamily::Proportional].clone();
    let familles: [(FontFamily, &str, &'static [u8]); 5] = [
        (
            FontFamily::Proportional,
            "sans",
            include_bytes!("../../assets/polices/IBMPlexSans-Regular.ttf"),
        ),
        (
            FontFamily::Name("semi".into()),
            "semi",
            include_bytes!("../../assets/polices/IBMPlexSans-SemiBold.ttf"),
        ),
        (
            FontFamily::Name("serif".into()),
            "serif",
            include_bytes!("../../assets/polices/IBMPlexSerif-Regular.ttf"),
        ),
        (
            FontFamily::Name("serif-moyen".into()),
            "serif-moyen",
            include_bytes!("../../assets/polices/IBMPlexSerif-Medium.ttf"),
        ),
        (
            FontFamily::Name("serif-italique".into()),
            "serif-italique",
            include_bytes!("../../assets/polices/IBMPlexSerif-Italic.ttf"),
        ),
    ];
    for (famille, nom, octets) in familles {
        f.font_data
            .insert(nom.into(), Arc::new(FontData::from_static(octets)));
        let liste = std::iter::once(nom.to_string()).chain(secours.clone());
        f.families.insert(famille, liste.collect());
    }
    f
}

pub fn installer(ctx: &egui::Context) {
    ctx.set_fonts(polices());
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        for (style, police) in &mut s.text_styles {
            police.size = match style {
                egui::TextStyle::Small => 11.0,
                egui::TextStyle::Heading => 22.0,
                _ => 13.0,
            };
        }
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.scroll.foreground_color = false;
        let v = &mut s.visuals;
        v.panel_fill = FOND;
        v.window_fill = PANNEAU;
        v.window_stroke = Stroke::new(1.0, BORDURE);
        v.extreme_bg_color = SURFACE;
        v.override_text_color = Some(TEXTE);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.4);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        for (w, fond, bord) in [
            (&mut v.widgets.noninteractive, PANNEAU, BORDURE),
            (&mut v.widgets.inactive, SURFACE, BORDURE),
            (&mut v.widgets.hovered, SURFACE_2, ACCENT),
            (&mut v.widgets.active, SURFACE_2, ACCENT),
            (&mut v.widgets.open, SURFACE_2, ACCENT),
        ] {
            w.bg_fill = fond;
            w.weak_bg_fill = fond;
            w.bg_stroke = Stroke::new(1.0, bord);
            w.corner_radius = CornerRadius::same(ARRONDI);
        }
    });
}
