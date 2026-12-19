use super::*;
use crate::fight::{Base, Experience, Rules, level_end, recordless};

/// A hero of the Seraphim's two skills and a class's list of fifteen.
fn seraphim() -> Base {
    let mut record = recordless(1);
    record.class = crate::minds::HEROES;
    record.skills = [12, 25];
    record.skills_extra = [12, 25, 1, 3, 4, 10, 9, 22, 7, 8, 2, 5, 6, 11, 14, 0];
    Base::of(&record)
}

/// `experience` raised to `level` under `rules`, each skill to learn learnt at once, the first
/// offered; the skill points of each level reached.
fn grown(base: &mut Base, experience: &mut Experience, level: u32, rules: &Rules) -> Vec<u32> {
    let mut points = Vec::new();
    for next in experience.level + 1..=level {
        let before = experience.skill_points;
        assert!(experience.add(level_end(next - 1) - experience.points, rules));
        points.push(experience.skill_points - before);
        while experience.to_learn() > 0 {
            let Some(&skill) = base.learnable_now(rules.offered()).first() else {
                break;
            };
            assert!(base.learn(skill, experience));
        }
    }
    points
}

#[test]
fn the_tables_defaults_are_the_originals() {
    let hero = Hero::default();
    assert_eq!(hero.check(), Ok(()));
    assert_eq!(Rules::default().with_hero(&hero), Rules::default());
    let skills = &hero.skills;
    assert_eq!(
        (
            skills.held,
            skills.to_learn,
            skills.slots_a_point,
            skills.offered
        ),
        (2, 0, 2, 8)
    );
    assert_eq!((skills.opens_at.as_ref(), skills.most_points), (None, None));
    // The record's two skills and its class's list of sixteen, as `Creature.pak` holds them.
    let record = recordless(1);
    assert_eq!((record.skills.len(), record.skills_extra.len()), (2, 16));
    assert_eq!(
        usize::try_from(RECORD_SKILLS + LISTED).unwrap(),
        crate::fight::SLOTS
    );
}

