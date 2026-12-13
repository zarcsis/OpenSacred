//! The hero's order and its art's action by its style ([`make`]; docs/re/arts.md, "An art in a
//! strike", "The special weapon arts"), with a bow's or a gun's shot of an art ([`bow_shot`]), the
//! Dwarf's sight and his `Rundum`'s gathering ([`in_sight`], [`gathers`]), a `Rundum`'s points
//! ([`rundum_points`]), the guns' sounds ([`gun_sound`]) and the whirling blow's spin ([`spin`]).
//!
//! The order needs the art ready and of a style whose action is read; the hero comes on to within
//! 10 of the reach of the two creatures, turns to the target and plays its class's clip of the art
//! at its rate ([`art_rate`]); the strikes are the rules' (`arts::attacke_target`,
//! `fight::art_strike`), the first starting the regeneration of every art of its kind. A spell is
//! cast where the hero stands and acts once the share of its clip still to play falls below its
//! own (`opensacred_rules::spells`, #872), and `spells` carries out what it does.

use super::*;

/// The distance of `point` from the segment from `from` to `to` (`0x6226B0`).
pub(super) fn segment_distance(point: Vec2, from: Vec2, to: Vec2) -> f32 {
    let line = to - from;
    let along = if line.length_squared() > f32::EPSILON {
        ((point - from).dot(line) / line.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (from + line * along - point).length()
}

/// The rate the hero's art of `action` plays its clip at, before its motion's own factor: from the
/// saddle by its `saddle` rate, the attack's clip speed (`0x593320`'s rate; seen 1.54 at the speed
/// 154, #2908) or 1.0; on foot its `rate` times the casts' rate (the Dwarf's guns', `0x518CF6`,
/// #4374), itself where it is fixed, or times the attack's clip speed, by what `action` takes.
pub(super) fn art_rate(
    action: &hero::ArtNode,
    rate: f32,
    saddle: Option<SaddleRate>,
    (clip_speed, cast_rate): (f32, f32),
) -> f32 {
    match saddle {
        Some(SaddleRate::Attack) => clip_speed,
        Some(SaddleRate::One) => 1.0,
        None if action.cast => cast_rate * rate,
        None if action.fixed => rate,
        None => clip_speed * rate,
    }
}

/// A whole distance on the ground, as the original's integer square root gives it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a distance on the ground, whole and positive, far below the integers' range"
)]
pub(crate) fn whole_distance(a: Vec3, b: Vec3) -> u32 {
    (a - b).xz().length().round() as u32
}

/// The art whose shot the art `art` makes with a weapon in hand, `ranged` a bow or a crossbow and
/// `gun` a gun: a class's own `Rundum`, `Hardhit` or `Attacke`, the Daemon's 1092 among them, with
/// a bow or a crossbow and not a gun (`0x4FD0F0`, `0x51B475`; #2238, #2275, #5042); none for any
/// other art or weapon.
pub(super) fn bow_shot(art: u16, ranged: bool, gun: bool) -> Option<u16> {
    [
        (arts::bow_rundum as fn(u16) -> bool, arts::BOW_RUNDUM),
        (arts::bow_hardhit, arts::BOW_HARDHIT),
        (arts::bow_attacke, arts::BOW_ATTACKE),
    ]
    .into_iter()
    .find(|(own, _)| own(art))
    .map(|(_, shot)| shot)
    .filter(|_| ranged && !gun)
}

