//! The hero's defence under Shift (#3392; docs/re/fight.md, "The hero's defence"): standing with
//! no order, in its fight stance, Shift held (the walk's key) and no mouse button held, the hero
//! plays its defending clip of what it holds (`motions::Slots::defend_slot`, the slots 53 to 65
//! that its model has), blended in over 0.25 s at its attack speed, at the world's ticks, again
//! and again while that holds, each clip ending 0.2 s before its end (`0x544890` at
//! `0x5460EB`–`0x546467`, `0x544B6A`–`0x5450B4`). While the clip plays past its blend, a strike
//! meets the hero's `D` eight times and its four resistances twice (`fight::resolve`,
//! `opensacred_rules::fight::Combat::defending`). A class whose model lacks the slot does not defend:
//! the Dwarf and the Daemon, the Wood Elf with her bow.

use std::time::Duration;

use bevy::prelude::*;

use crate::frame::{Step, Unpaused, WorldTick};
use crate::hero::{self, Body, Clips, GameSpeed};

/// The defending clip's blend in (`0x593320`'s 0.25), and how much of it is left as it ends
/// (`0x545204`).
const BLEND: f32 = 0.25;
const ENDS_LEFT: f32 = 0.2;

/// The hero playing its defending clip: whether its blend in is over, from which a strike meets
/// its defence.
#[derive(Component, Debug, Default)]
pub struct Defending {
    pub on: bool,
}

/// Starts, holds and ends the hero's defending clip.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its queries with their filters"
)]
fn defend(
    mut commands: Commands,
    tick: Res<WorldTick>,
    keys: crate::controls::Keys,
    buttons: Res<ButtonInput<MouseButton>>,
    nearest: Res<crate::crowd::Nearest>,
    (clips, speed, animations): (
        Option<Res<Clips>>,
        Res<GameSpeed>,
        Res<Assets<AnimationClip>>,
    ),
    mut heroes: Query<
        (
            Entity,
            &Body,
            Option<&mut Defending>,
            (
                Option<&crate::fight::Holding>,
                Option<&crate::fight::Combat>,
            ),
            (
                Has<crate::attack::Attack>,
                Has<crate::attack::Striking>,
                Has<crate::making::Playing>,
                Has<crate::npcs::Dies>,
                Has<crate::fight::Downed>,
            ),
        ),
        With<Body>,
    >,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(clips) = clips else {
        return;
    };
    let Some((node, clip)) = clips.defend.clone() else {
        return;
    };
    let Some((mut player, mut transitions)) = clips.player.and_then(|e| players.get_mut(e).ok())
    else {
        return;
    };
    let length = animations
        .get(&clip)
        .map_or(0.0, AnimationClip::duration)
        .max(0.01);
    for (hero, body, defending, (holding, combat), (attack, striking, making, dies, downed)) in
        &mut heroes
    {
        let busy = attack || striking || making || dies || downed || body.moving().is_some();
        if let Some(mut defending) = defending {
            let played = player
                .animation(node)
                .filter(|_| transitions.get_main_animation() == Some(node))
                .map(|active| {
                    (
                        (length - active.seek_time()).max(0.0) / active.speed().max(0.001),
                        active.elapsed(),
                    )
                });
            match holds(busy, played) {
                Some(on) => defending.on = on,
                None => {
                    commands.entity(hero).remove::<Defending>();
                }
            }
            continue;
        }
        let button =
            buttons.any_pressed([MouseButton::Left, MouseButton::Right, MouseButton::Middle]);
        if busy
            || tick.seconds.is_none()
            || !hero::in_fight(&nearest, holding)
            || button
            || !keys.pressed(crate::controls::Action::Walk)
        {
            continue;
        }
        // At its attack speed over 100 (`0x584FE0`, held at 220).
        let rate = combat.map_or(100.0, |combat| combat.speed.min(220.0)) / 100.0;
        transitions
            .play(&mut player, node, Duration::from_secs_f32(BLEND))
            .set_speed(speed.0 * rate);
        commands.entity(hero).insert(Defending::default());
        debug!("hero defence: {hero} defends");
    }
}

/// Whether the hero's defending clip goes on, and then whether a strike meets its defence, its
/// blend in over; none where it ends: `played` the seconds of its clip left at its rate and the
/// seconds it has played, none where another clip has taken its place. It plays out to
/// [`ENDS_LEFT`] before its end, then the hero stands and the next tick's test starts it again;
/// an order, a walk or a fall, which make the hero `busy`, end it at once.
fn holds(busy: bool, played: Option<(f32, f32)>) -> Option<bool> {
    match played {
        Some((left, elapsed)) if !busy && left >= ENDS_LEFT => Some(elapsed >= BLEND),
        _ => None,
    }
}

