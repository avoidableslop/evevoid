//! Golden pictures: the app drawn through wgpu (Vulkan; lavapipe where there is no GPU) for each style, a theme in every style,
//! light and dark, and the pages that exist. Nothing here is anti-aliased and text is rasterised on the CPU, so a picture is the same
//! on every driver; a pixel that moves is a real change. Regenerate with `UPDATE_SNAPSHOTS=true cargo test -p evevoid --test pictures`
//! and look at the result before committing it.

use egui_kittest::{Harness, SnapshotResults, kittest::Queryable};
use evevoid::{App, View, app::Options};
use evo_theme::{Kind, Settings};

const SIZE: (f32, f32) = (960.0, 600.0);

fn settings(kind: Kind, theme: &str, light: bool) -> Settings {
    Settings { kind, palette: theme.to_string(), light: Some(light), ..Settings::default() }
}

fn harness(s: Settings, view: Option<View>) -> Harness<'static, App> {
    let app = App::new(&egui::Context::default(), Options { fixed: Some(s), view, snapshot: Some(evevoid::xcyos::Snapshot::sample()), ..Options::default() });
    Harness::builder().with_size(egui::vec2(SIZE.0, SIZE.1)).with_pixels_per_point(1.0).wgpu().build_ui_state(|ui, app| app.show(ui), app)
}

fn name(kind: Kind, theme: &str, light: bool, page: &str) -> String {
    format!("{page}-{}-{theme}-{}", kind.id(), if light { "light" } else { "dark" })
}

fn shoot(results: &mut SnapshotResults, kind: Kind, theme: &str, light: bool, page: &str, view: Option<View>) {
    let mut h = harness(settings(kind, theme, light), view);
    h.run();
    h.snapshot(name(kind, theme, light, page));
    results.extend_harness(&mut h);
}

fn market() -> View {
    let m = evo_core::MODULES.iter().find(|m| m.code == "MKT").expect("the market module");
    View::Module(m, "TRITANIUM".into())
}

#[test]
fn every_page_in_every_style() {
    let mut r = SnapshotResults::new();
    for kind in Kind::ALL {
        shoot(&mut r, kind, "noir", false, "home", None);
        shoot(&mut r, kind, "noir", false, "look", Some(View::Look));
        shoot(&mut r, kind, "noir", false, "xcyos", Some(View::Xcyos));
        shoot(&mut r, kind, "noir", false, "module", Some(market()));
    }
    r.unwrap();
}

#[test]
fn every_theme_dark_and_light_in_a_style() {
    let mut r = SnapshotResults::new();
    for (i, id) in evo_theme::PRESETS.iter().map(|p| p.id).enumerate() {
        let kind = Kind::ALL[i % 3];
        shoot(&mut r, kind, id, false, "home", None);
        shoot(&mut r, Kind::ALL[(i + 1) % 3], id, true, "look", Some(View::Look));
    }
    r.unwrap();
}

#[test]
fn clicking_a_style_card_changes_the_look_at_once() {
    let mut h = harness(settings(Kind::Modern, "noir", false), Some(View::Look));
    h.run();
    assert_eq!(h.state().look().style.kind, Kind::Modern);
    h.get_by_label("pixel").click();
    h.run();
    assert_eq!(h.state().look().style.kind, Kind::Pixel);
    h.get_by_label("terminal").click();
    h.run();
    assert_eq!(h.state().look().style.kind, Kind::Terminal);
}

#[test]
fn clicking_a_theme_swatch_changes_the_palette() {
    let mut h = harness(settings(Kind::Modern, "noir", false), Some(View::Look));
    h.run();
    h.get_by_label("phosphor").click();
    h.run();
    assert_eq!(h.state().settings().palette, "phosphor");
    h.get_by_label("Light").click();
    h.run();
    assert!(h.state().look().light);
}

#[test]
fn the_command_line_takes_you_to_a_module() {
    let mut h = harness(settings(Kind::Pixel, "noir", false), None);
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run();
    h.event(egui::Event::Text("MKT TRITANIUM".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    match h.state().view() {
        View::Module(m, arg) => {
            assert_eq!(m.code, "MKT");
            assert_eq!(arg, "TRITANIUM");
        }
        _ => panic!("the command did not open the module"),
    }
}
