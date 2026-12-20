use std::collections::HashMap;

use serde_json::json;

use super::*;

fn clip(name: &str, slots: &[u16], length: f32) -> motions::Clip {
    motions::Clip {
        name: name.to_owned(),
        slots: slots.to_vec(),
        length,
    }
}

/// A warrior's three clips and one without a slot, the bow's shot with a factor of its own.
fn warrior() -> Listing {
    Listing::of(
        76,
        "models/models/0001-warrior.glb".to_owned(),
        vec![
            clip("W_SHOT", &[95], 1.25),
            clip("W_SPARE", &[], 0.5),
            clip("W_RUN", &[40], 0.75),
            clip("W_IDLE", &[14, 1], 2.0),
        ],
        &HashMap::from([("W_SHOT".to_owned(), 1.5)]),
    )
}

#[test]
fn the_clips_go_by_their_lowest_slot_and_take_their_motions_factors() {
    let listing = warrior();
    let names: Vec<&str> = listing
        .clips
        .iter()
        .map(|listed| listed.clip.name.as_str())
        .collect();
    assert_eq!(names, ["W_IDLE", "W_RUN", "W_SHOT", "W_SPARE"]);
    let factors: Vec<f32> = listing.clips.iter().map(|listed| listed.factor).collect();
    assert_eq!(factors, [1.0, 1.0, 1.5, 1.0]);
}

#[test]
fn the_listing_prints_a_line_a_clip_and_gives_the_same_as_json() {
    let listing = warrior();
    assert_eq!(
        listing.lines(),
        [
            "creature 76: models/models/0001-warrior.glb, 4 clips",
            "  W_IDLE  slots 14 1  2.00 s",
            "  W_RUN  slots 40  0.75 s",
            "  W_SHOT  slots 95  1.25 s  factor 1.50",
            "  W_SPARE  slots none  0.50 s",
        ]
    );
    assert_eq!(
        listing.json(),
        json!({
            "creature": 76,
            "model": "models/models/0001-warrior.glb",
            "clips": [
                {"name": "W_IDLE", "slots": [14, 1], "length": 2.0, "factor": 1.0},
                {"name": "W_RUN", "slots": [40], "length": 0.75, "factor": 1.0},
                {"name": "W_SHOT", "slots": [95], "length": 1.25, "factor": 1.5},
                {"name": "W_SPARE", "slots": [], "length": 0.5, "factor": 1.0},
            ],
        })
    );
}

#[test]
fn a_clip_is_found_by_its_name_case_aside_as_the_model_names_it() {
    let listing = warrior();
    assert_eq!(listing.clip("w_run"), Some("W_RUN"));
    assert_eq!(listing.clip("W_SHOT"), Some("W_SHOT"));
    assert_eq!(listing.clip("W_WALK"), None);
}

/// A world of the events' channel taking the clips' kind and a stand that shows `entity`, its clip
/// posed on `seeks` frames.
fn showing(world: &mut World, seeks: Option<u32>) -> Entity {
    let mut events = Events::default();
    events.turn(&[Kind::Clip], true);
    world.insert_resource(events);
    let entity = world.spawn_empty().id();
    world.insert_resource(Stand {
        backdrop: Color::BLACK,
        shown: Some(Shown {
            subject: Subject::Creature {
                creature: 76,
                clip: None,
                heading: 0.0,
                items: Vec::new(),
            },
            entity,
            playing: seeks.map(|seeks| Played {
                player: entity,
                node: AnimationNodeIndex::new(1),
                clip: AssetId::default(),
                length: 1.0,
                played: 0.0,
                seeks,
            }),
        }),
    });
    entity
}

#[test]
fn the_stands_creature_holds_weapons_and_shields_alone() {
    // A sword (5) and a shield (13), then a ring (8).
    let category = |item| match item {
        1729 => npcs::WEAPON,
        1211 => npcs::SHIELD,
        _ => 8,
    };
    assert_eq!(first_unheld(&[1729, 1211], category), None);
    assert_eq!(first_unheld(&[1729, 4001, 1211], category), Some(4001));
    assert_eq!(first_unheld(&[], category), None);
}

/// A frame of 6 by 4 pixels of the backdrop (10, 20, 30) with the creature's pixels `drawn`.
fn frame(drawn: &[(usize, usize, [u8; 3])]) -> Frame {
    let mut rgba = [10, 20, 30, 255].repeat(6 * 4);
    for &(x, y, [red, green, blue]) in drawn {
        let at = (y * 6 + x) * 4;
        rgba[at..at + 4].copy_from_slice(&[red, green, blue, 255]);
    }
    Frame {
        width: 6,
        height: 4,
        rgba,
    }
}

