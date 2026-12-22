//! L'app entière, pilotée par clics et clavier simulés, sur une bibliothèque inventée.

use std::path::PathBuf;

use eframe::egui::{self, Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};

use super::*;
use crate::sources::{Erreur, Resultat};
use recherche::Phase;

type Essai = Harness<'static, Option<App>>;

fn oeuvre(id: &str, cat: Categorie, titre: &str, status: Etat, added: i64) -> Oeuvre {
    Oeuvre {
        id: id.into(),
        creator: Some("Camille Exemple".into()),
        year: Some("2021".into()),
        genre: Some("Drame".into()),
        description: Some("Une description inventée pour les essais.".into()),
        status,
        added,
        ..Oeuvre::nouvelle(cat, titre)
    }
}

fn exemples() -> Vec<Oeuvre> {
    use Categorie::*;
    use Etat::*;
    let jour = 86_400_000;
    let base = 1_781_000_000_000;
    let mut phare = oeuvre("f1", Film, "Le Phare immobile", Termine, base + 8 * jour);
    phare.rating = 3.5;
    phare.note = Some("À revoir un soir de pluie.".into());
    phare.autres.insert("inconnu".into(), "gardé".into());
    vec![
        phare,
        oeuvre("s1", Serie, "Les Heures creuses", EnCours, base + 7 * jour),
        oeuvre("a1", Anime, "Nuage de fer", AFaire, base + 6 * jour),
        oeuvre("l1", Livre, "Élégie du port", EnCours, base + 5 * jour),
        oeuvre("j1", Jeu, "Zone boréale", Abandonne, base + 4 * jour),
        oeuvre("f2", Film, "Dernier Tramway", AFaire, base + 3 * jour),
    ]
}

fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opus-ui-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ouvrir_fichier(chemin: PathBuf, taille: [f32; 2]) -> Essai {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::from(taille))
        .wgpu()
        .build_ui_state(
            move |ui, app: &mut Option<App>| match app {
                Some(a) => a.dessiner(ui),
                // Les polices ne sont prêtes qu'à l'image suivante.
                None => {
                    let stockage = Stockage::nouveau(chemin.clone());
                    *app = Some(App::nouveau(ui.ctx(), stockage).unwrap());
                    ui.ctx().request_repaint();
                }
            },
            None,
        );
    h.run();
    h
}

fn ouvrir_taille(nom: &str, taille: [f32; 2]) -> Essai {
    let chemin = dossier(nom).join("opus-data.json");
    Stockage::nouveau(&chemin).enregistrer(&exemples()).unwrap();
    ouvrir_fichier(chemin, taille)
}

fn ouvrir(nom: &str) -> Essai {
    ouvrir_taille(nom, [1400.0, 900.0])
}

fn app(h: &mut Essai) -> &mut App {
    h.state_mut().as_mut().unwrap()
}

fn clic(h: &mut Essai, nom: &str) {
    h.get_by_label(nom).click();
    h.run();
}

fn touche(h: &mut Essai, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run();
}

fn sur_disque(h: &mut Essai) -> Vec<Oeuvre> {
    app(h).stockage.charger().unwrap()
}

fn trouver(l: &[Oeuvre], id: &str) -> Oeuvre {
    l.iter().find(|o| o.id == id).unwrap().clone()
}

fn message(h: &mut Essai) -> String {
    app(h).message.clone().map(|m| m.0).unwrap_or_default()
}

fn resultat(titre: &str) -> Resultat {
    Resultat {
        title: titre.into(),
        creator: Some("Camille Exemple".into()),
        year: Some("2021".into()),
        cover: None,
        genre: Some("Drame".into()),
        description: Some("Résumé inventé.".into()),
    }
}

fn avec_reponse(h: &mut Essai, reponse: crate::sources::Reponse) {
    app(h).ouvrir_recherche();
    let Some(Fenetre::Recherche(r)) = &mut app(h).fenetre else {
        panic!("fenêtre de recherche attendue");
    };
    r.phase = Phase::Finie(reponse);
    h.run();
}

