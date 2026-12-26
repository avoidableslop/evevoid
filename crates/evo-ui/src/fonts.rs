//! The type of the three styles, bundled in the binary so a picture looks the same on every machine (all four faces are SIL OFL 1.1; their
//! licences are in `assets/fonts`). Tiny5 is drawn on its own pixel grid for the pixel style; Geist and Geist Mono carry the modern and
//! terminal styles; Doto is the dot-matrix of big figures; Noto Sans is the plain sans and the fallback for every letter the others lack.

use std::sync::Arc;

use egui::{Context, FontData, FontDefinitions, FontFamily, FontId};
use evo_theme::Kind;

static TINY5: &[u8] = include_bytes!("../assets/fonts/Tiny5.ttf");
static GEIST: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
static GEIST_MONO: &[u8] = include_bytes!("../assets/fonts/GeistMono-Regular.ttf");
static DOTO: &[u8] = include_bytes!("../assets/fonts/Doto.ttf");
static NOTO: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");

pub fn tiny5() -> FontFamily {
    FontFamily::Name("tiny5".into())
}
pub fn geist() -> FontFamily {
    FontFamily::Name("geist".into())
}
pub fn geist_mono() -> FontFamily {
    FontFamily::Name("geist-mono".into())
}
pub fn doto() -> FontFamily {
    FontFamily::Name("doto".into())
}

pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [("tiny5", TINY5), ("geist", GEIST), ("geist-mono", GEIST_MONO), ("doto", DOTO), ("noto", NOTO)] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // what egui ships (emoji, symbols) stays behind ours as the fallback
    let tail: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with_tail = |first: &str| std::iter::once(first.to_string()).chain(tail.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, with_tail("noto"));
    fonts.families.insert(FontFamily::Monospace, with_tail("geist-mono"));
    fonts.families.insert(tiny5(), ["tiny5", "noto"].iter().map(|s| s.to_string()).chain(tail.iter().cloned()).collect());
    fonts.families.insert(geist(), with_tail("geist").into_iter().chain(["noto".to_string()]).collect());
    fonts.families.insert(geist_mono(), with_tail("geist-mono").into_iter().chain(["noto".to_string()]).collect());
    fonts.families.insert(doto(), with_tail("doto").into_iter().chain(["noto".to_string()]).collect());
    fonts
}

pub fn install(ctx: &Context) {
    ctx.set_fonts(definitions());
}

/// the sizes of one style's type, in logical pixels. Non-pixel faces are sized to Tiny5's capital height (0.625 em at 16 px: 10 px) so that
/// layouts hold when the style changes: Geist's capitals are 0.71 em, so 14 px.
#[derive(Clone, Debug, PartialEq)]
pub struct Faces {
    pub body: FontId,
    pub small: FontId,
    /// spaced capitals in modern; the body face elsewhere
    pub label: FontId,
    pub head: FontId,
    /// big figures: dot-matrix in modern and terminal, the pixel face in pixel
    pub figure: FontId,
    pub mono: FontId,
    /// the smallest letter: the label over a figure, the ordinal of a card
    pub micro: FontId,
    /// a figure that stands alone (a KPI)
    pub value: FontId,
}

pub fn faces(kind: Kind) -> Faces {
    match kind {
        Kind::Pixel => Faces {
            body: FontId::new(16.0, tiny5()),
            small: FontId::new(16.0, tiny5()),
            label: FontId::new(16.0, tiny5()),
            head: FontId::new(24.0, tiny5()),
            figure: FontId::new(32.0, tiny5()),
            mono: FontId::new(16.0, tiny5()),
            micro: FontId::new(16.0, tiny5()),
            value: FontId::new(24.0, tiny5()),
        },
        Kind::Terminal => Faces {
            body: FontId::new(14.0, geist_mono()),
            small: FontId::new(12.0, geist_mono()),
            label: FontId::new(14.0, geist_mono()),
            head: FontId::new(20.0, geist_mono()),
            figure: FontId::new(34.0, doto()),
            mono: FontId::new(14.0, geist_mono()),
            micro: FontId::new(11.0, geist_mono()),
            value: FontId::new(22.0, geist_mono()),
        },
        Kind::Modern => Faces {
            body: FontId::new(14.0, geist()),
            small: FontId::new(12.0, geist()),
            label: FontId::new(12.0, geist_mono()),
            head: FontId::new(22.0, geist()),
            figure: FontId::new(34.0, doto()),
            mono: FontId::new(13.0, geist_mono()),
            micro: FontId::new(11.0, geist_mono()),
            value: FontId::new(22.0, geist_mono()),
        },
    }
}