#[test]
fn a_sheet_crops_its_frames_to_the_creatures_box_over_them_all_in_rows() {
    // The creature over the cells x 1 to 3 and y 1 to 2 of its three frames.
    let frames = [
        frame(&[(1, 1, [200, 0, 0])]),
        frame(&[(3, 2, [0, 200, 0])]),
        frame(&[(2, 1, [0, 0, 200])]),
    ];
    let laid = lay(&frames).unwrap();
    assert_eq!((laid.cell, laid.columns), ((3, 2), 2));
    // Three frames in two rows of two cells, the fourth of the backdrop.
    assert_eq!((laid.width, laid.height), (6, 4));
    assert_eq!(laid.rgb.len(), 6 * 4 * 3);
    let pixel = |x: usize, y: usize| &laid.rgb[(y * 6 + x) * 3..(y * 6 + x) * 3 + 3];
    assert_eq!(pixel(0, 0), [200, 0, 0]);
    assert_eq!(pixel(3 + 2, 1), [0, 200, 0]);
    assert_eq!(pixel(1, 2), [0, 0, 200]);
    assert_eq!(pixel(4, 3), [10, 20, 30]);
    // A sheet of N frames: the fewest columns whose square holds them.
    let sizes: Vec<usize> = [1, 2, 4, 5, 9, 10, 16].map(columns).to_vec();
    assert_eq!(sizes, [1, 2, 2, 3, 3, 4, 4]);
    let sixteen = lay(&vec![frame(&[(1, 0, [1, 1, 1]), (5, 3, [1, 1, 1])]); 16]).unwrap();
    assert_eq!((sixteen.width, sixteen.height), (4 * 5, 4 * 4));
}

#[test]
fn a_sheet_of_no_creature_or_of_frames_of_two_sizes_is_refused() {
    assert_eq!(lay(&[]), Err("no frame taken".to_owned()));
    assert_eq!(
        lay(&[frame(&[]), frame(&[])]),
        Err("the creature shows on no frame".to_owned())
    );
    let mut small = frame(&[(1, 1, [1, 2, 3])]);
    small.width = 3;
    assert_eq!(
        lay(&[frame(&[(1, 1, [1, 2, 3])]), small]),
        Err("the frames differ in size".to_owned())
    );
}

#[test]
fn a_sheet_is_asked_of_a_stand_with_a_creature_and_given_up_with_none() {
    let mut world = World::new();
    let ask = |world: &mut World, frames| sheet(world, PathBuf::from("s.png"), frames);
    assert_eq!(ask(&mut world, 4), Err("no stand stands".to_owned()));
    world.insert_resource(Stand {
        backdrop: Color::BLACK,
        shown: None,
    });
    assert_eq!(
        ask(&mut world, 4),
        Err("the stand shows no creature".to_owned())
    );
    world.insert_resource(Next(Subject::Creature {
        creature: 76,
        clip: None,
        heading: 0.0,
        items: Vec::new(),
    }));
    let frames = format!("a sheet takes 1 to {MOST_FRAMES} frames");
    assert_eq!(ask(&mut world, 0), Err(frames.clone()));
    assert_eq!(ask(&mut world, MOST_FRAMES + 1), Err(frames));
    assert_eq!(
        ask(&mut world, 4),
        Ok("the stand draws 4 frames into s.png".to_owned())
    );
    assert_eq!(ask(&mut world, 4), Err("a sheet is being drawn".to_owned()));
    // The creature asked next, the sheet waits for it, and so does `wait staged`.
    draw_sheet(&mut world);
    assert!(world.contains_resource::<Sheet>());
    world.remove_resource::<Next>();
    assert!(!staged(&world));
    // No creature came: the sheet is given up.
    draw_sheet(&mut world);
    assert!(!world.contains_resource::<Sheet>());
    assert!(staged(&world));
}

#[test]
fn a_missing_clip_goes_to_the_events_channel_and_the_stand_shows_nothing() {
    let mut world = World::new();
    let shown = showing(&mut world, None);
    world.insert_resource(Next(Subject::Creature {
        creature: 76,
        clip: Some("W_FLY".to_owned()),
        heading: 0.0,
        items: Vec::new(),
    }));
    missing(&mut world, 76, "W_FLY");
    let told: Vec<(&str, Value)> = world
        .resource::<Events>()
        .since(0, &[Kind::Clip])
        .map(|event| (event.name, Value::Object(event.fields.clone())))
        .collect();
    assert_eq!(
        told,
        [("missing", json!({ "creature": 76, "clip": "W_FLY" }))]
    );
    assert!(!world.contains_resource::<Next>());
    assert!(world.resource::<Stand>().shown.is_none());
    assert!(world.get_entity(shown).is_err());
    // With nothing to show, `wait staged` waits for nothing.
    assert!(staged(&world));
}

