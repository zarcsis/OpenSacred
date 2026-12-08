//! Tests of what a creature earns of a player's hero it kills (docs/re/fight.md, "The hero's levels").

use super::*;

/// A class-10 killer of `level` that passes the gates, of no flag, on `difficulty`.
fn paid(level: u32, difficulty: Difficulty) -> u32 {
    hero_killers_experience((HERO_KILLERS_CLASS, level, 0), (false, true), difficulty)
}

#[test]
fn a_killer_of_the_class_10_earns_a_third_of_its_levels_span_by_the_difficulty_and_500() {
    // Seen: a flying lizard of level 4 earned 1,466 of the Seraphim on bronze,
    // `⌊(5,900 − 3,000)/3⌋ + 500`.
    assert_eq!(paid(4, Difficulty::Bronze), 1_466);
    assert_eq!(paid(4, Difficulty::Silver), 966 * 2 + 500);
    assert_eq!(paid(4, Difficulty::Niobium), 966 * 5 + 500);
    // At level 1 the level before ends at 0.
    assert_eq!(paid(1, Difficulty::Bronze), 100 + 500);
    assert_eq!(paid(2, Difficulty::Gold), 300 * 3 + 500);
    // Its marks but those of the gates pay in full: a boss's `0x80000`.
    assert_eq!(
        hero_killers_experience((10, 4, 0x8_0000), (false, true), Difficulty::Bronze),
        1_466
    );
}

#[test]
fn a_killer_of_another_class_earns_nothing_and_one_that_fails_a_gate_earns_1() {
    assert_eq!(
        hero_killers_experience((9, 4, 0), (false, true), Difficulty::Bronze),
        0
    );
    assert_eq!(
        hero_killers_experience((11, 4, 0), (false, true), Difficulty::Bronze),
        0
    );
    for flags in [
        crate::casts::RAISED,
        crate::minds::FOLLOWS,
        crate::minds::ESCORTED,
    ] {
        assert_eq!(
            hero_killers_experience((10, 4, flags), (false, true), Difficulty::Bronze),
            1,
            "{flags:#x}"
        );
    }
    assert_eq!(
        hero_killers_experience((10, 4, 0), (true, true), Difficulty::Bronze),
        1
    );
    assert_eq!(
        hero_killers_experience((10, 4, 0), (false, false), Difficulty::Bronze),
        1
    );
}
