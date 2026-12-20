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