#[test]
fn les_svg_se_rendent() {
    let (rgba, l, h) = rendre_svg(ICONE, 256).unwrap();
    assert_eq!((l, h, rgba.len()), (256, 256, 256 * 256 * 4));
    assert!(rgba.iter().any(|&o| o != 0));
    assert!(rendre_svg(LOGO, 232).is_ok());
}

#[test]
fn les_filtres_se_mettent_et_s_enlevent() {
    let mut h = ouvrir("filtres");
    clic(&mut h, "Films");
    assert_eq!(app(&mut h).filtres.categorie, Some(Categorie::Film));
    assert!(h.query_by_label("Le Phare immobile").is_some());
    assert!(h.query_by_label("Nuage de fer").is_none());
    h.get_by_role_and_label(egui::Role::Button, "Films").click();
    h.run();
    assert!(h.query_by_label("Nuage de fer").is_some());

    clic(&mut h, "Initiale E");
    assert!(h.query_by_label("Élégie du port").is_some());
    assert!(h.query_by_label("Nuage de fer").is_none());
    clic(&mut h, "En cours");
    assert_eq!(app(&mut h).filtres.initiale, None);
    clic(&mut h, "Enlever le filtre En cours");
    assert_eq!(app(&mut h).filtres.etat, None);
}

#[test]
fn ctrl_f_vise_le_filtre() {
    let mut h = ouvrir("ctrl-f");
    touche(&mut h, Modifiers::COMMAND, Key::F);
    h.event(egui::Event::Text("elegie".into()));
    h.run();
    assert_eq!(app(&mut h).filtres.texte, "elegie");
    assert!(h.query_by_label("Élégie du port").is_some());
    assert!(h.query_by_label("Nuage de fer").is_none());
}

#[test]
fn etat_et_note_s_enregistrent() {
    let mut h = ouvrir("etat");
    clic(&mut h, "Le Phare immobile");
    clic(&mut h, "Note 2 sur 5");
    assert_eq!(trouver(&sur_disque(&mut h), "f1").rating, 2.0);
    clic(&mut h, "Note 2 sur 5");
    assert_eq!(trouver(&sur_disque(&mut h), "f1").rating, 0.0);
    clic(&mut h, "Note 4,5 sur 5");
    assert_eq!(trouver(&sur_disque(&mut h), "f1").rating, 4.5);
    clic(&mut h, "Note 5 sur 5");
    // Deux « Abandonné » à l'écran : le filtre à gauche, le bouton de la fiche à droite.
    let boutons: Vec<_> = h.get_all_by_label("Abandonné").collect();
    boutons
        .iter()
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap()
        .click();
    h.run();
    let o = trouver(&sur_disque(&mut h), "f1");
    assert_eq!((o.status, o.rating), (Etat::Abandonne, 0.0));
    assert_eq!(o.autres["inconnu"], "gardé");
}

#[test]
fn modifier_garde_identifiant_date_et_champs_inconnus() {
    let mut h = ouvrir("modifier");
    let avant = trouver(&sur_disque(&mut h), "f1");
    clic(&mut h, "Le Phare immobile");
    clic(&mut h, "Modifier");
    let champ = h.get_by_role_and_label(egui::Role::TextInput, "TITRE *");
    champ.focus();
    h.run();
    touche(&mut h, Modifiers::NONE, Key::End);
    h.event(egui::Event::Text(" !".into()));
    h.run();
    clic(&mut h, "Enregistrer");
    let apres = trouver(&sur_disque(&mut h), "f1");
    let attendu = Oeuvre {
        title: "Le Phare immobile !".into(),
        ..avant
    };
    assert_eq!(apres, attendu);
    assert!(app(&mut h).fenetre.is_none());
}

fn ecrire(h: &mut Essai, champ: &str, texte: &str) {
    h.get_by_role_and_label(egui::Role::MultilineTextInput, champ)
        .focus();
    h.run();
    touche(h, Modifiers::NONE, Key::End);
    h.event(egui::Event::Text(texte.into()));
    h.run();
}

fn ouvrir_formulaire(h: &mut Essai, id: &str) {
    app(h).selection = Some(id.into());
    h.run();
    clic(h, "Modifier");
}