#[test]
fn the_stand_is_staged_once_its_next_subject_is_up_posed_and_drawn() {
    let mut world = World::new();
    showing(&mut world, Some(2));
    world.init_resource::<crate::drawn::Drawn>();
    // The models about the hero not drawn yet.
    assert!(!staged(&world));
    let mut posing = World::new();
    showing(&mut posing, Some(1));
    assert!(!staged(&posing));
    // A subject asked next, which the one shown does not answer.
    world.insert_resource(Next(Subject::Creature {
        creature: 77,
        clip: None,
        heading: 0.0,
        items: Vec::new(),
    }));
    assert!(!staged(&world));
    world.remove_resource::<Next>();
    world.resource_mut::<Stand>().shown = None;
    assert!(staged(&world));
}

#[test]
fn the_stand_is_staged_once_its_creature_holds_what_it_was_given() {
    use bevy::asset::AssetApp;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Gltf>()
        .init_asset::<Image>();
    let assets = app.world().resource::<AssetServer>().clone();
    let world = app.world_mut();
    let entity = showing(world, Some(2));
    world.insert_resource(crate::drawn::Drawn::given_up());
    assert!(staged(world));
    // A shield still to attach.
    let shield = npcs::Held::worn(0, 1200, "models/shield.glb".to_owned(), None);
    world
        .entity_mut(entity)
        .insert(npcs::equipment(&assets, &[shield]));
    assert!(!staged(world));
    world.entity_mut(entity).remove::<npcs::Equipment>();
    assert!(staged(world));
}

/// An app of the commands, the pause, the frame's steps and the stand, in the main menu, with a
/// game's request, the camera's clear colour and the cinema's look.
fn stand_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::state::app::StatesPlugin,
        crate::command::CommandPlugin,
    ))
    .insert_state(AppState::Menu)
    .add_plugins((
        crate::pause::PausePlugin,
        crate::frame::FramePlugin,
        StagePlugin,
    ))
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<Request>()
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(Look::default());
    app.update();
    app
}

#[test]
fn the_stand_loads_a_bare_game_held_still_on_its_backdrop_and_its_end_gives_the_colour_back() {
    let mut app = stand_app();
    let world = app.world_mut();
    let refused = crate::command::run(world, "stage off").unwrap_err();
    assert_eq!(refused, "no stand stands");
    let loads = crate::command::run(world, "stage").unwrap();
    assert_eq!(loads.lines, ["the stand loads"]);
    let game = &world.resource::<Request>().0;
    assert!(game.bare);
    assert_eq!(game.zoom, Some(ZOOM));
    assert_eq!(game.time.as_ref().map(Clock::minutes), Some(720.0));
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Loading
    );
    // The game loaded, its hero spawned.
    let hero = app
        .world_mut()
        .spawn((Body::standing(), Visibility::Inherited))
        .id();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    app.update();
    app.update();
    let world = app.world();
    assert!(world.contains_resource::<Stand>());
    assert_eq!(world.resource::<ClearColor>().0, BACKDROP);
    assert!(world.resource::<Still>().0);
    assert_eq!(*world.resource::<State<Play>>().get(), Play::Paused);
    assert!(world.resource::<Look>().shown());
    assert_eq!(world.get::<Visibility>(hero), Some(&Visibility::Hidden));
    let ends = crate::command::run(app.world_mut(), "stage off").unwrap();
    assert_eq!(ends.lines, ["to the main menu"]);
    app.update();
    let world = app.world();
    assert_eq!(*world.resource::<State<AppState>>().get(), AppState::Menu);
    assert!(!world.contains_resource::<Stand>());
    assert_eq!(world.resource::<ClearColor>().0, Color::BLACK);
}

#[test]
fn a_game_not_bare_sets_no_stand_up() {
    let mut app = stand_app();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    app.update();
    app.update();
    let world = app.world();
    assert!(!world.contains_resource::<Stand>());
    assert_eq!(world.resource::<ClearColor>().0, Color::BLACK);
    assert!(!world.resource::<Look>().shown());
    assert_eq!(*world.resource::<State<Play>>().get(), Play::Running);
}
