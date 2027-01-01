//! The cell under a point of the screen, as the original finds it for the cursor and for an
//! order of the player (`0x616AD0`, docs/re/movement.md, "The cursor's point"): from the cell
//! under the point at height 0 it walks down the screen, a cell along both axes a step, and
//! takes, of the walkable cells of the ground and of the buildings' floors that count, the one
//! whose point at its height lies near where the point's line of sight crosses that height, the
//! nearest the eye. A click sends the hero there, onto that cell's level (`0x617030`). With
//! `bin/treppe.bin` tables (`pick_with_tables`), static unwalkable entrance keys, small isolated
//! `low_nibble == 2` pit clusters, and single up-screen cave/stair overhang cells also resolve to
//! their entrance target (docs/decisions/movement.md, "Entrance hitboxes cover unwalkable stair
//! keys and small pits").

use bevy::prelude::*;
use bevy::shape::Ray3d;

use crate::buildings::{self, Buildings};
use crate::iso;
use crate::paths::{self, Cell};
use crate::tables::Tables;
use crate::terrain::{Heights, Level};

/// The cells tested at each step of the walk, from the step's own (`0x95F208`).
const AROUND: [Cell; 3] = [(0, 0), (1, 0), (0, 1)];
/// The four side neighbours for 4-connected pit-cluster traversal.
const CARDINAL: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// The eight neighbours around a pit cell when looking for adjacent floor-0 `treppe.bin` keys.
const NEIGHBOURS: [Cell; 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];
/// Maximum number of cells in an isolated `low_nibble == 2` pit/ladder cluster that expands an
/// adjacent floor-0 entrance hitbox (docs/decisions/movement.md, "Entrance hitboxes cover
/// unwalkable stair keys and small pits").
const MAX_PIT_CELLS: usize = 15;
/// Maximum Chebyshev distance in cells from a pit cell to the walkable floor-0 `treppe.bin` key
/// it routes to.
const MAX_PIT_KEY_DIST: i32 = 3;
/// The steps of the walk besides those of the hero's height.
const STEPS: f32 = 8.0;
/// Units of the models' height per step that the hero's height adds.
const HEIGHT_PER_STEP: f32 = 24.0;
/// How near the line of sight passes a cell's point, squared, in units of the models' frame
/// (`0x616AD0`); [`near`] in world units.
const NEAR_IN_MODEL_UNITS: f32 = 1200.0;

/// How near, squared, in world units, the line of sight must pass a cell's point at its height:
/// about a cell's side, a circle on the ground (docs/decisions/movement.md, "A click's cell within
/// a circle").
fn near() -> f32 {
    NEAR_IN_MODEL_UNITS * iso::MODEL_SCALE * iso::MODEL_SCALE
}

/// What a point of the screen picks: a point of the world, its level, and the entrance target
/// cell when the picked cell is a `bin/treppe.bin` key or an expanded unwalkable entrance/stair
/// cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picked {
    pub point: Vec3,
    pub level: Level,
    /// Target cell of a `bin/treppe.bin` entrance or expanded pit/stair cell when picked via
    /// [`pick_with_tables`] (docs/decisions/movement.md, "Entrance hitboxes cover unwalkable stair
    /// keys and small pits").
    pub entrance: Option<Cell>,
}

/// Where `ray` crosses the horizontal plane at `height`.
pub fn at_height(ray: Ray3d, height: f32) -> Vec3 {
    let along = (height - ray.origin.y) / ray.direction.y;
    ray.origin + ray.direction.as_vec3() * along
}

/// The order's point on the ground or a floor under `ray` for a hero at `(y, level)` ([`pick`]),
/// falling back to [`at_height`] at height `0.0` (`0x617030`) where no walkable cell is picked or
/// the world is absent.
pub fn order_point(
    ray: Ray3d,
    heights: Option<&Heights>,
    buildings: Option<&Buildings>,
    (y, level): (f32, Level),
) -> Vec3 {
    heights
        .zip(buildings)
        .and_then(|(heights, buildings)| pick(ray, heights, buildings, (y, level)))
        .map_or_else(|| at_height(ray, 0.0), |picked| picked.point)
}

