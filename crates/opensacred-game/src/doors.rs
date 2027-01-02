//! The doors that the hero opens and closes (#372; docs/re/fight.md, "Doors in the way"). The
//! client's left click sends the hero the event 7 with the object under the cursor (`0x6172C0`),
//! whose AI's state 1 (`0x53A170`) walks it to a door and, standing within 300 of it, sends the
//! door the event `0x21` (`0x44BCD0`): a closed door opens, an open one closes, its trigger's
//! cells with it, and the door keeps the hero's mark, so that no townsperson closes it again.
//!
//! The door is the one that the cursor picks by its model's rectangle (`under_cursor`, #2873); the
//! hero walks by a way to the door's point on its own side, as a creature does
//! (`opensacred_rules::ways::DoorPoints`, `ai::door_point`, #3831), in place of the click's
//! ground, which over a door's tall model lies in the room behind it, and turns the door once it
//! stands within 300 of it on a layer that meets the door's, stopping short on one that does not.
//!
//! The hero's way passes the cells of a closed door that no barred trigger holds ([`ClosedDoors`]),
//! and as its next step would enter one the hero stands, opens the door as a hero and goes on
//! once its cells are free (`hero::run`, #3832), where the original's way never passes a closed
//! door (docs/decisions/movement.md, "Hero opens the doors on its way").

use std::collections::HashMap;

use bevy::prelude::*;

use crate::attack::{self, Aim};
use crate::buildings::Layered;
use crate::frame::{Control, Step, Unpaused};
use crate::hero::{self, Body};
use crate::hud::Pointer;
use crate::npcs::{Door, Npcs, Object, Swing};
use crate::terrain::{Heights, Level};
use opensacred_rules::minds::{AT_THE_DOOR_POINT, meets, opens_within, rides_through};

/// The door that the hero was sent to by a click, which it turns as it stands near.
#[derive(Component)]
pub struct Opens(Entity);

#[cfg(test)]
impl Opens {
    /// A hero walking to open `door`, for other modules' tests.
    pub(crate) fn for_test(door: Entity) -> Self {
        Self(door)
    }
}

/// The hero's walk to open a door as a save keeps it (#3763): the door by its name.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the containers' of its name, which the saves' layout test traces by name
// (#2306); RON writes no struct names.
#[serde(rename = "SavedDoorOpens")]
pub struct SavedOpens {
    #[serde(with = "crate::names::required")]
    target: Entity,
}

impl bevy::ecs::entity::MapEntities for SavedOpens {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.target = mapper.get_mapped(self.target);
    }
}

impl crate::doings::Saves for Opens {
    type Saved = SavedOpens;

    fn saved(&self, _: &crate::doings::Moment) -> Option<SavedOpens> {
        Some(SavedOpens { target: self.0 })
    }

    fn again(saved: SavedOpens, _: &crate::doings::Moment) -> Option<Self> {
        Some(Self(crate::names::found(Some(saved.target))?))
    }
}

