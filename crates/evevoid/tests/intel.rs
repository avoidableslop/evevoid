//! The intel desk, drawn and used: pictures of a local roster in the three styles, of a d-scan and a probe scan, of the empty page, of ESI
//! down and half down; and what a click on its buttons and its headers does. Every pilot, corporation and alliance on these pictures is made
//! up by the stand-in of `common` from the name: nobody here is anyone in the game.

mod common;

use std::sync::{Arc, Mutex, mpsc};

use common::{IntelFails, intel_feed, intel_feed_failing};
use egui_kittest::{Harness, SnapshotResults, kittest::Queryable};
use evevoid::grid::Dir;
use evevoid::intel::model::{ContactCol, PilotCol, SigCol};
use evevoid::{App, View, app::Options, desk::feed::Feed};
use evo_esi::{Esi, Reply, Transport};
use evo_intel::Paste;
use evo_theme::{Kind, Settings};

const SIZE: (f32, f32) = (1180.0, 960.0);

fn intel() -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == "INTEL").expect("the intel module");
    View::Module(m, String::new())
}

fn harness(kind: Kind, feed: Feed, size: (f32, f32)) -> Harness<'static, App> {
    let s = Settings { kind, palette: "noir".into(), light: Some(false), ..Settings::default() };
    let opts = Options {
        fixed: Some(s),
        view: Some(intel()),
        background: Some(false),
        clock: Some(evo_theme::backdrop::STILL_SECS),
        market: Some(feed),
        ..Options::default()
    };
    let app = App::new(&egui::Context::default(), opts);
    Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(1.0).wgpu().build_ui_state(|ui, app| app.show(ui), app)
}

/// a local list of `n` pilots, and two names that are nobody
fn local(n: usize) -> String {
    format!("{}\nNobody Vane\nNobody Orrin", common::local_paste(n))
}

fn check(h: &mut Harness<'static, App>, text: &str) {
    h.run();
    h.state_mut().intel_mut().set_text(text);
    h.run();
    h.get_by_label("check").click();
    h.run();
}

#[test]
fn the_desk_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        let mut h = harness(kind, intel_feed(), SIZE);
        check(&mut h, &local(36));
        h.snapshot(format!("intel-{}", kind.id()));
        r.extend_harness(&mut h);
    }
    r.unwrap();
}

#[test]
fn a_local_becomes_a_roster_of_the_pilots_esi_knows_and_says_how_many_it_does_not() {
    let mut h = harness(Kind::Modern, intel_feed(), SIZE);
    check(&mut h, &local(36));
    let d = h.state().intel();
    assert_eq!(d.kind(), Some(Paste::Local));
    let r = d.roster().expect("a roster");
    assert_eq!((r.asked, r.pilots.len()), (38, 36), "two of the names are nobody");
    assert!(r.pilots.iter().all(|p| p.corp.is_some()), "every pilot has a corporation");
    assert!(r.pilots.iter().any(|p| p.alliance.is_none()) && r.pilots.iter().any(|p| p.alliance.is_some()));
    assert!(r.pilots.iter().any(|p| p.sec.is_none()), "some have no standing: the stand-in gives none to one in eleven");
    assert!(r.pilots.iter().all(|p| p.corp.as_deref().is_some_and(|c| !c.starts_with('#'))), "the corporations are named");
    assert_eq!(r.sec_cap, None);
    assert!(d.error().is_empty());
}

#[test]
fn a_roster_starts_on_security_status_highest_first_and_a_header_turns_it() {
    let mut h = harness(Kind::Modern, intel_feed(), SIZE);
    check(&mut h, &local(20));
    assert_eq!(h.state().intel().orders().0.0, Some((PilotCol::Sec, Dir::Down)));
    h.get_by_label("corp").click();
    h.run();
    assert_eq!(h.state().intel().orders().0.0, Some((PilotCol::Corp, Dir::Up)), "words begin at A");
    h.get_by_label("corp").click();
    h.run();
    assert_eq!(h.state().intel().orders().0.0, Some((PilotCol::Corp, Dir::Down)));
    h.get_by_label("sec").click();
    h.run();
    assert_eq!(h.state().intel().orders().0.0, Some((PilotCol::Sec, Dir::Down)), "numbers begin at the most");
    h.get_by_label("pilot").click();
    h.run();
    h.snapshot("intel-by-pilot");
    h.get_by_label("alliance").click();
    h.run();
    assert_eq!(h.state().intel().orders().0.0, Some((PilotCol::Alliance, Dir::Up)));
}

