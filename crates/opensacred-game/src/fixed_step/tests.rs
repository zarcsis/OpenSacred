use super::*;

/// What holds the steps in a test.
#[derive(Resource, Default)]
struct Busy(bool);

const STEP: Duration = Duration::from_millis(10);

/// An app of the fixed step alone, at [`STEP`] where `fixed`, its steps held while [`Busy`].
fn app(fixed: bool) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(FixedStepPlugin)
        .init_resource::<Busy>()
        .hold_steps("the test", |busy: Res<Busy>| busy.0);
    if fixed {
        app.insert_resource(Fixed(STEP));
    }
    app
}

fn game_time(app: &App) -> Duration {
    app.world().resource::<Time<Virtual>>().elapsed()
}

fn real_time(app: &App) -> Duration {
    app.world().resource::<Time<Real>>().elapsed()
}

fn on_step(app: &App) -> bool {
    app.world().resource::<Steps>().this
}

#[test]
fn every_frame_advances_the_clocks_by_the_step() {
    let mut app = app(true);
    // The first frame starts the clocks, as without the flag, and is no step.
    app.update();
    assert!(!on_step(&app));
    assert_eq!(game_time(&app), Duration::ZERO);
    for _ in 0..5 {
        app.update();
        assert!(on_step(&app));
    }
    assert_eq!(game_time(&app), STEP * 5);
    assert_eq!(real_time(&app), STEP * 5);
    assert_eq!(app.world().resource::<Steps>().ran(), 5);
}

#[test]
fn a_hold_stands_the_clocks_from_the_next_frame_until_it_ends() {
    let mut app = app(true);
    for _ in 0..3 {
        app.update();
    }
    app.world_mut().resource_mut::<Busy>().0 = true;
    // The frame that ends busy still ran on the step decided before it.
    app.update();
    assert_eq!(game_time(&app), STEP * 3);
    app.update();
    app.update();
    assert!(!on_step(&app));
    assert_eq!(game_time(&app), STEP * 3);
    assert_eq!(real_time(&app), STEP * 3);
    assert_eq!(app.world().resource::<Steps>().ran(), 3);
    app.world_mut().resource_mut::<Busy>().0 = false;
    // The frame that ends no longer busy is still held, as the one before decided.
    app.update();
    assert_eq!(game_time(&app), STEP * 3);
    app.update();
    assert!(on_step(&app));
    assert_eq!(game_time(&app), STEP * 4);
    assert_eq!(app.world().resource::<Steps>().ran(), 4);
}

#[test]
fn without_the_flag_every_frame_is_a_step_and_nothing_holds() {
    let mut app = app(false);
    app.world_mut().resource_mut::<Busy>().0 = true;
    for _ in 0..3 {
        app.update();
        assert!(on_step(&app));
    }
    assert!(matches!(
        app.world().resource::<TimeUpdateStrategy>(),
        TimeUpdateStrategy::Automatic
    ));
}

#[test]
fn step_runs_a_paused_games_time_for_its_steps_alone() {
    let mut app = app(true);
    app.update();
    app.insert_resource(State::new(Play::Paused));
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.update();
    let before = game_time(&app);
    app.world_mut().resource_mut::<Stepping>().add(3);
    let ran = app.world().resource::<Steps>().ran();
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(game_time(&app), before + STEP * 3);
    assert_eq!(app.world().resource::<Steps>().ran(), ran + 3);
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
}

#[test]
fn step_leaves_alone_a_game_that_went_on_meanwhile() {
    let mut app = app(true);
    app.insert_resource(State::new(Play::Paused));
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.world_mut().resource_mut::<Stepping>().add(5);
    app.update();
    app.update();
    // The game goes on, as `pause off` makes it: its time runs and stays running.
    app.insert_resource(State::new(Play::Running));
    for _ in 0..4 {
        app.update();
    }
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
}

