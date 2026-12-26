//! What eve.xcy.cx's intel page makes of pasted game text (`src/lib/eve/intel.ts`): a local member list becomes pilot names, a
//! directional scan becomes rows of name, type and distance, a probe scan becomes signatures, and a paste is sniffed for which of
//! the three it is. Plain functions over text; nothing here touches a window, a file or the network.
//!
//! eve's parsers are a handful of regular expressions, and JavaScript's differ from the textbook ones where it counts: `trim` and `\s`
//! take the byte-order mark and not U+0085, `.` stops at U+2028 and U+2029, a name's length is counted in UTF-16 units, and a lazy
//! group gives way to the one after it. [`js`] has those, and `tests/parity.rs` replays what eve's own code makes of thousands of
//! awkward pastes against these functions.

pub mod js;
mod parse;
mod tally;

pub use parse::{DscanRow, Paste, SigRow, parse_dscan, parse_local, parse_sigs, sniff_paste};
pub use tally::{by_type, top_counts};