#[test]
fn the_page_before_anything_is_pasted_and_the_buttons_that_wait_for_something_to_press() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 620.0));
    h.run();
    h.snapshot("intel-empty");
    // nothing pasted: nothing to check or clear
    h.get_by_label("check").click();
    h.run();
    assert_eq!(h.state().intel().kind(), None, "the button is not live");
    h.state_mut().intel_mut().set_text("   \n  ");
    h.run();
    h.get_by_label("check").click();
    h.run();
    assert_eq!(h.state().intel().kind(), None, "white space is nothing");
    h.state_mut().intel_mut().set_text("Aldous Vane\nBrenna Orrin");
    h.run();
    h.get_by_label("clear").click();
    h.run();
    assert_eq!(h.state().intel().text(), "");
}

#[test]
fn a_clear_empties_the_box_and_the_results() {
    let mut h = harness(Kind::Modern, intel_feed(), SIZE);
    check(&mut h, &local(8));
    assert!(h.state().intel().roster().is_some());
    h.get_by_label("clear").click();
    h.run();
    assert!(h.state().intel().roster().is_none() && h.state().intel().text().is_empty() && h.state().intel().kind().is_none());
}

#[test]
fn the_tables_are_put_in_order_once_for_a_paste_and_once_for_a_click_and_not_once_a_frame() {
    let mut h = harness(Kind::Modern, intel_feed(), SIZE);
    check(&mut h, &local(20));
    let after_paste = h.state().intel().arranged();
    for _ in 0..5 {
        h.run();
    }
    assert_eq!(h.state().intel().arranged(), after_paste, "frames with nothing new sort nothing");
    h.get_by_label("corp").click();
    h.run();
    assert_eq!(h.state().intel().arranged(), after_paste + 1, "a click on a header sorts once");
}

#[test]
fn the_box_takes_what_is_typed_into_it() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 620.0));
    h.run();
    h.get_by_role(egui::accesskit::Role::MultilineTextInput).focus();
    h.run();
    h.get_by_role(egui::accesskit::Role::MultilineTextInput).type_text("Aldous Vane");
    h.run();
    assert_eq!(h.state().intel().text(), "Aldous Vane");
    h.get_by_label("check").click();
    h.run();
    assert_eq!(h.state().intel().roster().map(|r| r.pilots.len()), Some(1));
}

#[test]
fn a_directional_scan_becomes_a_contact_table_with_a_count_by_kind() {
    let mut h = harness(Kind::Modern, intel_feed(), SIZE);
    check(&mut h, common::DSCAN_PASTE);
    let (rows, sigs) = h.state().intel().scan();
    assert_eq!((rows.len(), sigs.len()), (12, 0));
    assert_eq!(h.state().intel().kind(), Some(Paste::Dscan));
    assert!(h.state().intel().roster().is_none(), "a scan asks ESI nothing");
    h.snapshot("intel-dscan");
    h.get_by_label("dist").click();
    h.run();
    assert_eq!(h.state().intel().orders().1.0, Some((ContactCol::Dist, Dir::Down)));
    h.get_by_label("dist").click();
    h.run();
    assert_eq!(h.state().intel().orders().1.0, Some((ContactCol::Dist, Dir::Up)));
    h.snapshot("intel-dscan-near");
}

#[test]
fn a_scan_of_many_kinds_names_the_first_fourteen_and_says_how_many_more() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 760.0));
    let scan: Vec<String> = (0..16).map(|i| format!("Contact {i}\tKind {i:02}\t{} km", 100 + i)).collect();
    check(&mut h, &scan.join("\n"));
    assert_eq!(h.state().intel().scan().0.len(), 16);
    h.get_by_label("and 2 more kinds");
    h.snapshot("intel-many-kinds");
    // fourteen kinds are all shown, with nothing more to say
    let scan: Vec<String> = (0..14).map(|i| format!("Contact {i}\tKind {i:02}\t{} km", 100 + i)).collect();
    check(&mut h, &scan.join("\n"));
    assert_eq!(h.state().intel().scan().0.len(), 14);
    assert!(h.query_by_label_contains("more kind").is_none());
}

#[test]
fn a_roster_of_one_says_one_pilot() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 700.0));
    check(&mut h, "Aldous Vane");
    assert_eq!(h.state().intel().roster().map(|r| r.pilots.len()), Some(1));
    h.snapshot("intel-one");
}

#[test]
fn a_probe_scan_becomes_a_list_of_signatures() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 760.0));
    check(&mut h, common::SIGS_PASTE);
    assert_eq!(h.state().intel().kind(), Some(Paste::Sigs));
    assert_eq!(h.state().intel().scan().1.len(), 6);
    h.snapshot("intel-sigs");
    h.get_by_label("str").click();
    h.run();
    assert_eq!(h.state().intel().orders().2.0, Some((SigCol::Str, Dir::Down)));
}

