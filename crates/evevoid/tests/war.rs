//! The war room desk, drawn and used: pictures of `FW` and `INC` in the three styles, with ESI down, with one route missing, with nothing
//! under attack and nothing on the board; and what a click on a column does. Everything it reads is the stand-in of `common` (a war made
//! up on the game's map), so no figure on these pictures is a reading of ESI.

mod common;

use common::{WarWorld, war_feed, war_feed_with};
use egui_kittest::{Harness, SnapshotResults, kittest::Queryable};
use evevoid::grid::Dir;
use evevoid::war::model::{FrontCol, IncCol, MilitiaCol};
use evevoid::{App, View, app::Options, desk::feed::Feed};
use evo_theme::{Kind, Settings};

const SIZE: (f32, f32) = (1240.0, 1180.0);

fn module(code: &str) -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == code).unwrap_or_else(|| panic!("the module {code}"));
    View::Module(m, String::new())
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
fn the_front_line_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, module("FW"), war_feed(), SIZE);
        h.run();
        h.snapshot(format!("war-fw-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn the_incursions_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, module("INC"), war_feed(), (1240.0, 640.0));
        h.run();
        h.snapshot(format!("war-inc-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn with_esi_down_both_pages_say_so_and_show_no_war() {
    let mut r = SnapshotResults::new();
    for code in ["FW", "INC"] {
        let mut h = harness(Kind::Modern, module(code), common::down_feed(), (1240.0, 520.0));
        h.run();
        assert!(h.get_all_by_label_contains("no answer from ESI").count() >= 1, "{code} says why there is nothing");
        h.snapshot(format!("war-{}-down", code.to_lowercase()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn a_page_with_one_route_missing_shows_the_other_and_says_what_is_missing() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, module("FW"), war_feed_with(WarWorld { stats_fail: true, ..WarWorld::default() }), (1240.0, 1000.0));
    h.run();
    assert_eq!(h.get_all_by_label_contains("connection refused").count(), 1, "the militias' panel says why, and the front line does not");
    assert!(h.query_by_label("system").is_some(), "the front line is there");
    h.snapshot("war-fw-no-stats");
    r.extend_harness(&mut h);
    let mut h = harness(Kind::Modern, module("FW"), war_feed_with(WarWorld { systems_fail: true, ..WarWorld::default() }), (1240.0, 700.0));
    h.run();
    assert!(h.query_by_label("kills last week").is_some(), "the militias are there without the systems");
    h.snapshot("war-fw-no-systems");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn a_quiet_front_and_a_bare_board_say_so_and_are_not_failures() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, module("FW"), war_feed_with(WarWorld { calm: true, ..WarWorld::default() }), (1240.0, 700.0));
    h.run();
    assert!(h.query_by_label_contains("every system is quiet").is_some());
    assert!(h.query_by_label_contains("no answer from ESI").is_none());
    h.snapshot("war-fw-calm");
    r.extend_harness(&mut h);
    let mut h = harness(Kind::Modern, module("FW"), war_feed_with(WarWorld { no_militias: true, ..WarWorld::default() }), (1240.0, 900.0));
    h.run();
    assert!(h.query_by_label_contains("ESI listed no militia").is_some());
    r.extend_harness(&mut h);
    let mut h = harness(Kind::Modern, module("INC"), war_feed_with(WarWorld { no_incursions: true, ..WarWorld::default() }), (1240.0, 420.0));
    h.run();
    assert!(h.query_by_label_contains("No incursion is on the board").is_some());
    h.snapshot("war-inc-bare");
    r.extend_harness(&mut h);
    let mut h = harness(Kind::Modern, module("INC"), war_feed_with(WarWorld { one_incursion: true, ..WarWorld::default() }), (1240.0, 460.0));
    h.run();
    h.snapshot("war-inc-one");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn a_click_on_a_column_orders_the_table_by_it_and_a_second_turns_it_over() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, module("FW"), war_feed(), SIZE);
    h.run();
    let (front, militias, inc) = h.state().war().orders();
    assert_eq!(front.0, Some((FrontCol::Contest, Dir::Down)), "the front line starts with the furthest along");
    assert_eq!(militias.0, Some((MilitiaCol::Kills, Dir::Down)), "the militias with the most kills");
    assert_eq!(inc.0, None);
    h.get_by_label("system").click();
    h.run();
    assert_eq!(h.state().war().orders().0.0, Some((FrontCol::System, Dir::Up)), "words start A to Z");
    h.get_by_label("system").click();
    h.run();
    assert_eq!(h.state().war().orders().0.0, Some((FrontCol::System, Dir::Down)));
    h.get_by_label("systems").click();
    h.run();
    assert_eq!(h.state().war().orders().1.0, Some((MilitiaCol::Systems, Dir::Down)), "numbers start with the most");
    h.snapshot("war-fw-by-system");
    r.extend_harness(&mut h);
    let mut h = harness(Kind::Modern, module("INC"), war_feed(), (1240.0, 640.0));
    h.run();
    h.get_by_label("influence").click();
    h.run();
    assert_eq!(h.state().war().orders().2.0, Some((IncCol::Influence, Dir::Down)));
    r.extend_harness(&mut h);
    r.unwrap();
}