/// The hero's order (`0x4FD0F0`) and its art's action (the executors, `0x4FF0B0`, `0x5038F0`):
/// it comes on to within 10 of the reach of the two creatures, or makes it where it stands for
/// an art of the distance 0, then plays its art's clip and strikes: an `Attacke` at each of its
/// clip's hit points, on its target or the next hostile creature within the reach and 45, and
/// ends with none or after its last; a `Rundum`, the Gladiator's from 0.3 of its clip, about its
/// weapon's or its hand's bone, on the nearest creature within its radius but the one it struck
/// last, until its clip ends; a `Hardhit` once at its hit point, on its target. The Dwarf's three
/// with a gun are made where he stands, a pistol's by a line of sight, his `Attacke` striking its
/// one target at any distance and his `Rundum` its target and those it gathered in turn, a shot at
/// each hit point (#3122). The first strike, or a `Rundum`'s start, starts the regeneration. The
/// spells' casts and the special weapon arts are carried out in their styles' arms, told there.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::too_many_lines,
    reason = "a Bevy system takes its resources and queries as arguments; the order and its three \
              styles read best together"
)]
pub(super) fn make(
    mut commands: Commands,
    (tick, speed, buttons, clock, rules): (
        Res<WorldTick>,
        Res<GameSpeed>,
        Res<ButtonInput<MouseButton>>,
        Option<Res<crate::daynight::Clock>>,
        Res<fight::Rules>,
    ),
    experience: Res<Experience>,
    clips: Option<Res<Clips>>,
    mut arts: Option<ResMut<HeroArts>>,
    mut dice: ResMut<Dice>,
    (animations, factors, sets, tables, graphs): (
        Res<Assets<AnimationClip>>,
        Res<crate::motions::Factors>,
        Option<Res<crate::sets::WeaponSets>>,
        Option<Res<crate::drops::Tables>>,
        Res<Assets<AnimationGraph>>,
    ),
    mut heroes: Query<
        (
            Entity,
            &mut Transform,
            &mut Body,
            &Making,
            Option<&mut Playing>,
            Option<&Combat>,
            Option<&hero::Size>,
            Option<&fight::Holding>,
            Option<&fight::Frenzy>,
            Option<&crate::riding::Seat>,
            Option<&fight::Base>,
            Option<&crate::effects::Effects>,
            Has<OnTheWay>,
        ),
        (
            Without<Dies>,
            Without<fight::Downed>,
            Without<fight::Pushed>,
        ),
    >,
    creatures: Query<(Entity, &GlobalTransform, &Mind, &Health), (Without<Dies>, Without<Body>)>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    (mut hits, mut cries, ranks, leaps, sizes, mut launches, mut acts, corpses, ways, mut points): (
        MessageWriter<fight::Hit>,
        MessageWriter<crate::voices::BattleCry>,
        Query<&fight::Ranked>,
        Query<(), With<Leap>>,
        Query<&crate::arrows::Size>,
        MessageWriter<crate::bolts::Launch>,
        MessageWriter<crate::spells::Acts>,
        Query<(&GlobalTransform, &crate::npcs::Corpse)>,
        Query<&crate::crowd::InTheWay>,
        MessageWriter<crate::sfx::PlayAt>,
    ),
    (nearest, heights, mut fires, mut sparks, worn, mut rings, mut impacts, dungeons, wielded): (
        Res<crate::crowd::Nearest>,
        Res<crate::terrain::Heights>,
        MessageWriter<crate::sfx::Gunfire>,
        MessageWriter<Spark>,
        Worn,
        MessageWriter<crate::poison_rings::Made>,
        MessageWriter<crate::gun_fires::Impact>,
        Option<Res<crate::daynight::Dungeons>>,
        Query<(Entity, &crate::npcs::Wielded, &crate::models::OrderedWith)>,
    ),
    places: Query<&GlobalTransform>,
) {
    let (Some(clips), Some(arts)) = (clips, arts.as_mut()) else {
        return;
    };
    let by_day = clock.is_none_or(|clock| clock.phase() == crate::daynight::Phase::Day);
    for (
        hero,
        mut transform,
        mut body,
        making,
        playing,
        combat,
        size,
        holding,
        frenzy,
        seat,
        base,
        effects,
        on_the_way,
    ) in &mut heroes
    {
        // From the saddle its spells take the rider's clips and its `Hardhit` the rider's 194
        // (#2302), and its orders turn the horse with him (#4045).
        let riding = seat.is_some_and(|seat| seat.ridden().is_some());
        // The type of the horse he rides, which a shot's turn of it reads.
        let mount = seat
            .and_then(crate::riding::Seat::ridden)
            .and_then(|horse| creatures.get(horse).ok())
            .map_or(0, |(_, _, mind, _)| mind.creature);
        // How many times as long set 59 makes the Daemon's 1094 last (#3136).
        let flight_times = holding.map_or(1.0, |holding| holding.0.sets.flight_times());
        // The reach of the hero and a creature, by their sizes (`0x4DBC60`, #642).
        let size = size.map_or(minds::SIZE, |size| size.0);
        let reach = |mind: &Mind| minds::reach(size, mind.size());
        let Some((mut player, mut transitions)) =
            clips.player.and_then(|player| players.get_mut(player).ok())
        else {
            continue;
        };
        let here = transform.translation;
        let end = |commands: &mut Commands| end_art(commands, hero);
        let Some(mut playing) = playing else {
            // The order's state runs at the world's ticks alone, so that the art's clip starts
            // at the first tick after its order (`0x4FD0F0` in the creature's update at
            // `0x5398F6`; docs/re/arts.md, "At the world's ticks", #4135).
            if tick.seconds.is_none() {
                continue;
            }
            // An art made at a point wants it on the hero's floor, a straight way to it and a
            // cell there he may stand on, else it ends without its regeneration, the hero
            // standing (`0x51D840`, its case 3).
            if launch(arts, making.art) == Some(3)
                && let Some(point) = making.point
            {
                let level = body.level();
                let walkable = |cell| heights.walkable_on(cell, level);
                let flown = |cell| heights.flown_onto(cell, level);
                if !point_reached((here, level), (point, level), (flown, walkable)) {
                    info!(
                        "making: no straight way leads to {}'s point, or it may not be stood on",
                        making.art
                    );
                    body.stop();
                    end(&mut commands);
                    continue;
                }
            }
            if let Some(Style::Cast(slot)) = arts::style(making.art) {
                // A rider's cast plays its own slot (`0x522030`).
                let slot = if riding {
                    spells::riding_slot(making.art)
                } else {
                    slot
                };
                // A spell is cast where the hero stands (its order's reach not read), with the
                // clip of its slot, blended in over 0.2, at its casts' speed (`+0x3E`).
                body.stop();
                // Its target's place where it is another creature, and its point: the order's,
                // the cell under the cursor, else that place.
                let aimed = creatures
                    .get(making.target)
                    .ok()
                    .filter(|_| making.target != hero)
                    .map(|(_, at, ..)| at.translation());
                let point = making.point.or(aimed).unwrap_or(here);
                // Its cast turns him first, at once, to its target else its point, or to its
                // point, by the spell (`0x51E110`'s cases; docs/re/arts.md, "The spells' cast"),
                // from the saddle his horse with him, straight (`0x4DBC10`; seen, #4045); a spell
                // that does not turn him leaves him facing as he faced.
                let toward = match spells::turn(making.art) {
                    Some(spells::Turn::Target) => aimed.unwrap_or(point),
                    Some(spells::Turn::Point) => point,
                    None => here,
                };
                let toward = (toward - here).with_y(0.0);
                if toward.length() > f32::EPSILON {
                    transform.rotation = hero::facing(toward);
                }
                let level = making.level.or_else(|| {
                    arts.arts.level_in_play(
                        making.art,
                        Creature {
                            kind: arts.kind,
                            level: experience.level,
                            player: true,
                        },
                    )
                });
                let action = clips
                    .arts
                    .iter()
                    .find(|a| a.style == Style::Cast(slot) && a.node.is_some())
                    .or_else(|| {
                        let mut arts = clips.arts.iter();
                        arts.find(|a| a.style == Style::Cast(154) && a.node.is_some())
                    });
                let (Some(level), Some(share), Some(action)) =
                    (level, spells::share(making.art), action)
                else {
                    info!("making: the hero has no cast of {} read", making.art);
                    end(&mut commands);
                    continue;
                };
                let (Some(node), Some(clip)) = (action.node, &action.clip) else {
                    end(&mut commands);
                    continue;
                };
                let length = animations
                    .get(clip)
                    .map_or(1.0, AnimationClip::duration)
                    .max(0.01);
                let cast = combat.map_or(opensacred_rules::fight::CAST_SPEED, |combat| combat.cast);
                // Times its motion's own factor (`0x413610`, #3567), and blended in over its
                // blend, 0.2, over the casts' speed, not that factor (`0x593320` from
                // `0x521BD2`).
                let rate = arts::cast_rate(cast);
                let played = speed.0 * rate * factors.of(clip);
                let blend = Duration::from_secs_f32(arts::clip_blend(action.blend, rate));
                transitions.play(&mut player, node, blend).set_speed(played);
                // Its clip starts here: the spells' captures time their frames from this record
                // (`tools/game/arts.py`, #4285).
                info!(
                    "making: the hero casts {} at level {level} on {}",
                    making.art, making.target
                );
                commands.entity(hero).insert(Playing {
                    style: Style::Cast(slot),
                    node,
                    length,
                    seconds: length / played.max(f32::EPSILON),
                    point,
                    points: vec![1.0 - share],
                    struck: 0,
                    fired: 0,
                    gathered: Vec::new(),
                    regenerated: false,
                    target: making.target,
                    last: None,
                    level,
                    factor: 1.0,
                    resume: false,
                    clip: Some(clip.clone()),
                    graph: clips.graph_id(),
                    played: 0.0,
                    figures: Vec::new(),
                    acted: None,
                    stance: None,
                    // A spell's cast acts at its share whatever its blend (`0x522480` and
                    // `0x51D150` read no `+0x241`).
                    blend: 0.0,
                });
                continue;
            }
            let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) else {
                end(&mut commands);
                continue;
            };
            // The awakening takes a dead creature that it may raise within 400, with a straight
            // way to it, else it ends without its regeneration (`0x513868`).
            let raises = arts::style(making.art) == Some(Style::Raise);
            let bow =
                holding.and_then(|holding| bow_shot(making.art, holding.0.ranged, holding.0.gun));
            // The class of the gun in hand of one of the Dwarf's own three (#3122), a musket's
            // as his order reads it (#3961).
            let gun = holding
                .filter(|holding| holding.0.gun && arts::dwarf_gun_art(making.art))
                .map(|holding| arts::executors_class(holding.0.class, holding.0.gun));
            if raises {
                let level = body.level();
                let takes = corpses.get(making.target).is_ok_and(|(at, corpse)| {
                    let at = at.translation();
                    arts::raises(corpse.class, corpse.creature, corpse.dialogue, false)
                        && (at - here).xz().length() <= arts::RAISES_WITHIN
                        && crate::paths::clear(here.xz(), at.xz(), |cell| {
                            heights.walkable_on(cell, level)
                        })
                });
                if !takes {
                    info!("making: {} finds no dead creature to raise", making.art);
                    end(&mut commands);
                    continue;
                }
            }
            // The mortar wants its target's place, else its point, on the hero's floor and in a
            // dungeon a straight way to it, else it ends without its regeneration, the hero
            // standing (`0x51D840`).
            if arts::style(making.art) == Some(Style::Mortar) {
                let level = body.level();
                let aimed = creatures.get(making.target).ok().map(|(_, at, ..)| {
                    let on = ways.get(making.target).map_or(level, |way| way.level);
                    (at.translation(), on)
                });
                let point = aimed.or_else(|| making.point.map(|point| (point, level)));
                let dungeon = dungeons
                    .as_deref()
                    .is_some_and(|dungeons| dungeons.holds(here.x, here.z));
                let reaches = point.is_some_and(|point| {
                    mortar_reaches((here, level), point, dungeon, |cell| {
                        heights.flown_onto(cell, level)
                    })
                });
                if !reaches {
                    info!(
                        "making: {}'s point is off the hero's floor or no straight way leads there",
                        making.art
                    );
                    body.stop();
                    end(&mut commands);
                    continue;
                }
            }
            // A boon is made where the hero stands, on itself, and the changeling there whatever
            // its target (`0x50E6C0`, #4124); any other art on its target alive, within its
            // distance.
            let changeling = arts::style(making.art) == Some(Style::Changeling);
            // The changeling's creature, at its place of this tick.
            let changelings_target = creatures
                .get(making.target)
                .ok()
                .filter(|_| changeling && making.target != hero)
                .map(|(_, at, ..)| at.translation());
            if making.target != hero && !raises && !changeling {
                // On an enemy hostile; one of the launch type 2 on a friend, which the aim
                // admitted (#3124).
                let friendly = launch(arts, making.art) == Some(2);
                let Some((target, target_reach)) = creatures
                    .get(making.target)
                    .ok()
                    .filter(|(_, _, mind, health)| {
                        (mind.hostile() || friendly) && health.current > 0
                    })
                    .map(|(_, at, mind, _)| (at.translation(), reach(mind)))
                else {
                    end(&mut commands);
                    continue;
                };
                // With a bow, the `Rundum`, the `Hardhit` and the `Attacke` are shots made where
                // the hero stands (`0x4FD0F0`); with a gun the Dwarf's own three too, a pistol's
                // only by a line of sight to the target, which the order asks again as he walks.
                let level = body.level();
                let by_gun = gun.and_then(|class| {
                    arts::gun_order_distance(class, || in_sight(here, target, level, &heights))
                });
                let distance = if bow.is_some() {
                    0
                } else if let Some(distance) = by_gun {
                    distance
                } else {
                    arts::order_distance(making.art, record.distance)
                };
                let Some((at, within)) = made_from(distance, to_f32(target_reach)) else {
                    info!("making: {}'s distance is not made yet", making.art);
                    end(&mut commands);
                    continue;
                };
                let distance = (target - here).with_y(0.0).length();
                // On the level it stands on, which the hero's way to it is tested on
                // (`0x4F8560`).
                let onto = ways.get(making.target).ok().map(|way| way.level);
                // A rider within 120 of it at the order (`0x4FE630`).
                let within = if riding { arts::RIDER_WITHIN } else { within };
                let reach = if !on_the_way {
                    arts::at_order(at, within, distance)
                } else if !body.ordered() && body.target().is_none() {
                    // Its walk over, it makes the art where it stands (`0x4FD87A`).
                    Reach::Make
                } else if tick.seconds.is_some() {
                    arts::on_the_way(at, distance)
                } else {
                    continue;
                };
                match reach {
                    Reach::Make => {}
                    Reach::Approach => {
                        body.send_to(target, onto);
                        commands.entity(hero).insert(OnTheWay);
                        continue;
                    }
                    Reach::StepBack => {
                        // The first point it may stand on, a straight walk's line leading there,
                        // the cells alone counting (`0x4EBC40`, `0x4FCC80`).
                        let floor = onto.unwrap_or(level);
                        let tries = if on_the_way {
                            arts::step_back_again([here.x, here.z], [target.x, target.z], at)
                        } else {
                            arts::step_back_points([here.x, here.z], [target.x, target.z], at)
                        };
                        let point = tries
                            .into_iter()
                            .map(|[x, z]| Vec3::new(x, here.y, z))
                            .find(|point| {
                                heights.walkable_on(crate::paths::cell_of(point.x, point.z), floor)
                                    && crate::paths::clear(here.xz(), point.xz(), |cell| {
                                        heights.walkable_on(cell, floor)
                                    })
                            });
                        match point {
                            // Backwards on foot; a rider's horse to it (**hypothesis**: not seen).
                            Some(point) => {
                                if riding {
                                    body.send_to(point, onto);
                                } else {
                                    body.send_back_to(point, onto);
                                }
                                commands.entity(hero).insert(OnTheWay);
                            }
                            // None at the order: it stops, and makes nothing (`0x54E6D0(1, 0)`).
                            None if !on_the_way => {
                                info!("making: no point to step back to for {}", making.art);
                                body.stop();
                                end(&mut commands);
                            }
                            // None on the way: it walks on to the point it had.
                            None => {}
                        }
                        continue;
                    }
                }
                debug!(
                    "making: {} made {distance:.0} from its target, its distance {at:.0}",
                    making.art
                );
                // From the saddle his order turns the horse with him by its executor, off the
                // line to its target, a shot of a bow as a shot does (`0x4DBAD0`, `0x4DBB70`;
                // docs/re/horses.md, "The mount's turns"; seen, #2908, #4045); an art of no such
                // turn keeps the pair's facing.
                let toward = (target - here).with_y(0.0);
                if !riding {
                    transform.rotation = hero::facing(toward);
                } else if let Some(turn) = bow
                    .map(|_| opensacred_rules::horses::MountTurn::Shot)
                    .or_else(|| arts::mount_turn(arts.kind, making.art, true))
                    && let Some(facing) =
                        crate::riding::mount_facing(toward, turn, (arts.kind, mount))
                {
                    transform.rotation = facing;
                }
            } else if riding {
                // From the saddle, made on no living creature, it turns the horse with him by
                // its executor to the dead one it raises, else to its point, one made on himself
                // of no point keeping the pair's facing (docs/re/horses.md, "The mount's turns",
                // #4045).
                let toward = if raises {
                    corpses
                        .get(making.target)
                        .ok()
                        .map(|(at, _)| at.translation())
                } else if changeling {
                    changelings_target.or(making.point)
                } else {
                    making.point
                };
                if let Some(toward) = toward
                    && let Some(turn) = arts::mount_turn(arts.kind, making.art, false)
                    && let Some(facing) =
                        crate::riding::mount_facing(toward - here, turn, (arts.kind, mount))
                {
                    transform.rotation = facing;
                }
            } else if arts::turns_to_point(arts.kind, making.art) {
                // Made on no living creature, it turns him on foot at once, before its clip, to the
                // dead one it raises, else to its point where his executor turns to the order's
                // point (docs/re/arts.md, "The maker's turn"); one made on himself, of no point,
                // keeps his facing (docs/decisions/arts.md, "Self-made arts keep the maker's
                // facing"). The changeling, made where she stands, turns her to its creature
                // first, else to its point (`0x5131C7` to `0x513299`, #4124).
                let toward = if raises {
                    corpses
                        .get(making.target)
                        .ok()
                        .map(|(at, _)| at.translation())
                } else if changeling {
                    changelings_target.or(making.point)
                } else {
                    making.point
                };
                if let Some(toward) = toward.map(|to| (to - here).with_y(0.0))
                    && toward.length() > f32::EPSILON
                {
                    transform.rotation = hero::facing(toward);
                }
            }
            body.stop();
            // Its clip starts in this run, or its shot or its act where it has none, as the
            // original's executor's first run plays its clip at the tick its action is set
            // (`0x4FD0F0`): the arts' captures time their frames from here (`tools/game/arts.py`,
            // #4272).
            info!("making: {} begins where the hero stands", making.art);
            // A combo's step at its own level (`0x56ABE0`).
            let (Some(style), Some(level)) = (
                arts::style(making.art),
                making.level.or_else(|| {
                    arts.arts.level_in_play(
                        making.art,
                        Creature {
                            kind: arts.kind,
                            level: experience.level,
                            player: true,
                        },
                    )
                }),
            ) else {
                end(&mut commands);
                continue;
            };
            // The backbreaker takes up a creature of its classes alone, small, and for any other
            // ends at once, without its regeneration (`0x4FF0B0` at `0x502D01`).
            if style == Style::Backbreaker
                && !creatures.get(making.target).is_ok_and(|(_, _, mind, _)| {
                    let thinks = &mind.thinks;
                    arts::backbreaker_takes(thinks.creature, thinks.class, thinks.big)
                })
            {
                info!("making: {} does not take up {}", making.art, making.target);
                end(&mut commands);
                continue;
            }
            // The Seraphim's 1013, 1020 and 1054 with a bow or a crossbow in hand end at once,
            // without their clips and their regeneration, their streaks laid on the clip in play.
            if holding.is_some_and(|holding| {
                arts::refused_with_bow(
                    arts.kind,
                    making.art,
                    arts::executors_class(holding.0.class, holding.0.gun),
                )
            }) {
                info!("making: {} is refused with a bow in hand", making.art);
                let in_play = in_play(
                    (&player, &transitions),
                    graphs.get(clips.graph_id()),
                    &animations,
                );
                crate::weapon_streaks::lay(
                    &mut commands,
                    hero,
                    (making.art, arts.kind, true),
                    crate::weapon_streaks::Lasts::Seconds(
                        opensacred_rules::particles::streak_seconds(in_play.unwrap_or(0.0)),
                    ),
                );
                end(&mut commands);
                continue;
            }
            // The hurled weapon wants a weapon in the right hand, else in the left where the
            // right is empty, and without one ends at once, without its clip and its
            // regeneration (`0x5031C6`, `0x4FF82E`; seen 2026-12-01, #4029).
            if style == Style::Throw
                && !sets
                    .as_deref()
                    .zip(tables.as_deref())
                    .is_some_and(|(sets, tables)| sets.hurls(|item| tables.category(item)))
            {
                info!("making: {} finds no weapon to hurl", making.art);
                end(&mut commands);
                continue;
            }
            // The multi-shot plays no clip: its effect at once, its regeneration, and it ends
            // (`0x50AC00` at `0x50C585`).
            if style == Style::Volley {
                let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art)
                else {
                    end(&mut commands);
                    continue;
                };
                let (effect, seconds) = arts::volley(record, level);
                info!(
                    "making: {} gives the hero {} arrows a shot for {seconds} s",
                    making.art, effect.whole
                );
                commands
                    .entity(hero)
                    .entry::<crate::effects::Effects>()
                    .or_default()
                    .and_modify(move |mut effects| effects.add(effect, seconds));
                // Its comets at her left hand for its seconds (861, `0x50C633`).
                crate::elf_sights::multi_shot(&mut commands, hero, level, seconds);
                arts.start(making.art);
                end(&mut commands);
                continue;
            }
            // The `Rundum` with a bow is the hero's shot of its arrows at its target and its
            // nearest hostiles, by 1061's factor at the art's level (#2238); the `Hardhit` its
            // ray at its target by 1062's, the `Attacke` its arrows fanned by 1063's at the level
            // of 1063 itself, which the hero may not hold (#2275).
            if let Some(shot) = bow {
                let struck = if shot == arts::BOW_ATTACKE {
                    arts.arts
                        .level_in_play(
                            shot,
                            Creature {
                                kind: arts.kind,
                                level: experience.level,
                                player: true,
                            },
                        )
                        .unwrap_or(0)
                } else {
                    level
                };
                let factor = arts
                    .tables
                    .weapon_arts
                    .iter()
                    .find(|a| a.id == shot)
                    .map_or(1.0, |record| arts::factor(record, struck));
                let special = crate::arrows::Special {
                    art: shot,
                    level: struck,
                    factor,
                    seconds: None,
                    count: if shot == arts::BOW_HARDHIT {
                        1
                    } else {
                        arts::bow_rundum_arrows(level)
                    },
                };
                info!(
                    "making: {} with a bow shoots {} at the level {level}",
                    making.art, making.target
                );
                commands
                    .entity(hero)
                    .insert(crate::attack::Attack::shot(making.target, special));
                // The `Hardhit`'s and the `Attacke`'s start of the group 0, their time to every art
                // of their kind, the Vampiress's bites and the Dark Elf's traps too (`0x5133A1`,
                // `0x50A29C`, `0x50A409`; #2995); the `Rundum`'s executor starts none, its shot
                // starts 1061's time as it looses (`arrows::loose`, `0x4DEB8C`; #3297).
                if shot != arts::BOW_RUNDUM {
                    arts.start_with(making.art, 1.0, None);
                }
                end(&mut commands);
                continue;
            }
            // A special arrow is the hero's shot at its target, of the art's own arrows, with a
            // bow or a crossbow in hand, its regeneration started; without one, nothing
            // (`0x50AC00`).
            if style == Style::Arrow {
                if holding.is_some_and(|holding| holding.0.ranged) && making.target != hero {
                    // The blades' strikes carry their own factor, and fly for a time.
                    let (seconds, factor) = if making.art == 1008 {
                        let (seconds, factor) = arts::blades(record, level);
                        (Some(seconds), factor)
                    } else {
                        (None, arts::factor(record, level))
                    };
                    let special = crate::arrows::Special {
                        art: making.art,
                        level,
                        factor,
                        seconds,
                        count: 1,
                    };
                    info!(
                        "making: {} shoots {} at the level {level}",
                        making.art, making.target
                    );
                    commands
                        .entity(hero)
                        .insert(crate::attack::Attack::shot(making.target, special));
                    arts.start(making.art);
                } else {
                    info!("making: {} wants a bow or a crossbow", making.art);
                }
                end(&mut commands);
                continue;
            }
            // With a gun the Dwarf's own three test a line of sight to their target from his floor,
            // the way of the flyer's flag, at their first run; without it he stands and the art
            // ends without its clip or its regeneration (`0x518484` to `0x51852B`).
            if gun.is_some()
                && making.target != hero
                && let Ok((_, at, ..)) = creatures.get(making.target)
                && !in_sight(here, at.translation(), body.level(), &heights)
            {
                info!("making: {} sees no line to its target", making.art);
                end(&mut commands);
                continue;
            }
            let Some(action) = clips.arts.iter().find(|a| a.style == style) else {
                info!(
                    "making: the hero has no clip of {} for its model and what it holds",
                    making.art
                );
                end(&mut commands);
                continue;
            };
            // From the saddle a `Hardhit` plays the rider's 194 at its attack speed (the Gladiator's
            // `0x4FF0B0` at `0x502B01`, the Seraphim's `0x5038F0` at `0x505EC6`, the Wood Elf's
            // `0x50AC00` at `0x50C35D`, the others' alike), at its first hit; the arts of a
            // rider's clip of their own play it, at its hit points where it has them, else at
            // the art's (`arts::saddle_clip`, #3134).
            let saddle = if !riding {
                None
            } else if style == Style::Hardhit {
                clips.riding_attack.as_ref().map(|(node, clip, fractions)| {
                    let points = vec![fractions[0]];
                    (
                        *node,
                        clip.clone(),
                        points,
                        SaddleRate::Attack,
                        arts::RIDER_BLEND,
                    )
                })
            } else {
                arts::saddle_clip(making.art).and_then(|(slot, rate)| {
                    let own = clips
                        .arts
                        .iter()
                        .find(|a| a.style == Style::Cast(slot) && a.node.is_some())?;
                    let points = if own.points.is_empty() {
                        action.points.clone()
                    } else {
                        own.points.clone()
                    };
                    Some((
                        own.node?,
                        own.clip.clone()?,
                        points,
                        rate,
                        arts::saddle_blend(slot),
                    ))
                })
            };
            // The art's clip, or one of the attack's at random for the Seraphim's `Hardhit`.
            let (node, clip, mut points) = match (action.node, &action.clip) {
                _ if let Some((node, clip, points, ..)) = &saddle => {
                    (*node, clip.clone(), points.clone())
                }
                // The Daemon's charge plays his running clip, his form's while it holds
                // (`0x5467A0(2)` at `0x51B68A`, #3887).
                _ if style == Style::Charge => {
                    let (node, clip) = clips.running(hero::soaring(effects));
                    (node, clip, action.points.clone())
                }
                (Some(node), Some(clip)) => (node, clip.clone(), action.points.clone()),
                _ => {
                    let count = u32::try_from(clips.attacks.len()).unwrap_or(0);
                    let Some((node, clip, fractions)) = usize::try_from(dice.0.below(count))
                        .ok()
                        .and_then(|index| clips.attacks.get(index))
                    else {
                        end(&mut commands);
                        continue;
                    };
                    (*node, clip.clone(), vec![fractions[0]])
                }
            };
            let length = animations
                .get(&clip)
                .map_or(1.0, AnimationClip::duration)
                .max(0.01);
            // At the attack speed, quickened by the Dwarf's frenzy (`0x584FE0`), or the casts'
            // rate.
            let clip_speed = combat.map_or(1.0, |combat| {
                arts::quickened(combat.speed, frenzy.map_or(0.0, |frenzy| frenzy.0)) / 100.0
            });
            let cast_rate = arts::cast_rate(
                combat.map_or(opensacred_rules::fight::CAST_SPEED, |combat| combat.cast),
            );
            // The target's place, the jump's point, else the order's point; the order's point,
            // whatever the target, for the arts that go to it: the traps' ball, the breath and
            // the summoning (docs/re/arts.md, "The right button"; seen for the traps, #4046).
            let target_place = creatures
                .get(making.target)
                .ok()
                .map(|(_, at, ..)| at.translation());
            let mut point = match (style, making.point) {
                (Style::Trap | Style::Breath | Style::Summon, Some(point)) => point,
                _ => target_place.or(making.point).unwrap_or(here),
            };
            let mut rate = action.rate;
            if style == Style::Panther {
                // Its point at its reach at most, at its reach where the middle button is held,
                // where it may stand, and its clip at a rate by its reach (`0x506770` at
                // `0x509E7B`).
                let aimed = making.point.unwrap_or(point);
                let reach = arts::panther_reach(record, level);
                let [x, z] = arts::panther_point(
                    here.xz().into(),
                    aimed.xz().into(),
                    reach,
                    buttons.pressed(MouseButton::Middle),
                );
                point = Vec3::new(x, here.y, z);
                // He turned above to the order's point, or its creature, along the same line,
                // before its cell is tested, and keeps that facing through the flight (the
                // executor's block `0x509CCB` to `0x509DA9`; the flight `0x44DED0` turns no one).
                let to = crate::paths::cell_of(point.x, point.z);
                if !heights.walkable_on(to, body.level()) {
                    info!("making: the panther may not stand at its point");
                    end(&mut commands);
                    continue;
                }
                rate = arts::panther_rate(reach);
            }
            let mut figures = Vec::new();
            if style == Style::Dash {
                // A straight way to its point and a place to stand there, else it ends at once
                // (`0x5139FA`); its line ends at the first thirtieth step beyond her reach, counted
                // along its longer axis, where she may stand, else at its point (`0x50F6AD`).
                let aimed = making.point.unwrap_or(point);
                let floor = body.level();
                let walkable = |cell| heights.walkable_on(cell, floor);
                let stands = |at: Vec3| walkable(crate::paths::cell_of(at.x, at.z));
                if !stands(aimed) || !crate::paths::clear(here.xz(), aimed.xz(), walkable) {
                    info!(
                        "making: the dash's point {:?} from {:?} has no straight way or may not \
                         be stood on",
                        crate::paths::cell_of(aimed.x, aimed.z),
                        crate::paths::cell_of(here.x, here.z)
                    );
                    end(&mut commands);
                    continue;
                }
                let reach = arts::dash_reach(record, level);
                let dash = arts::dash(here.xz().into(), aimed.xz().into(), reach, |at| {
                    stands(Vec3::new(at[0], here.y, at[1]))
                });
                point = Vec3::new(dash.end[0], here.y, dash.end[1]);
                figures = dash.figures;
            }
            if matches!(style, Style::Jump | Style::Charge) {
                // A jump, and the Daemon's charge, want a straight way to their point and a place
                // to stand there, else end at once (`0x5038F0` at `0x505B6E`; `0x5192E0` at
                // `0x51B65D`, #3173).
                let level = body.level();
                let walkable = |cell| heights.walkable_on(cell, level);
                let flown = |cell| heights.flown_onto(cell, level);
                if !point_reached((here, level), (point, level), (flown, walkable)) {
                    info!("making: no straight way for the jump or the charge to its target");
                    // Ended, it still reaches its executor's switch, which streaks its weapons
                    // for the clip in play (docs/re/effects.md, "The arts' streaks").
                    let in_play = in_play(
                        (&player, &transitions),
                        graphs.get(clips.graph_id()),
                        &animations,
                    );
                    crate::weapon_streaks::lay(
                        &mut commands,
                        hero,
                        (making.art, arts.kind, true),
                        crate::weapon_streaks::Lasts::Seconds(
                            opensacred_rules::particles::streak_seconds(in_play.unwrap_or(0.0)),
                        ),
                    );
                    end(&mut commands);
                    continue;
                }
            }
            if style == Style::Jump {
                // A jump plays at a rate by its length (`0x5038F0` at `0x505B6E`).
                rate = if arts.kind == arts::VAMPIRESS_BY_NIGHT {
                    arts::CLAW_JUMP_RATE
                } else {
                    arts::jump_rate(whole_distance(here, point))
                };
            }
            // Times its motion's own factor, the Vampiress's clip of the slot 221 among them
            // (`0x413610`, #3567).
            let rate = art_rate(
                action,
                rate,
                saddle.as_ref().map(|saddle| saddle.3),
                (clip_speed, cast_rate),
            );
            let played = speed.0 * factors.of(&clip) * rate;
            // Blended in over its executor's blend over that rate, not its motion's factor, at
            // most 0.2 s (`0x593320`; docs/re/arts.md, "The blends of the arts' clips").
            let blend = saddle.as_ref().map_or(action.blend, |saddle| saddle.4);
            let blend = Duration::from_secs_f32(arts::clip_blend(blend, rate));
            transitions.play(&mut player, node, blend).set_speed(played);
            let factor = if style == Style::Backbreaker {
                arts::backbreaker_factor(level)
            } else {
                held_factor(arts::factor(record, level), action.halved)
            };
            // The backbreaker takes its target up, at his neck, and holds it (`0x4FF0B0`,
            // `backbreaker`).
            if style == Style::Backbreaker
                && let Ok((_, at, _, health)) = creatures.get(making.target)
            {
                let seconds = arts::backbreaker_hold(experience.level, health.level);
                let mut held = commands.entity(making.target);
                held.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                held.entry::<Mind>()
                    .and_modify(move |mut mind| mind.stunned(seconds));
                crate::backbreaker::take_up(&mut commands, making.target, hero, at.rotation());
            }
            // A smite strikes at its own point of its clip, the hurled blades throw at theirs.
            if style == Style::Smite {
                points = vec![1.0 - arts::SMITE_LEFT];
            }
            if style == Style::Throw {
                points = vec![1.0 - arts::THROW_LEFT];
            }
            // A boon gives its effects at its own point of its clip.
            if matches!(
                style,
                Style::Boon
                    | Style::Frenzy
                    | Style::Bolts
                    | Style::Glance
                    | Style::Ward
                    | Style::WardSpells
                    | Style::Form
            ) {
                let boon = boon_of(arts, record, level, (1.0, flight_times));
                points = boon
                    .as_ref()
                    .map(|boon| vec![boon.point])
                    .unwrap_or_default();
                // What it takes off and gives as it starts (the Daemon's 1094).
                if let Some(boon) = boon.filter(|b| !b.clears.is_empty() || !b.starts.is_empty()) {
                    commands
                        .entity(hero)
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| {
                            effects.take_off(&boon.clears);
                            for (effect, seconds) in boon.starts {
                                effects.add(effect, seconds);
                            }
                        });
                }
            }
            // A `Rundum` and the whirling blow start their regeneration as they start, by their
            // classes' groups (`arts::rundum_starts`, #2995), but the Gladiator's and the
            // Dwarf's, later; the hurled blades likewise, its own group. The backbreaker starts
            // its at its let-go and the domination at its point (#4073).
            if matches!(style, Style::Rundum | Style::Whirl) {
                if let Some(group) = arts::rundum_starts(making.art) {
                    arts.start_with(making.art, 1.0, group);
                }
            } else if style == Style::Blades {
                arts.start(making.art);
            }
            info!(
                "making: the hero makes {} ({style:?}) at level {level}, its factor {factor}",
                making.art
            );
            // The hero's battle cry (`0x67A7A0`'s event 5, `0x693FE0`, #713, #3938), after a walk
            // to the art's distance too, where the original's post finds no maker (#3947;
            // docs/decisions/sound.md, "Battle cry after a walk to the art's distance").
            if let Some(cry) = crate::art_sounds::battle_cry(making.art, arts.kind) {
                cries.write(crate::voices::BattleCry {
                    hero,
                    sure: cry == crate::art_sounds::Cry::Sure,
                });
            }
            let seconds = length / played.max(f32::EPSILON);
            // The Dwarf's `Rundum` with a gun gathers up to three other hostiles of the hero's
            // list before its clip (`0x518760` to `0x518894`).
            let gathered = if gun.is_some() && style == Style::Rundum {
                let listed = nearest.hostiles.iter().filter_map(|&entity| {
                    let (_, at, mind, health) = creatures.get(entity).ok()?;
                    let hostile = mind.hostile() && health.current > 0;
                    Some((entity, at.translation(), reach(mind), hostile))
                });
                gathers((here, body.level(), making.target), listed, &heights)
            } else {
                Vec::new()
            };
            commands.entity(hero).remove::<OnTheWay>().insert(Playing {
                style,
                node,
                length,
                seconds,
                point,
                points,
                struck: 0,
                fired: 0,
                gathered,
                regenerated: false,
                target: making.target,
                last: None,
                level,
                factor,
                resume: false,
                clip: Some(clip),
                graph: clips.graph_id(),
                played: 0.0,
                figures,
                acted: None,
                stance: None,
                blend: blend.as_secs_f32(),
            });
            // The weapons' streaks of the arts that its executor streaks, for its clip (#3454).
            crate::weapon_streaks::lay(
                &mut commands,
                hero,
                (making.art, arts.kind, true),
                crate::weapon_streaks::Lasts::Seconds(seconds),
            );
            continue;
        };
        // A walk ordered while it plays takes the action from it at the next tick of the
        // world, before its act or after it, and the hero walks off (`0x4EE030`); while the
        // maker's `+0x200` bit `0x10` holds, and while a flight carries the hero, the walk is
        // lost (`0x52EE6B`; docs/re/arts.md, "A walk while an art plays", #4123), but in the
        // Dark Elf's leap, which sets no bit: there it walks on from the landing (`hero::run`;
        // docs/re/arts.md, "The click after the act").
        if body.ordered() {
            let flight_holds = leaps.contains(hero) && playing.style != Style::Panther;
            if playing.holds_bit(making.art) || flight_holds {
                body.stop();
            } else if tick.seconds.is_some() {
                info!("making: a walk takes the action from {}", making.art);
                end(&mut commands);
                continue;
            }
        }
        let at_tick = tick.seconds.is_some();
        // The world's ticks since its last act and since its stance started, each counted at
        // the ticks after it.
        if at_tick {
            let Playing { acted, stance, .. } = &mut *playing;
            for ticks in [acted, stance].into_iter().flatten() {
                *ticks = ticks.saturating_add(1);
            }
        }
        // The clip the hero stands in after the art, of what it holds now.
        let standing = clips.standing(&nearest, holding, (riding, effects));
        // A loaded save's art plays its clip again from its start at its own rate
        // (docs/decisions/fight.md, "Clips at their own rate after a load").
        if std::mem::take(&mut playing.resume) {
            transitions
                .play(&mut player, playing.node, Duration::ZERO)
                .set_speed(playing.rate());
            playing.graph = clips.graph_id();
            playing.clip = clips.clip_at(playing.node).cloned();
        } else if playing.graph != clips.graph_id() && playing.stance.is_some() {
            // The hero's clips made anew while its stance blends in: the new graph's stance at
            // once.
            transitions
                .play(&mut player, standing, Duration::ZERO)
                .repeat()
                .set_speed(speed.0);
            playing.graph = clips.graph_id();
        } else if playing.graph != clips.graph_id() {
            // The hero's clips made anew under it, its model kept, as the BFG comes into the
            // Seraphim's hands at her 1018's act (`arsenal`): its clip plays on in the new graph
            // from where it was, as the original's plays on to its end (`0x503B52`, #4065).
            // A new model, the Vampiress's change of form, plays its own clip of the art's
            // slot from the time the old one had reached, at the art's rate: the original's
            // change keeps the clip's time and puts it back on the new model's same slot
            // (`0x557040`, #4124).
            let kept = playing
                .clip
                .as_ref()
                .and_then(|clip| Some((clips.node_of(clip)?, clip.clone())));
            let slots = || {
                let art = clips.arts.iter().find(|art| art.style == playing.style)?;
                Some((art.node?, art.clip.clone()?))
            };
            if let Some((node, clip)) = kept.or_else(slots) {
                let rate = playing.rate();
                transitions
                    .play(&mut player, node, Duration::ZERO)
                    .seek_to(playing.played)
                    .set_speed(rate);
                playing.node = node;
                playing.length = animations
                    .get(&clip)
                    .map_or(playing.length, AnimationClip::duration)
                    .max(0.01);
                playing.seconds = playing.length / rate.max(f32::EPSILON);
                playing.clip = Some(clip);
            }
            playing.graph = clips.graph_id();
        }
        // Its clip, gone once the stance after it has blended in.
        let clip = player
            .animation(playing.node)
            .map(|active| (active.seek_time(), active.speed()));
        let done = match clip {
            Some((seek, rate)) => {
                playing.played = seek;
                // The stance queued after its clip, of what the hero holds then, starts once
                // what is left of the clip is the stance's blend, 0.1 over the rate of the attack
                // speed, none after the jumps, at the rate 1.0 (docs/re/arts.md, "The art's end
                // and the stance after it", #4203, "The art's later clips").
                let left = (playing.length - seek).max(0.0) / rate.abs().max(f32::EPSILON);
                let quickened = combat.map_or(100.0, |combat| {
                    arts::quickened(combat.speed, frenzy.map_or(0.0, |frenzy| frenzy.0))
                });
                let blend = arts::stance_blend(arts.kind, playing.style, quickened);
                if playing.stance.is_none() && arts::stance_starts(left, blend) {
                    transitions
                        .play(&mut player, standing, Duration::from_secs_f32(blend))
                        .repeat()
                        .set_speed(speed.0);
                    playing.stance = Some(0);
                }
                seek / playing.length
            }
            None if playing.stance.is_some() => 1.0,
            None => {
                end(&mut commands);
                continue;
            }
        };
        // Its executor runs at the world's ticks alone: it acts at the first tick past its share
        // of the clip, counted from the clip's start at a tick (docs/re/arts.md, "At the world's
        // ticks", #4135); it ends at the second tick after its stance started, the stance then
        // whole (`arts::ends_after_stance`, #4203). An attack ordered while it plays is taken at
        // the second tick after its last act (`Playing::act`), and its strike's clip ends the art
        // (`attack::engage`); the Vampiress's arts so too (`0x50E8D7`, `0x53AAAA`–`0x53AAC8`;
        // docs/re/arts.md, "Her arts' ends", "The click after the act", #4072). It acts only
        // once its first clip has blended in (`Playing::blended`, #4259).
        let finished = arts::ends_after_stance(playing.stance);
        let blended = playing.blended(done);
        let due = |point: f32, done: f32| at_tick && blended && arts::due(point, done);
        let hit = |target: Entity, playing: &Playing| fight::Hit {
            fixed: None,
            kind: fight::Kind::Art,
            word: fight::Word::None,
            ward: false,
            object: false,
            attacker: hero,
            target,
            share: playing.factor,
            ranged: false,
            art: Some(playing.level),
        };
        let gun_held = holding.is_some_and(|holding| holding.0.gun);
        match playing.style {
            Style::Cast(_) => {
                // Once the share of its clip still to play falls below the spell's, it acts
                // once: its regeneration starts and its object does what it does (`0x521D60`,
                // `0x522480`; `spells`); with less than 0.3 s of its clip to play after, or its
                // clip done, it ends.
                if playing.struck == 0 && playing.points.first().is_some_and(|&p| due(p, done)) {
                    playing.struck = 1;
                    arts.start(making.art);
                    // The fireball turns him again as it acts, to its target's place of that tick
                    // where it has one (`0x522480` at `0x5235D1`), from the saddle his horse with
                    // him (`0x52364D`, #4045).
                    if spells::turns_at_act(making.art)
                        && playing.target != hero
                        && let Ok((_, at, ..)) = creatures.get(playing.target)
                    {
                        let toward = (at.translation() - here).with_y(0.0);
                        if toward.length() > f32::EPSILON {
                            transform.rotation = hero::facing(toward);
                        }
                    }
                    acts.write(crate::spells::Acts {
                        caster: hero,
                        spell: making.art,
                        target: playing.target,
                        point: playing.point,
                        level: playing.level,
                    });
                }
                let left = (1.0 - done) * playing.seconds;
                if finished || (playing.struck > 0 && left < spells::STANDS_WITHIN) {
                    end(&mut commands);
                }
            }
            Style::Kiss => {
                // Below 0.6 left of its clip a skull leaves her neck and homes on its target,
                // cursing each hostile creature it touches (`0x51042C`, `spells::kiss`); its
                // regeneration starts; its clip plays on to its end.
                if playing.struck > 0 || !due(1.0 - arts::KISSES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                // Its regeneration as the skull leaves her, whatever its target (`0x50E6C0`,
                // #2827).
                arts.start(making.art);
                if let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) {
                    let neck = bone(hero, &[NECK], &children, (&bones, &worn))
                        .unwrap_or(here + Vec3::Y * 100.0);
                    crate::spells::kiss(
                        &mut commands,
                        (hero, playing.target),
                        neck,
                        (
                            arts::curse(record, playing.level),
                            arts::bleed_value(record, playing.level),
                        ),
                        arts::skull_life(record, playing.level),
                        body.level(),
                    );
                    info!(
                        "making: {} sends its skull at {}",
                        making.art, playing.target
                    );
                }
            }
            Style::Dominate => {
                // Below 0.6 left of its clip its target, no boss nor champion, is stopped and takes
                // the effect 13, under which it does not fight her (`ai`); its clip plays on to its
                // end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::DOMINATES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                // Its regeneration starts there, whatever the target, with the group 1024 for
                // both arts (`0x51258F`–`0x5125A9`, `0x512CCB`, #4073).
                arts.start_with(making.art, 1.0, Some(arts::DOMINATION));
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let ranked = ranks.get(playing.target).map(|rank| rank.0).ok();
                let common = !matches!(
                    ranked,
                    Some(
                        opensacred_rules::fight::Rank::Boss
                            | opensacred_rules::fight::Rank::Champion
                    )
                );
                if let (Some(record), Ok((_, _, mind, health))) =
                    (record, creatures.get(playing.target))
                    && mind.hostile()
                    && health.current > 0
                    && common
                {
                    let seconds = arts::domination_seconds(record, playing.level, health.level);
                    let effect = opensacred_rules::fight::Effect {
                        whole: 1,
                        ..opensacred_rules::fight::Effect::new(arts::DOMINATED, 0.0)
                    };
                    let mut dominated = commands.entity(playing.target);
                    dominated.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                    dominated
                        .entry::<Mind>()
                        .and_modify(|mut mind| mind.stunned(0.1));
                    dominated
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| effects.add(effect, seconds));
                    // Its object 857 at it (`0x5124CE`), looping `VAMP_BEHERRSCHUNG_LOOP` while
                    // it lives, for the effect's time (**hypothesis** for its life), and its
                    // ring about its neck (`vamp_sights`).
                    dominated.with_child((
                        crate::hums::Hum(DOMINATION_LOOP),
                        crate::spells::Fades(seconds),
                        Transform::default(),
                    ));
                    crate::vamp_sights::dominate(&mut commands, playing.target, seconds);
                    info!(
                        "making: {} dominates {} for {seconds} s",
                        making.art, playing.target
                    );
                }
            }
            Style::Trap => {
                // Below 0.7 left of its clip he throws its ball to the action's point, which makes
                // the trap where it lands; its regeneration starts; then it plays on to its end
                // after the stance (`0x506770`; docs/re/arts.md, "Which arts end at their act",
                // #4264).
                if playing.struck > 0 || !due(1.0 - arts::TRAPS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                arts.start(making.art);
                let multipliers = combat.map_or([1.0; 4], |combat| combat.spells);
                // Its strikes' factor by his skills 2 and 26, his `a2` and the points spent on it
                // (`0x5AC6E9`, #3135).
                let trap = rules.trap_factor(
                    &arts.skills,
                    (
                        combat.map_or(0.0, |combat| combat.attributes[2]),
                        base.map_or(0, |base| base.extras[2]),
                    ),
                );
                // From his right hand (the bone 2, `0x5A55B2`, #2112).
                let hand = bone(hero, &[HAND_BONE], &children, (&bones, &worn)).unwrap_or(here);
                crate::spells::throw_trap(
                    &mut commands,
                    hero,
                    (making.art, playing.level),
                    (multipliers, trap),
                    (hand, playing.point, body.level()),
                );
                playing.struck = 1;
                playing.act();
            }
            Style::Bats => {
                // Below 0.87 left of its clip a bat of its type beside her as her follower, her
                // older bats of that type beyond its number killed; its regeneration starts; its
                // clip plays on to its end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::BATS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                if let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) {
                    crate::followers::bats(
                        &mut commands,
                        hero,
                        arts::bat(making.art),
                        arts::bats_most(record, playing.level),
                    );
                }
            }
            Style::MasterBite => {
                // Below 0.6 left of its clip its target, of no big type and below her bound,
                // takes the effect 14 for 12 + 3·L s, which turns
                // its sides over, so that it fights its old friends (seen); its clip plays on to
                // its end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::MASTER_BITES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                // Its regeneration once it has a target of no big type (`0x426CB0`), whether its
                // level lets it take it or not; without one it waits at each frame, and a clip
                // that ends so starts none (`0x50E6C0` at `0x50FF4D`, #2827).
                if !creatures
                    .get(playing.target)
                    .is_ok_and(|(_, _, mind, _)| !mind.big)
                {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let boss = ranks
                    .get(playing.target)
                    .is_ok_and(|rank| rank.0 == opensacred_rules::fight::Rank::Boss);
                if let (Some(record), Ok((_, _, mind, health))) =
                    (record, creatures.get(playing.target))
                    && mind.hostile()
                    && health.current > 0
                    && arts::master_bites(
                        mind.big,
                        health.level,
                        boss,
                        experience.level,
                        playing.level,
                    )
                {
                    let seconds = arts::master_bite_seconds(record, playing.level);
                    // Its three ghosts about its head, each lighting where she stands
                    // (`0x50FC88`, #3062).
                    let size = sizes
                        .get(playing.target)
                        .map_or(crate::arrows::size(0), |size| size.0);
                    crate::bite_sights::master_bite(
                        &mut commands,
                        playing.target,
                        (size, seconds),
                        transform.translation,
                    );
                    let effect = opensacred_rules::fight::Effect {
                        whole: 1,
                        art: u32::from(making.art),
                        ..opensacred_rules::fight::Effect::new(
                            opensacred_rules::spells::CONVERTED,
                            0.0,
                        )
                    };
                    let mut bitten = commands.entity(playing.target);
                    bitten.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                    bitten
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| effects.add(effect, seconds));
                    info!(
                        "making: {} turns {} over for {seconds} s",
                        making.art, playing.target
                    );
                }
            }
            Style::Raise => {
                // Below 0.6 left of its clip its dead creature rises as her follower, its level
                // `⌊3·L + 0.4·l⌋`, for twice its factor in seconds (the effect 29); its
                // regeneration starts; its clip plays on to its end (`0x511088`).
                if playing.struck > 0 || !due(1.0 - arts::RAISES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                if let Some(record) = record
                    && let Ok((corpse, _)) = corpses.get(playing.target)
                {
                    // Its object 866 at the corpse (`0x51127E`): its `VAMP_PENTA` as it starts
                    // (`0x79E5D0`), and its pentagram under it (`vamp_sights`).
                    points.write(crate::sfx::PlayAt {
                        sound: crate::sfx::Of::Id(RAISE_SOUND),
                        point: corpse.translation(),
                        rate: (0.5, crate::sfx::Roll::None),
                        factor: 1.0,
                    });
                    crate::vamp_sights::raise(&mut commands, playing.target, corpse.translation());
                    crate::followers::raise(
                        &mut commands,
                        hero,
                        playing.target,
                        arts::raised_level(experience.level, playing.level),
                        Some(arts::raised_seconds(record, playing.level)),
                    );
                }
            }
            Style::Summon => {
                // Below 0.6 left of its clip a summoning at the first point about the call's that a
                // straight way from her reaches, which makes her a wolf of her level and the
                // call's for her follower; its regeneration starts whether one is made or not;
                // its clip plays on to its end (`0x512A13`, `0x512AEC`).
                if playing.struck > 0 || !due(1.0 - arts::SUMMONS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                let level = body.level();
                let reaches = |[x, z]: [f32; 2]| {
                    heights.walkable_on(crate::paths::cell_of(x, z), level)
                        && crate::paths::straight(here.xz(), Vec2::new(x, z), |cell| {
                            heights.walkable_on(cell, level)
                        })
                };
                let point = [playing.point.x, playing.point.z];
                match arts::summoning_point(point, &mut dice.0, reaches) {
                    Some([x, z]) => crate::followers::summon(
                        &mut commands,
                        hero,
                        opensacred_rules::spells::summoned(arts.kind),
                        arts::wolf_level(experience.level, playing.level, !by_day),
                        Vec3::new(x, here.y, z),
                    ),
                    None => info!("making: {} finds no point to summon at", making.art),
                }
            }
            Style::Bite => {
                // Below 0.9 left of its clip its target is held with the effect 15 and struck with
                // a fixed physical damage of its drain, and she takes as much health as a heal,
                // her poisons cured; its clip plays on to its end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::BITES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                // Its regeneration, with a target or none, whatever her bones and her beam reach
                // (`0x50E6C0` at `0x510418`, #2827).
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                // Her star at her spine where her target is a creature (`0x50FFAC`, #3062).
                if creatures.contains(playing.target) {
                    crate::bite_sights::bite(&mut commands, hero);
                }
                // Her beam from her spine to its (`beams`, #2119), whose line, which a cell it may
                // not pass cuts short, the bite's hold and drain go with (`0x510140`, `0x604030`,
                // #2123).
                crate::beams::lay(
                    &mut commands,
                    (
                        crate::beams::End::spine(hero),
                        crate::beams::End::spine(playing.target),
                    ),
                    opensacred_rules::particles::BITE_BEAM,
                );
                if let (Some(record), Ok((_, at, mind, health))) =
                    (record, creatures.get(playing.target))
                    && mind.hostile()
                    && health.current > 0
                    && crate::paths::laser_reaches(
                        transform.translation,
                        at.translation(),
                        |cell| heights.passes(cell, body.level()),
                    )
                {
                    let drain = arts::bite_drain(record, playing.level);
                    // Its star at its spine, as the bite reaches it (`0x51014D`, #3062).
                    crate::bite_sights::bite(&mut commands, playing.target);
                    let effect = opensacred_rules::fight::Effect {
                        art: u32::from(making.art),
                        ..opensacred_rules::fight::Effect::new(15, 0.0)
                    };
                    // Its effect 15 freezes it in what it does (`npc_time`).
                    commands
                        .entity(playing.target)
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| effects.add(effect, arts::BITE_HOLD));
                    // A record of fixed damages of the kind 0, which takes no hit chance
                    // (`0x5102EA`, `0x56B939`, #4106).
                    hits.write(fight::Hit {
                        share: 1.0,
                        fixed: Some([to_f32(drain), 0.0, 0.0, 0.0]),
                        kind: fight::Kind::Plain,
                        ..hit(playing.target, &playing)
                    });
                    // Her health by her own event 6 of the sub-kind 3, the heal's, which cures
                    // her poisons too (`0x510248` to `0x5102DC`, #3213).
                    commands
                        .entity(hero)
                        .entry::<Health>()
                        .and_modify(move |mut health| {
                            health.current = (health.current + drain).min(health.most);
                        });
                    crate::effects::heal_cures(&mut commands, hero);
                    info!("making: {} drains {drain}", making.art);
                }
            }
            Style::Backbreaker => {
                // At its point it lets its target go with its strike, thrown from his right hand
                // along the line from him to where it was taken up (`0x5014C7`–`0x501769`,
                // `backbreaker`); the target stays held by a roll, else its timer comes back
                // within 0.5 s (`0x4FF0B0`).
                let point = playing.points.first().copied().unwrap_or(0.5);
                // Its regeneration starts at its end, whether it let its target go or found it
                // gone, with the group 0 (`0x4FFB49`–`0x4FFB5A`, #4073). After its let-go it
                // plays on to its end after the stance (`0x5019C9`, #4264).
                if playing.struck > 0 || !due(point, done) {
                    if finished {
                        if playing.struck == 0 {
                            arts.start_with(making.art, 1.0, None);
                        }
                        end(&mut commands);
                    }
                    continue;
                }
                arts.start_with(making.art, 1.0, None);
                if let Ok((_, _, _, health)) = creatures.get(playing.target)
                    && health.current > 0
                {
                    let speed = arts
                        .tables
                        .weapon_arts
                        .iter()
                        .find(|a| a.id == making.art)
                        .map_or(0.0, |record| {
                            arts::backbreaker_throw(
                                record,
                                playing.level,
                                experience.level,
                                health.level,
                            )
                        });
                    let hand = bone(
                        hero,
                        &crate::backbreaker::LET_GO_AT,
                        &children,
                        (&bones, &worn),
                    )
                    .unwrap_or(here);
                    let level = ways.get(playing.target).ok().and_then(|way| way.level);
                    let ground = heights.standing(hand.x, hand.z, level).unwrap_or(here.y);
                    let along = (playing.point - here).xz().normalize_or_zero() * speed;
                    let flight = arts::Flight {
                        height: crate::backbreaker::model_height(hand.y, ground),
                        ..arts::Flight::new(along.into(), arts::BACKBREAKER_RISE)
                    };
                    info!(
                        "making: {} throws {} at {speed:.0}",
                        making.art, playing.target
                    );
                    crate::backbreaker::throw(&mut commands, playing.target, hand, flight);
                    hits.write(hit(playing.target, &playing));
                    sparks.write(Spark {
                        art: making.art,
                        by: hero,
                        on: playing.target,
                    });
                    let boss = ranks
                        .get(playing.target)
                        .is_ok_and(|rank| rank.0 == opensacred_rules::fight::Rank::Boss);
                    let roll = dice.0.below(100);
                    if !arts::backbreaker_holds(playing.level, health.level, boss, roll) {
                        commands
                            .entity(playing.target)
                            .entry::<Mind>()
                            .and_modify(|mut mind| mind.let_go(arts::LET_GO));
                    }
                }
                playing.struck = 1;
                playing.act();
            }
            Style::Dash => {
                // Below 0.8 left of its clip, at the world's first tick past it as her executor
                // runs (#4071), she runs her line, a figure of her in red sparks at every 30th
                // count of it (`0x50F857`, #3468, #4126), is put at its point, starts its
                // regeneration and plays on to its end after the stance (`0x50E6C0`, `0x50F980`,
                // #4264).
                let dashes = playing.struck == 0 && due(1.0 - arts::DASHES, done);
                if dashes && tick.seconds.is_some() {
                    let places = std::mem::take(&mut playing.figures);
                    commands.queue(move |world: &mut World| {
                        crate::group_looks::figures_at(world, hero, &places, arts::DASH_SPARKS);
                    });
                    body.teleport(&mut transform, playing.point);
                    arts.start(making.art);
                    playing.struck = 1;
                    playing.act();
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Changeling => {
                // Below 0.5 left of its clip the Vampiress changes her form: 1022 into her
                // night's for its time and its regeneration started, 1023 back to her day's, the
                // change setting 1022's regeneration whole again (seen; `0x50E6C0`, `0x557040`);
                // its clip plays on to its end, the new form's model playing it on (#4124).
                if playing.struck > 0 || !due(1.0 - arts::CHANGES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                let night = making.art == 1022;
                let seconds = arts
                    .tables
                    .weapon_arts
                    .iter()
                    .find(|a| a.id == making.art)
                    .map_or(0.0, |record| {
                        arts::changeling_seconds(
                            record,
                            playing.level,
                            by_day,
                            holding.map_or(1.0, |holding| holding.0.sets.night_form_times()),
                        )
                    });
                // Her change's event with no ring (`0x51285A`, `0x512963`, #4249).
                commands.trigger(crate::forms::Change {
                    night,
                    seconds,
                    again: false,
                    ring: false,
                });
                // 1022 its own start; 1023 its own only out of her night's form, which it is
                // made in, so none then (`0x5129D7`); her change of form then sets her day's
                // arts' waits whole (`forms`, `0x557040`; #2995).
                if night || arts.kind != opensacred_rules::arts::VAMPIRESS_BY_NIGHT {
                    arts.start(making.art);
                }
            }
            Style::Panther => {
                // Below 0.7 left of its clip it leaps to its point in half its clip's time and
                // starts its regeneration (`0x506770` at `0x507DAA`); its executor ends there, but
                // the hero's action stays the art's while its clip plays on through the flight and
                // the landing, and the making ends with the clip. Its act is its leap
                // (`0x507E75`), so that a click in its flight is taken, the flight going on under
                // the strike (docs/re/arts.md, "The click after the act").
                if playing.struck == 0 && due(1.0 - arts::PANTHER_LEAPS, done) {
                    playing.struck = 1;
                    playing.act();
                    let to = Vec3::new(playing.point.x, here.y, playing.point.z);
                    commands.entity(hero).insert(Leap {
                        from: here,
                        to,
                        time: playing.seconds * arts::PANTHER_FLIGHT,
                        flown: 0.0,
                        peak: arts::jump_height((to - here).xz().length(), 0.5),
                        stops: arts::flight_stops(arts.kind),
                    });
                    arts.start(making.art);
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Viper => {
                // Below 0.2 left of its clip, at the world's first tick past it as its executor
                // runs (seen 2.18 s into its clip, #4069), its target and each hostile of the
                // hero's look within its radius of the target, by a kick's roll, stunned with the
                // effect 35; then it plays on to its end after the stance (`0x506770` at
                // `0x508C3B`, `0x5090B7`, #4264).
                let stings = playing.struck == 0 && due(1.0 - arts::VIPER_LEFT, done);
                if !stings || tick.seconds.is_none() {
                    if finished && !stings {
                        end(&mut commands);
                    }
                    continue;
                }
                // Its regeneration, with a target or none (`0x506770` at `0x507D84`, #2827).
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                if let (Some(record), Ok((_, centre, ..))) = (record, creatures.get(playing.target))
                {
                    let (radius, seconds) = arts::viper(record, playing.level);
                    let centre = centre.translation();
                    let mut stung = Vec::new();
                    let others = nearest.hostiles.iter().filter(|&&e| e != playing.target);
                    for &entity in std::iter::once(&playing.target).chain(others) {
                        let Ok((_, at, mind, health)) = creatures.get(entity) else {
                            continue;
                        };
                        let near = entity == playing.target
                            || to_f32(whole_distance(at.translation(), centre)) < radius;
                        if !near || !mind.hostile() || health.current == 0 {
                            continue;
                        }
                        if knocks_back(&mut dice.0, playing.level, mind, is_boss(&ranks, entity)) {
                            stung.push(entity);
                            let effect = opensacred_rules::fight::Effect {
                                id: 35,
                                whole: 0,
                                value: 0.0,
                                art: u32::from(making.art),
                                level: 0,
                            };
                            let mut stunned = commands.entity(entity);
                            stunned.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                            stunned
                                .entry::<Mind>()
                                .and_modify(move |mut mind| mind.stunned(seconds));
                            stunned
                                .entry::<crate::effects::Effects>()
                                .or_default()
                                .and_modify(move |mut effects| effects.add(effect, seconds));
                            // Its object 864 at it, the magic circle for its time
                            // (`dark_sights`).
                            commands.spawn(crate::dark_sights::sight(crate::dark_sights::Sight {
                                bearer: entity,
                                kind: DarkSightKind::Circle,
                                seconds,
                                bone: None,
                                follows: true,
                            }));
                        }
                    }
                    info!(
                        "making: {} stuns {} creatures for {seconds} s",
                        making.art,
                        stung.len()
                    );
                }
                playing.struck = 1;
                playing.act();
            }
            Style::Roar => {
                // At its first run each hostile creature within its radius of the hero, or of
                // the friend it is made on (`0x5490B0`, #3124), by a kick's roll, is knocked back
                // from there and held; then its regeneration starts and its clip plays on
                // (`0x4FF0B0` at `0x4FFB75`), that run its act (`0x50073A`).
                if playing.struck == 0 {
                    playing.struck = 1;
                    playing.act();
                    let here = creatures
                        .get(playing.target)
                        .map_or(here, |(_, at, ..)| at.translation());
                    if let Some(record) =
                        arts.tables.weapon_arts.iter().find(|a| a.id == making.art)
                    {
                        let radius = arts::roar_radius(record, playing.level);
                        let left = to_f32(arts::roar_knockback(record, playing.level));
                        let held = arts::roar_hold(record, playing.level);
                        let mut roared = 0;
                        for (entity, at, mind, health) in &creatures {
                            if !mind.hostile()
                                || health.current == 0
                                || whole_distance(at.translation(), here) >= radius
                            {
                                continue;
                            }
                            roared += 1;
                            sparks.write(Spark {
                                art: making.art,
                                by: hero,
                                on: entity,
                            });
                            // Its hit clip, roared at, knocked or not (`0x593770`, #3141).
                            hit_clip(&mut commands, entity, left);
                            if knocks_back(
                                &mut dice.0,
                                playing.level,
                                mind,
                                is_boss(&ranks, entity),
                            ) {
                                commands
                                    .entity(entity)
                                    .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                    .insert(Knocked {
                                        by: hero,
                                        left,
                                        held,
                                        throw: None,
                                        unheld: false,
                                    });
                            }
                        }
                        info!("making: {} roars at {roared} creatures", making.art);
                    }
                    arts.start(making.art);
                }
                if finished {
                    end(&mut commands);
                }
            }
            Style::Hurl => {
                // Once what is left of its clip is below its first hit point, once: its target
                // thrown along the line from the hero, held where it lives and struck; then its
                // regeneration starts, with a target or without, the standing clip comes over its
                // own and it ends at the next tick (`0x514790` at `0x517EE2`, `0x5183B4`,
                // `0x5183C8`; `arts::act_cut`, `arts::stance_at_act`).
                let Some(&point) = playing.points.first() else {
                    end(&mut commands);
                    continue;
                };
                if playing.struck > 0 || !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                if let (Some(record), Ok((_, at, mind, health))) =
                    (record, creatures.get(playing.target))
                    && health.current > 0
                {
                    let speed = arts::hurl_speed(
                        record,
                        playing.level,
                        (mind.creature, mind.level),
                        mind.big,
                    );
                    let along = (at.translation() - here).xz().normalize_or_zero() * speed;
                    let hold = arts::hurl_hold(playing.level, mind.level);
                    info!(
                        "making: {} throws {} at {speed:.0}, held {hold:.1} s",
                        making.art, playing.target
                    );
                    // Its burning light for its hold's whole seconds (the FX event `0x2B`'s `[1]`,
                    // #3142).
                    crate::holding_sights::burn(&mut commands, playing.target, hold);
                    // Its hit clip at the rate 1.0 (`0x5182F3`, seen, #3141).
                    commands
                        .entity(playing.target)
                        .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                        .insert((
                            Knocked {
                                by: hero,
                                left: 0.0,
                                held: hold,
                                throw: Some(arts::Flight::new(along.into(), arts::THROW_RISE)),
                                unheld: false,
                            },
                            crate::npcs::ScriptClip::fall(arts::HIT_CLIP),
                        ));
                    hits.write(fight::Hit {
                        share: arts::hurl_factor(record, playing.level),
                        ..hit(playing.target, &playing)
                    });
                }
                arts.start(making.art);
                playing.struck = 1;
                playing.act();
                if let Some(blend) = arts::act_cut(making.art) {
                    transitions
                        .play(
                            &mut player,
                            standing,
                            Duration::from_secs_f32(arts::clip_blend(blend, 1.0)),
                        )
                        .repeat()
                        .set_speed(speed.0);
                }
                playing.stance = arts::stance_at_act(making.art);
            }
            Style::Throw => {
                // Once what is left of its clip is below 0.6, once: the weapon leaves the hero's
                // hand toward where its target stands (`hurled`) and its regeneration starts
                // (`0x501D39`, `0x50226D`); its clip plays on to its end, the throw its act (seen
                // for 1013, docs/re/arts.md, "The click after the act", #4203).
                let point = playing.points.first().copied().unwrap_or(0.4);
                if playing.struck > 0 || !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let at = creatures.get(playing.target).map_or_else(
                    |_| here + transform.rotation * Vec3::X,
                    |(_, at, ..)| at.translation(),
                );
                commands.entity(hero).insert(crate::hurled::Hurls {
                    at,
                    level: playing.level,
                    factor: playing.factor,
                    clip_left: playing.seconds * (1.0 - done.clamp(0.0, 1.0)),
                });
                arts.start(making.art);
                playing.struck = 1;
                playing.act();
            }
            Style::Sweep => {
                // Once what is left of its clip is below its first hit point: its target alive and
                // every hostile creature alive about it, those at a part of its factor; then its
                // regeneration starts, with a target or without, and it ends at the next tick, its
                // clip playing on until the stance comes over it (`0x514790` at `0x517BB5`,
                // `0x517BDD`, `0x517BE4`; `arts::stance_at_act`).
                let Some(&point) = playing.points.first() else {
                    end(&mut commands);
                    continue;
                };
                if playing.struck > 0 || !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let target = creatures
                    .get(playing.target)
                    .ok()
                    .filter(|(.., health)| health.current > 0);
                if let (Some(record), Some((_, at, ..))) = (record, target) {
                    hits.write(hit(playing.target, &playing));
                    sparks.write(Spark {
                        art: making.art,
                        by: hero,
                        on: playing.target,
                    });
                    let centre = at.translation();
                    let part = arts::sweep_factor(record, playing.level);
                    let about: Vec<Entity> = creatures
                        .iter()
                        .filter(|&(entity, at, mind, health)| {
                            entity != playing.target
                                && mind.hostile()
                                && health.current > 0
                                && arts::sweep_reaches(
                                    record,
                                    (at.translation() - centre).xz().into(),
                                )
                        })
                        .map(|(entity, ..)| entity)
                        .collect();
                    info!(
                        "making: {} strikes its target and {} about it",
                        making.art,
                        about.len()
                    );
                    for entity in about {
                        hits.write(fight::Hit {
                            share: part,
                            ..hit(entity, &playing)
                        });
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: entity,
                        });
                    }
                }
                arts.start(making.art);
                playing.struck = 1;
                playing.act();
                playing.stance = arts::stance_at_act(making.art);
            }
            Style::Flamer | Style::Mortar | Style::Cannon => {
                // The Dwarf's guns (`0x514790`), their damages by his multipliers and his gun's
                // factor, his `a2`'s and his skill 2's (`0x4D21C0`).
                let Some(record) = arts
                    .tables
                    .weapon_arts
                    .iter()
                    .find(|a| a.id == making.art)
                    .cloned()
                else {
                    end(&mut commands);
                    continue;
                };
                let multipliers = combat.map_or([1.0; 4], |combat| combat.multipliers);
                // His clips' rate `r`, the casts' (`0x518CF6`, #4374).
                let rate = arts::cast_rate(
                    combat.map_or(opensacred_rules::fight::CAST_SPEED, |combat| combat.cast),
                );
                let gun = rules.glance_factor(
                    &arts.skills,
                    combat.map_or(0.0, |combat| combat.attributes[2]),
                );
                let facing = (transform.rotation * Vec3::X).xz().normalize_or(Vec2::X);
                let target = creatures
                    .get(playing.target)
                    .ok()
                    .filter(|(.., health)| health.current > 0)
                    .map(|(_, at, ..)| at.translation());
                let first = playing.points.first().copied().unwrap_or(0.5);
                let hostile_near = |from: Vec2, to: Vec2| -> Vec<(Entity, &Mind)> {
                    creatures
                        .iter()
                        .filter(|&(entity, at, mind, health)| {
                            let size = sizes.get(entity).map_or(crate::arrows::size(0), |s| s.0);
                            mind.hostile()
                                && health.current > 0
                                && segment_distance(at.translation().xz(), from, to)
                                    < crate::arrows::size(0) + size
                        })
                        .map(|(entity, _, mind, _)| (entity, mind))
                        .collect()
                };
                match playing.style {
                    Style::Flamer => {
                        // At its clip's first hit point its regeneration starts; while what is
                        // left of its clip lies within the flames' part, every hostile creature
                        // along the line before him burns, once a burn (`0x516D45`); below it, its
                        // act marked, it plays on to its end after the stance (`0x517208`,
                        // #4264).
                        if playing.struck == 0 && due(first, done) {
                            playing.struck = 1;
                            arts.start(making.art);
                            gun_sound(&mut points, FLAMER_SOUND, here);
                            // Its flames at his cannon's muzzle (1016, `dwarf_fires`).
                            crate::dwarf_fires::fire(
                                &mut commands,
                                opensacred_rules::particles::DwarfFire::Flamer,
                                hero,
                                rate,
                            );
                        }
                        let left = 1.0 - done;
                        if finished {
                            end(&mut commands);
                            continue;
                        }
                        if left < arts::FLAMES[1] {
                            if playing.struck == 1 {
                                playing.struck = 2;
                                playing.act();
                            }
                            continue;
                        }
                        if left < arts::FLAMES[0] {
                            let fire = arts::gun_damage(
                                record.value_58,
                                playing.level,
                                multipliers[1],
                                gun,
                            );
                            let seconds = to_f32(arts::flame_seconds(&record, playing.level));
                            let from = here.xz();
                            // On his layer and reached by a straight way from him (`0x5FFC70`,
                            // `0x4FCC80`; #3143).
                            let level = body.level();
                            let reached = |entity: Entity| {
                                ways.get(entity).is_ok_and(|way| way.level == level)
                                    && creatures.get(entity).is_ok_and(|(_, at, ..)| {
                                        crate::paths::straight(
                                            from,
                                            at.translation().xz(),
                                            |cell| heights.walkable_on(cell, level),
                                        )
                                    })
                            };
                            let burned: Vec<Entity> =
                                hostile_near(from, from + facing * arts::FLAMES_LENGTH)
                                    .into_iter()
                                    .map(|(entity, _)| entity)
                                    .filter(|&entity| reached(entity))
                                    .collect();
                            if !burned.is_empty() {
                                commands
                                    .entity(hero)
                                    .entry::<crate::burns::Burns>()
                                    .or_default()
                                    .and_modify(move |mut burns| {
                                        for entity in burned {
                                            if burns.add(entity, arts::Burn::new(fire, 1, seconds))
                                            {
                                                debug!("making: the flames burn {entity}");
                                            }
                                        }
                                    });
                            }
                        }
                    }
                    Style::Mortar => {
                        // At the world's first tick past its clip's first hit point, as its
                        // executor runs (seen, #4099), a shell to its target's place, else its
                        // point, at least 200 off, which strikes 0.775 s later; its regeneration
                        // starts and it plays on to its end after the stance (`0x514790`,
                        // `0x5B40CD`, `0x516BE8`, #4264).
                        if playing.struck > 0
                            || !due(first, done)
                            || (tick.seconds.is_none() && !finished)
                        {
                            if finished {
                                end(&mut commands);
                            }
                            continue;
                        }
                        let aim = target.unwrap_or(playing.point);
                        let at =
                            arts::mortar_point(here.xz().into(), aim.xz().into(), facing.into());
                        let damages = [
                            arts::gun_damage(record.factor, playing.level, multipliers[0], gun),
                            arts::gun_damage(record.value_58, playing.level, multipliers[1], gun),
                            0.0,
                            0.0,
                        ];
                        info!(
                            "making: {} throws a shell to {at:?} of {damages:?}",
                            making.art
                        );
                        gun_sound(&mut points, MORTAR_SOUND, here);
                        // Its burst at his cannon's muzzle (1018, `dwarf_fires`).
                        crate::dwarf_fires::fire(
                            &mut commands,
                            opensacred_rules::particles::DwarfFire::Grenade,
                            hero,
                            rate,
                        );
                        commands.spawn(crate::guns::Shell::thrown(
                            hero,
                            Vec2::from(at),
                            body.level(),
                            damages,
                        ));
                        arts.start(making.art);
                        playing.struck = 1;
                        playing.act();
                    }
                    _ => {
                        // While what is left of its clip lies above `0.5 − 0.0002·d` he turns to
                        // his target; then the shot along the line to it, to the first cell
                        // that stops it, strikes every hostile creature on it and may knock it
                        // back; its regeneration starts and it plays on to its end after the
                        // stance (`0x5174E7`, `0x517AF4`, #4264).
                        // Its flash 1017 once what is left of its clip falls below
                        // `1 − h₀ + 0.05·r` (`0x5172F0`).
                        if playing.struck == 0 && due(first - 0.05 * rate, done) {
                            playing.struck = 1;
                            gun_sound(&mut points, CANNON_SOUND, here);
                            // Its flash at his cannon's muzzle (1017, `dwarf_fires`).
                            crate::dwarf_fires::fire(
                                &mut commands,
                                opensacred_rules::particles::DwarfFire::Shoot,
                                hero,
                                rate,
                            );
                        }
                        let aim = target.unwrap_or(playing.point);
                        let line = (aim - here).xz();
                        if playing.struck > 1 || !due(1.0 - arts::cannon_left(line.length()), done)
                        {
                            if playing.struck < 2
                                && target.is_some()
                                && line.length() > f32::EPSILON
                            {
                                transform.rotation = hero::facing(line.extend(0.0).xzy());
                            }
                            if finished {
                                end(&mut commands);
                            }
                            continue;
                        }
                        let direction = line.try_normalize().unwrap_or(facing);
                        let from = here.xz();
                        let mut reach = 0.0;
                        for step in 1..=arts::CANNON_STEPS {
                            let at = from + direction * arts::CANNON_STEP * to_f32(step);
                            if !heights.walkable_on(crate::paths::cell_of(at.x, at.y), body.level())
                            {
                                break;
                            }
                            reach = arts::CANNON_STEP * to_f32(step);
                        }
                        let far = from + direction * reach;
                        let struck = hostile_near(from, far);
                        info!("making: {} shoots {} creatures", making.art, struck.len());
                        for (entity, mind) in struck {
                            // Its impact at the creature along the line's far end less it
                            // (`0x517A10`, `gun_fires`).
                            let away = creatures
                                .get(entity)
                                .ok()
                                .and_then(|(_, at, _, _)| {
                                    (far - at.translation().xz()).try_normalize()
                                })
                                .unwrap_or(direction);
                            impacts.write(crate::gun_fires::Impact {
                                on: entity,
                                direction: Vec3::new(away.x, 0.0, away.y),
                            });
                            let damages = arts::cannon_damages(
                                &record,
                                playing.level,
                                multipliers,
                                gun,
                                entity == playing.target,
                            );
                            hits.write(fight::Hit {
                                attacker: hero,
                                target: entity,
                                share: 1.0,
                                ranged: false,
                                art: None,
                                fixed: Some(damages),
                                kind: fight::Kind::Plain,
                                word: fight::Word::None,
                                ward: false,
                                object: false,
                            });
                            if !mind.big
                                && knocks_back(
                                    &mut dice.0,
                                    playing.level,
                                    mind,
                                    is_boss(&ranks, entity),
                                )
                            {
                                hit_clip(&mut commands, entity, arts::CANNON_KNOCK);
                                commands
                                    .entity(entity)
                                    .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                    .insert(Knocked {
                                        by: hero,
                                        left: arts::CANNON_KNOCK,
                                        held: 0.0,
                                        throw: None,
                                        // Its hold cleared at once (`0x51798E`, #3430).
                                        unheld: true,
                                    });
                            }
                        }
                        arts.start(making.art);
                        playing.struck = 2;
                        playing.act();
                    }
                }
            }
            Style::Ring | Style::Fan | Style::Breath => {
                // Below 0.3 of its clip, once: the ring of poison burns every hostile creature
                // alive within its reach and the creature's size (`0x5192E0` at `0x51A9B7`), or
                // the fan of bolts leaves him toward his target, else his point (at `0x51AD88`);
                // its regeneration starts, and the art plays on to its end after the stance, as
                // the original's AI state 11 holds, which keeps his health ring (`0x599A04`,
                // #4239).
                if playing.struck > 0 || !due(1.0 - arts::DAEMON_ACTS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let multipliers = combat.map_or([1.0; 4], |combat| combat.multipliers);
                if let Some(record) = record {
                    if playing.style == Style::Breath {
                        // His breath toward his point (`0x51AD2B`).
                        let fire = crate::breath::Fire {
                            by: hero,
                            damage: arts::ring_poison(record, playing.level, multipliers[1]),
                            seconds: to_f32(arts::daemon_ratio(record, playing.level)),
                        };
                        info!("making: {} breathes {fire:?}", making.art);
                        // From his place to the point, each at its ground's height, his
                        // height in the frame his ground's (`0x51AA29` to `0x51AB59`).
                        let grounded = |at: Vec3| {
                            at.with_y(heights.standing(at.x, at.z, body.level()).unwrap_or(at.y))
                        };
                        commands.spawn(crate::breath::Breath::new(
                            fire,
                            grounded(here),
                            grounded(playing.point),
                            body.level(),
                        ));
                    } else if playing.style == Style::Ring {
                        let seconds = to_f32(arts::daemon_ratio(record, playing.level));
                        let poison = arts::ring_poison(record, playing.level, multipliers[3]);
                        let burned: Vec<Entity> = creatures
                            .iter()
                            .filter(|&(entity, at, mind, health)| {
                                let size =
                                    sizes.get(entity).map_or(crate::arrows::size(0), |s| s.0);
                                mind.hostile()
                                    && health.current > 0
                                    && (at.translation() - here).xz().length()
                                        < arts::RING_REACH + size
                            })
                            .map(|(entity, ..)| entity)
                            .collect();
                        info!(
                            "making: {}'s ring burns {} creatures for {poison} a second, {seconds} s",
                            making.art,
                            burned.len()
                        );
                        // Its look, the object 1008 at him (`0x51B46E`).
                        rings.write(crate::poison_rings::Made {
                            at: here,
                            kind: crate::poison_rings::Kind::Poison,
                        });
                        commands
                            .entity(hero)
                            .entry::<crate::burns::Burns>()
                            .or_default()
                            .and_modify(move |mut burns| {
                                for entity in burned {
                                    burns.add(entity, arts::Burn::new(poison, 3, seconds));
                                }
                            });
                    } else {
                        let aim = creatures
                            .get(playing.target)
                            .ok()
                            .filter(|(.., health)| health.current > 0)
                            .map_or(playing.point, |(_, at, ..)| at.translation());
                        let n = arts::daemon_ratio(record, playing.level);
                        let physical = arts::ring_poison(record, playing.level, multipliers[0]);
                        let magic = arts::fan_magic(record, playing.level, multipliers[2]);
                        // The line, its length with its height and its turns in the effects'
                        // frame, the bolts' directions brought to the ground (`0x51AF2B`; #4228).
                        let line = aim - here;
                        let fan = arts::fan(crate::iso::in_flight_3d(line), n);
                        let line = line.xz();
                        info!(
                            "making: {} fans out {} bolts of {magic} magic",
                            making.art,
                            fan.len()
                        );
                        for direction in fan {
                            launches.write(crate::bolts::Launch {
                                shooter: hero,
                                direction: crate::iso::flight(direction).xz().normalize_or(line),
                                course: crate::bolts::Course::emperor(),
                                damages: [physical, 0.0, magic, 0.0],
                                wait: 0.0,
                            });
                        }
                    }
                }
                arts.start(making.art);
                playing.struck = 1;
                playing.act();
            }
            Style::Charge => {
                // At its first run once its clip has blended in, 0.2 s, mostly the third tick of
                // the world, he flies to his target short of half the two's reach, or to its
                // point, in a flight of his own (`0x5192E0` at `0x519BD0`; it waits at `0x5194EF`
                // while his `+0x241`, the slot blending in, holds, #4221, `Playing::blended`, as
                // every weapon art, #4259); landed, at the next
                // tick, his rage's effects go (those keyed by 1094 and `DAEMON_FORM`), its
                // regeneration starts, he strikes his target within the reach, else the first of
                // his hostiles within it, makes his blast about him (at `0x519D41`) and plays on
                // through a loop of his stance (#4264).
                if tick.seconds.is_none() {
                    continue;
                }
                if playing.struck > 1 {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                if playing.struck == 0 {
                    if !blended {
                        continue;
                    }
                    playing.struck = 1;
                    let target = creatures
                        .get(playing.target)
                        .ok()
                        .filter(|(.., health)| health.current > 0);
                    let to = target.map_or(playing.point, |(_, at, ..)| at.translation());
                    let within = target.map(|(_, _, mind, _)| reach(mind));
                    let [x, z] = arts::jump_landing(here.xz().into(), to.xz().into(), within);
                    let (time, peak) = arts::charge_flight((to - here).xz().length());
                    commands.entity(hero).insert(Leap {
                        from: here,
                        to: Vec3::new(x, here.y, z),
                        time,
                        flown: 0.0,
                        peak,
                        stops: arts::flight_stops(arts.kind),
                    });
                    continue;
                }
                if leaps.contains(hero) {
                    continue;
                }
                commands
                    .entity(hero)
                    .entry::<crate::effects::Effects>()
                    .or_default()
                    .and_modify(|mut effects| effects.take_off(&[1094, arts::DAEMON_FORM]));
                arts.start(making.art);
                let near = |(_, at, _, health): &(Entity, &GlobalTransform, &Mind, &Health),
                            within: u32| {
                    health.current > 0 && whole_distance(at.translation(), here) <= within
                };
                let struck = creatures
                    .get(playing.target)
                    .ok()
                    .filter(|target| near(target, reach(target.2)))
                    .or_else(|| {
                        let first = creatures.get(*nearest.hostiles.first()?).ok()?;
                        near(&first, reach(first.2).saturating_sub(1)).then_some(first)
                    })
                    .filter(|(_, _, mind, _)| mind.hostile());
                if let Some((entity, ..)) = struck {
                    hits.write(hit(entity, &playing));
                    sparks.write(Spark {
                        art: making.art,
                        by: hero,
                        on: entity,
                    });
                }
                if let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) {
                    let blast = arts::Blast::of(record, playing.level);
                    info!("making: the hero's charge lands, its blast {blast:?}");
                    commands.spawn(crate::blast::Blasting::new(
                        hero,
                        blast,
                        body.level(),
                        playing.level,
                        here,
                    ));
                }
                // Landed, he plays his stance, out of his form, over the charge's clip at the
                // blend 0.5 (`0x519E6E`; docs/re/arts.md, "The art's later clips"), queues his
                // standing clip again and marks his act (`0x519EB6`, `0x519ECF`): the art plays
                // on through that loop, its clip now, and ends a tick after the stance after it
                // (docs/re/arts.md, "Which arts end at their act", #4264).
                let stance = clips.standing(&nearest, holding, (riding, None));
                let blend = arts::clip_blend(arts::CLIP_BLEND, 1.0);
                transitions
                    .play(&mut player, stance, Duration::from_secs_f32(blend))
                    .repeat()
                    .set_speed(speed.0);
                let Some(clip) = clips.clip_at(stance).cloned() else {
                    end(&mut commands);
                    continue;
                };
                let length = animations
                    .get(&clip)
                    .map_or(1.0, AnimationClip::duration)
                    .max(0.01);
                playing.node = stance;
                playing.length = length;
                playing.seconds = length / speed.0.max(f32::EPSILON);
                playing.clip = Some(clip);
                playing.struck = 2;
                playing.act();
            }
            Style::Jump => {
                // Once what is left of its clip is below its first point it flies to its target,
                // short of it by half the two's reach, or to its point; below its second it lands:
                // the Seraphim strikes her target where it lives (`0x5038F0` at `0x504570`), the
                // Gladiator every hostile of his list about him, stunning some by the kicks' roll
                // (`0x4FF0B0` at `0x50057C`); then its clip plays on to its end (seen for 1003,
                // docs/re/arts.md, "The Gladiator's", #4203).
                let [flies, lands] = arts::jump_points(arts.kind);
                if playing.struck == 0 && due(1.0 - flies, done) {
                    playing.struck = 1;
                    let target = creatures
                        .get(playing.target)
                        .ok()
                        .filter(|(.., health)| health.current > 0);
                    let to = target.map_or(playing.point, |(_, at, ..)| at.translation());
                    // Its height a twelfth of the way to its target's place, before its landing
                    // comes short of it (`0x5005CD`–`0x50067B`, `0x504624`–`0x5046A4`; #4205).
                    let peak = arts::jump_height((to - here).xz().length(), 0.5);
                    let within = target.map(|(_, _, mind, _)| reach(mind));
                    let [x, z] = arts::jump_landing(here.xz().into(), to.xz().into(), within);
                    let to = Vec3::new(x, here.y, z);
                    commands.entity(hero).insert(Leap {
                        from: here,
                        to,
                        time: playing.seconds * arts::JUMP_FLIGHT,
                        flown: 0.0,
                        peak,
                        stops: arts::flight_stops(arts.kind),
                    });
                    arts.start(making.art);
                } else if playing.struck == 1 && due(1.0 - lands, done) {
                    playing.struck = 2;
                    let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                    match (arts.kind, record) {
                        (2, Some(record)) => {
                            // The screen's quake of 45 as it lands (`0x4FF0B0` at `0x500765`).
                            commands.queue(|world: &mut World| {
                                if let Some(mut weather) =
                                    world.get_resource_mut::<crate::weather::Weather>()
                                {
                                    weather.set(opensacred_rules::weather::Event::Quake(
                                        arts::JUMP_SHAKES,
                                    ));
                                }
                            });
                            let (radius, factor) = arts::jump_quake(record, playing.level);
                            // Each hostile in reach struck once, where the original's strikes all
                            // fall on the art's target (`0x5008BF`; docs/decisions/arts.md,
                            // "Gladiator's jump strikes each creature in reach once").
                            for &entity in &nearest.hostiles {
                                let Ok((_, at, mind, health)) = creatures.get(entity) else {
                                    continue;
                                };
                                let distance = to_f32(whole_distance(at.translation(), here));
                                if !mind.hostile() || health.current == 0 || distance >= radius {
                                    continue;
                                }
                                hits.write(fight::Hit {
                                    fixed: None,
                                    word: fight::Word::None,
                                    ward: false,
                                    share: factor,
                                    ..hit(entity, &playing)
                                });
                                if knocks_back(
                                    &mut dice.0,
                                    playing.level,
                                    mind,
                                    is_boss(&ranks, entity),
                                ) {
                                    let seconds = arts::jump_stun(mind.level);
                                    // Its burning light for its hold, where the original's shows
                                    // at the Gladiator for 0.5 s (`0x5009F6`; docs/decisions/
                                    // arts.md, "Gladiator's jump's light at each creature it
                                    // stuns").
                                    crate::holding_sights::burn(&mut commands, entity, seconds);
                                    commands
                                        .entity(entity)
                                        .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                        .entry::<Mind>()
                                        .and_modify(move |mut mind| mind.stunned(seconds));
                                }
                            }
                        }
                        (arts::VAMPIRESS_BY_NIGHT, Some(record)) => {
                            // Each hostile about her beyond the two's reach: a strike of a fixed
                            // physical damage, and held by the kicks' roll (`0x50E6C0` at
                            // `0x512F6F`).
                            let (radius, damage) = arts::claw_quake(record, playing.level);
                            for &entity in &nearest.hostiles {
                                let Ok((_, at, mind, health)) = creatures.get(entity) else {
                                    continue;
                                };
                                let distance = to_f32(whole_distance(at.translation(), here));
                                if !mind.hostile()
                                    || health.current == 0
                                    || distance >= radius + to_f32(reach(mind))
                                {
                                    continue;
                                }
                                if knocks_back(
                                    &mut dice.0,
                                    playing.level,
                                    mind,
                                    is_boss(&ranks, entity),
                                ) {
                                    commands
                                        .entity(entity)
                                        .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                        .entry::<Mind>()
                                        .and_modify(|mut mind| mind.stunned(arts::CLAW_HOLD));
                                }
                                // Its landing's record of the kind 0 (`0x51308A`), of fixed
                                // damages, which takes no hit chance (`0x56B939`, #4106).
                                hits.write(fight::Hit {
                                    share: 1.0,
                                    fixed: Some([damage, 0.0, 0.0, 0.0]),
                                    kind: fight::Kind::Plain,
                                    ..hit(entity, &playing)
                                });
                            }
                        }
                        _ => {
                            if let Ok((_, _, mind, health)) = creatures.get(playing.target)
                                && mind.hostile()
                                && health.current > 0
                            {
                                hits.write(hit(playing.target, &playing));
                                sparks.write(Spark {
                                    art: making.art,
                                    by: hero,
                                    on: playing.target,
                                });
                            }
                        }
                    }
                    // Its clip plays on to its end, the landing its act (#4203).
                    playing.act();
                } else if finished {
                    end(&mut commands);
                }
            }
            // The multi-shot ends as it starts, without a clip.
            Style::Volley | Style::Arrow => end(&mut commands),
            // Its strikes are `blades`'; it ends with its clip.
            Style::Blades => {
                if finished {
                    end(&mut commands);
                }
            }
            Style::Smite => {
                // Its target and the hero's hostiles nearer it than the two's reach, once
                // (`0x4FF0B0`).
                if playing.struck == 0
                    && playing
                        .points
                        .first()
                        .is_some_and(|&point| due(point, done))
                {
                    playing.struck = 1;
                    // The hostiles about the target, by their distance from it (`0x4FF0B0`).
                    let target = creatures.get(playing.target).ok();
                    let within = target.map_or(0, |(_, _, mind, _)| reach(mind));
                    let centre = target.map_or(here, |(_, at, ..)| at.translation());
                    let others: Vec<(Entity, Candidate)> = nearest
                        .hostiles
                        .iter()
                        .enumerate()
                        .filter_map(|(index, &entity)| {
                            let (_, at, mind, health) = creatures.get(entity).ok()?;
                            Some((
                                entity,
                                Candidate {
                                    id: u32::try_from(index).ok()?,
                                    distance: whole_distance(at.translation(), centre),
                                    reach: reach(mind),
                                    hostile: mind.hostile() && health.current > 0,
                                },
                            ))
                        })
                        .collect();
                    let target_id = others
                        .iter()
                        .find(|(entity, _)| *entity == playing.target)
                        .map(|&(_, c)| c.id);
                    let candidates: Vec<Candidate> = others.iter().map(|&(_, c)| c).collect();
                    let mut struck: Vec<Entity> = Vec::new();
                    if target.is_some() && target_id.is_none() {
                        struck.push(playing.target);
                    }
                    for id in arts::smitten(target_id, &candidates, within) {
                        if let Some(&(entity, _)) =
                            usize::try_from(id).ok().and_then(|index| others.get(index))
                        {
                            struck.push(entity);
                        }
                    }
                    info!("making: {} strikes {} creatures", making.art, struck.len());
                    for entity in struck {
                        hits.write(hit(entity, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: entity,
                        });
                    }
                    // It plays on to its end after the stance (`0x4FFB3A`, #4264).
                    arts.start(making.art);
                    playing.act();
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Boon
            | Style::Frenzy
            | Style::Bolts
            | Style::Glance
            | Style::Ward
            | Style::WardSpells
            | Style::Form => {
                // Its effects on the hero at its point (`0x506770`), and its regeneration; its
                // act, after which it plays on (docs/re/arts.md, "Which arts end at their act").
                if playing.struck == 0
                    && playing
                        .points
                        .first()
                        .is_some_and(|&point| due(point, done))
                {
                    playing.struck = 1;
                    playing.act();
                    for &id in crate::art_sounds::objects(making.art).1 {
                        points.write(crate::sfx::PlayAt {
                            sound: crate::sfx::Of::Id(id),
                            point: transform.translation,
                            rate: (0.5, crate::sfx::Roll::None),
                            factor: 1.0,
                        });
                    }
                    let boon = arts
                        .tables
                        .weapon_arts
                        .iter()
                        .find(|a| a.id == making.art)
                        .and_then(|record| {
                            // The Gladiator's 1016 by his skill 2 and his `a0`.
                            let glance = rules.glance_factor(
                                &arts.skills,
                                combat.map_or(0.0, |combat| combat.attributes[0]),
                            );
                            boon_of(arts, record, playing.level, (glance, flight_times))
                        });
                    // The Daemon's 1094 cuts its clip as it gives its effects.
                    let ends = boon.as_ref().is_some_and(|boon| boon.ends);
                    // An art of the launch type 2 made on a friend gives it its effects and its
                    // sights there (`0x5490B0`; 1015's target, the wards' objects at it; #3124).
                    let bearer = if launch(arts, making.art) == Some(2)
                        && creatures.contains(playing.target)
                    {
                        playing.target
                    } else {
                        hero
                    };
                    if let Some(boon) = boon {
                        info!("making: {} gives {bearer} {:?}", making.art, boon.effects);
                        // The soulcatcher's object 869 hangs at him for its effect's time,
                        // looping `DELF_SOULCATCHER_LOOP` from its start (`0x76AC5F`), its
                        // twirls over his neck (`soulcatchers`).
                        if let Some(&(_, seconds)) = boon
                            .effects
                            .iter()
                            .find(|(effect, _)| effect.id == arts::SOULCATCHER)
                        {
                            commands.entity(hero).with_child((
                                crate::hums::Hum(SOULCATCHER_LOOP),
                                crate::spells::Fades(seconds),
                                crate::soulcatchers::Catcher,
                                Transform::default(),
                            ));
                        }
                        // The Daemon's forms' object 1014 at his head for the form's time
                        // (`0x51A47B`; `demon_forms`).
                        if (1097..=1100).contains(&making.art)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            commands.spawn((
                                crate::demon_forms::Form {
                                    bearer: hero,
                                    art: making.art,
                                    seconds,
                                },
                                DespawnOnExit(crate::game::AppState::InGame),
                            ));
                        }
                        // The Dwarf's war cry's sign 1150 on him for the boon's seconds
                        // (`0x51630A`; `war_cry_signs`), and its effects at half their values
                        // on each of his followers, the sign on those within 500 (#3431).
                        if making.art == 1089
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            crate::war_cry_signs::show(&mut commands, hero, seconds);
                            let effects = boon.effects.clone();
                            let at = transform.translation;
                            commands.queue(move |world: &mut World| {
                                crate::war_cry_signs::share(world, (hero, at), &effects);
                            });
                        }
                        // The Seraphim's energy bolts' two objects 844 at her hands for the
                        // effect's seconds (`0x504B96`, `0x504C4F`; `sera_sights`).
                        if making.art == 1019
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            crate::sera_sights::bolts(&mut commands, hero, seconds);
                        }
                        // The heroic courage's and the dagger stare's object 842 at their
                        // bearer for their effects' seconds, made with them (`0x500030`,
                        // `0x5002B5`; `glad_rings`, #4074).
                        if matches!(making.art, 1015 | 1016)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            commands.spawn((
                                crate::glad_rings::Rings {
                                    bearer,
                                    art: making.art,
                                    seconds,
                                    kept: false,
                                },
                                DespawnOnExit(crate::game::AppState::InGame),
                            ));
                        }
                        // The arrowproof's object 883 and the spellproof's 870 about him for
                        // their effects' seconds, made with them (`0x5085DE`, `0x50894B`;
                        // `dark_wards`).
                        if matches!(making.art, 1045 | 1046)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            commands.spawn((
                                crate::dark_wards::Ward {
                                    bearer,
                                    arrows: making.art == 1045,
                                    seconds,
                                },
                                DespawnOnExit(crate::game::AppState::InGame),
                            ));
                        }
                        // The testosterone's and the adrenaline's two objects 864 at his hands'
                        // bones 21 and 22, made with their effects (`0x5080F0`, `0x5081CB`;
                        // `0x508396`, `0x508471`), each living the effects' time (the event's
                        // `+0x2C`), crackling red or yellow (`dark_sights`) and looping its sound.
                        if ADRENALINE.contains(&making.art)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            for hand in ["Bip01 L Finger3", "Bip01 R Finger3"] {
                                commands.entity(hero).with_child((
                                    crate::hums::Hum(ADRENALINE_LOOP),
                                    crate::spells::Fades(seconds),
                                    Transform::default(),
                                ));
                                commands.spawn(crate::dark_sights::sight(
                                    crate::dark_sights::Sight {
                                        bearer: hero,
                                        kind: DarkSightKind::Crackle {
                                            red: making.art == ADRENALINE[0],
                                        },
                                        seconds,
                                        bone: Some(hand),
                                        follows: true,
                                    },
                                ));
                            }
                        }
                        // The frenzy's object 1019 at him, made with its effect 47 (`0x5160AA`),
                        // for the effect's time (its event's `+0x30`) and a second's fades.
                        if making.art == FRENZY
                            && let Some(&(effect, seconds)) = boon
                                .effects
                                .iter()
                                .find(|(effect, _)| effect.id == FRENZY_EFFECT)
                        {
                            // Its ribbons over his head (`dwarf_berserks`).
                            let whole = f32::from(i16::try_from(effect.whole).unwrap_or(i16::MAX));
                            crate::dwarf_berserks::show(&mut commands, hero, seconds, whole);
                            commands.entity(hero).with_child((
                                crate::hums::Hum(FRENZY_LOOP),
                                crate::spells::Fades(seconds + 1.0),
                                Transform::default(),
                            ));
                        }
                        commands
                            .entity(bearer)
                            .entry::<crate::effects::Effects>()
                            .or_default()
                            .and_modify(move |mut effects| {
                                effects.take_off(&boon.replaces);
                                for (effect, seconds) in boon.effects {
                                    effects.add(effect, seconds);
                                }
                            });
                    }
                    arts.start(making.art);
                    if ends {
                        // The Daemon's 1094 cuts its clip at its point with his form's stance,
                        // blended in over its blend at the rate 1.0, so 0.2 s (its second run's
                        // `0x593320`; seen, #3907), and ends two ticks after
                        // (`arts::stance_at_act`).
                        if making.art == arts::FORM
                            && let Some(node) = clips.soaring_stand()
                        {
                            let blend = arts::clip_blend(FORM_BLEND, 1.0);
                            transitions
                                .play(&mut player, node, Duration::from_secs_f32(blend))
                                .repeat()
                                .set_speed(speed.0);
                        }
                        playing.stance = arts::stance_at_act(making.art).or(Some(0));
                    }
                }
                if finished {
                    end(&mut commands);
                }
            }
            Style::Attacke => {
                // Its strikes at its points, then its clip plays on to its end, its last strike
                // its act (seen for 1059, docs/re/arts.md, "The click after the act", #4203).
                // With no hit points its act is marked at once and it plays on so too (#4264).
                let Some(&point) = playing.points.get(playing.struck) else {
                    if playing.points.is_empty() {
                        playing.act();
                    }
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                };
                if !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                // The Dwarf's with a gun fires at each point at its one target, alive or not, at
                // any distance (`0x514B62` to `0x514CA8`, `0x514E8F`).
                if making.art == arts::DWARF_ATTACKE {
                    fires.write(crate::sfx::Gunfire { shooter: hero });
                }
                if making.art == arts::DWARF_ATTACKE && gun_held {
                    if playing.struck == 0 {
                        arts.start(making.art);
                    }
                    if creatures.contains(playing.target) {
                        hits.write(hit(playing.target, &playing));
                    }
                    if places.contains(playing.target) {
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: playing.target,
                        });
                    }
                    playing.struck += 1;
                    if playing.struck >= playing.points.len() {
                        playing.act();
                    }
                    continue;
                }
                // Its target, else the first hostile creature within the reach and 45.
                let mut found: Vec<(Entity, Candidate)> = Vec::new();
                let candidate =
                    |index: usize, at: &GlobalTransform, mind: &Mind, health: &Health| Candidate {
                        id: u32::try_from(index).unwrap_or(u32::MAX),
                        distance: whole_distance(at.translation(), here),
                        reach: reach(mind),
                        hostile: mind.hostile() && health.current > 0,
                    };
                for (entity, at, mind, health) in &creatures {
                    let index = found.len();
                    found.push((entity, candidate(index, at, mind, health)));
                }
                let current = found
                    .iter()
                    .find(|(entity, _)| *entity == playing.target)
                    .map(|&(_, c)| c);
                // A target gone from the world ends the Gladiator's and the Daemon's at the next
                // tick, its clip playing on (`0x4FF827`, `0x5199E4`, #4264).
                if current.is_none() && arts::attacke_ends_with_target_gone(arts.kind) {
                    playing.struck = playing.points.len();
                    playing.stance = Some(1);
                    playing.act();
                    continue;
                }
                let others: Vec<Candidate> = found.iter().map(|&(_, c)| c).collect();
                let Some(chosen) = attacke_target(current, &others)
                    .and_then(|id| usize::try_from(id).ok())
                    .and_then(|index| found.get(index))
                    .map(|&(entity, _)| entity)
                else {
                    // With no target left for its next strike it plays the standing clip over
                    // its own, which empties its queued stance, marks its act and ends at the
                    // second tick, the Dwarf's at the next (docs/re/arts.md, "The art's later
                    // clips", "Which arts end at their act", #4264).
                    let blend = arts::clip_blend(arts::attacke_end_blend(arts.kind), 1.0);
                    transitions
                        .play(&mut player, standing, Duration::from_secs_f32(blend))
                        .repeat()
                        .set_speed(speed.0);
                    playing.struck = playing.points.len();
                    playing.stance = Some(arts::attacke_end_counted(arts.kind));
                    playing.act();
                    continue;
                };
                if playing.struck == 0 {
                    arts.start(making.art);
                }
                hits.write(hit(chosen, &playing));
                sparks.write(Spark {
                    art: making.art,
                    by: hero,
                    on: chosen,
                });
                // The Gladiator's bare-handed one holds its creature 3 s at least, as a knock does,
                // without ending what it does (the slot 210, `0x502711`, #3429).
                if making.art == opensacred_rules::casts::GLADIATORS_ATTACKE
                    && holding.is_none_or(|holding| holding.0.class == 0)
                {
                    commands
                        .entity(chosen)
                        .entry::<Mind>()
                        .and_modify(|mut mind| mind.held_at_least(BARE_ATTACKE_HOLD));
                }
                playing.target = chosen;
                playing.struck += 1;
                if playing.struck >= playing.points.len() {
                    playing.act();
                }
            }
            Style::Kick => {
                // One strike at its point, which may knock its target back; its clip plays on
                // to its end (#650). The Wood Elf's 1064 and the generic 1009 have none and
                // strike nothing, their regeneration not started (#3121).
                if playing.struck == 0 && playing.points.first().is_some_and(|&at| due(at, done)) {
                    playing.struck = 1;
                    if let Ok((_, _, mind, health)) = creatures.get(playing.target)
                        && health.current > 0
                    {
                        hits.write(hit(playing.target, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: playing.target,
                        });
                        let knocks = knocks_back(
                            &mut dice.0,
                            playing.level,
                            mind,
                            is_boss(&ranks, playing.target),
                        );
                        let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                        if knocks
                            && let Some(left) = record.and_then(|record| {
                                arts::knockback(record, playing.level, mind.level)
                            })
                        {
                            hit_clip(&mut commands, playing.target, to_f32(left));
                            commands
                                .entity(playing.target)
                                .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                .insert(Knocked {
                                    by: hero,
                                    left: to_f32(left),
                                    held: 0.0,
                                    throw: None,
                                    unheld: false,
                                });
                        }
                    }
                    arts.start(making.art);
                    playing.act();
                }
                if finished {
                    end(&mut commands);
                }
            }
            Style::Hardhit => {
                // One strike at its point, then its clip plays on to its end (seen for 1058,
                // docs/re/arts.md, "The art's end and the stance after it", #4203).
                if playing.struck == 0 && due(hardhit_point(&playing.points), done) {
                    // The Dwarf's fires a gun held at its point (`0x515298`).
                    if making.art == arts::DWARF_HARDHIT {
                        fires.write(crate::sfx::Gunfire { shooter: hero });
                    }
                    if creatures.get(playing.target).is_ok() {
                        hits.write(hit(playing.target, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: playing.target,
                        });
                    }
                    arts.start(making.art);
                    playing.struck = 1;
                    playing.act();
                    // The Dwarf's cuts its clip with the standing clip and ends at the next tick
                    // (`0x515500`, `0x515507`, #4264).
                    if let Some(blend) = arts::act_cut(making.art) {
                        transitions
                            .play(
                                &mut player,
                                standing,
                                Duration::from_secs_f32(arts::clip_blend(blend, 1.0)),
                            )
                            .repeat()
                            .set_speed(speed.0);
                        playing.stance = arts::stance_at_act(making.art);
                    }
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Rundum | Style::Whirl => {
                // The Dwarf's with a gun fires at each of its clip's hit points, its target first,
                // the gathered three in turn, the fifth at no one, turning to each, and ends after
                // its last, its clip playing on (`0x515C21` to `0x516028`, #3122); each shot at
                // the world's first tick after its point, as its executor runs (seen, #3607).
                if making.art == arts::DWARF_RUNDUM && gun_held {
                    while tick.seconds.is_some()
                        && playing
                            .points
                            .get(playing.fired)
                            .is_some_and(|&point| due(point, done))
                    {
                        let shot = playing.fired;
                        let whom =
                            arts::gun_rundum_shot(shot, Some(playing.target), &playing.gathered)
                                .filter(|&whom| places.contains(whom));
                        // At an object of the shot's word, alive or not, at any distance; with
                        // none toward the order's point, striking nothing.
                        let at = whom
                            .and_then(|whom| places.get(whom).ok())
                            .map_or(playing.point, GlobalTransform::translation);
                        let toward = (at - here).with_y(0.0);
                        if toward.length() > f32::EPSILON {
                            transform.rotation = hero::facing(toward);
                        }
                        info!(
                            "making: {}'s shot {shot} with a gun at {whom:?}, {} gathered",
                            making.art,
                            playing.gathered.len()
                        );
                        fires.write(crate::sfx::Gunfire { shooter: hero });
                        if let Some(whom) = whom {
                            if creatures.contains(whom) {
                                hits.write(hit(whom, &playing));
                            }
                            sparks.write(Spark {
                                art: making.art,
                                by: hero,
                                on: whom,
                            });
                        }
                        // The first starts its regeneration, of the group 0 (`0x515FB3`).
                        if shot == 0 {
                            arts.start_with(making.art, 1.0, None);
                        }
                        playing.fired += 1;
                    }
                    if finished || playing.fired >= playing.points.len() {
                        end(&mut commands);
                    }
                    continue;
                }
                // The Gladiator's, and the Dwarf's without a gun, start their regeneration below
                // a part of the clip left, once, of the group 0 (`0x500CCC`, `0x51556D`; #3011,
                // #4073).
                if let Some(left) = arts::rundum_starts_late(making.art)
                    && !playing.regenerated
                    && due(1.0 - left, done)
                {
                    arts.start_with(making.art, 1.0, None);
                    playing.regenerated = true;
                }
                if finished {
                    end(&mut commands);
                    continue;
                }
                // It looks for the creatures about its bones as its executor runs, on the
                // world's tick (**hypothesis**, #617), the Gladiator's from 0.3 of its clip and
                // the Dwarf's without a gun from 0.4 (#4083).
                if !arts::rundum_looks(making.art, done) || tick.seconds.is_none() {
                    continue;
                }
                // The tables apart from the arts, whose regeneration each strike starts.
                let tables = std::sync::Arc::clone(&arts.tables);
                let Some(record) = tables.weapon_arts.iter().find(|a| a.id == making.art) else {
                    continue;
                };
                // About the effects' bone of the item in the right hand, else the hand's own,
                // its radius truncated; then about the bone of the item in the left hand, its
                // radius whole (docs/re/arts.md, "A `Rundum`'s run", #3120).
                let held_bone = |half: usize| {
                    wielded
                        .iter()
                        .find(|(_, hand, by)| by.0 == hero && hand.half() == half)
                        .and_then(|(model, ..)| {
                            bone(model, &WEAPON_BONES, &children, (&bones, &worn))
                        })
                };
                let hand = || bone(hero, &[HAND_BONE], &children, (&bones, &worn));
                for (point, truncated) in rundum_points((held_bone(1), hand), held_bone(0), here) {
                    let radius = |reach| {
                        let radius = rundum_radius(record, playing.level, reach);
                        if truncated { radius.trunc() } else { radius }
                    };
                    let found: Vec<(Entity, Candidate)> = creatures
                        .iter()
                        .enumerate()
                        .map(|(index, (entity, at, mind, health))| {
                            (
                                entity,
                                Candidate {
                                    id: u32::try_from(index).unwrap_or(u32::MAX),
                                    distance: whole_distance(at.translation(), point),
                                    reach: reach(mind),
                                    hostile: mind.hostile() && health.current > 0,
                                },
                            )
                        })
                        .collect();
                    let last = playing.last.and_then(|last| {
                        found
                            .iter()
                            .find(|(entity, _)| *entity == last)
                            .map(|&(_, c)| c.id)
                    });
                    let candidates: Vec<Candidate> = found.iter().map(|&(_, c)| c).collect();
                    if let Some(&(chosen, _)) = rundum_target(&candidates, radius, last)
                        .and_then(|id| usize::try_from(id).ok())
                        .and_then(|index| found.get(index))
                    {
                        hits.write(hit(chosen, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: chosen,
                        });
                        playing.last = Some(chosen);
                        // A fifth of its time again for each new creature struck, by its class
                        // (`0x50F318`, `0x50758A`, `0x505434`, `0x50BAC7`, `0x50DA5D`; #2995).
                        if arts::rundum_hops(making.art) {
                            arts.start_with(making.art, arts::RUNDUM_HOP, Some(making.art));
                        }
                        // The whirling blow knocks back each creature it strikes by a kick's roll
                        // (`0x5038F0` at `0x50522A`), and so do the Dark Elf's 1065 and the
                        // generic 1000, 200 whatever its level (`0x5073CF`, #4066).
                        let knockback = if playing.style == Style::Whirl {
                            Some(to_f32(arts::whirl_knockback(record, playing.level)))
                        } else {
                            arts::rundum_knockback(making.art)
                        };
                        if let Some(left) = knockback
                            && let Ok((_, _, mind, _)) = creatures.get(chosen)
                            && knocks_back(
                                &mut dice.0,
                                playing.level,
                                mind,
                                is_boss(&ranks, chosen),
                            )
                        {
                            commands
                                .entity(chosen)
                                .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                .insert(Knocked {
                                    by: hero,
                                    left,
                                    held: 0.0,
                                    throw: None,
                                    unheld: false,
                                });
                        }
                    }
                }
            }
        }
    }
}