#[test]
fn a_paste_that_is_none_of_the_three_says_so_and_a_chat_with_no_names_in_it_says_that() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 620.0));
    // a lone byte-order mark is a paste to the box and nothing to the parser
    check(&mut h, "\u{feff}");
    assert_eq!(h.state().intel().kind(), Some(Paste::Unknown));
    h.get_by_label("that is not a local list, a d-scan or a probe scan: paste one of those");
    h.snapshot("intel-unknown");
    // lines that are all a clock and what was said
    check(&mut h, "12:00:01 hello\n12:00:09 o7");
    assert_eq!(h.state().intel().kind(), Some(Paste::Local));
    assert_eq!(h.state().intel().roster().map(|r| (r.asked, r.pilots.len())), Some((0, 0)), "no names, so nothing was asked of ESI");
    h.get_by_label("no pilot names could be read from that paste");
}

#[test]
fn names_that_are_all_nobody_say_so() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 620.0));
    check(&mut h, "Nobody One\nNobody Two\nNobody Three");
    assert_eq!(h.state().intel().roster().map(|r| (r.asked, r.pilots.len())), Some((3, 0)));
    h.get_by_label("none of the 3 names is a pilot ESI knows");
    h.snapshot("intel-nobody");
}

#[test]
fn esi_down_is_said_and_not_shown_as_an_empty_local() {
    let mut h = harness(Kind::Modern, common::down_feed(), (1180.0, 620.0));
    check(&mut h, &local(12));
    assert!(h.state().intel().roster().is_none());
    assert!(h.state().intel().error().starts_with("resolve failed — no answer from ESI"), "{}", h.state().intel().error());
    h.snapshot("intel-down");
}

#[test]
fn a_roster_whose_sheets_and_names_did_not_come_says_what_is_missing() {
    let fails = IntelFails { sheets: true, orgs: true, ..IntelFails::default() };
    let mut h = harness(Kind::Modern, intel_feed_failing(fails), (1180.0, 1080.0));
    check(&mut h, &local(14));
    let r = h.state().intel().roster().expect("a roster");
    assert_eq!((r.sec_failed, r.orgs_unnamed), (14, true));
    assert!(r.pilots.iter().all(|p| p.sec.is_none() && p.corp.as_deref().is_some_and(|c| c.starts_with('#'))));
    h.snapshot("intel-partial");
}

#[test]
fn a_failed_names_call_or_affiliation_call_is_an_error_and_not_an_empty_roster() {
    for fails in [IntelFails { names: true, ..IntelFails::default() }, IntelFails { affiliation: true, ..IntelFails::default() }] {
        let mut h = harness(Kind::Modern, intel_feed_failing(fails), (1180.0, 620.0));
        check(&mut h, &local(5));
        assert!(h.state().intel().roster().is_none());
        assert!(h.state().intel().error().starts_with("resolve failed"));
    }
}

#[test]
fn a_big_local_asks_for_standing_of_the_first_sixty_only() {
    let mut h = harness(Kind::Modern, intel_feed(), (1180.0, 1060.0));
    let names: Vec<String> = (0..90).map(|i| format!("Pilot Number{i:03}")).collect();
    check(&mut h, &names.join("\n"));
    let r = h.state().intel().roster().expect("a roster");
    assert_eq!((r.pilots.len(), r.sec_cap), (90, Some(60)));
    assert!(r.pilots[..60].iter().filter(|p| p.sec.is_some()).count() >= 45, "the first sixty were asked (the stand-in gives one in eleven none)");
    assert!(r.pilots[60..].iter().all(|p| p.sec.is_none()), "the rest were not");
    h.snapshot("intel-over-cap");
}

/// a transport whose roster call waits until it is let go
struct Gate {
    open: Mutex<mpsc::Receiver<()>>,
    inner: Box<dyn Transport>,
}

impl Transport for Gate {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<Reply, String> {
        self.inner.get(url, etag)
    }

    fn post(&self, url: &str, body: &str) -> Result<Reply, String> {
        if url.ends_with("/universe/ids/") {
            let _ = self.open.lock().unwrap().recv_timeout(std::time::Duration::from_secs(20));
        }
        self.inner.post(url, body)
    }
}

#[test]
fn while_a_roster_is_on_its_way_the_page_says_so_and_the_window_is_never_held() {
    let (tx, rx) = mpsc::channel();
    // the same invented world, behind a gate
    let inner = common::pilots_transport();
    let esi = Esi::new("http://sample/latest", Box::new(Gate { open: Mutex::new(rx), inner }), Box::new(|| common::NOW));
    let ctx = egui::Context::default();
    let feed = Feed::new(Arc::new(esi), || common::NOW, ctx);
    let mut h = harness(Kind::Modern, feed, (1180.0, 620.0));
    check(&mut h, &local(6));
    assert!(h.state().intel().roster().is_none(), "nothing yet: the answer is held at the gate");
    h.get_by_label("resolving…");
    h.snapshot("intel-resolving");
    tx.send(()).unwrap();
    for _ in 0..400 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run();
        if h.state().intel().roster().is_some() {
            break;
        }
    }
    assert_eq!(h.state().intel().roster().map(|r| r.pilots.len()), Some(6), "and then it came, with no click");
}
