//! Building Nex with stars: what can be built, what it costs, and the saved layout. The game
//! spends stars here and the server checks no one spends more than they earned.

pub struct Building {
    /// Stable name used in saves; never rename one.
    pub id: &'static str,
    pub name: &'static str,
    /// Stars.
    pub cost: u32,
    /// Added to the city's population.
    pub people: u32,
}

pub static BUILDINGS: &[Building] = &[
    Building { id: "tree", name: "Park tree", cost: 1, people: 0 },
    Building { id: "house", name: "House", cost: 2, people: 40 },
    Building { id: "shop", name: "Corner shop", cost: 3, people: 60 },
    Building { id: "windmill", name: "Wind turbine", cost: 3, people: 0 },
    Building { id: "water", name: "Water tower", cost: 4, people: 0 },
    Building { id: "tower", name: "Office tower", cost: 6, people: 200 },
];

/// A building the player placed: its tile and its index in BUILDINGS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Placed {
    pub x: i32,
    pub z: i32,
    pub building: usize,
}

/// More than any island holds; keeps saves small.
const MAX_PLACED: usize = 400;
const MAX_COORD: i32 = 256;

/// Reads a saved layout, "x:z:id;x:z:id". Malformed saves, unknown buildings and two buildings on
/// one tile are refused as a whole.
pub fn parse(s: &str) -> Option<Vec<Placed>> {
    let mut city: Vec<Placed> = vec![];
    for part in s.split(';').filter(|p| !p.is_empty()) {
        let mut fields = part.split(':');
        let (x, z, id): (i32, i32, &str) = (fields.next()?.parse().ok()?, fields.next()?.parse().ok()?, fields.next()?);
        let building = BUILDINGS.iter().position(|b| b.id == id)?;
        if fields.next().is_some() || x.abs() > MAX_COORD || z.abs() > MAX_COORD || city.iter().any(|p| p.x == x && p.z == z) {
            return None;
        }
        city.push(Placed { x, z, building });
    }
    (city.len() <= MAX_PLACED).then_some(city)
}

pub fn format(city: &[Placed]) -> String {
    city.iter().map(|p| format!("{}:{}:{}", p.x, p.z, BUILDINGS[p.building].id)).collect::<Vec<_>>().join(";")
}

/// Stars earned, from a saved "3,2,0" list.
pub fn earned(stars: &str) -> u32 {
    stars.split(',').filter_map(|s| s.trim().parse::<u32>().ok()).map(|s| s.min(3)).sum()
}

pub fn spent(city: &[Placed]) -> u32 {
    city.iter().map(|p| BUILDINGS[p.building].cost).sum()
}

pub fn people(city: &[Placed]) -> u32 {
    city.iter().map(|p| BUILDINGS[p.building].people).sum()
}

/// A layout a player with these stars could have built.
pub fn affordable(stars: &str, city: &str) -> bool {
    parse(city).is_some_and(|c| spent(&c) <= earned(stars))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_round_trip() {
        let city = parse("1:2:house;-3:4:tower").unwrap();
        assert_eq!(city, vec![Placed { x: 1, z: 2, building: 1 }, Placed { x: -3, z: 4, building: 5 }]);
        assert_eq!(format(&city), "1:2:house;-3:4:tower");
        assert_eq!(parse(""), Some(vec![]));
    }

    #[test]
    fn bad_layouts_are_refused() {
        assert_eq!(parse("1:2:castle"), None, "unknown building");
        assert_eq!(parse("1:2:house;1:2:tree"), None, "two on one tile");
        assert_eq!(parse("1:house"), None, "missing field");
        assert_eq!(parse("1:2:house:x"), None, "extra field");
        assert_eq!(parse("9999:2:house"), None, "off the map");
    }

    #[test]
    fn spending_is_capped_by_stars_earned() {
        assert_eq!(earned("3,2,0,9"), 8);
        assert!(affordable("3,3", "0:1:tower"));
        assert!(!affordable("3,2", "0:1:tower"));
        assert!(!affordable("3,3", "0:1:castle"));
        assert_eq!(people(&parse("0:1:house;0:2:tower;0:3:tree").unwrap()), 240);
    }
}
