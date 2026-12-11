//! Tests of a creature's dodge from a stronger target after its strikes ([`dodges`]; docs/re/fight.md,
//! "Melee: the AI's state 4", #4423).

use super::*;
use crate::spawning::Script;

/// A ghost (the type 46, whose mark has the bit [`DODGES_MARK`]) of the level 3, fighting.
fn ghost() -> Mind {
    let mut ghost = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (46, 11));
    ghost.fighting = true;
    ghost.level = 3;
    ghost
}

/// What a creature at `here` sees of its target at the origin, standing, of the level `level`.
fn target_at(here: Spot, level: u32) -> Pursuit {
    Pursuit {
        target_level: level,
        listed: None,
        ..listed(here, 0, Spot::default())
    }
}

/// Its melee's decision after a strike that did not chain, two ticks on.
fn after_strike(mind: &mut Mind, sight: &Pursuit, rolls: Vec<u32>) -> Option<Pursues> {
    assert!(!mind.ends_strike(1));
    assert_eq!(mind.takes_up(), TakeUp::Waits);
    assert_eq!(mind.takes_up(), TakeUp::Decides);
    mind.pursue(sight, || true, &mut Script::new(rolls))
}

#[test]
fn a_ghost_dodges_a_target_two_levels_above_it_at_every_second_decision_after_its_strikes() {
    assert_ne!(casts::mark(46) & DODGES_MARK, 0);
    let here = at(150.0, 40.0);
    let sight = target_at(here, 5);
    let mut ghost = ghost();
    // Its first decision flips the bit to 1 and dodges, `k` 1 along x and 5 along y, at a run.
    let dodge = Some(Pursues::Dodges {
        to: at(300.0, 240.0),
        runs: true,
    });
    assert_eq!(after_strike(&mut ghost, &sight, vec![0, 4]), dodge);
    assert!(ghost.dodge_bit && !ghost.fled());
    // Its dodge's end leaves it in the sub-state 0, a tick later: that decision flips nothing.
    let dodging = Pursuit {
        walk: Some(Walking {
            target: at(300.0, 240.0),
            comes_on: false,
            runs: true,
        }),
        ..sight
    };
    assert_eq!(
        ghost.pursue(&dodging, || true, &mut Script::new(vec![1])),
        None
    );
    ghost.walk_goes_on(false);
    assert_eq!(ghost.takes_up(), TakeUp::Waits);
    assert_eq!(ghost.takes_up(), TakeUp::Decides);
    let decided = ghost.pursue(&sight, || true, &mut Script::new(vec![1; 4]));
    assert!(
        !matches!(decided, Some(Pursues::Dodges { .. })),
        "{decided:?}"
    );
    assert!(ghost.dodge_bit);
    // Its next strike's decision flips it to 0 and dodges not; the one after dodges again.
    let decided = after_strike(&mut ghost, &sight, vec![1; 4]);
    assert!(
        !matches!(decided, Some(Pursues::Dodges { .. })),
        "{decided:?}"
    );
    assert!(!ghost.dodge_bit);
    assert_eq!(after_strike(&mut ghost, &sight, vec![0, 4]), dodge);
}

#[test]
fn a_ghost_dodges_not_a_target_one_level_above_it_nor_one_that_makes_an_art_nor_from_200() {
    let here = at(150.0, 40.0);
    let refused = [
        target_at(here, 4),
        Pursuit {
            target_makes: true,
            ..target_at(here, 5)
        },
        target_at(at(199.6, 0.0), 5),
    ];
    for sight in refused {
        let mut ghost = ghost();
        let decided = after_strike(&mut ghost, &sight, vec![1; 4]);
        assert!(
            !matches!(decided, Some(Pursues::Dodges { .. })),
            "{decided:?}"
        );
        // The bit flips all the same.
        assert!(ghost.dodge_bit);
    }
    let mut ghost = ghost();
    assert!(matches!(
        after_strike(&mut ghost, &target_at(at(199.4, 0.0), 5), vec![0, 0]),
        Some(Pursues::Dodges { .. })
    ));
}

