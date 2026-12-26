//! The fittings desk, drawn and used: pictures of a fit worked out in the three styles, of a fit that asks for more than its hull has, of
//! one with fighters and one with names the game's data does not know, of the empty page and of a paste that is no fit; and what a click on
//! its buttons and its headers does. Every fit here is written out in the test: the figures are the engine's, and no fit is anyone's.

use egui_kittest::{Harness, SnapshotResults, kittest::Queryable};
use evevoid::fit::model::{EXAMPLES, HINT, WeaponCol};
use evevoid::grid::Dir;
use evevoid::{App, View, app::Options};
use evo_theme::{Kind, Settings};

const SIZE: (f32, f32) = (1240.0, 1500.0);

fn module() -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == "FIT").expect("the fit module");
    View::Module(m, String::new())
}

fn harness(kind: Kind, text: Option<&str>, size: (f32, f32)) -> Harness<'static, App> {
    let s = Settings { kind, palette: "noir".into(), light: Some(false), ..Settings::default() };
    let opts = Options { fixed: Some(s), view: Some(module()), background: Some(false), clock: Some(evo_theme::backdrop::STILL_SECS), ..Options::default() };
    let mut app = App::new(&egui::Context::default(), opts);
    if let Some(t) = text {
        app.fit_mut().set_text(t);
        app.fit_mut().analyse();
    }
    Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(1.0).wgpu().build_ui_state(|ui, app| app.show(ui), app)
}

/// a battleship's fit that does not fit: pulse lasers it has not the grid for, and a name the game does not know
const TOO_MUCH: &str = "[Megathron, too much]\nDamage Control II\nSuper Imaginary Module Mk 9\n\n10MN Afterburner II\n\n\
Mega Pulse Laser II, Multifrequency L\nMega Pulse Laser II, Multifrequency L\nMega Pulse Laser II, Multifrequency L\nMega Pulse Laser II, Multifrequency L\n\
Mega Pulse Laser II, Multifrequency L\nMega Pulse Laser II, Multifrequency L\nMega Pulse Laser II, Multifrequency L\nMega Pulse Laser II, Multifrequency L";

/// a carrier with a squadron of each class
const FIGHTERS: &str = "[Nidhoggur, fighters]\nDamage Control II\n\n\n\nTemplar II x9\nDragonfly II x9\nSiren II x6\nScarab II x6";