/// Whether a line of sight or of flight leads from `here` to `there`, tested on the level `level`:
/// the straight way of the flyer's flag (`0x4FCC80`), over the water and the fences, which the
/// Dwarf's gun arts ask at their order, at their first run and of the creatures his `Rundum`
/// gathers (`0x4FD40D`, `0x51852B`, `0x518760`), and a gun's shot of its target (`0x4DD2B4`,
/// `attack`).
pub(crate) fn in_sight(
    here: Vec3,
    there: Vec3,
    level: crate::terrain::Level,
    heights: &crate::terrain::Heights,
) -> bool {
    crate::paths::straight(here.xz(), there.xz(), |cell| {
        heights.flown_onto(cell, level)
    })
}

/// The creatures that the Dwarf's `Rundum` with a gun, made from `here` on the level `level` at
/// `target`, gathers of the hero's list of hostiles `listed` (`crowd::Nearest`, nearest first:
/// each creature with its place, its reach with the hero and whether it lives and he may strike
/// it; `arts::gun_rundum_gathers`): up to three others alive that he may strike, nearer him than
/// 1,000 and in his line of sight ([`in_sight`]), in the list's order.
pub(super) fn gathers(
    (here, level, target): (Vec3, crate::terrain::Level, Entity),
    listed: impl IntoIterator<Item = (Entity, Vec3, u32, bool)>,
    heights: &crate::terrain::Heights,
) -> Vec<Entity> {
    let listed: Vec<(Entity, Vec3, Candidate)> = listed
        .into_iter()
        .enumerate()
        .map(|(index, (entity, at, reach, hostile))| {
            let candidate = Candidate {
                id: u32::try_from(index).unwrap_or(u32::MAX),
                distance: whole_distance(at, here),
                reach,
                hostile,
            };
            (entity, at, candidate)
        })
        .collect();
    let of = |id: u32| usize::try_from(id).ok().and_then(|index| listed.get(index));
    let target = listed
        .iter()
        .find(|(entity, ..)| *entity == target)
        .map(|(_, _, candidate)| candidate.id);
    let candidates: Vec<Candidate> = listed.iter().map(|&(_, _, candidate)| candidate).collect();
    let sees = |candidate: &Candidate| {
        of(candidate.id).is_some_and(|&(_, at, _)| in_sight(here, at, level, heights))
    };
    arts::gun_rundum_gathers(target, &candidates, sees)
        .into_iter()
        .filter_map(|id| of(id).map(|&(entity, ..)| entity))
        .collect()
}

