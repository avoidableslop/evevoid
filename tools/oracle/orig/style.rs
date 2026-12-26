// How styles differ besides colours; every program draws through pxbox, gauge, notched and the Ui parts, so a style reaches all of them.
use std::sync::atomic::{AtomicU32, Ordering};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corners {
    Notch,
    Round,
    Square,
}
impl Corners {
    const ALL: [Corners; 3] = [Corners::Notch, Corners::Round, Corners::Square];
    pub fn from_id(s: &str) -> Option<Corners> {
        ["notch", "round", "square"].iter().position(|x| *x == s).map(|i| Corners::ALL[i])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shadow {
    Hard,
    Soft,
    Off,
}
impl Shadow {
    const ALL: [Shadow; 3] = [Shadow::Hard, Shadow::Soft, Shadow::Off];
    pub fn from_id(s: &str) -> Option<Shadow> {
        ["hard", "soft", "off", "none"].iter().position(|x| *x == s).map(|i| Shadow::ALL[i.min(2)])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Pixel,
    Terminal, // square lines, [x] boxes, inverse selection, one mono font
    Modern,   // the site's look: hairlines, brackets in the corners, tinted selection, mono labels
    Plain,    // neutral, for the apps outside oxcyde
}
/// the styles a person picks: `preset`, name, what it is
pub const STYLES: [(&str, &str, &str); 3] =
    [("modern", "современный", "тонкие линии, стекло"), ("terminal", "терминал", "рамки, моно-шрифт"), ("pixel", "пиксельный", "ступенчатые углы")];
impl Kind {
    const ALL: [Kind; 4] = [Kind::Pixel, Kind::Terminal, Kind::Modern, Kind::Plain];
    /// the family of a style whose font was not chosen; "": Tiny5
    pub fn font(self) -> &'static str {
        ["", "Geist Mono", "Geist", "sans"][self as usize]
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
    pub const PLAIN: Style = Style { kind: Kind::Plain, corners: Corners::Round, radius: 8, shadow: Shadow::Soft, bevel: false, cells: false, smooth: true };
    /// a `preset` of the settings; "xcywm" and an unknown one are the pixel look files before the styles meant
    pub fn of(preset: &str) -> Style {
        match preset {
            "terminal" => Style::TERMINAL,
            "modern" => Style::MODERN,
            "plain" => Style::PLAIN,
            _ => Style::PIXEL,
        }
    }
    fn pack(self) -> u32 {
        self.corners as u32
            | (self.shadow as u32) << 2
            | (self.bevel as u32) << 4
            | (self.cells as u32) << 5
            | (self.smooth as u32) << 6
            | (self.radius as u32) << 8
            | (self.kind as u32) << 16
    }
    fn unpack(v: u32) -> Style {
        Style {
            kind: Kind::ALL[(v >> 16 & 3) as usize],
            corners: Corners::ALL[(v & 3) as usize % 3],
            shadow: Shadow::ALL[(v >> 2 & 3) as usize % 3],
            bevel: v >> 4 & 1 == 1,
            cells: v >> 5 & 1 == 1,
            smooth: v >> 6 & 1 == 1,
            radius: (v >> 8 & 255) as u8,
        }
    }
}
static STYLE: AtomicU32 = AtomicU32::new(0x30); // PIXEL until set, for shots and tests without settings (bevel | cells: 1 << 4 | 1 << 5)
pub fn set(s: Style) {
    STYLE.store(s.pack(), Ordering::Relaxed);
}
pub fn current() -> Style {
    Style::unpack(STYLE.load(Ordering::Relaxed))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pack_is_lossless_and_the_static_starts_as_pixel() {
        assert_eq!(Style::PIXEL.pack(), 0x30);
        for s in [Style::PIXEL, Style::TERMINAL, Style::MODERN, Style { radius: 255, bevel: true, ..Style::PLAIN }] {
            assert_eq!(Style::unpack(s.pack()), s);
        }
    }
}