/// On a press of the left button that went to no attack, the door that the cursor picks
/// (`under_cursor`) becomes the hero's to turn, and the hero goes by a way to the door's point
/// on its own side on its level, its outer point on the ground and its inner on a building's
/// floor (`0x53A170`, `0x43B290`; docs/re/fight.md, "The hero's click"), or stands where it is
/// within 25 of it along each axis, in place of the click's ground (`hero::steer`), as near as its
/// way goes where none reaches the point (docs/decisions/fight.md, "The hero's walk to a door with
/// no way"); a mounted hero only approaches the 19 gate types (`rides_through`) and dismounts on
/// any other door (`0x53A170`, docs/re/fight.md, "Doors in the way"); any press ends the last
/// such order.
/// A [`crate::hero::Deaf`] hero loses the press, its last order kept.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
pub(crate) fn pick(
    mut commands: Commands,
    buttons: Res<ButtonInput<MouseButton>>,
    (pointer, under): (Res<Pointer>, Res<crate::under_cursor::UnderCursor>),
    aim: Res<Aim>,
    doors: Query<(&Door, &Object)>,
    mut heroes: Query<
        (Entity, &Transform, &mut Body, Option<&crate::riding::Seat>),
        Without<crate::hero::Deaf>,
    >,
    npcs: Option<Res<crate::npcs::Npcs>>,
    heights: Option<Res<crate::terrain::Heights>>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    for (hero, ..) in &heroes {
        commands.entity(hero).remove::<Opens>();
    }
    if pointer.0.is_none() || aim.0 {
        return;
    }
    let Some((entity, door, object)) = under
        .0
        .and_then(|entity| doors.get(entity).ok().map(|(door, at)| (entity, door, at)))
    else {
        return;
    };
    let points = npcs
        .as_deref()
        .zip(heights.as_deref())
        .map(|(npcs, heights)| crate::ai::door_points(door, npcs.door_cell(door), heights));
    for (hero, transform, mut body, seat) in &mut heroes {
        if seat.is_some_and(crate::riding::Seat::busy) {
            continue;
        }
        // A rider in the saddle only opens the 19 gate/palisade/fence/cage types; another door
        // takes its mount as its target and dismounts it (`0x53A170`, docs/re/fight.md, "Doors in
        // the way").
        if seat.is_some_and(|seat| seat.ridden().is_some()) && !rides_through(door.kind()) {
            debug!(
                "doors: the mounted hero dismounts instead of opening door {entity} (kind {})",
                door.kind()
            );
            body.stop();
            commands.queue(move |world: &mut World| {
                crate::riding::get_off(world, hero, (true, true));
            });
            continue;
        }
        let (Some(points), Some(heights)) = (points, heights.as_deref()) else {
            continue;
        };
        let here = transform.translation;
        let level = body.level();
        let point = crate::ai::door_point(points, object.at, here, level, heights);
        debug!("doors: the hero goes to turn {entity} from {point}");
        if stands(here, point) {
            body.stop();
        } else {
            body.send_onto(point, level);
        }
        commands.entity(hero).insert(Opens(entity));
    }
}

/// Whether a hero at `hero` stands rather than walks to a door's point at `point`: within
/// [`AT_THE_DOOR_POINT`] of it along each axis.
fn stands(hero: Vec3, point: Vec3) -> bool {
    let off = (point - hero).abs();
    off.x <= AT_THE_DOOR_POINT && off.z <= AT_THE_DOOR_POINT
}

/// The cells of the doors that the hero opens on its way, at their levels: those of each door
/// closed whose trigger is not barred (#3832).
#[derive(Resource, Default)]
pub struct ClosedDoors(HashMap<((i32, i32), Level), Entity>);

impl ClosedDoors {
    /// The closed door whose trigger closes `cell` at `level`, if any.
    pub fn at(&self, cell: (i32, i32), level: Level) -> Option<Entity> {
        self.0.get(&(cell, level)).copied()
    }
}

/// Lists the cells of the doors closed and not barred, for the hero's way (`hero::run`).
fn list_closed(
    mut closed: ResMut<ClosedDoors>,
    doors: Query<(Entity, &Door)>,
    (npcs, heights): (Option<Res<Npcs>>, Option<Res<Heights>>),
) {
    closed.0.clear();
    let (Some(npcs), Some(heights)) = (npcs, heights) else {
        return;
    };
    for (entity, door) in &doors {
        if door.open || npcs.locked(door) {
            continue;
        }
        for cell in npcs.door_cells(door, &heights) {
            closed.0.insert(cell, entity);
        }
    }
}

