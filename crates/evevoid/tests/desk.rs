//! The market desk, drawn and used: pictures of it in the three styles, at a hub, with nothing to read, and with ESI down; and what a click
//! on it does. Everything it reads is the sample of `common` (eve's mock ESI), so no price on these pictures is a price in the game.

mod common;

use egui_kittest::{Harness, SnapshotResults, kittest::Queryable};
use evevoid::{App, View, app::Options};
use evo_theme::{Kind, Settings};

const SIZE: (f32, f32) = (1180.0, 1720.0);

fn market(arg: &str) -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == "MKT").expect("the market module");
    View::Module(m, arg.into())
}

fn harness(kind: Kind, view: View, down: bool, size: (f32, f32)) -> Harness<'static, App> {
    let s = Settings { kind, palette: "noir".into(), light: Some(false), ..Settings::default() };
    let opts = Options {
        fixed: Some(s),
        view: Some(view),
        background: Some(false),
        clock: Some(evo_theme::backdrop::STILL_SECS),
        market: Some(if down { common::down_feed() } else { common::sample_feed() }),
        ..Options::default()
    };
    let app = App::new(&egui::Context::default(), opts);
    Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(1.0).wgpu().build_ui_state(|ui, app| app.show(ui), app)
}

#[test]
fn the_desk_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, market("Tritanium"), false, SIZE);
        h.run();
        h.snapshot(format!("desk-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn a_hub_tab_shows_that_hubs_book_and_the_matrix_row_does_too() {
    let mut h = harness(Kind::Modern, market("Pyerite"), false, SIZE);
    h.run();
    assert_eq!(h.state().desk().hub(), 0, "Jita first");
    h.get_by_label("Amarr").click();
    h.run();
    assert_eq!(h.state().desk().hub(), 1);
    h.snapshot("desk-amarr");
    h.get_by_label("Hek").click();
    h.run();
    assert_eq!(h.state().desk().hub(), 4);
}

#[test]
fn lanes_are_listed_best_first_when_hubs_pay() {
    let mut h = harness(Kind::Modern, market("Pyerite"), false, SIZE);
    h.run();
    h.snapshot("desk-lanes");
}

#[test]
fn an_item_without_a_name_gets_a_landing_page_and_a_click_opens_the_item() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, market(""), false, (960.0, 700.0));
    h.run();
    h.snapshot("desk-landing");
    r.extend_harness(&mut h);
    h.get_by_label("Tritanium").click();
    h.run();
    match h.state().view() {
        View::Module(m, arg) => assert_eq!((m.code, arg.as_str()), ("MKT", "Tritanium")),
        v => panic!("not the market: {v:?}"),
    }
    r.unwrap();
}

#[test]
fn an_unknown_name_says_so_and_an_item_that_is_not_sold_has_no_book() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, market("Zzzqx not an item"), false, (960.0, 700.0));
    h.run();
    h.snapshot("desk-unknown");
    r.extend_harness(&mut h);
    // a type with no market group: the Tritanium of the game's own files is sold, a ship wreck is not
    let sde = evo_sde::Sde::get();
    let unsold = sde
        .types()
        .iter()
        .find(|t| !t.marketable() && t.name.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') && sde.resolve(t.name).is_some_and(|x| x.id == t.id))
        .expect("an item that is not sold");
    let mut h = harness(Kind::Modern, market(unsold.name), false, (960.0, 700.0));
    h.run();
    h.snapshot("desk-not-sold");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn with_esi_down_the_page_says_why_and_shows_no_prices() {
    let mut h = harness(Kind::Modern, market("Tritanium"), true, (960.0, 600.0));
    h.run();
    h.snapshot("desk-down");
}

#[test]
fn the_sample_has_lanes_for_pyerite_and_none_for_tritanium() {
    use evevoid::desk::model;
    let feed = common::sample_feed();
    let lanes = |ty: u32| {
        let books: Vec<_> =
            evo_sde::hubs::HUBS.iter().map(|h| feed.book(h.region_id, ty).data.map(|b| model::walkable(&b.orders, Some(h.station_id)))).collect();
        model::lanes(&books, &evo_market::fees_for(&evo_market::DEFAULT_FEE_PROFILE))
    };
    assert!(lanes(34).is_empty(), "the pictures of Tritanium show the empty lanes panel");
    let py = lanes(35);
    assert_eq!(py.len(), 6, "and those of Pyerite show a full one");
    assert!(py.windows(2).all(|w| w[0].walk.net >= w[1].walk.net), "best lane first");
}