/// The seconds that the clip in play, the main one of `transitions`, lasts at its speed in
/// `player`, its node's clip in `graph`; none where it is not found.
pub(super) fn in_play(
    (player, transitions): (&AnimationPlayer, &AnimationTransitions),
    graph: Option<&AnimationGraph>,
    animations: &Assets<AnimationClip>,
) -> Option<f32> {
    let node = transitions.get_main_animation()?;
    let speed = player.animation(node)?.speed().abs();
    let bevy::animation::graph::AnimationNodeType::Clip(clip) = &graph?.get(node)?.node_type else {
        return None;
    };
    Some(animations.get(clip)?.duration() / speed.max(f32::EPSILON))
}

/// The points about which a `Rundum` looks for a creature in turn, and whether the radius of each
/// is truncated (docs/re/arts.md, "A `Rundum`'s run", #3120): the effects' bone of the item in the
/// right hand (`right`), else the hand's own (`hand`), else its place `here`, truncated; then the
/// bone of the item in the left hand (`left`), whole, where it has one.
pub(super) fn rundum_points(
    (right, hand): (Option<Vec3>, impl FnOnce() -> Option<Vec3>),
    left: Option<Vec3>,
    here: Vec3,
) -> impl Iterator<Item = (Vec3, bool)> {
    let right = right.or_else(hand).unwrap_or(here);
    std::iter::once((right, true)).chain(left.map(|left| (left, false)))
}