/// The hero sent to a door, at each tick of its way there and once it stands (the AI's state 1
/// in its sub-state 2, `0x53A170`; docs/re/fight.md, "Doors in the way"): on a layer that does not
/// meet the door's ([`meets`]) it stops and gives up (`0x53BDD4`–`0x53BDF4`); once its way
/// ends, within 300 of the door's logical position (`npcs::Object`) it turns it, as a hero, else
/// it gives up (`0x53BE8C`).
fn turn(
    mut commands: Commands,
    mut doors: Query<(&Object, &Layered, &mut Door)>,
    mut heroes: Query<(
        Entity,
        &Transform,
        &mut Body,
        &Opens,
        Option<&crate::riding::Seat>,
    )>,
    heights: Option<Res<Heights>>,
) {
    let Some(heights) = heights else {
        return;
    };
    for (hero, transform, mut body, opens, seat) in &mut heroes {
        let Ok((at, door_layer, door)) = doors.get_mut(opens.0) else {
            commands.entity(hero).remove::<Opens>();
            continue;
        };
        if seat.is_some_and(|seat| seat.ridden().is_some()) && !rides_through(door.kind()) {
            debug!(
                "doors: the mounted hero stops short of non-gate door {} (kind {})",
                opens.0,
                door.kind()
            );
            body.stop();
            commands.entity(hero).remove::<Opens>();
            commands.queue(move |world: &mut World| {
                crate::riding::get_off(world, hero, (true, true));
            });
            continue;
        }
        let here = transform.translation;
        let layer = Layered::at(&heights, here.x, here.z, body.level()).layer;
        if !meets(layer, door_layer.layer) {
            debug!(
                "doors: the hero on the layer {layer} stops short of {}",
                opens.0
            );
            body.stop();
            commands.entity(hero).remove::<Opens>();
            continue;
        }
        // Its walk there, ordered for the world's next tick or begun (`hero::Body`).
        if body.target().is_some() || body.ordered() {
            continue;
        }
        commands.entity(hero).remove::<Opens>();
        if turns((here, layer), (at.at, door_layer.layer)) {
            debug!("doors: the hero turns {}", opens.0);
            commands.entity(opens.0).insert(Swing::by_hero(!door.open));
        }
    }
}

/// Whether a hero standing at `hero` on its layer turns the door at `door` on its own: within
/// [`OPENS_WITHIN`](opensacred_rules::minds::OPENS_WITHIN) of it on the ground, rounded ([`opens_within`]), on a layer that meets the
/// door's ([`meets`]).
fn turns((hero, layer): (Vec3, i32), (door, door_layer): (Vec3, i32)) -> bool {
    opens_within((door - hero).xz().length()) && meets(layer, door_layer)
}

/// The doors that the hero opens and closes.
pub struct DoorsPlugin;

