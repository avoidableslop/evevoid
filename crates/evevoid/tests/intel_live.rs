//! The intel desk's roster against CCP's real ESI, by hand: `cargo test -p evevoid --test intel_live -- --ignored`. It needs the network
//! and is left out of the gate. Invented names only: nobody real is looked up.

use evevoid::intel::model::{Step, resolve};

#[test]
#[ignore = "talks to the real ESI"]
fn names_nobody_has_come_back_as_an_empty_roster_and_not_as_an_error() {
    let esi = evo_esi::Esi::live();
    let names: Vec<String> = ["Quillon Fathomwright", "Maribel Oakhaven-Tarn", "Zephyrine Vandermoor"].map(String::from).to_vec();
    let seen = std::sync::Mutex::new(Vec::new());
    let r = resolve(&esi, &names, &|s: Step| seen.lock().unwrap().push(s)).expect("ESI answers a list of names nobody has");
    assert_eq!((r.asked, r.pilots.len(), r.cut), (3, 0, 0));
    assert_eq!(seen.into_inner().unwrap(), [Step::Names], "no pilots: nothing more is asked");
}