#[test]
fn annuler_la_frappe_ne_ramene_pas_le_texte_d_une_autre_oeuvre() {
    let mut h = ouvrir("ctrl-z");
    ouvrir_formulaire(&mut h, "f1");
    ecrire(&mut h, "NOTE PERSONNELLE", " Secret");
    clic(&mut h, "Annuler");
    ouvrir_formulaire(&mut h, "a1");
    h.get_by_role_and_label(egui::Role::MultilineTextInput, "NOTE PERSONNELLE")
        .focus();
    h.run();
    touche(&mut h, Modifiers::COMMAND, Key::Z);
    clic(&mut h, "Enregistrer");
    assert_eq!(trouver(&sur_disque(&mut h), "a1").note, None);
}

#[test]
fn echap_ne_jette_pas_une_saisie() {
    let mut h = ouvrir("echap-saisie");
    ouvrir_formulaire(&mut h, "f1");
    ecrire(&mut h, "NOTE PERSONNELLE", " Long texte");
    touche(&mut h, Modifiers::NONE, Key::Escape);
    touche(&mut h, Modifiers::NONE, Key::Escape);
    assert!(app(&mut h).fenetre.is_some());
    clic(&mut h, "Annuler");
    assert!(app(&mut h).fenetre.is_none());
    ouvrir_formulaire(&mut h, "f1");
    touche(&mut h, Modifiers::NONE, Key::Escape);
    assert!(app(&mut h).fenetre.is_none());
}

#[test]
fn insister_n_ecrase_pas_une_modification_faite_ailleurs() {
    let mut h = ouvrir("insister");
    ouvrir_formulaire(&mut h, "f1");
    ecrire(&mut h, "NOTE PERSONNELLE", " Ici");
    let mut ailleurs = exemples();
    ailleurs[0].note = Some("Là-bas".into());
    app(&mut h).stockage.enregistrer(&ailleurs).unwrap();
    clic(&mut h, "Enregistrer");
    clic(&mut h, "Enregistrer");
    let note = trouver(&sur_disque(&mut h), "f1").note;
    assert_eq!(note.as_deref(), Some("Là-bas"));
    assert!(app(&mut h).fenetre.is_some());
}

#[test]
fn un_doublon_deja_present_reste_modifiable() {
    let chemin = dossier("doublon").join("opus-data.json");
    let mut l = exemples();
    l.push(oeuvre(
        "f9",
        Categorie::Film,
        "Le phare immobile",
        Etat::AFaire,
        1,
    ));
    Stockage::nouveau(&chemin).enregistrer(&l).unwrap();
    let mut h = ouvrir_fichier(chemin, [1400.0, 900.0]);
    ouvrir_formulaire(&mut h, "f9");
    ecrire(&mut h, "NOTE PERSONNELLE", "Prêté");
    clic(&mut h, "Enregistrer");
    let note = trouver(&sur_disque(&mut h), "f9").note;
    assert_eq!(note.as_deref(), Some("Prêté"));
}

#[test]
fn un_doublon_a_l_annee_mal_formee_reste_modifiable() {
    let chemin = dossier("doublon-annee").join("opus-data.json");
    let mut l = exemples();
    for (id, annee) in [("f8", ""), ("f9", " 2021")] {
        l.push(Oeuvre {
            year: Some(annee.into()),
            ..oeuvre(id, Categorie::Film, "Le phare immobile", Etat::AFaire, 1)
        });
    }
    Stockage::nouveau(&chemin).enregistrer(&l).unwrap();
    let mut h = ouvrir_fichier(chemin, [1400.0, 900.0]);
    for id in ["f8", "f9"] {
        ouvrir_formulaire(&mut h, id);
        ecrire(&mut h, "NOTE PERSONNELLE", "Prêté");
        clic(&mut h, "Enregistrer");
        let note = trouver(&sur_disque(&mut h), id).note;
        assert_eq!(note.as_deref(), Some("Prêté"), "{id}");
    }
}

#[test]
fn preciser_l_annee_debloque_un_homonyme() {
    let mut h = ouvrir("homonyme");
    let f = Formulaire::nouveau(Categorie::Film, "Le Phare immobile");
    app(&mut h).fenetre = Some(Fenetre::Formulaire(Box::new(f)));
    h.run();
    clic(&mut h, "Enregistrer");
    assert_eq!(sur_disque(&mut h).len(), 6);
    h.get_by_role_and_label(egui::Role::TextInput, "ANNÉE")
        .focus();
    h.run();
    h.event(egui::Event::Text("1999".into()));
    h.run();
    clic(&mut h, "Enregistrer");
    assert_eq!(sur_disque(&mut h).len(), 7);
}

