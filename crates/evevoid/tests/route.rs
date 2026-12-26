//! The route desk, drawn and used: pictures of a gate path in the three styles, of the safe way round, of a way with stops, of a capital's
//! chain of jumps and of the empty page and the ways a plan fails; and what a click on its buttons and its boxes does. The map is the real
//! one, baked in; no pilot or fleet is anywhere in these pictures.

use egui_kittest::{
    Harness, SnapshotResults,
    kittest::{NodeT, Queryable},
};
use evevoid::route::model::{EXAMPLES, How, Rows};
use evevoid::{App, View, app::Options};
use evo_theme::{Kind, Settings};

fn module(arg: &str) -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == "ROUTE").expect("the route module");
    View::Module(m, arg.to_string())
}

fn harness(kind: Kind, arg: &str, size: (f32, f32), setup: impl FnOnce(&mut App)) -> Harness<'static, App> {
    let s = Settings { kind, palette: "noir".into(), light: Some(false), ..Settings::default() };
    let opts = Options { fixed: Some(s), view: Some(module(arg)), background: Some(false), clock: Some(evo_theme::backdrop::STILL_SECS), ..Options::default() };
    let mut app = App::new(&egui::Context::default(), opts);
    setup(&mut app);
    Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(1.0).wgpu().build_ui_state(|ui, app| app.show(ui), app)
}

const SIZE: (f32, f32) = (1240.0, 940.0);

