//! The five NPC trade hubs and where a type's book is read (eve's `src/lib/eve/hubs.ts`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hub {
    pub region_id: u32,
    pub region: &'static str,
    pub hub: &'static str,
    pub station_id: u64,
}

/// the five hub regions with the station whose book is the hub's
pub const HUBS: [Hub; 5] = [
    Hub { region_id: 10000002, region: "The Forge", hub: "Jita", station_id: 60003760 },
    Hub { region_id: 10000043, region: "Domain", hub: "Amarr", station_id: 60008494 },
    Hub { region_id: 10000032, region: "Sinq Laison", hub: "Dodixie", station_id: 60011866 },
    Hub { region_id: 10000030, region: "Heimatar", hub: "Rens", station_id: 60004588 },
    Hub { region_id: 10000042, region: "Metropolis", hub: "Hek", station_id: 60005686 },
];

/// PLEX trades only on the Global PLEX Market: its own region, with no station to filter on
pub const PLEX_TYPE_ID: u32 = 44992;
pub const PLEX_REGION: u32 = 19000001;

/// the hub of a region, when the region is one
pub fn hub_of(region_id: u32) -> Option<&'static Hub> {
    HUBS.iter().find(|h| h.region_id == region_id)
}

/// the hub of a name (`jita`, `Jita`, `The Forge`), as a person would type it
pub fn hub_named(name: &str) -> Option<&'static Hub> {
    let n = name.trim();
    HUBS.iter().find(|h| h.hub.eq_ignore_ascii_case(n) || h.region.eq_ignore_ascii_case(n))
}

/// where to read one type's book: PLEX on its global region with no station, everything else on the region with the hub's station. A
/// region that is not a hub gives the whole region's book (`station_id: None`), as eve does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub region_id: u32,
    pub station_id: Option<u64>,
}

pub fn book_scope(type_id: u32, region_id: u32) -> Scope {
    if type_id == PLEX_TYPE_ID {
        Scope { region_id: PLEX_REGION, station_id: None }
    } else {
        Scope { region_id, station_id: hub_of(region_id).map(|h| h.station_id) }
    }
}