#[test]
fn demi_etoile_depuis_le_formulaire() {
    let mut h = ouvrir("demi-formulaire");
    ouvrir_formulaire(&mut h, "f1");
    // La fiche, à droite derrière la fenêtre, a les mêmes étoiles.
    let etoiles: Vec<_> = h.get_all_by_label("Note 4,5 sur 5").collect();
    etoiles
        .iter()
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap()
        .click();
    h.run();
    clic(&mut h, "Enregistrer");
    assert_eq!(trouver(&sur_disque(&mut h), "f1").rating, 4.5);
}

#[test]
fn enregistrer_sans_changement_garde_le_bak() {
    let mut h = ouvrir("sans-changement");
    let phare = trouver(&exemples(), "f1");
    assert!(app(&mut h).supprimer(&phare));
    let bak = app(&mut h).stockage.chemin().with_extension("json.bak");
    ouvrir_formulaire(&mut h, "a1");
    clic(&mut h, "Enregistrer");
    assert!(app(&mut h).fenetre.is_none());
    assert_eq!(Stockage::nouveau(bak).charger().unwrap(), exemples());
    // Fichier disparu entre-temps : même sans changement, il faut le réécrire.
    std::fs::remove_file(app(&mut h).stockage.chemin()).unwrap();
    ouvrir_formulaire(&mut h, "a1");
    clic(&mut h, "Enregistrer");
    assert_eq!(sur_disque(&mut h).len(), 5);
}

#[test]
fn une_ecriture_ratee_ne_change_rien() {
    let mut h = ouvrir("ecriture-ratee");
    // Un dossier à la place du fichier temporaire fait échouer l'écriture.
    let temporaire = app(&mut h).stockage.chemin().with_extension("json.tmp");
    std::fs::create_dir(temporaire).unwrap();
    let phare = trouver(&exemples(), "f1");
    assert!(!app(&mut h).supprimer(&phare));
    assert!(message(&mut h).starts_with("Rien n'a été enregistré"));
    assert_eq!(app(&mut h).oeuvres, exemples());
    assert_eq!(sur_disque(&mut h), exemples());
}

#[test]
fn suppression_demande_confirmation() {
    let mut h = ouvrir("supprimer");
    clic(&mut h, "Nuage de fer");
    clic(&mut h, "Supprimer");
    assert_eq!(sur_disque(&mut h).len(), 6);
    clic(&mut h, "Annuler");
    assert_eq!(sur_disque(&mut h).len(), 6);
    clic(&mut h, "Supprimer");
    // Le bouton de la fiche est derrière la fenêtre ; celui de la confirmation est plus à gauche.
    let boutons: Vec<_> = h.get_all_by_label("Supprimer").collect();
    boutons
        .iter()
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap()
        .click();
    h.run();
    let reste = sur_disque(&mut h);
    assert_eq!(reste.len(), 5);
    assert!(reste.iter().all(|o| o.id != "a1"));
    assert_eq!(app(&mut h).selection, None);
}

#[test]
fn ajout_groupe_ignore_les_doublons() {
    let mut h = ouvrir("ajout");
    let reponse = vec![
        resultat("le phare  IMMOBILE"),
        resultat("Marée basse"),
        resultat("Vent debout"),
    ];
    avec_reponse(&mut h, Ok(reponse));
    clic(&mut h, "Tout sélectionner");
    clic(&mut h, "Ajouter la sélection (3)");
    assert_eq!(message(&mut h), "2 œuvres ajoutées (1 doublon ignoré)");
    let l = sur_disque(&mut h);
    assert_eq!(l.len(), 8);
    let titres: Vec<&str> = l.iter().map(|o| o.title.as_str()).collect();
    assert!(titres.contains(&"Marée basse") && titres.contains(&"Vent debout"));
    let ids: std::collections::BTreeSet<&str> = l.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids.len(), 8);
}