#[test]
fn a_fit_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, Some(EXAMPLES[0]), SIZE);
        h.run();
        h.snapshot(format!("fit-rifter-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn a_shield_tank_with_drones_and_missiles_and_a_battleship_on_sentries() {
    let mut r = SnapshotResults::new();
    for (i, name) in [(1, "drake"), (2, "dominix")] {
        let mut h = harness(Kind::Modern, Some(EXAMPLES[i]), SIZE);
        h.run();
        h.snapshot(format!("fit-{name}"));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn a_fit_that_asks_for_more_than_its_hull_has_shows_the_resource_red_and_names_what_it_left_out() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, Some(TOO_MUCH), SIZE);
    h.run();
    assert!(h.query_by_label_contains("powergrid: ").is_some(), "the grid is on the page");
    assert!(h.query_all_by_label_contains(", over").count() >= 2, "the grid and the slots say they are over");
    assert!(h.state().fit().report().is_some_and(|r| r.unknown == ["Super Imaginary Module Mk 9"]));
    h.snapshot("fit-too-much");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn fighters_are_weapons_of_their_own_with_squadron_tubes() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, Some(FIGHTERS), (1240.0, 1700.0));
    h.run();
    let rep = h.state().fit().report().expect("a fit");
    assert!(rep.weapons.len() >= 4, "{} abilities", rep.weapons.len());
    assert!(rep.bars.iter().any(|b| b.label == "fighter tubes"));
    h.snapshot("fit-fighters");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn a_narrow_window_puts_the_panels_in_one_column() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, Some(EXAMPLES[1]), (860.0, 2300.0));
    h.run();
    assert!(h.query_by_label_contains("powergrid: ").is_some());
    h.snapshot("fit-narrow");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn the_empty_page_and_a_paste_that_is_no_fit_say_what_to_do() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, None, (1240.0, 560.0));
        h.run();
        assert!(h.state().fit().report().is_none() && h.state().fit().error().is_none());
        h.snapshot(format!("fit-empty-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    let mut h = harness(Kind::Modern, Some("Damage Control II\n5MN Microwarpdrive II"), (1240.0, 560.0));
    h.run();
    assert_eq!(h.state().fit().error(), Some("that is not an EFT fit: its first line must read [Ship, fit name]"));
    h.snapshot("fit-no-fit");
    r.extend_harness(&mut h);
    let mut h = harness(Kind::Modern, Some("[Tritanium, nothing]"), (1240.0, 560.0));
    h.run();
    assert_eq!(h.state().fit().error(), Some("\"Tritanium\" is not a ship the game's data knows"));
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn the_buttons_analyse_try_an_example_and_clear() {
    let mut h = harness(Kind::Modern, None, (1240.0, 900.0));
    h.run();
    assert_eq!(h.state().fit().analysed(), 0);
    h.state_mut().fit_mut().set_text(EXAMPLES[1]);
    h.run();
    assert_eq!(h.state().fit().analysed(), 0, "typing does not work the fit out: the button does");
    h.get_by_label("analyse").click();
    h.run();
    assert_eq!(h.state().fit().analysed(), 1);
    assert_eq!(h.state().fit().report().map(|r| r.ship.as_str()), Some("Drake"));
    h.run();
    h.run();
    assert_eq!(h.state().fit().analysed(), 1, "once for the paste, not once a frame");
    // the example button writes the examples in turn and works each one out
    h.get_by_label("example").click();
    h.run();
    assert_eq!((h.state().fit().text(), h.state().fit().analysed()), (EXAMPLES[0], 2));
    h.get_by_label("example").click();
    h.run();
    assert_eq!(h.state().fit().text(), EXAMPLES[1]);
    h.get_by_label("example").click();
    h.run();
    h.get_by_label("example").click();
    h.run();
    assert_eq!(h.state().fit().text(), EXAMPLES[0], "and round again");
    h.get_by_label("clear").click();
    h.run();
    assert!(h.state().fit().text().is_empty() && h.state().fit().report().is_none() && h.state().fit().error().is_none());
    assert!(h.get_all_by_label_contains("paste a fit").count() >= 1);
    let _ = HINT;
}

#[test]
fn a_click_on_a_column_orders_the_weapons_by_it_and_a_second_turns_it_over() {
    let mut h = harness(Kind::Modern, Some(EXAMPLES[1]), SIZE);
    h.run();
    assert_eq!(h.state().fit().order().0, Some((WeaponCol::Dps, Dir::Down)), "the weapons that do the most come first");
    h.get_by_label("weapon").click();
    h.run();
    assert_eq!(h.state().fit().order().0, Some((WeaponCol::Name, Dir::Up)), "words start A to Z");
    h.get_by_label("weapon").click();
    h.run();
    assert_eq!(h.state().fit().order().0, Some((WeaponCol::Name, Dir::Down)));
    h.get_by_label("volley").click();
    h.run();
    assert_eq!(h.state().fit().order().0, Some((WeaponCol::Volley, Dir::Down)), "numbers start with the most");
}

#[test]
fn the_figures_are_on_the_page_for_a_reader_who_cannot_see_the_bars() {
    let mut h = harness(Kind::Modern, Some(EXAMPLES[0]), SIZE);
    h.run();
    for label in ["cpu: ", "powergrid: ", "dps: ", "effective hp: ", "capacitor: ", "max speed: ", "scan resolution: ", "shield: ", "armor: ", "hull: "] {
        assert!(h.query_by_label_contains(label).is_some(), "{label:?} is on the page");
    }
}
