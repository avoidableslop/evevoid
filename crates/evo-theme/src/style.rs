// Ported from xcywm-px (oxcyde, MIT): `shell/px/src/style.rs`. How styles differ besides colours; every widget draws through the skin's
// `pxbox`, `gauge` and `notched`, so a style reaches all of them. Changed: no process-wide current style (a `Look` carries it) and no
// neutral `plain` kind, because evevoid has the three styles of xcysh; a file that asks for `plain` gets `modern`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corners {
    Notch,
    Round,
    Square,
}
impl Corners {
    pub fn from_id(s: &str) -> Option<Corners> {
        match s {
            "notch" => Some(Corners::Notch),
            "round" => Some(Corners::Round),
            "square" => Some(Corners::Square),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shadow {
    Hard,
    Soft,
    Off,
}
impl Shadow {
    pub fn from_id(s: &str) -> Option<Shadow> {
        match s {
            "hard" => Some(Shadow::Hard),
            "soft" => Some(Shadow::Soft),
            "off" | "none" => Some(Shadow::Off),
            _ => None,
        }
    }
}

/// the three voices a person picks between
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Pixel,
    /// square lines, `[x]` boxes, inverse selection, one mono font
    Terminal,
    /// the site's look: hairlines, brackets in the corners, tinted selection, mono labels
    Modern,
}
impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Modern, Kind::Terminal, Kind::Pixel];
    /// the `preset` of style.json
    pub fn id(self) -> &'static str {
        match self {
            Kind::Pixel => "pixel",
            Kind::Terminal => "terminal",
            Kind::Modern => "modern",
        }
    }
    /// what the picker says about each style
    pub fn about(self) -> &'static str {
        match self {
            Kind::Modern => "fine lines, glass, corner marks",
            Kind::Terminal => "frames, mono type, [x] boxes",
            Kind::Pixel => "stepped corners, hard cells",
        }
    }
    pub fn from_id(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == s)
    }
    /// the family of a style whose font was not chosen
    pub fn font(self) -> &'static str {
        match self {
            Kind::Pixel => "Tiny5",
            Kind::Terminal => "Geist Mono",
            Kind::Modern => "Geist",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub kind: Kind,
    pub corners: Corners,
    pub radius: u8, // Round only
    pub shadow: Shadow,
    pub bevel: bool,
    pub cells: bool, // else a solid bar
    pub smooth: bool,
}
impl Style {
    pub const PIXEL: Style = Style { kind: Kind::Pixel, corners: Corners::Notch, radius: 0, shadow: Shadow::Hard, bevel: true, cells: true, smooth: false };
    pub const TERMINAL: Style =
        Style { kind: Kind::Terminal, corners: Corners::Square, radius: 0, shadow: Shadow::Off, bevel: false, cells: true, smooth: true };
    pub const MODERN: Style = Style { kind: Kind::Modern, corners: Corners::Square, radius: 0, shadow: Shadow::Soft, bevel: false, cells: false, smooth: true };
    /// a `preset` of the settings; "xcywm" and an unknown one are the pixel look files before the styles meant, "plain" is the neutral look
    /// of oxcyde's other programs, which evevoid draws as `modern`
    pub fn of(preset: &str) -> Style {
        match preset {
            "terminal" => Style::TERMINAL,
            "modern" | "plain" => Style::MODERN,
            _ => Style::PIXEL,
        }
    }
    pub fn of_kind(kind: Kind) -> Style {
        match kind {
            Kind::Pixel => Style::PIXEL,
            Kind::Terminal => Style::TERMINAL,
            Kind::Modern => Style::MODERN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_kind_round_trips_through_its_id_and_its_preset() {
        for k in Kind::ALL {
            assert_eq!(Kind::from_id(k.id()), Some(k));
            assert_eq!(Style::of(k.id()).kind, k);
            assert_eq!(Style::of_kind(k).kind, k);
        }
        assert_eq!(Style::of("xcywm").kind, Kind::Pixel, "the name files had before the styles");
        assert_eq!(Style::of("plain").kind, Kind::Modern, "oxcyde's neutral look is drawn as modern here");
    }
}