/// Whether a `bin/treppe.bin` target cell `to` on `floor` is live (walkable itself or reached
/// via at least one walkable key cell on `floor`), excluding dead unwalkable targets.
fn target_live(to: Cell, floor: usize, heights: &Heights, tables: &Tables) -> bool {
    heights.walkable_on(to, heights.on_floor(to, floor))
        || tables.stair_keys_for(to, floor).iter().any(|&[kx, ky]| {
            let key = (i32::from(kx), i32::from(ky));
            heights.walkable_on(key, heights.on_floor(key, floor))
        })
}

/// Resolves a static unwalkable (`low_nibble` 1 or 2) cell `(cell, at)` on `floor` to its
/// entrance target cell if it belongs to a live `bin/treppe.bin` entrance, a small isolated
/// floor-0 `low_nibble == 2` pit/ladder cluster adjacent to a walkable `treppe.bin` key, or the
/// single up-screen (`(-1, -1)`) overhang cell of a walkable floor-0 `treppe.bin` key or
/// upper-floor stair (docs/decisions/movement.md, "Entrance hitboxes cover unwalkable stair keys
/// and small pits"). Never matches closed triggers on walkable `low_nibble == 0` cells.
fn unwalkable_entrance(
    cell: Cell,
    at: Level,
    floor: usize,
    heights: &Heights,
    tables: &Tables,
) -> Option<Cell> {
    let nibble = heights.nibble(cell, at)?;
    if !matches!(nibble, 1 | 2) {
        return None;
    }
    if let Some(to) = tables.stair_to(cell, floor)
        && target_live(to, floor, heights, tables)
    {
        return Some(to);
    }
    if floor == 0 && at.is_none() && nibble == 2 {
        let mut visited = Vec::with_capacity(MAX_PIT_CELLS);
        visited.push(cell);
        let mut head = 0;
        while head < visited.len() {
            let cur = visited[head];
            head += 1;
            for (dx, dy) in CARDINAL {
                let next = (cur.0 + dx, cur.1 + dy);
                if heights.nibble(next, None) == Some(2) && !visited.contains(&next) {
                    if visited.len() >= MAX_PIT_CELLS {
                        return None;
                    }
                    visited.push(next);
                }
            }
        }
        let mut best: Option<((i32, i32, i32), Cell)> = None;
        for &pit in &visited {
            for (dx, dy) in NEIGHBOURS {
                let key = (pit.0 + dx, pit.1 + dy);
                let (rx, ry) = (key.0 - cell.0, key.1 - cell.1);
                if rx.abs().max(ry.abs()) > MAX_PIT_KEY_DIST {
                    continue;
                }
                if heights.walkable_on(key, None)
                    && let Some(to) = tables.stair_to(key, 0)
                    && target_live(to, 0, heights, tables)
                {
                    let rank = (rx * rx + ry * ry, key.0, key.1);
                    if best.is_none_or(|(prev, _)| rank < prev) {
                        best = Some((rank, to));
                    }
                }
            }
        }
        if let Some((_, to)) = best {
            return Some(to);
        }
    }
    let front = (cell.0 + 1, cell.1 + 1);
    if floor == 0 && at.is_none() && nibble == 1 {
        if heights.walkable_on(front, None)
            && let Some(to) = tables.stair_to(front, 0)
            && target_live(to, 0, heights, tables)
        {
            return Some(to);
        }
    } else if floor >= 1
        && at.is_some()
        && heights.on_floor(front, floor) == at
        && heights.walkable_on(front, at)
    {
        if let Some(to) = tables.stair_to(front, floor) {
            if target_live(to, floor, heights, tables) {
                return Some(to);
            }
        } else if heights.beckons(front, at) {
            return Some(front);
        }
    }
    None
}

/// The cell under `ray`, the line of sight of a point of the screen, for a hero standing at
/// height `y` on `level`: of the cells the walk passes, on the ground and on each floor of a
/// building there that counts, the walkable one whose point at its height lies near the
/// line's crossing of that height, the nearest the eye; `None` when none does.
///
/// A floor `n` counts when its building is open to the sky, when `n` is 1 and the hero is on the
/// ground, when the building's state shows it, or when the hero stands on a floor `n`. The point
/// is the line's crossing of the ground in the cell under the screen's point, else the centre of
/// the cell found.
pub fn pick(
    ray: Ray3d,
    heights: &Heights,
    buildings: &Buildings,
    (y, level): (f32, Level),
) -> Option<Picked> {
    pick_with_tables(ray, heights, buildings, None, (y, level))
}