#[test]
fn under_the_flag_the_systems_run_one_at_a_time_on_the_frames_thread() {
    let mut app = app(true);
    let threads = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    // Systems that share nothing, which the schedule leaves unordered.
    for _ in 0..8 {
        let threads = std::sync::Arc::clone(&threads);
        app.add_systems(Update, move || {
            std::thread::sleep(Duration::from_millis(1));
            threads.lock().unwrap().push(std::thread::current().id());
        });
    }
    app.finish();
    for _ in 0..3 {
        app.update();
    }
    let threads = threads.lock().unwrap();
    assert_eq!(threads.len(), 24);
    assert!(threads.iter().all(|&id| id == std::thread::current().id()));
}

/// How many frames each counted system ran on.
#[derive(Resource, Default)]
struct Ran {
    play: u32,
    builds: u32,
    seen: u32,
}

/// What a building system made, which another of the building sees in its frame.
#[derive(Component)]
struct Made;

#[test]
fn a_held_frame_runs_of_update_the_building_alone_its_commands_applied_between() {
    let mut app = app(true);
    app.init_resource::<Ran>()
        .add_systems(Update, |mut ran: ResMut<Ran>| ran.play += 1)
        .add_systems(
            Update,
            (
                |mut commands: Commands, mut ran: ResMut<Ran>| {
                    ran.builds += 1;
                    commands.spawn(Made);
                },
                |made: Query<(), With<Made>>, mut ran: ResMut<Ran>| {
                    ran.seen = u32::try_from(made.iter().count()).unwrap();
                },
            )
                .chain()
                .in_set(Builds),
        );
    app.finish();
    for _ in 0..3 {
        app.update();
    }
    app.world_mut().resource_mut::<Busy>().0 = true;
    // The frame that ends busy is still a step; the three after it are held.
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(app.world().resource::<Steps>().ran(), 3);
    let ran = app.world().resource::<Ran>();
    assert_eq!((ran.play, ran.builds), (4, 7));
    // Each frame's building saw what it made in that frame, its commands applied at once.
    assert_eq!(ran.seen, 7);
    app.world_mut().resource_mut::<Busy>().0 = false;
    for _ in 0..2 {
        app.update();
    }
    let ran = app.world().resource::<Ran>();
    assert_eq!((ran.play, ran.builds), (5, 9));
}

/// A message of the play, written on a step.
#[derive(Message)]
struct Sent;

#[test]
fn a_message_written_on_the_step_before_a_hold_is_read_on_the_step_after_it() {
    let mut app = app(true);
    app.add_message::<Sent>()
        .init_resource::<Ran>()
        // The reader runs before the writer, so that it reads in the next frame.
        .add_systems(
            Update,
            (
                |mut sent: MessageReader<Sent>, mut ran: ResMut<Ran>| {
                    ran.seen += u32::try_from(sent.read().count()).unwrap();
                },
                |mut sent: MessageWriter<Sent>, busy: Res<Busy>| {
                    if busy.0 {
                        sent.write(Sent);
                    }
                },
            )
                .chain(),
        );
    app.finish();
    for _ in 0..3 {
        app.update();
    }
    app.world_mut().resource_mut::<Busy>().0 = true;
    // The step that ends busy writes; the frame after it is held, and busy still.
    for _ in 0..2 {
        app.update();
    }
    app.world_mut().resource_mut::<Busy>().0 = false;
    app.update();
    // Two frames held, the reader skipped on them.
    assert_eq!(app.world().resource::<Steps>().ran(), 3);
    assert_eq!(app.world().resource::<Ran>().seen, 0);
    app.update();
    assert_eq!(app.world().resource::<Ran>().seen, 1);
}

#[test]
fn without_the_flag_the_building_is_a_set_like_another() {
    let mut app = app(false);
    app.init_resource::<Ran>()
        .add_systems(Update, |mut ran: ResMut<Ran>| ran.play += 1)
        .add_systems(
            Update,
            (|mut ran: ResMut<Ran>| ran.builds += 1).in_set(Builds),
        );
    app.finish();
    app.world_mut().resource_mut::<Busy>().0 = true;
    for _ in 0..3 {
        app.update();
    }
    let ran = app.world().resource::<Ran>();
    assert_eq!((ran.play, ran.builds), (3, 3));
    assert!(!app.world().contains_resource::<Skips>());
}