#[test]
fn a_gate_route_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, "jita amarr", SIZE, |_| {});
        h.run();
        assert_eq!(h.state().route().page().map(|p| p.note.as_str()), Some("11 jumps · 1 low or null"));
        h.snapshot(format!("route-jita-amarr-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn the_safe_way_round_and_the_way_by_stops() {
    let mut r = SnapshotResults::new();
    let mut h = harness(Kind::Modern, "", (1240.0, 1180.0), |app| {
        let c = app.route_mut().controls_mut();
        c.from = "Hek".into();
        c.to = "Jita".into();
        c.how = How::Safe;
        app.route_mut().plot();
    });
    h.run();
    let page = h.state().route().page().expect("a route");
    assert_eq!(page.tiles[3].label, "SHORTEST WAY");
    h.snapshot("route-hek-jita-safe");
    r.extend_harness(&mut h);

    let mut h = harness(Kind::Modern, "", (1240.0, 1500.0), |app| {
        let c = app.route_mut().controls_mut();
        c.from = "Jita".into();
        c.to = "Amarr".into();
        c.via = "Dodixie, Rens".into();
        app.route_mut().plot();
    });
    h.run();
    let Rows::Gate(rows) = &h.state().route().page().expect("a route").rows else { panic!("a gate path") };
    assert!(rows.iter().filter(|r| r.via).map(|r| r.name.as_str()).eq(["Dodixie", "Rens"]), "{rows:?}");
    h.snapshot("route-via");
    r.extend_harness(&mut h);
    r.unwrap();
}

#[test]
fn a_black_ops_chain_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, "", (1240.0, 1000.0), |app| {
            app.route_mut().controls_mut().from = EXAMPLES[3].from.into();
            app.route_mut().controls_mut().to = EXAMPLES[3].to.into();
            *app.route_mut().controls_mut() = evevoid::route::model::Controls::of(&EXAMPLES[3].query());
            app.route_mut().plot();
        });
        h.run();
        assert!(h.state().route().page().is_some(), "{:?}", h.state().route().failure());
        h.snapshot(format!("route-chain-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn the_empty_page_and_the_plans_that_fail_say_what_to_do() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, "", (1240.0, 560.0), |_| {});
        h.run();
        assert!(h.state().route().page().is_none() && h.state().route().failure().is_none());
        h.snapshot(format!("route-empty-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    for (name, from, to, how, want) in [
        ("nobody", "Jita", "Nowhere", How::Shortest, "no system called \"Nowhere\""),
        ("many", "J", "Amarr", How::Shortest, "\"J\" starts more than one system: "),
        ("no-gate", "Jita", "J105443", How::Shortest, "no gate path from Jita"),
    ] {
        let mut h = harness(Kind::Modern, "", (1240.0, 700.0), |app| {
            let c = app.route_mut().controls_mut();
            (c.from, c.to, c.how) = (from.into(), to.into(), how);
            app.route_mut().plot();
        });
        h.run();
        let said = h.state().route().failure().unwrap_or_else(|| panic!("{name} planned"));
        assert!(said.starts_with(want), "{name}: {said}");
        h.snapshot(format!("route-{name}"));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

fn plain(arg: &str) -> Harness<'static, App> {
    harness(Kind::Modern, arg, (1240.0, 1100.0), |_| {})
}

#[test]
fn the_command_names_both_ends_and_plans_once() {
    let mut h = plain("jita amarr");
    h.run();
    assert_eq!(h.state().route().plans(), 1, "plotted at once");
    assert_eq!((h.state().route().controls().from.as_str(), h.state().route().controls().to.as_str()), ("jita", "amarr"));
    h.run();
    h.run();
    assert_eq!(h.state().route().plans(), 1, "once for the command, not once a frame");
    // a name alone fills the first box and waits
    let mut h = plain("hek");
    h.run();
    assert_eq!((h.state().route().controls().from.as_str(), h.state().route().controls().to.as_str(), h.state().route().plans()), ("hek", "", 0));
    assert!(h.state().route().page().is_none() && h.state().route().failure().is_none());
    // a name of several words is one name
    let mut h = plain("jita new caldari");
    h.run();
    assert_eq!(h.state().route().controls().to, "new caldari");
    let Some(Rows::Gate(rows)) = h.state().route().page().map(|p| &p.rows) else { panic!("a route: {:?}", h.state().route().failure()) };
    assert_eq!(rows.last().map(|r| r.name.as_str()), Some("New Caldari"));
    let mut h = plain("jita nowhere town");
    h.run();
    assert_eq!(h.state().route().failure(), Some("no system called \"nowhere town\""));
}

#[test]
fn the_buttons_plot_change_the_way_try_an_example_and_copy() {
    let mut h = plain("");
    h.run();
    h.state_mut().route_mut().controls_mut().from = "Jita".into();
    h.state_mut().route_mut().controls_mut().to = "Amarr".into();
    h.run();
    assert_eq!(h.state().route().plans(), 0, "typing does not plan: the button does");
    h.get_by_label("plot the route").click();
    h.run();
    assert_eq!(h.state().route().plans(), 1);
    assert_eq!(h.state().route().page().map(|p| p.tiles[0].value.as_str()), Some("11"));
    h.run();
    h.run();
    assert_eq!(h.state().route().plans(), 1);
    // once there is a page, a click on how plans again; the same way again does not
    h.get_by_label("prefer safe").click();
    h.run();
    assert_eq!((h.state().route().controls().how, h.state().route().plans()), (How::Safe, 2));
    h.get_by_label("prefer safe").click();
    h.run();
    assert_eq!(h.state().route().plans(), 2);
    h.get_by_label("shortest").click();
    h.run();
    assert_eq!((h.state().route().controls().how, h.state().route().plans()), (How::Shortest, 3));
    // the examples fill every box and plan
    h.get_by_label("Hek to Jita, prefer safe").click();
    h.run();
    let c = h.state().route().controls();
    assert_eq!((c.from.as_str(), c.to.as_str(), c.how), ("Hek", "Jita", How::Safe));
    assert_eq!((h.state().route().plans(), h.state().route().page().map(|p| p.tiles[0].value.as_str())), (4, Some("19")));
    h.get_by_label("a black ops chain").click();
    h.run();
    assert_eq!(h.state().route().controls().how, How::Jump);
    assert!(matches!(h.state().route().page().map(|p| &p.rows), Some(Rows::Jump(rows)) if rows.len() == 7));
    // the way of a chain: a hull, and the skills
    h.get_by_label("supercarrier / titan").click();
    h.run();
    assert_eq!((h.state().route().controls().hull, h.state().route().controls().iso), (0, 3000.0));
    assert_eq!(h.state().route().plans(), 6);
    // a click on the key the way a chain is read does not need the page to be a chain
    h.get_by_label("shortest").click();
    h.run();
    assert!(matches!(h.state().route().page().map(|p| &p.rows), Some(Rows::Gate(_))));
}

#[test]
fn nothing_can_be_plotted_or_copied_until_there_is_something() {
    let mut h = plain("");
    h.run();
    assert!(h.get_by_label("plot the route").accesskit_node().is_disabled());
    assert!(h.get_by_label("copy the stops").accesskit_node().is_disabled());
    h.state_mut().route_mut().controls_mut().from = "Jita".into();
    h.run();
    assert!(h.get_by_label("plot the route").accesskit_node().is_disabled(), "one end is not a trip");
    h.state_mut().route_mut().controls_mut().to = "Amarr".into();
    h.run();
    assert!(!h.get_by_label("plot the route").accesskit_node().is_disabled());
    assert!(h.get_by_label("copy the stops").accesskit_node().is_disabled(), "nothing planned, nothing to copy");
    h.get_by_label("plot the route").click();
    h.run();
    assert!(!h.get_by_label("copy the stops").accesskit_node().is_disabled());
}

#[test]
fn a_name_that_starts_several_offers_them_and_a_click_fills_the_box() {
    let mut h = plain("");
    h.run();
    h.state_mut().route_mut().controls_mut().from = "Jit".into();
    h.state_mut().route_mut().controls_mut().to = "Am".into();
    h.run();
    h.run();
    // "Jit" starts one system only, so it is that system; "Am" starts several, and each is offered
    assert!(h.query_by_label("Jita · 0.9 · The Forge").is_some());
    let g = evo_route::Galaxy::baked();
    let evevoid::route::model::Seen::Many(m) = evevoid::route::model::seen(g, "Am") else { panic!("Am starts several") };
    let names: Vec<String> = m.iter().map(|&i| g.system(i).name.clone()).collect();
    assert!(names.len() >= 2);
    for n in &names {
        assert!(h.query_by_label(n).is_some(), "{n} is offered");
    }
    h.get_by_label(&names[0]).click();
    h.run();
    h.run();
    assert_eq!(h.state().route().controls().to, names[0]);
    assert!(h.query_by_label_contains(&format!("{} · ", names[0])).is_some(), "and the box says what it now is");
}

#[test]
fn a_page_with_a_route_says_it_to_a_reader_who_cannot_see_the_colours() {
    let mut h = plain("jita amarr");
    h.run();
    for label in
        ["JUMPS: 11, Jita to Amarr", "LOW OR NULL: 1, lowest 0.4 at Ahbazon", "REGIONS: 4, The Forge to Domain", "SAFER WAY: the same, already the safest way"]
    {
        assert!(h.query_by_label(label).is_some(), "{label:?} is on the page");
    }
    assert!(h.query_by_label("stop 4: Ahbazon, 0.4 low security, Genesis").is_some());
    assert!(h.query_by_label("stop 0: Jita, 0.9 high security, The Forge").is_some());
    assert!(h.query_by_label("security along the way: 1 of 12 stops in low or null").is_some());
}

#[test]
fn the_route_page_is_listed_among_the_native_pages() {
    let m = evo_core::MODULES.iter().find(|m| m.code == "ROUTE").expect("the route module");
    assert!(evevoid::home::NATIVE.contains(&m.code));
}

#[test]
fn a_narrow_window_keeps_every_figure_in_view() {
    let mut r = SnapshotResults::new();
    for (name, from, to, how) in [("gate", "Hek", "Jita", How::Safe), ("chain", "Tama", "1DQ1-A", How::Jump)] {
        let mut h = harness(Kind::Modern, "", (700.0, 1300.0), |app| {
            let c = app.route_mut().controls_mut();
            *c = evevoid::route::model::Controls::of(&EXAMPLES[if how == How::Jump { 3 } else { 1 }].query());
            (c.from, c.to) = (from.into(), to.into());
            app.route_mut().plot();
        });
        h.run();
        assert!(h.state().route().page().is_some(), "{name}: {:?}", h.state().route().failure());
        h.snapshot(format!("route-narrow-{name}"));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}
