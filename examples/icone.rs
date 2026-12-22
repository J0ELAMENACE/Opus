//! Refait `assets/icone.ico` depuis `assets/icone.svg` : `cargo run --example icone`.

use resvg::{tiny_skia, usvg};

const TAILLES: [u32; 6] = [16, 24, 32, 48, 64, 256];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arbre = usvg::Tree::from_data(
        include_bytes!("../assets/icone.svg"),
        &usvg::Options::default(),
    )?;
    // Format ICO : un en-tête, une entrée de 16 octets par taille, puis les PNG.
    let mut entete = vec![0, 0, 1, 0, TAILLES.len() as u8, 0];
    let mut images = Vec::new();
    for t in TAILLES {
        let mut p = tiny_skia::Pixmap::new(t, t).ok_or("taille nulle")?;
        let echelle = t as f32 / arbre.size().width();
        let agrandir = tiny_skia::Transform::from_scale(echelle, echelle);
        resvg::render(&arbre, agrandir, &mut p.as_mut());
        let rgba: Vec<u8> = p
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_raw(t, t, rgba)
            .ok_or("image incomplète")?
            .write_to(&mut png, image::ImageFormat::Png)?;
        let png = png.into_inner();
        // 256 s'écrit 0.
        let cote = t as u8;
        entete.extend([cote, cote, 0, 0, 1, 0, 32, 0]);
        entete.extend((png.len() as u32).to_le_bytes());
        entete.extend((6 + 16 * TAILLES.len() as u32 + images.len() as u32).to_le_bytes());
        images.extend(png);
    }
    entete.extend(images);
    std::fs::write("assets/icone.ico", entete)?;
    Ok(())
}