#[test]
fn a_file_reads_with_its_missing_fields_the_originals() {
    let hero: Hero = serde_json::from_str(r#"{"skills": {"offered": 13}}"#).unwrap();
    assert_eq!(
        hero.skills,
        Skills {
            offered: 13,
            ..Skills::default()
        }
    );
    assert!(serde_json::from_str::<Hero>(r#"{"skills": {"offerd": 13}}"#).is_err());
}

#[test]
fn each_field_is_checked_against_its_range() {
    let with = |change: fn(&mut Skills)| {
        let mut hero = Hero::default();
        change(&mut hero.skills);
        hero.check()
    };
    // Its bounds pass.
    assert_eq!(with(|s| s.held = 0), Ok(()));
    assert_eq!(with(|s| s.opens_at = Some(vec![2, 216])), Ok(()));
    assert_eq!(with(|s| s.slots_a_point = 1), Ok(()));
    assert_eq!(with(|s| s.slots_a_point = 18), Ok(()));
    assert_eq!(with(|s| s.offered = 0), Ok(()));
    assert_eq!(with(|s| s.offered = 16), Ok(()));
    assert_eq!(with(|s| s.most_points = Some(0)), Ok(()));
    assert_eq!(with(|s| s.opens_at = Some(Vec::new())), Ok(()));
    // Two held, two to learn and fourteen opened are the most slots a hero holds.
    assert_eq!(
        with(|s| {
            s.to_learn = 2;
            s.opens_at = Some((5..=70).step_by(5).collect());
        }),
        Ok(())
    );
    // Past them, the field is named.
    let refused = |result: Result<(), String>, field: &str| {
        let error = result.unwrap_err();
        assert!(error.starts_with(field), "{error}");
    };
    refused(with(|s| s.held = 3), "skills.held");
    refused(with(|s| s.opens_at = Some(vec![1])), "skills.opens_at");
    refused(with(|s| s.opens_at = Some(vec![217])), "skills.opens_at");
    refused(with(|s| s.slots_a_point = 0), "skills.slots_a_point");
    refused(with(|s| s.slots_a_point = 19), "skills.slots_a_point");
    refused(with(|s| s.offered = 17), "skills.offered");
    refused(
        with(|s| {
            s.to_learn = 3;
            s.opens_at = Some((5..=70).step_by(5).collect());
        }),
        "skills: 19 slots",
    );
    refused(with(|s| s.to_learn = u32::MAX), "skills: ");
}

#[test]
fn a_level_gives_the_slots_divided_and_rounded_up_at_most_its_most() {
    let skills = Skills::default();
    assert_eq!(
        (skills.points(0), skills.points(7), skills.points(8)),
        (0, 4, 4)
    );
    let thirds = Skills {
        slots_a_point: 3,
        most_points: Some(2),
        ..Skills::default()
    };
    assert_eq!(
        (thirds.points(3), thirds.points(4), thirds.points(9)),
        (1, 2, 2)
    );
    let zero = Skills {
        slots_a_point: 0,
        ..Skills::default()
    };
    // A divisor the check refuses divides as 1.
    assert_eq!(zero.points(5), 5);
}

#[test]
fn a_slot_every_fifth_level_and_thirteen_offered_learn_the_whole_list() {
    let hero = Hero {
        skills: Skills {
            opens_at: Some((5..=65).step_by(5).collect()),
            offered: 13,
            ..Skills::default()
        },
    };
    assert_eq!(hero.check(), Ok(()));
    let rules = Rules::default().with_hero(&hero);
    let mut base = seraphim();
    let mut experience = Experience::starting(&hero.skills);
    // The first slot opens at 5, not 3, and thirteen are offered with two held.
    assert_eq!(base.learnable_now(rules.offered()).len(), 13);
    grown(&mut base, &mut experience, 4, &rules);
    assert_eq!(experience.to_learn(), 0);
    let points = grown(&mut base, &mut experience, 65, &rules);
    let mut held: Vec<u8> = base.skills.iter().copied().filter(|&s| s != 0).collect();
    held.sort_unstable();
    let mut listed: Vec<u8> = seraphim()
        .learnable
        .into_iter()
        .filter(|&s| s != 0)
        .collect();
    listed.sort_unstable();
    assert_eq!(held, listed);
    assert!(base.learnable_now(rules.offered()).is_empty());
    // Fifteen slots, eight points at the level 65 that opens the last.
    assert_eq!(points.last(), Some(&8));
}

#[test]
fn a_new_hero_of_none_held_and_two_to_learn_holds_none() {
    let rules = Rules::default().with_hero(&Hero {
        skills: Skills {
            held: 0,
            to_learn: 2,
            ..Skills::default()
        },
    });
    let mut record = recordless(1);
    record.class = crate::minds::HEROES;
    record.skills = [12, 25];
    record.skills_extra = seraphim().learnable;
    // As the game makes a new hero, by the rules' table.
    let mut base = Base::hero(&record, rules.skills());
    assert_eq!(base.learnable, record.skills_extra);
    assert_eq!(base.skills, [0; crate::fight::SLOTS]);
    let mut experience = Experience::starting(rules.skills());
    assert_eq!((experience.to_learn(), experience.skill_points), (2, 0));
    // Its type's two skills are offered first (docs/re/character.md, "The setting
    // `DEFAULT_SKILLS`").
    assert_eq!(
        base.learnable_now(rules.offered()),
        [12, 25, 1, 3, 4, 10, 9, 22]
    );
    // Seen: one skill point at the level 2, then two more and a third to learn at the level 3.
    let mut kept = experience;
    assert!(kept.add(level_end(1), &rules));
    assert_eq!((kept.skill_points, kept.to_learn()), (1, 2));
    assert!(kept.add(level_end(2) - kept.points, &rules));
    assert_eq!((kept.skill_points, kept.to_learn()), (3, 3));
    // Learnt, its skills count as they did to learn.
    let points = grown(&mut base, &mut experience, 3, &rules);
    assert_eq!(points, [1, 2]);
    // The default hero of its type holds its record's two.
    let default = Base::hero(&record, &Skills::default());
    assert_eq!(default.skills[..3], [12, 25, 0]);
    assert_eq!(
        Experience::starting(&Skills::default()),
        Experience::default()
    );
}

#[test]
fn a_hero_holding_one_keeps_its_records_first_skill() {
    let mut record = recordless(1);
    record.class = crate::minds::HEROES;
    record.skills = [12, 25];
    let base = Base::hero(
        &record,
        &Skills {
            held: 1,
            ..Skills::default()
        },
    );
    assert_eq!(base.skills[..3], [12, 0, 0]);
}

#[test]
fn the_tables_levels_take_the_balances_place() {
    let hero = Hero {
        skills: Skills {
            opens_at: Some(vec![2]),
            ..Skills::default()
        },
    };
    let rules = Rules::default().with_hero(&hero);
    let mut experience = Experience::default();
    assert!(experience.add(level_end(1), &rules));
    assert_eq!(experience.to_learn(), 1);
    // Under the balance's, no skill opens before the level 3.
    let mut plain = Experience::default();
    assert!(plain.add(level_end(1), &Rules::default()));
    assert_eq!(plain.to_learn(), 0);
    // A table that names none keeps the balance's.
    let balance_levels = Rules::default().with_hero(&Hero::default());
    let mut three = Experience::default();
    assert!(three.add(level_end(2), &balance_levels));
    assert_eq!(three.to_learn(), 1);
}