/// As [`pick`], also accepting static unwalkable entrance/stair cells resolved through `tables`
/// (docs/decisions/movement.md, "Entrance hitboxes cover unwalkable stair keys and small pits").
pub fn pick_with_tables(
    ray: Ray3d,
    heights: &Heights,
    buildings: &Buildings,
    tables: Option<&Tables>,
    (y, level): (f32, Level),
) -> Option<Picked> {
    let direction = ray.direction.as_vec3();
    if direction.y >= 0.0 {
        return None;
    }
    // Where the line of sight crosses a height, and how far along it.
    let along = |height: f32| (height - ray.origin.y) / direction.y;
    let crossing = |height: f32| ray.origin + direction * along(height);
    let ground = crossing(0.0);
    let start = paths::cell_of(ground.x, ground.z);
    let units = y / iso::height(iso::PIXELS_PER_MODEL_HEIGHT);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a few dozen steps, truncated as the client's `__ftol` does"
    )]
    let steps = (STEPS + (units / HEIGHT_PER_STEP).abs().trunc()) as i32;
    let own_floor = heights
        .floor(level)
        .map_or(0, |(_, floor)| usize::from(floor));
    let counts = |building: buildings::Anchor, floor: usize| {
        heights.open(building)
            || (floor == 1 && level.is_none())
            || usize::try_from(buildings::layer(buildings.state(building)))
                .is_ok_and(|shown| shown == floor)
            || floor == own_floor
    };
    let mut best: Option<(f32, Picked)> = None;
    for step in 0..steps {
        for (dx, dy) in AROUND {
            let cell = (start.0 + step + dx, start.1 + step + dy);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a global cell, below 6,400, is exact in an f32"
            )]
            let centre = iso::ground(cell.0 as f32 + 0.5, cell.1 as f32 + 0.5);
            let building = heights
                .building(centre.x, centre.z)
                .map(|(building, _)| building);
            let floors = building.map_or(0, |building| heights.floor_count(building));
            for floor in 0..=floors {
                let at = match (floor, building) {
                    (0, _) => None,
                    (_, Some(building)) if counts(building, floor) => {
                        match heights.floor_level(building, floor) {
                            Some(key) => Some(key),
                            None => continue,
                        }
                    }
                    _ => continue,
                };
                let walkable = heights.walkable_on(cell, at);
                let entrance = if walkable {
                    tables.and_then(|tables| tables.stair_to(cell, floor))
                } else if let Some(tables) = tables {
                    match unwalkable_entrance(cell, at, floor, heights, tables) {
                        Some(to) => Some(to),
                        None => continue,
                    }
                } else {
                    continue;
                };
                let Some(height) = heights.standing(centre.x, centre.z, at) else {
                    continue;
                };
                let seen = crossing(height);
                if (seen.xz() - centre.xz()).length_squared() > near() {
                    continue;
                }
                let t = along(height);
                if best.is_some_and(|(nearest, _)| nearest <= t) {
                    continue;
                }
                let point = if walkable && cell == start && at.is_none() {
                    ground.with_y(height)
                } else {
                    centre.with_y(height)
                };
                best = Some((
                    t,
                    Picked {
                        point,
                        level: at,
                        entrance,
                    },
                ));
            }
        }
    }
    best.map(|(_, picked)| picked)
}

#[cfg(test)]
mod tests {
    use opensacred_data::world::{self, Building, Layer, LayerCell, SIDE, Sector};

    use super::*;

    /// A cell of the ground: walkable unless `ground`'s low nibble makes it a mass or a wall.
    fn cell(ground: u8, flags: u8, offsets: [i8; 2], raised: i8) -> world::Cell {
        world::Cell {
            tile: 0,
            overlays: Vec::new(),
            heights: [0; 4],
            light: [255; 4],
            heights2: [raised; 4],
            offsets,
            flags,
            ground,
        }
    }

