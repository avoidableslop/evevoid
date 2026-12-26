//! The lit layer: what makes a page read like eve.xcy.cx's own while it is still drawn in a xcyOS theme.
//!
//! The web app lights its data on a true black floor: the surfaces step up from zero in small neutral steps, the edges are hairlines, and
//! each domain (market, industry, intel, war room…) has one colour that every armed, hovered and chosen thing reads. oxcyde's themes lift
//! their graphite further from black and tint it with the accent, which on a data page reads as grey and heavy. So the surfaces are pulled
//! towards black ([`lit`]) and the accent is the page's own colour ([`for_domain`]); the theme's other colours (text, ok, warn, err) stay
//! as they are. Light themes keep their surfaces: there is no black floor to light a page on.

use evo_theme::{C, Look, Settings, Theme};

/// which part of eve a page belongs to; it picks the colour of the page
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Domain {
    /// the home screen, the look page and the xcyOS page: the theme's own accent
    #[default]
    Home,
    Ops,
    Market,
    Industry,
    Intel,
    War,
    You,
}

/// the colour of a domain, taken from the theme so that every theme keeps its own air: the functional green of the market, the amber of
/// industry, a violet for intel, a coral for the war room, the theme's own accent for home and navigation
pub fn colour(t: &Theme, d: Domain) -> C {
    match d {
        Domain::Home | Domain::Ops => t.red,
        Domain::Market => t.ok.lerp(t.red, 0.18),
        Domain::Industry => t.warn.lerp(t.red, 0.12),
        Domain::Intel => C::hex(0xd96ad9).lerp(t.red, 0.2),
        Domain::War => C::hex(0xff7b54).lerp(t.red, 0.15),
        Domain::You => t.ok.lerp(t.text_dim, 0.3),
    }
}

/// the accent a page of this domain is drawn with as `#rrggbb`; `None` keeps the theme's accent
pub fn tint(base: &Look, d: Domain) -> Option<u32> {
    match d {
        Domain::Home | Domain::Ops => None,
        _ => Some(colour(&base.theme, d).0 & 0x00ff_ffff),
    }
}

/// the look of a page of this domain: the settings with the domain's accent, then the surfaces pulled towards black
pub fn for_domain(settings: &Settings, base: &Look, d: Domain) -> Look {
    let look = match tint(base, d) {
        Some(hex) if settings.accent.is_none() || d != Domain::Ops => Look::build(&Settings { accent: Some(hex), ..settings.clone() }, None),
        _ => base.clone(),
    };
    lit(&look)
}

/// how far each surface of a dark theme is pulled towards black (1 keeps it). The steps keep their order and their gaps shrink, the way
/// the web app's `#000 · #060606 · #131313` do, so a panel is told from the floor by its edge and its tint and not by being grey.
const FLOOR: f32 = 0.22;
const PANEL: f32 = 0.50;
const SURFACE: f32 = 0.55;
const SURFACE_HI: f32 = 0.78;
const CODE: f32 = 0.40;
const EDGE: f32 = 0.80;

/// the same look with its surfaces on a black floor (a light theme is returned as it is)
pub fn lit(look: &Look) -> Look {
    if look.light {
        return look.clone();
    }
    let mut l = look.clone();
    pull(&mut l.theme);
    l
}

fn pull(t: &mut Theme) {
    let k = |c: C, keep: f32| c.lerp(C(c.0 & 0xff00_0000), 1.0 - keep);
    t.bg = k(t.bg, FLOOR);
    t.panel = k(t.panel, PANEL);
    t.surface = k(t.surface, SURFACE);
    t.surface_hi = k(t.surface_hi, SURFACE_HI);
    t.code_bg = k(t.code_bg, CODE);
    t.border = k(t.border, EDGE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_theme::Kind;

    fn look(pal: &str, light: bool) -> Look {
        Look::build(&Settings { palette: pal.into(), kind: Kind::Modern, ..Settings::default() }, Some(light))
    }

    fn luma(c: C) -> f32 {
        let (r, g, b) = c.rgbf();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    #[test]
    fn a_dark_floor_goes_towards_black_and_keeps_the_order_of_its_steps() {
        for pal in ["noir", "phosphor", "amber", "sakura", "ice"] {
            let (a, b) = (look(pal, false), lit(&look(pal, false)));
            let (ta, tb) = (&a.theme, &b.theme);
            assert!(luma(tb.bg) < luma(ta.bg) && luma(tb.panel) < luma(ta.panel) && luma(tb.surface) < luma(ta.surface), "{pal}");
            assert!(
                luma(tb.bg) <= luma(tb.panel) && luma(tb.panel) <= luma(tb.surface) && luma(tb.surface) <= luma(tb.surface_hi),
                "{pal}: the steps keep their order"
            );
            assert_eq!((tb.text, tb.red, tb.ok, tb.warn, tb.err), (ta.text, ta.red, ta.ok, ta.warn, ta.err), "{pal}: the colours that carry meaning stay");
        }
    }

    #[test]
    fn a_light_theme_keeps_its_surfaces() {
        let l = look("noir", true);
        assert_eq!(lit(&l), l);
    }

    #[test]
    fn home_and_ops_keep_the_themes_accent_and_the_other_domains_take_their_own() {
        let base = look("noir", false);
        let s = Settings::default();
        assert_eq!(tint(&base, Domain::Home), None);
        assert_eq!(tint(&base, Domain::Ops), None);
        let colours: Vec<u32> = [Domain::Market, Domain::Industry, Domain::Intel, Domain::War, Domain::You].iter().map(|d| tint(&base, *d).unwrap()).collect();
        let mut sorted = colours.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), colours.len(), "five domains, five colours");
        let market = for_domain(&s, &base, Domain::Market);
        assert_ne!(market.theme.red, base.theme.red, "the market page is not the accent of the theme");
        assert_eq!(for_domain(&s, &base, Domain::Home), lit(&base));
    }

    #[test]
    fn the_edges_stay_visible_against_the_floor_and_dim_a_little() {
        for pal in ["noir", "phosphor", "amber"] {
            let (a, b) = (look(pal, false), lit(&look(pal, false)));
            assert!(luma(b.theme.border) < luma(a.theme.border), "{pal}: the edge is pulled a little");
            // not so far that a panel dissolves into the floor: the edge still stands well clear of the black
            assert!(luma(b.theme.border) > luma(a.theme.border) * 0.6, "{pal}: but only a little");
            assert!(luma(b.theme.border) > luma(b.theme.panel), "{pal}: and stays brighter than the panel it frames");
        }
    }

    #[test]
    fn each_domain_reads_as_its_own_hue() {
        let t = look("noir", false).theme;
        let hue = |d: Domain| colour(&t, d).rgbf();
        let (mr, mg, mb) = hue(Domain::Market);
        assert!(mg > mr && mg > mb, "the market is green");
        let (ir, ig, ib) = hue(Domain::Industry);
        assert!(ir > ig && ig > ib, "industry is amber: red over green over blue");
        let (xr, xg, xb) = hue(Domain::Intel);
        assert!(xr > xg && xb > xg, "intel is violet: green is its weakest");
        let (wr, wg, wb) = hue(Domain::War);
        assert!(wr > wg && wg > wb, "war is a warm coral");
        let (yr, yg, yb) = hue(Domain::You);
        assert!(yg > yr && yg > yb, "you is a soft green");
    }
}