#[test]
fn ajout_d_un_seul_nomme_la_bonne_oeuvre() {
    let mut h = ouvrir("ajout-un");
    let reponse = vec![resultat("Le Phare immobile"), resultat("Marée basse")];
    avec_reponse(&mut h, Ok(reponse));
    clic(&mut h, "Tout sélectionner");
    clic(&mut h, "Ajouter la sélection (2)");
    assert_eq!(message(&mut h), "« Marée basse » ajouté (1 doublon ignoré)");
}

#[test]
fn erreur_de_recherche_mene_a_la_saisie_manuelle() {
    let mut h = ouvrir("manuelle");
    avec_reponse(&mut h, Err(Erreur::HorsLigne));
    clic(&mut h, "Saisie manuelle");
    h.event(egui::Event::Text("Dernier tramway".into()));
    h.run();
    clic(&mut h, "Enregistrer");
    assert!(
        h.query_by_label("Déjà présente. Autre œuvre ? Précise l'année.")
            .is_some()
    );
    h.event(egui::Event::Text("x".into()));
    h.get_by_role_and_label(egui::Role::TextInput, "TITRE *")
        .focus();
    h.run();
    touche(&mut h, Modifiers::NONE, Key::End);
    h.event(egui::Event::Text(" bis".into()));
    h.run();
    clic(&mut h, "Enregistrer");
    let l = sur_disque(&mut h);
    assert_eq!(l.len(), 7);
    assert!(l[0].title.ends_with(" bis"));
}

#[test]
fn ctrl_n_ouvre_et_echap_ferme_fenetre_puis_fiche() {
    let mut h = ouvrir("clavier");
    clic(&mut h, "Nuage de fer");
    touche(&mut h, Modifiers::COMMAND, Key::N);
    assert!(matches!(app(&mut h).fenetre, Some(Fenetre::Recherche(_))));
    touche(&mut h, Modifiers::NONE, Key::Escape);
    assert!(app(&mut h).fenetre.is_none());
    assert!(app(&mut h).selection.is_some());
    touche(&mut h, Modifiers::NONE, Key::Escape);
    assert!(app(&mut h).selection.is_none());
}

#[test]
fn petite_fenetre_ouvre_la_fiche_au_centre() {
    let mut h = ouvrir_taille("etroite", [800.0, 600.0]);
    clic(&mut h, "Nuage de fer");
    assert!(h.query_by_label("Fermer la fiche").is_some());
    touche(&mut h, Modifiers::NONE, Key::Escape);
    assert!(app(&mut h).selection.is_none());
}

#[test]
fn export_puis_import() {
    let mut h = ouvrir("export");
    let copie = app(&mut h).stockage.chemin().with_file_name("copie.json");
    app(&mut h).exporter(&copie);
    assert_eq!(message(&mut h), "6 œuvres exportées");
    app(&mut h).importer(&copie);
    assert_eq!(message(&mut h), "Aucune nouvelle œuvre à importer");
    let phare = trouver(&exemples(), "f1");
    app(&mut h).supprimer(&phare);
    app(&mut h).importer(&copie);
    assert_eq!(message(&mut h), "1 œuvre importée");
    assert_eq!(sur_disque(&mut h).len(), 6);
    std::fs::write(&copie, "pas du JSON").unwrap();
    app(&mut h).importer(&copie);
    assert!(message(&mut h).starts_with("Import impossible"));
    assert_eq!(sur_disque(&mut h).len(), 6);
}

#[test]
fn un_changement_fait_ailleurs_n_est_pas_ecrase() {
    let mut h = ouvrir("ailleurs");
    let mut ailleurs = exemples();
    ailleurs.push(oeuvre(
        "x1",
        Categorie::Jeu,
        "Ajouté ailleurs",
        Etat::AFaire,
        1,
    ));
    app(&mut h).stockage.enregistrer(&ailleurs).unwrap();
    let phare = trouver(&exemples(), "f1");
    assert!(!app(&mut h).supprimer(&phare));
    assert_eq!(sur_disque(&mut h).len(), 7);
    assert_eq!(app(&mut h).oeuvres.len(), 7);
}

