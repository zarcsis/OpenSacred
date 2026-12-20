use super::*;

/// The channel's record of a creature of the type `creature` killed.
fn death(events: &mut Events, creature: u32) {
    events.push(
        Kind::Fight,
        "death",
        1.0,
        json!({ "creature": "5v0", "type": creature, "level": 3, "killed": true }),
    );
}

/// The channel's record of the sector `x, y` spawned.
fn spawned(events: &mut Events, x: u32, y: u32) {
    events.push(Kind::Streaming, "spawned", 1.0, json!({ "sector": [x, y] }));
}

#[test]
fn the_counting_reads_the_kills_and_the_sectors_from_its_turning_on() {
    let mut events = Events::default();
    events.turn(&[Kind::Fight], true);
    death(&mut events, 9);
    let mut coverage = Coverage::default();
    coverage.turn(true, &mut events);
    // The channel takes the kinds the categories read.
    assert!(events.takes(Kind::Streaming));
    death(&mut events, 76);
    death(&mut events, 76);
    spawned(&mut events, 50, 44);
    events.push(Kind::Fight, "strike", 1.0, json!({ "attacker": "1v0" }));
    coverage.read(&events);
    assert_eq!(
        coverage.run,
        BTreeMap::from([
            (Category::Creatures, BTreeSet::from(["76".to_owned()])),
            (Category::Sectors, BTreeSet::from(["50,44".to_owned()])),
        ])
    );
    // A read reads each event once; the counts stay as the counting stops.
    spawned(&mut events, 51, 44);
    coverage.read(&events);
    coverage.turn(false, &mut events);
    assert!(!coverage.on);
    assert_eq!(coverage.run[&Category::Sectors].len(), 2);
}

#[test]
fn the_report_counts_the_run_of_all_less_the_excluded() {
    let every = BTreeMap::from([
        (
            Category::Creatures,
            BTreeSet::from(["1".to_owned(), "2".to_owned(), "3".to_owned()]),
        ),
        (
            Category::Sectors,
            BTreeSet::from(["1,1".to_owned(), "1,2".to_owned()]),
        ),
    ]);
    let excluded = [Excluded {
        category: Category::Creatures,
        id: "3".into(),
        reason: "no script makes it".into(),
    }];
    let coverage = Coverage {
        on: true,
        // An id the tables do not name is not counted.
        run: BTreeMap::from([(
            Category::Creatures,
            BTreeSet::from(["1".to_owned(), "9".to_owned()]),
        )]),
        next: 0,
    };
    let report = Report::of(&coverage, &every, &excluded);
    assert_eq!(
        report.lines(),
        [
            "coverage on",
            "creatures: 1 / 2 run, 1 excluded",
            "  not run: 2",
            "sectors: 0 / 2 run, 0 excluded",
            "  not run: 1,1 1,2",
        ]
    );
    assert_eq!(
        report.json(),
        json!({
            "on": true,
            "categories": [
                {
                    "category": "creatures", "run": ["1"], "all": 2, "not_run": ["2"],
                    "excluded": [{ "id": "3", "reason": "no script makes it" }],
                },
                {
                    "category": "sectors", "run": [], "all": 2, "not_run": ["1,1", "1,2"],
                    "excluded": [],
                },
            ],
        })
    );
}

#[test]
fn the_ids_go_in_their_numbers_order() {
    let ids = ["10", "9", "2,10", "x", "2,9"].map(String::from);
    assert_eq!(ordered(ids.iter()), ["2,9", "2,10", "9", "10", "x"]);
}

#[test]
fn the_exclusions_read_each_with_its_reason() {
    let exclusions = exclusions().unwrap();
    assert!(
        exclusions
            .iter()
            .all(|excluded| !excluded.reason.is_empty())
    );
    let read: Vec<Excluded> =
        ron::from_str(r#"[(category: sectors, id: "0,0", reason: "the void")]"#).unwrap();
    assert_eq!(read[0].category, Category::Sectors);
}

#[test]
fn the_plugin_counts_the_frames_events_while_on_and_nothing_while_off() {
    let mut app = App::new();
    app.init_resource::<Events>().add_plugins(CoveragePlugin);
    app.world_mut()
        .resource_mut::<Events>()
        .turn(&[Kind::Fight], true);
    death(&mut app.world_mut().resource_mut::<Events>(), 76);
    app.update();
    assert!(app.world().resource::<Coverage>().run.is_empty());
    app.world_mut()
        .resource_scope(|world, mut coverage: Mut<Coverage>| {
            coverage.turn(true, &mut world.resource_mut::<Events>());
        });
    death(&mut app.world_mut().resource_mut::<Events>(), 77);
    app.update();
    assert_eq!(
        app.world().resource::<Coverage>().run[&Category::Creatures],
        BTreeSet::from(["77".to_owned()])
    );
}