#[test]
fn the_type_73_dodges_by_a_coin_and_class_5_walks_its_dodge() {
    let here = at(150.0, 40.0);
    let sight = target_at(here, 5);
    let creature = |creature, class| {
        let mut mind = Mind::new(
            Spot::default(),
            0x1,
            (true, false),
            None,
            SPEEDS,
            (creature, class),
        );
        mind.fighting = true;
        mind.level = 3;
        mind
    };
    // The coin's 0 refuses it; its 1 lets it dodge, `k` 2 and 1.
    let mut bitten = creature(DODGES_BY_COIN, 8);
    let decided = after_strike(&mut bitten, &sight, vec![0, 1, 1, 1]);
    assert!(
        !matches!(decided, Some(Pursues::Dodges { .. })),
        "{decided:?}"
    );
    let mut bitten = creature(DODGES_BY_COIN, 8);
    assert_eq!(
        after_strike(&mut bitten, &sight, vec![1, 1, 0]),
        Some(Pursues::Dodges {
            to: at(450.0, 80.0),
            runs: true,
        })
    );
    // A dodger of class 5 walks.
    let mut walker = ghost();
    walker.class = 5;
    assert_eq!(
        after_strike(&mut walker, &sight, vec![0, 0]),
        Some(Pursues::Dodges {
            to: at(300.0, 80.0),
            runs: false,
        })
    );
}

#[test]
fn a_decision_of_the_sub_state_0_or_a_specials_order_spends_no_dodge() {
    let sight = target_at(at(150.0, 40.0), 5);
    // Gone into its fight, its first decision is of the sub-state 0: no flip, no dodge.
    let mut ghost = ghost();
    let decided = ghost.pursue(&sight, || true, &mut Script::new(vec![1; 4]));
    assert!(
        !matches!(decided, Some(Pursues::Dodges { .. })),
        "{decided:?}"
    );
    assert!(!ghost.dodge_bit);
    // A special's order that takes the decision of the sub-state 6 flips the bit, and the
    // decision after it is of the sub-state 0.
    assert!(!ghost.ends_strike(1));
    ghost.decides_special();
    assert!(ghost.dodge_bit);
    let decided = ghost.pursue(&sight, || true, &mut Script::new(vec![1; 4]));
    assert!(
        !matches!(decided, Some(Pursues::Dodges { .. })),
        "{decided:?}"
    );
    assert!(ghost.dodge_bit);
}

#[test]
fn a_creature_of_no_dodgers_mark_neither_flips_nor_dodges() {
    // A goblin, whose mark lacks the bit, two levels below its target.
    assert_eq!(casts::mark(76) & DODGES_MARK, 0);
    let sight = target_at(at(150.0, 40.0), 5);
    let mut goblin = goblin();
    goblin.level = 3;
    let decided = after_strike(&mut goblin, &sight, vec![0; 8]);
    assert!(
        !matches!(decided, Some(Pursues::Dodges { .. })),
        "{decided:?}"
    );
    assert!(!goblin.dodge_bit);
    assert!(!goblin.ends_strike(1));
    goblin.decides_special();
    assert!(!goblin.dodge_bit);
    // A dodger's special's order outside a decision of the sub-state 6 flips nothing.
    let mut ghost = ghost();
    ghost.decides_special();
    assert!(!ghost.dodge_bit);
}

#[test]
fn a_dodge_runs_off_along_its_line_from_the_target_and_a_crow_alone_takes_off() {
    // The target at 100,100, the ghost 150 and 40 beyond it: `k` 1 and 5 along each axis.
    let sight = Pursuit {
        hero: at(100.0, 100.0),
        ..target_at(at(250.0, 140.0), 5)
    };
    let mut dodger = ghost();
    assert_eq!(
        after_strike(&mut dodger, &sight, vec![0, 4]),
        Some(Pursues::Dodges {
            to: at(400.0, 340.0),
            runs: true,
        })
    );
    assert!(!dodger.flying);
    // A crow given a dodger's mark, on the ground outside a dungeon, takes off (`0x4E0E83`).
    let mut crow = ghost();
    crow.creature = FLY_LOOP[0];
    crow.phase = Some(DODGES_MARK);
    assert!(matches!(
        after_strike(&mut crow, &sight, vec![0, 0]),
        Some(Pursues::Dodges { .. })
    ));
    assert!(crow.flying);
}