impl Plugin for DoorsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ClosedDoors>().add_systems(
            Update,
            (
                list_closed.before(hero::run),
                pick.in_set(Control)
                    .in_set(crate::frame::OnWorld)
                    .after(attack::aim)
                    .after(hero::steer),
                turn.after(hero::run),
            )
                .in_set(Unpaused)
                .in_set(Step::HeroMove),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_turns_a_door_it_stands_within_300_of_on_a_layer_that_meets_its() {
        let door = Vec3::new(1000.0, 0.0, 1000.0);
        let ground = |at: Vec3| (at, 0);
        assert!(turns(
            ground(door + Vec3::new(200.0, 50.0, 200.0)),
            ground(door)
        ));
        assert!(turns(
            ground(door + Vec3::new(300.0, 0.0, 0.0)),
            ground(door)
        ));
        // Rounded to the nearest, 300.4 off (#4424).
        assert!(turns(
            ground(door + Vec3::new(300.4, 0.0, 0.0)),
            ground(door)
        ));
        assert!(!turns(
            ground(door + Vec3::new(250.0, 0.0, 250.0)),
            ground(door)
        ));
        // From a building's first floor it turns a door on the ground, from its second not.
        let near = door + Vec3::new(100.0, 0.0, 0.0);
        assert!(turns((near, 1), ground(door)));
        assert!(!turns((near, 2), ground(door)));
        assert!(turns((near, 2), (door, 2)));
    }

    #[test]
    fn a_closed_doors_cells_are_found_while_they_are_listed() {
        let door = Entity::from_raw_u32(7).unwrap();
        let mut closed = ClosedDoors::default();
        closed.0.insert(((3724, 88), None), door);
        assert_eq!(closed.at((3724, 88), None), Some(door));
        assert_eq!(closed.at((3723, 88), None), None);
        closed.0.clear();
        assert_eq!(closed.at((3724, 88), None), None);
    }

    #[test]
    fn the_hero_stands_within_25_of_the_doors_point_along_each_axis() {
        let point = Vec3::new(1000.0, 0.0, 1000.0);
        assert!(stands(point + Vec3::new(25.0, 40.0, -25.0), point));
        assert!(stands(point + Vec3::new(-24.0, 0.0, 7.0), point));
        assert!(!stands(point + Vec3::new(26.0, 0.0, 0.0), point));
        assert!(!stands(point + Vec3::new(0.0, 0.0, -30.0), point));
    }

    #[test]
    fn mounted_hero_clicking_house_door_dismounts_while_gate_sets_opens() {
        // #7305: `doors::pick` checks `Seat::Riding` + `rides_through` (`0x53A170`).
        let run = |door_kind: u32| {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .init_resource::<ButtonInput<MouseButton>>()
                .insert_resource(Pointer(Some(Vec2::ZERO)))
                .init_resource::<crate::under_cursor::UnderCursor>()
                .init_resource::<Aim>()
                .insert_resource(crate::npcs::Npcs::with_gear(&[]))
                .insert_resource(crate::ai::tests::open_field())
                .add_systems(Update, pick);
            let at = crate::iso::ground(10.0, 10.0);
            let door = app
                .world_mut()
                .spawn((
                    Door::for_test_kind(door_kind, false),
                    Object {
                        at: at + Vec3::X * 150.0,
                        level: None,
                    },
                ))
                .id();
            let horse = app
                .world_mut()
                .spawn((
                    Transform::from_translation(at),
                    crate::riding::Horse { class: 1 },
                ))
                .id();
            let mut body = Body::standing();
            body.send_onto(at + Vec3::X * 300.0, None);
            let hero = app
                .world_mut()
                .spawn((
                    Transform::from_translation(at),
                    body,
                    crate::riding::Seat::Riding {
                        horse,
                        speeds: [120.0, 300.0],
                        offset: Vec3::ZERO,
                    },
                ))
                .id();
            app.world_mut()
                .entity_mut(horse)
                .insert(crate::riding::Ridden::by(hero, None));
            app.world_mut()
                .resource_mut::<crate::under_cursor::UnderCursor>()
                .0 = Some(door);
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            app.update();
            let mounted = app
                .world()
                .get::<crate::riding::Seat>(hero)
                .is_some_and(|seat| seat.ridden().is_some());
            let has_opens = app.world().get::<Opens>(hero).is_some();
            let ordered = app.world().get::<Body>(hero).unwrap().ordered();
            (mounted, has_opens, ordered)
        };
        // Non-gate house door (5700): stops, dismounts, never inserts `Opens`.
        assert_eq!(run(5700), (false, false, false));
        // Gate (5740, in `rides_through`): stays mounted and inserts `Opens`.
        assert_eq!(run(5740), (true, true, true));
    }

    #[test]
    fn mounted_hero_in_turn_drops_non_gate_opens_and_dismounts() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(crate::ai::tests::open_field())
            .add_systems(Update, turn);
        let at = crate::iso::ground(10.0, 10.0);
        let door = app
            .world_mut()
            .spawn((
                Door::for_test_kind(5700, false),
                Object {
                    at: at + Vec3::X * 50.0,
                    level: None,
                },
                Layered {
                    building: None,
                    layer: 0,
                    open: false,
                },
            ))
            .id();
        let horse = app
            .world_mut()
            .spawn((
                Transform::from_translation(at),
                crate::riding::Horse { class: 1 },
            ))
            .id();
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_translation(at),
                Body::standing(),
                Opens(door),
                crate::riding::Seat::Riding {
                    horse,
                    speeds: [120.0, 300.0],
                    offset: Vec3::ZERO,
                },
            ))
            .id();
        app.world_mut()
            .entity_mut(horse)
            .insert(crate::riding::Ridden::by(hero, None));
        app.update();
        assert!(app.world().get::<Opens>(hero).is_none());
        assert!(app.world().get::<Swing>(door).is_none());
        assert!(
            app.world()
                .get::<crate::riding::Seat>(hero)
                .is_none_or(|seat| seat.ridden().is_none())
        );
    }
}
