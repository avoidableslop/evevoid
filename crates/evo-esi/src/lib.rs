//! The public market of ESI, read the way CCP asks and the way eve.xcy.cx reads it (`src/server/esi/public.ts`): a book is walked page
//! by page until a short one, deduplicated by order id (orders move between pages while it is read), a 404 past the first page is the
//! end, any other failure is a failure (a partial book must never pass for the whole), and at most ten pages are read, said so when the
//! book was longer.
//!
//! The rules of the road are kept here, not left to callers: an answer is reused until its `Expires`, asked again with its `ETag` after
//! that (a 304 costs CCP almost nothing), and when ESI says the error limit is nearly spent (420) or the rate limit is (429) nothing more
//! is asked until the time it names has passed.
//!
//! Everything but the socket is plain code: [`Transport`] is the one seam, so the tests drive the client against a stand-in server on
//! the loopback with the real HTTP stack in between, and with a clock they move by hand.

mod client;
mod date;
mod model;
mod net;

pub use client::{Book, Error, Esi, History, IndustrySystems, Prices, Reply, Transport, USER_AGENT};
pub use date::{http_date, parse_http_date};
pub use model::{HistoryDay, MarketOrder, PriceRow, SystemIndices, parse_history, parse_industry_systems, parse_orders, parse_prices};
pub use net::Ureq;