    /// Sector (0, 0), flat but for `changes`, and a building over cells 30..=32 anchored at
    /// (30, 30), a mass on the ground, of two floors, the second 112 units of the models' height
    /// up, open to the sky or not.
    fn world(changes: &[((usize, usize), world::Cell)], open: bool) -> Heights {
        let mut cells = vec![cell(0x40, 0, [0, 0], 0); SIDE * SIDE];
        let back = |v: usize| i8::try_from(30 - i64::try_from(v).unwrap()).unwrap();
        for y in 30..=32_usize {
            for x in 30..=32_usize {
                cells[y * SIDE + x] = cell(0x41, 0x1, [back(x), back(y)], 0);
            }
        }
        for ((x, y), c) in changes {
            cells[y * SIDE + x] = c.clone();
        }
        let free = LayerCell {
            heights2: [0; 4],
            offsets: [0; 2],
            flags: 0,
            ground: 0x40,
        };
        let floor = Layer {
            x: 30,
            y: 30,
            width: 3,
            height: 3,
            cells: vec![free; 9],
        };
        let sector = Sector {
            x: 0,
            y: 0,
            id: 0,
            liquids: [0; 2],
            cells,
            statics: Vec::new(),
            layers: vec![floor.clone(), floor],
            buildings: vec![Building {
                cell: u16::try_from(30 * SIDE + 30).unwrap(),
                floors: vec![1, 2],
                heights: vec![0, 112],
                open,
            }],
        };
        let mut heights = Heights::default();
        heights.add(&sector);
        heights
    }

    /// The line of sight through the point of cell fractions `(x, y)` at `height`.
    fn sight(x: f32, y: f32, height: f32) -> Ray3d {
        let point = iso::ground(x, y).with_y(height);
        let forward = iso::forward();
        Ray3d::new(point - forward * 5_000.0, Dir3::new(forward).unwrap())
    }

    /// The cell and the level of what a click picks.
    fn picked_cell(picked: Option<Picked>) -> Option<(Cell, Level)> {
        picked.map(|p| (paths::cell_of(p.point.x, p.point.z), p.level))
    }

    #[test]
    fn a_click_on_flat_ground_picks_the_point_under_the_cursor() {
        let heights = world(&[], false);
        let ray = sight(20.7, 20.5, 0.0);
        let picked = pick(ray, &heights, &Buildings::default(), (0.0, None)).unwrap();
        assert_eq!(picked.level, None);
        // The line's crossing itself, in the cell under the cursor.
        assert!(
            (picked.point - iso::ground(20.7, 20.5)).length() < 0.01,
            "{picked:?}"
        );
    }

    #[test]
    fn a_raised_cell_whose_top_shows_under_the_cursor_wins_unless_it_is_a_wall() {
        // Cell (24, 24) raised by 40 steps: its top is drawn over the flat cells up the screen.
        let top = |ground| ((24, 24), cell(ground, 0, [0, 0], 40));
        let heights = world(&[top(0x40)], false);
        let centre = iso::ground(24.5, 24.5);
        let height = heights.standing(centre.x, centre.z, None).unwrap();
        assert!(height > iso::CELL, "{height}");
        let ray = sight(24.5, 24.5, height);
        let buildings = Buildings::default();
        assert_eq!(
            picked_cell(pick(ray, &heights, &buildings, (0.0, None))),
            Some(((24, 24), None))
        );
        // A wall there: the flat ground the line reaches instead, up the screen.
        let heights = world(&[top(0x42)], false);
        let (at, level) = picked_cell(pick(ray, &heights, &buildings, (0.0, None))).unwrap();
        assert_eq!(level, None);
        assert!(at.0 < 24 && at.1 < 24, "{at:?}");
    }

    #[test]
    fn an_upper_floor_counts_when_open_or_the_heros_own() {
        let second = Some((0, 0, 2));
        let up = iso::height(112.0 * iso::PIXELS_PER_MODEL_HEIGHT);
        let ray = sight(31.5, 31.5, up);
        let buildings = Buildings::default();
        // A closed building, the hero outside: not its floor 2; the ground before the house.
        let closed = world(&[], false);
        let (at, level) = picked_cell(pick(ray, &closed, &buildings, (0.0, None))).unwrap();
        assert_eq!(level, None);
        assert!(at.0 < 30 && at.1 < 30, "{at:?}");
        // Open to the sky, or the hero on a floor 2: floor 2 of the cell under the cursor.
        let open = world(&[], true);
        assert_eq!(
            picked_cell(pick(ray, &open, &buildings, (0.0, None))),
            Some(((31, 31), second))
        );
        assert_eq!(
            picked_cell(pick(ray, &closed, &buildings, (up, second))),
            Some(((31, 31), second))
        );
    }