#[test]
fn un_fichier_illisible_n_est_jamais_modifie() {
    let chemin = dossier("illisible").join("opus-data.json");
    std::fs::write(&chemin, "[{ abîmé").unwrap();
    let mut h = ouvrir_fichier(chemin.clone(), [1400.0, 900.0]);
    assert!(h.query_by_label("Ta bibliothèque est illisible").is_some());
    touche(&mut h, Modifiers::COMMAND, Key::N);
    assert!(app(&mut h).fenetre.is_none());
    assert_eq!(std::fs::read_to_string(&chemin).unwrap(), "[{ abîmé");
}

#[test]
fn bibliotheque_vide_invite_a_ajouter() {
    let h = ouvrir_fichier(dossier("vide").join("opus-data.json"), [1400.0, 900.0]);
    assert!(h.query_by_label("Rien à afficher").is_some());
}

/// Images des écrans dans `target/captures`, à regarder : `cargo test captures -- --ignored`.
#[test]
#[ignore = "produit des images"]
fn captures() {
    let sortie = PathBuf::from("target/captures");
    std::fs::create_dir_all(&sortie).unwrap();
    let garder = |h: &mut Essai, nom: &str| {
        h.run();
        // Le banc d'essai ajoute une marge blanche de 8 points.
        let image = h.render().unwrap();
        let (l, h) = (image.width() - 16, image.height() - 16);
        let utile = image::imageops::crop_imm(&image, 8, 8, l, h).to_image();
        utile.save(sortie.join(nom)).unwrap();
    };
    let mut h = ouvrir("captures");
    garder(&mut h, "1-liste.png");
    clic(&mut h, "Le Phare immobile");
    garder(&mut h, "2-fiche.png");
    clic(&mut h, "Modifier");
    garder(&mut h, "3-formulaire.png");
    touche(&mut h, Modifiers::NONE, Key::Escape);
    clic(&mut h, "Supprimer");
    garder(&mut h, "4-suppression.png");
    touche(&mut h, Modifiers::NONE, Key::Escape);
    let l = ["Le Phare immobile", "Marée basse", "Vent debout"].map(resultat);
    avec_reponse(&mut h, Ok(l.to_vec()));
    clic(&mut h, "Marée basse");
    garder(&mut h, "5-recherche.png");
    clic(&mut h, "Ajouter la sélection (1)");
    garder(&mut h, "6-message.png");
    let mut h = ouvrir_taille("captures-petit", [800.0, 600.0]);
    clic(&mut h, "Films");
    garder(&mut h, "7-petite.png");
    clic(&mut h, "Le Phare immobile");
    garder(&mut h, "8-petite-fiche.png");
    let mut h = ouvrir_taille("captures-moyen", [1050.0, 700.0]);
    clic(&mut h, "Le Phare immobile");
    garder(&mut h, "9-moyenne.png");
}

/// Du titre tapé à l'œuvre enregistrée, avec le vrai service : `cargo test recherche_reelle -- --ignored`.
#[test]
#[ignore = "interroge TVMaze"]
fn recherche_reelle() {
    let mut h = ouvrir("reelle");
    // La fenêtre d'ajout reprend la catégorie filtrée.
    clic(&mut h, "Séries");
    touche(&mut h, Modifiers::COMMAND, Key::N);
    h.get_by_role_and_label(egui::Role::TextInput, "TITRE À RECHERCHER")
        .focus();
    h.run();
    h.event(egui::Event::Text("dark".into()));
    h.run();
    h.key_press(Key::Enter);
    for _ in 0..100 {
        h.step();
        if h.query_by_label("Tout sélectionner").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    // La fenêtre se recentre quand les résultats l'agrandissent.
    h.run();
    clic(&mut h, "Tout sélectionner");
    std::thread::sleep(Duration::from_secs(3));
    h.run();
    std::fs::create_dir_all("target/captures").unwrap();
    let image = h.render().unwrap();
    image.save("target/captures/recherche-reelle.png").unwrap();
    clic(&mut h, "Ajouter la sélection (5)");
    let l = sur_disque(&mut h);
    assert!(l.iter().any(|o| o.title == "Dark" && o.cover.is_some()));
    // Les deux « Dark Matter » (2015 et 2024) sont gardées.
    assert_eq!(l.len(), 11);
}
