use paths::{LandGround, LandPaths, LandPoint};

/// Infantry's kinds of ground: clear, shields and infantry only; hover's: clear, shields and water.
const INFANTRY: i32 = 65;
const HOVER: i32 = 97;

/// A grid of 12 cells a side, clear but for a wall down column 6, of obstacles or of water, with a gap in row 3 or not.
struct World {
    kinds: Vec<u16>,
    open: Vec<u8>,
    version: u64,
}

impl World {
    fn new(gap: bool, water: bool) -> Self {
        let mut kinds = vec![1; 144];
        for row in 0..12 {
            if !(gap && row == 3) {
                kinds[row * 12 + 6] = if water { 33 } else { 4 };
            }
        }
        Self { kinds, open: vec![1; 144], version: 0 }
    }

    fn ground(&self) -> LandGround<'_> {
        LandGround {
            size: 12,
            version: self.version,
            kinds: &self.kinds,
            open: &self.open,
            play_min: None,
            play_max: None,
        }
    }
}

const fn at(x: f64, y: f64) -> LandPoint {
    LandPoint::new(x, y)
}

#[test]
fn a_wall_with_no_gap_has_no_route_and_brings_the_goal_to_its_near_side() {
    let world = World::new(false, false);
    let mut paths = LandPaths::new();
    assert_eq!(paths.route(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0), 0.0, None), None);
    assert!(!paths.reaches(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0), None));
    assert_eq!(paths.zone_goal(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0)), Some(at(100.0, 100.0)));
}

#[test]
fn a_route_goes_through_the_gap() {
    let world = World::new(true, false);
    let mut paths = LandPaths::new();
    let way = paths.route(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0), 0.0, None);
    assert_eq!(way, Some(vec![at(120.0, 60.0), at(180.0, 100.0)]));
    assert!(paths.reaches(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0), None));
    let roomy = paths.route(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0), 30.0, None);
    assert_eq!(roomy, Some(vec![at(120.0, 60.0), at(180.0, 100.0)]));
}

#[test]
fn an_open_way_is_straight_to_the_goal() {
    let world = World::new(false, false);
    let mut paths = LandPaths::new();
    let way = paths.route(&world.ground(), INFANTRY, at(40.0, 40.0), at(100.0, 160.0), 0.0, None);
    assert_eq!(way, Some(vec![at(100.0, 160.0)]));
    assert!(paths.line(INFANTRY, at(40.0, 40.0), at(100.0, 160.0)));
    assert!(!paths.line(INFANTRY, at(40.0, 100.0), at(180.0, 100.0)));
}

#[test]
fn the_nearest_cell_is_found_ring_by_ring_from_the_row_above() {
    let world = World::new(false, false);
    let mut paths = LandPaths::new();
    paths.sync(&world.ground());
    assert_eq!(paths.nearest_cell(INFANTRY, 120.0, 100.0), Some(at(100.0, 80.0)));
}

#[test]
fn water_parts_infantry_and_joins_hover() {
    let world = World::new(false, true);
    let mut paths = LandPaths::new();
    paths.sync(&world.ground());
    let zones = |paths: &mut LandPaths, mask: i32| {
        let mut zones = paths.zones(mask).to_vec();
        zones.sort_unstable();
        zones.dedup();
        zones
    };
    assert_eq!(zones(&mut paths, INFANTRY), [-1, 0, 1]);
    assert_eq!(zones(&mut paths, HOVER), [-1, 0]);
    let way = paths.route(&world.ground(), HOVER, at(40.0, 100.0), at(180.0, 100.0), 0.0, None);
    assert_eq!(way, Some(vec![at(180.0, 100.0)]));
}

#[test]
fn the_grid_is_filed_again_only_when_the_ground_s_count_changes() {
    let mut world = World::new(false, false);
    let mut paths = LandPaths::new();
    let route = |paths: &mut LandPaths, world: &World| {
        paths.route(&world.ground(), INFANTRY, at(40.0, 100.0), at(180.0, 100.0), 0.0, None)
    };
    assert_eq!(route(&mut paths, &world), None);
    world.kinds[3 * 12 + 6] = 1;
    assert_eq!(route(&mut paths, &world), None);
    world.version += 1;
    assert_eq!(route(&mut paths, &world), Some(vec![at(120.0, 60.0), at(180.0, 100.0)]));
}