    #[test]
    fn a_closed_trigger_cell_is_skipped_by_pick() {
        let mut heights = world(&[], false);
        let buildings = Buildings::default();
        let ray = sight(20.5, 20.5, 0.0);
        assert_eq!(
            picked_cell(pick(ray, &heights, &buildings, (0.0, None))),
            Some(((20, 20), None))
        );
        heights.occupy((20, 20), None);
        assert_ne!(
            picked_cell(pick(ray, &heights, &buildings, (0.0, None))),
            Some(((20, 20), None))
        );
    }

    #[test]
    fn order_point_falls_back_to_ground_height_zero() {
        let buildings = Buildings::default();
        let heights = Heights::default();
        let ray = sight(12.5, 8.5, 0.0);
        let point = order_point(
            ray,
            Some(&heights),
            Some(&buildings),
            (200.0, Some((0, 0, 1))),
        );
        let expected = at_height(ray, 0.0);
        assert!(
            (point - expected).length() < 1e-3,
            "{point:?} != {expected:?}"
        );
        assert!(point.y.abs() < 1e-3, "{point:?}");
    }

    #[test]
    fn unwalkable_treppe_keys_small_nibble_2_pits_and_archways_pick_entrance_while_large_and_dead_skip()
     {
        // docs/decisions/movement.md, "Entrance hitboxes cover unwalkable stair keys and small pits"
        // (#7598, #7609):
        // 1. Live unwalkable `treppe.bin` keys pick their target; dead targets (`w == 0`) do not.
        let mut changes = vec![
            // Unwalkable `nib == 2` key at (10, 10) -> walkable target (10, 11).
            ((10, 10), cell(0x02, 0, [0, 0], 0)),
            // Dead `w == 0` target: both key (14, 10) and target (14, 11) are unwalkable.
            ((14, 10), cell(0x01, 0, [0, 0], 0)),
            ((14, 11), cell(0x01, 0, [0, 0], 0)),
            // Small 7-cell `nib == 2` pit like `tprein7.1` beside walkable key (20, 20).
            ((21, 20), cell(0x02, 0, [0, 0], 0)),
            ((20, 21), cell(0x02, 0, [0, 0], 0)),
            ((21, 21), cell(0x02, 0, [0, 0], 0)),
            ((22, 21), cell(0x02, 0, [0, 0], 0)),
            ((20, 22), cell(0x02, 0, [0, 0], 0)),
            ((21, 22), cell(0x02, 0, [0, 0], 0)),
            ((22, 22), cell(0x02, 0, [0, 0], 0)),
            // Tall cave mouth (`nib == 1` at (40, 40) directly up-screen of walkable key (41, 41)).
            ((40, 40), cell(0x01, 0, [0, 0], 0)),
            // Ordinary `nib == 1` wall far from any key.
            ((45, 45), cell(0x01, 0, [0, 0], 0)),
        ];
        // Large 20-cell `nib == 2` water strip beside walkable key (5, 40): must NOT expand.
        for x in 6..26_usize {
            changes.push(((x, 40), cell(0x02, 0, [0, 0], 0)));
        }
        let mut heights = world(&changes, false);
        let buildings = Buildings::default();
        let tables = Tables::with_stairs(&[
            ((10, 10, 0), [10, 11]),
            ((10, 11, 0), [10, 11]),
            ((14, 10, 0), [14, 11]),
            ((19, 20, 0), [20, 20]),
            ((20, 20, 0), [20, 20]),
            ((41, 41, 0), [41, 41]),
            ((5, 40, 0), [5, 40]),
        ]);

        // Unwalkable live key (10, 10) resolves to (10, 11).
        let picked = pick_with_tables(
            sight(10.5, 10.5, 0.0),
            &heights,
            &buildings,
            Some(&tables),
            (0.0, None),
        )
        .expect("unwalkable live key picks");
        assert_eq!(picked.entrance, Some((10, 11)));

        // Dead `w == 0` key (14, 10) is skipped.
        assert!(
            pick_with_tables(
                sight(14.5, 10.5, 0.0),
                &heights,
                &buildings,
                Some(&tables),
                (0.0, None)
            )
            .is_none()
        );

        // Every cell of the 7-cell pit (including far corner (22, 22)) picks (20, 20).
        for &(px, py) in &[(21.5, 20.5), (21.5, 21.5), (22.5, 22.5)] {
            let picked = pick_with_tables(
                sight(px, py, 0.0),
                &heights,
                &buildings,
                Some(&tables),
                (0.0, None),
            )
            .expect("small pit cell picks entrance");
            assert_eq!(picked.entrance, Some((20, 20)), "at ({px}, {py})");
        }

        // Large 20-cell `nib == 2` strip does NOT expand.
        assert!(
            pick_with_tables(
                sight(7.5, 40.5, 0.0),
                &heights,
                &buildings,
                Some(&tables),
                (0.0, None)
            )
            .is_none()
        );

        // Single up-screen `nib == 1` cell (40, 40) above cave mouth (41, 41) picks (41, 41).
        let cave = pick_with_tables(
            sight(40.5, 40.5, 0.0),
            &heights,
            &buildings,
            Some(&tables),
            (0.0, None),
        )
        .expect("cave archway picks");
        assert_eq!(cave.entrance, Some((41, 41)));

        // Unrelated `nib == 1` wall (45, 45) still returns None.
        assert!(
            pick_with_tables(
                sight(45.5, 45.5, 0.0),
                &heights,
                &buildings,
                Some(&tables),
                (0.0, None)
            )
            .is_none()
        );

        // Closed trigger on walkable `nib == 0` key (41, 41) is NOT bypassed.
        heights.occupy((41, 41), None);
        assert!(
            pick_with_tables(
                sight(41.5, 41.5, 0.0),
                &heights,
                &buildings,
                Some(&tables),
                (0.0, None)
            )
            .is_none()
        );

        // Upper-floor (`floor >= 1`) unwalkable cell directly up-screen `(-1, -1)` of a walkable
        // stair cell (`beckons` nibble 5) resolves to that stair cell.
        let mut floor_cells = vec![
            LayerCell {
                heights2: [0; 4],
                offsets: [0; 2],
                flags: 0,
                ground: 0x40,
            };
            9
        ];
        // (30, 30) is local index 0 (unwalkable `nib == 1`); (31, 31) is local index 4 (`nib == 5` stair).
        floor_cells[0].ground = 0x41;
        floor_cells[4].ground = 0x45;
        let floor = Layer {
            x: 30,
            y: 30,
            width: 3,
            height: 3,
            cells: floor_cells,
        };
        let mut upper_cells = vec![cell(0x41, 0, [0, 0], 0); SIDE * SIDE];
        let back = |v: usize| i8::try_from(30 - i64::try_from(v).unwrap()).unwrap();
        for y in 30..=32_usize {
            for x in 30..=32_usize {
                upper_cells[y * SIDE + x] = cell(0x41, 0x1, [back(x), back(y)], 0);
            }
        }
        let sector = Sector {
            x: 0,
            y: 0,
            id: 0,
            liquids: [0; 2],
            cells: upper_cells,
            statics: Vec::new(),
            layers: vec![floor.clone(), floor],
            buildings: vec![Building {
                cell: u16::try_from(30 * SIDE + 30).unwrap(),
                floors: vec![1, 2],
                heights: vec![0, 112],
                open: true,
            }],
        };
        let mut upper_heights = Heights::default();
        upper_heights.add(&sector);
        let up = iso::height(112.0 * iso::PIXELS_PER_MODEL_HEIGHT);
        let second = Some((0, 0, 2));
        let upper_picked = pick_with_tables(
            sight(30.5, 30.5, up),
            &upper_heights,
            &buildings,
            Some(&tables),
            (up, second),
        )
        .expect("upper-floor stair overhang picks");
        assert_eq!(upper_picked.level, second);
        assert_eq!(upper_picked.entrance, Some((31, 31)));
    }
}