/// The sounds of the Dwarf's guns' objects at him, each once as it starts: the flames' 1016
/// `DWARF_FLAMMENWERFER` (`0x516C36`, `0x7B3EFB`), the mortar's grenade's 1018
/// `DWARF_MOERSER_ABSCHUSS` (`0x516A4A`, `0x7B577E`) and the cannon's flash's 1017
/// `DWARF_KANONE_ABSCHUSS` (`0x5172F0`, `0x7B4AD8`); their sights are `dwarf_fires`'.
pub(super) const FLAMER_SOUND: u32 = 2113;
pub(super) const MORTAR_SOUND: u32 = 2114;
pub(super) const CANNON_SOUND: u32 = 2116;
/// How long the Gladiator's bare-handed `Attacke` holds its creature at least, in seconds (the
/// float 3.0 at `0x890768`, `0x502711`).
pub(super) const BARE_ATTACKE_HOLD: f32 = 3.0;

/// A gun's object's sound at `at`.
pub(super) fn gun_sound(points: &mut MessageWriter<crate::sfx::PlayAt>, sound: u32, at: Vec3) {
    points.write(crate::sfx::PlayAt {
        sound: crate::sfx::Of::Id(sound),
        point: at,
        rate: (0.5, crate::sfx::Roll::None),
        factor: 1.0,
    });
}

/// A whole number of world units as a float.
pub(super) fn to_f32(value: u32) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

/// The Seraphim's whirling blow, whose bit `0x800000` spins her heading while it runs.
pub(super) const WHIRLING_BLOW: u16 = 1020;
/// How fast it spins her heading, in degrees a second (`0x890B54`).
pub(super) const WHIRL_SPIN: f32 = 1_000.0;

/// Spins the heading of a hero who makes the whirling blow 1020 by [`WHIRL_SPIN`] a second of the
/// frame's time while it runs, as its bit `0x800000` turns her at each frame of her animation's
/// step (`0x594C8F`; docs/re/arts.md, "The Seraphim's", #3435).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's query carries its filters"
)]
pub(super) fn spin(
    time: Res<Time>,
    mut heroes: Query<(&mut Transform, &Making), (With<Playing>, With<Body>)>,
) {
    for (mut transform, making) in &mut heroes {
        if making.art == WHIRLING_BLOW {
            transform.rotate_y(WHIRL_SPIN.to_radians() * time.delta_secs());
        }
    }
}
