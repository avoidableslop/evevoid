//! The factions of the war room, as eve's `features/war/facs.ts` names them. ESI gives ids; these are the seven a war board can show.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faction {
    pub id: u32,
    pub name: &'static str,
    pub short: &'static str,
    /// the one colour the faction keeps in every chart (0xRRGGBB): eve's categorical set, which has no blue, so Caldari takes the aqua
    pub color: u32,
}

pub const FACS: [Faction; 7] = [
    Faction { id: 500001, name: "Caldari State", short: "Caldari", color: 0x41e8ca },
    Faction { id: 500002, name: "Minmatar Republic", short: "Minmatar", color: 0xe06d00 },
    Faction { id: 500003, name: "Amarr Empire", short: "Amarr", color: 0xf8c20d },
    Faction { id: 500004, name: "Gallente Federation", short: "Gallente", color: 0x4cc46e },
    Faction { id: 500010, name: "Guristas Pirates", short: "Guristas", color: 0xb270df },
    Faction { id: 500011, name: "Angel Cartel", short: "Angel", color: 0xfc90bc },
    Faction { id: 500019, name: "Sansha's Nation", short: "Sansha", color: 0xff7b54 },
];

/// the four militias of the faction warfare zone
pub const MILITIA: [u32; 4] = [500001, 500002, 500003, 500004];

/// a faction by id, if it is one of the seven
pub fn faction(id: u32) -> Option<&'static Faction> {
    FACS.iter().find(|f| f.id == id)
}

/// the colour of a faction, and the grey of one the war room does not know
pub fn color_of(id: u32) -> u32 {
    faction(id).map_or(0x8a8f98, |f| f.color)
}

/// a faction's short name, or `#id` for one the war room does not know
pub fn short_of(id: u32) -> String {
    faction(id).map_or_else(|| format!("#{id}"), |f| f.short.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faction_nobody_knows_has_a_grey_and_its_number_for_a_name() {
        assert_eq!(short_of(500003), "Amarr");
        assert_eq!(short_of(500012), "#500012");
        assert_eq!(color_of(500001), 0x41e8ca);
        assert_eq!(color_of(1), 0x8a8f98);
        assert_eq!(MILITIA.map(|id| faction(id).map(|f| f.short)), [Some("Caldari"), Some("Minmatar"), Some("Amarr"), Some("Gallente")]);
    }
}