/// The hero's defence under Shift.
pub struct HeroDefencePlugin;

impl Plugin for HeroDefencePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            defend
                .after(hero::run)
                .in_set(Unpaused)
                .in_set(Step::HeroMove),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seconds of the defending clip in the tests.
    const LENGTH: f32 = 1.6;

    /// A hero of the attack speed `speed` that stands in its stance, its nearest hostile 200
    /// away, Shift held and no button, its model's defending clip of [`LENGTH`] at the node 5,
    /// and its model's player: the app, the hero and the player.
    fn standing(speed: f32) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WorldTick>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Assets<AnimationClip>>()
            .insert_resource(GameSpeed(1.25))
            .add_systems(Update, defend);
        let world = app.world_mut();
        let mut clip = AnimationClip::default();
        clip.set_duration(LENGTH);
        let clip = world.resource_mut::<Assets<AnimationClip>>().add(clip);
        let player = world
            .spawn((AnimationPlayer::default(), AnimationTransitions::new()))
            .id();
        let mut clips = Clips::played_by(player);
        clips.defend = Some((AnimationNodeIndex::new(5), clip));
        world.insert_resource(clips);
        let mut nearest = crate::crowd::Nearest::default();
        nearest.found = true;
        nearest.distance = 200.0;
        world.insert_resource(nearest);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        let hero = world
            .spawn((
                Body::standing(),
                crate::fight::Combat(opensacred_rules::fight::Combat {
                    attack: 100.0,
                    defence: 100.0,
                    damage: [[0.0; 2]; 4],
                    resistance: [0.0; 4],
                    damping: [0; 4],
                    speed,
                    pace: 100.0,
                    multipliers: [1.0; 4],
                    resistance_factors: [1.0; 4],
                    spells: [1.0; 4],
                    cast: opensacred_rules::fight::CAST_SPEED,
                    attributes: [0.0; 6],
                    attack_factor: 1.0,
                    defence_factor: 1.0,
                }),
            ))
            .id();
        (app, hero, player)
    }

    /// One frame of `app`, a tick of the world's in it where `ticked`.
    fn frame(app: &mut App, ticked: bool) {
        app.world_mut().resource_mut::<WorldTick>().seconds = ticked.then_some(0.1);
        app.update();
    }

    /// The rate of the defending clip that the hero plays after a frame at a tick, the hero of
    /// [`standing`] changed by `change`; none where it does not defend.
    fn defends_at(speed: f32, change: impl FnOnce(&mut World, Entity)) -> Option<f32> {
        let (mut app, hero, player) = standing(speed);
        change(app.world_mut(), hero);
        frame(&mut app, true);
        let world = app.world();
        world.get::<Defending>(hero)?;
        world
            .get::<AnimationPlayer>(player)?
            .animation(AnimationNodeIndex::new(5))
            .map(|active| active.speed())
    }

    #[test]
    fn the_hero_defends_standing_in_its_stance_with_shift_held_and_no_button_at_a_tick() {
        // docs/re/fight.md, "The hero's defence", "When" and "The clip": at the rate of its
        // attack speed over 100, held at 220, times the game's speed.
        let rate = defends_at(154.0, |_, _| {}).expect("it defends");
        assert!((rate - 1.25 * 1.54).abs() < 1e-5, "{rate}");
        let held = defends_at(300.0, |_, _| {}).expect("it defends");
        assert!((held - 1.25 * 2.2).abs() < 1e-5, "{held}");
        // Between the world's ticks, nothing starts.
        let (mut app, hero, _) = standing(154.0);
        frame(&mut app, false);
        assert!(app.world().get::<Defending>(hero).is_none());
        // Shift not held, or a mouse button held: no defence.
        let released = defends_at(154.0, |world, _| {
            world
                .resource_mut::<ButtonInput<KeyCode>>()
                .release(KeyCode::ShiftLeft);
        });
        assert_eq!(released, None);
        for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
            let pressed = defends_at(154.0, |world, _| {
                world
                    .resource_mut::<ButtonInput<MouseButton>>()
                    .press(button);
            });
            assert_eq!(pressed, None, "{button:?}");
        }
        // Out of its stance: its nearest hostile at 350 or beyond, or none found; 1,000 with a
        // ranged weapon in hand.
        let at = |distance: f32, found: bool, ranged: bool| {
            defends_at(154.0, |world, hero| {
                let mut nearest = world.resource_mut::<crate::crowd::Nearest>();
                nearest.distance = distance;
                nearest.found = found;
                world
                    .entity_mut(hero)
                    .insert(crate::fight::Holding(crate::fight::Holds {
                        ranged,
                        ..Default::default()
                    }));
            })
            .is_some()
        };
        assert!(at(349.0, true, false));
        assert!(!at(350.0, true, false));
        assert!(!at(200.0, false, false));
        assert!(at(999.0, true, true));
        assert!(!at(1_000.0, true, true));
        // An order under way, a fall or a death: none.
        let ordered = defends_at(154.0, |world, hero| {
            let foe = world.spawn_empty().id();
            world
                .entity_mut(hero)
                .insert(crate::attack::Attack::ordered(foe));
        });
        assert_eq!(ordered, None);
        let downed = defends_at(154.0, |world, hero| {
            world.entity_mut(hero).insert(crate::fight::Downed {
                left: 5.0,
                from: Vec3::ZERO,
                thrown: 0.0,
            });
        });
        assert_eq!(downed, None);
        let dying = defends_at(154.0, |world, hero| {
            world.entity_mut(hero).insert(crate::npcs::Dies::default());
        });
        assert_eq!(dying, None);
        // A model without the defending slot: the Dwarf, the Daemon, the Wood Elf with her bow.
        let lacking = defends_at(154.0, |world, _| {
            world.resource_mut::<Clips>().defend = None;
        });
        assert_eq!(lacking, None);
    }

    #[test]
    fn the_defending_clip_ends_0_2_s_before_its_end_and_at_an_order_and_starts_again() {
        // docs/re/fight.md, "The hero's defence", "The clip": it ends once less than 0.2 s of it
        // is left, and the same test, Shift still held, starts it again.
        let node = AnimationNodeIndex::new(5);
        let (mut app, hero, player) = standing(154.0);
        frame(&mut app, true);
        let rate = 1.25 * 1.54;
        let seek = |app: &mut App, left: f32| {
            let mut played = app.world_mut().get_mut::<AnimationPlayer>(player).unwrap();
            played
                .animation_mut(node)
                .unwrap()
                .seek_to(LENGTH - left * rate);
        };
        // Its blend in not over, a strike meets the plain defence.
        assert!(!app.world().get::<Defending>(hero).unwrap().on);
        // 0.3 s of its clip left at its rate: it holds, between the ticks too.
        seek(&mut app, 0.3);
        frame(&mut app, false);
        assert!(app.world().get::<Defending>(hero).is_some());
        // Less than 0.2 s: it ends, and the next tick's test starts it again, Shift still held.
        seek(&mut app, 0.15);
        frame(&mut app, false);
        assert!(app.world().get::<Defending>(hero).is_none());
        frame(&mut app, true);
        assert!(app.world().get::<Defending>(hero).is_some());
        let played = app.world().get::<AnimationPlayer>(player).unwrap();
        assert!(played.animation(node).unwrap().seek_time() < 0.01);
        // An order ends it at once.
        let foe = app.world_mut().spawn_empty().id();
        app.world_mut()
            .entity_mut(hero)
            .insert(crate::attack::Attack::ordered(foe));
        frame(&mut app, false);
        assert!(app.world().get::<Defending>(hero).is_none());
    }

    #[test]
    fn a_strike_meets_the_defence_once_its_blend_is_over_until_0_2_s_before_its_end() {
        // docs/re/fight.md, "The hero's defence", "What it gives" and "Seen".
        assert_eq!(holds(false, Some((1.0, 0.0))), Some(false));
        assert_eq!(holds(false, Some((1.0, BLEND - 0.01))), Some(false));
        assert_eq!(holds(false, Some((1.0, BLEND))), Some(true));
        assert_eq!(holds(false, Some((0.2, 1.0))), Some(true));
        // Less than 0.2 s of its clip left, another clip in its place, or an order, a walk or a
        // fall: it ends.
        assert_eq!(holds(false, Some((0.19, 1.0))), None);
        assert_eq!(holds(false, None), None);
        assert_eq!(holds(true, Some((1.0, 1.0))), None);
    }
}
