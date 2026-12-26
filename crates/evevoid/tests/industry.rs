//! The industry desk, drawn and used: pictures of it in the three styles, for a ship and for a reaction, with nothing to read, with ESI's
//! lists missing and with ESI down; and what a click on its controls does. Everything it reads is the stand-in of `common` (Jita's books
//! made up from each type's number), so no price on these pictures is a price in the game.

mod common;

use egui_kittest::{Harness, SnapshotResults, kittest::Queryable};
use evevoid::{App, View, app::Options, desk::feed::Feed};
use evo_industry::{PriceSide, Sec};
use evo_theme::{Kind, Settings};

const SIZE: (f32, f32) = (1180.0, 1380.0);

fn industry(arg: &str) -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == "IND").expect("the industry module");
    View::Module(m, arg.into())
}

fn harness(kind: Kind, view: View, feed: Feed, size: (f32, f32)) -> Harness<'static, App> {
    let s = Settings { kind, palette: "noir".into(), light: Some(false), ..Settings::default() };
    let opts = Options {
        fixed: Some(s),
        view: Some(view),
        background: Some(false),
        clock: Some(evo_theme::backdrop::STILL_SECS),
        market: Some(feed),
        ..Options::default()
    };
    let app = App::new(&egui::Context::default(), opts);
    Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(1.0).wgpu().build_ui_state(|ui, app| app.show(ui), app)
}

#[test]
fn the_desk_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, industry("Rifter"), common::industry_feed(), SIZE);
        h.run();
        h.snapshot(format!("ind-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn a_reaction_has_no_efficiency_to_set_and_a_refinery_to_do_it_in() {
    let mut h = harness(Kind::Modern, industry("Fernite Carbide"), common::industry_feed(), (1180.0, 1160.0));
    h.run();
    assert_eq!(h.state().industry().controls().structure, "athanor", "a Raitaru cannot react: the refinery the page would start on");
    assert!(h.query_by_label("0").is_none() || h.get_all_by_label("10").count() == 0, "no ME cells on a reaction");
    h.snapshot("ind-reaction");
}

#[test]
fn the_controls_change_the_job() {
    let mut h = harness(Kind::Modern, industry("Rifter"), common::industry_feed(), SIZE);
    h.run();
    let c = h.state().industry().controls().clone();
    assert_eq!((c.runs, c.me, c.te, c.structure, c.side), (1, 10, 20, "raitaru", PriceSide::Buy), "the page's own start");
    h.get_by_label("Azbel").click();
    h.run();
    assert_eq!(h.state().industry().controls().structure, "azbel");
    h.get_by_label("Low-sec").click();
    h.run();
    assert_eq!(h.state().industry().controls().sec, Sec::Low);
    h.get_by_label("the asks").click();
    h.run();
    assert_eq!(h.state().industry().controls().side, PriceSide::Sell);
    h.snapshot("ind-azbel-low-asks");
}

#[test]
fn the_cheapest_systems_are_offered_and_one_click_takes_its_index() {
    let mut h = harness(Kind::Modern, industry("Rifter"), common::industry_feed(), SIZE);
    h.run();
    // Jita first, which the page starts on; the cheapest of the stand-in's eight is Hek's neighbour in the list
    assert_eq!(h.state().industry().controls().system, "Jita");
    let cheapest = evo_sde::Sde::get().system(30001161).expect("a system of the stand-in").name;
    h.get_by_label_contains(cheapest).click();
    h.run();
    assert_eq!(h.state().industry().controls().system, cheapest);
}

#[test]
fn a_name_that_is_not_a_product_gets_the_landing_page_and_a_click_opens_the_product() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, industry(""), common::industry_feed(), (960.0, 700.0));
    h.run();
    h.snapshot("ind-landing");
    r.extend_harness(&mut h);
    h.get_by_label("Drake").click();
    h.run();
    match h.state().view() {
        View::Module(m, arg) => assert_eq!((m.code, arg.as_str()), ("IND", "Drake")),
        v => panic!("not the industry desk: {v:?}"),
    }
    let mut h = harness(Kind::Modern, industry("Zzzqx not an item"), common::industry_feed(), (960.0, 700.0));
    h.run();
    h.snapshot("ind-unknown");
    r.extend_harness(&mut h);
    // an item no blueprint makes: the Tritanium of the game's own files is mined, not built
    let mut h = harness(Kind::Modern, industry("Tritanium"), common::industry_feed(), (960.0, 500.0));
    h.run();
    h.snapshot("ind-not-built");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn without_the_adjusted_prices_there_is_no_install_cost_and_so_no_profit() {
    let mut h = harness(Kind::Modern, industry("Rifter"), common::industry_feed_without_lists(), SIZE);
    h.run();
    h.snapshot("ind-no-lists");
}

#[test]
fn with_esi_down_the_page_says_why_and_shows_no_prices() {
    let mut h = harness(Kind::Modern, industry("Rifter"), common::down_feed(), (1180.0, 900.0));
    h.run();
    h.snapshot("ind-down");
}
