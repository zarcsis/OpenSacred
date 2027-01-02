//! Tests of [`Combat::striking_with`], [`Combat::struck_with`], [`is_marked`] and [`item_effect`] (docs/re/items.md, "The slots against a class of opponents (`0x568D70`)", "The bonus effects that the code reads").

use super::*;

#[test]
fn striking_with_and_struck_with_keep_fractional_at_unity_and_use_pre_multiplier_base() {
    // 1. At combined factor 1.0, fractional A and D are kept without truncation (`0x568D70`).
    let unity = Combat {
        attack: 26.5,
        defence: 28.4,
        attack_base: 26.5,
        defence_base: 28.4,
        damage_base: [[10.0, 20.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance_base: [10.0, 0.0, 0.0, 0.0],
        damage: [[10.0, 20.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance: [10.0, 0.0, 0.0, 0.0],
        damping: [0; KINDS],
        speed: 100.0,
        pace: 100.0,
        multipliers: [1.0; KINDS],
        base_multipliers: [1.0; KINDS],
        resistance_factors: [1.0; KINDS],
        spells: [1.0; KINDS],
        cast: CAST_SPEED,
        attributes: [0.0; 6],
        attribute_blue: 0,
        attack_factor: 1.0,
        defence_factor: 1.0,
    };
    let ends_only = AgainstClass {
        ends: [3.96, 0.0, 0.0, 0.0],
        ..AgainstClass::default()
    };
    assert_eq!(unity.striking_with(&ends_only).attack, 26.5);
    assert_eq!(unity.struck_with(&ends_only).defence, 28.4);

    // 2. From `combat_with` with a non-unity factor (1.5 -> truncated A/D), adding +0.5 applies
    //    total factor 2.0 to the exact pre-multiplier base (not truncated / 1.5), and adding -0.5
    //    returns to unity without truncation.
    let base = Base {
        id: 1,
        ..Base::default()
    };
    let mut bonus_item = ItemValues {
        attack: 26.5,
        defence: 28.4,
        ..ItemValues::default()
    };
    bonus_item.bonuses[0] = Bonus {
        condition: 0,
        effect: 809,
        value: 50,
    };
    bonus_item.bonuses[1] = Bonus {
        condition: 0,
        effect: 810,
        value: 50,
    };
    let holds = Holds {
        items: vec![bonus_item],
        ..Holds::default()
    };
    let rules = Rules::default();
    let computed = combat_with(&base, 1, holds, &[], &[], &rules);
    assert!((computed.attack_factor - 1.5).abs() < 1e-6);
    assert!((computed.defence_factor - 1.5).abs() < 1e-6);
    // Pre-multiplier base has fractional part (26.5 + attribute part, 28.4 + attribute part).
    let expected_a_2x = (f64::from(computed.attack_base) * 2.0).trunc();
    let expected_d_2x = (f64::from(computed.defence_base) * 2.0).trunc();
    let plus_half = AgainstClass {
        attack_factor: 0.5,
        defence_factor: 0.5,
        ..AgainstClass::default()
    };
    assert_eq!(
        f64::from(computed.striking_with(&plus_half).attack),
        expected_a_2x
    );
    assert_eq!(
        f64::from(computed.struck_with(&plus_half).defence),
        expected_d_2x
    );
    // Adding -0.5 brings combined factor back to 1.0, returning un-truncated `attack_base`/`defence_base`.
    let minus_half = AgainstClass {
        attack_factor: -0.5,
        defence_factor: -0.5,
        ..AgainstClass::default()
    };
    assert_eq!(
        computed.striking_with(&minus_half).attack,
        computed.attack_base
    );
    assert_eq!(
        computed.struck_with(&minus_half).defence,
        computed.defence_base
    );

    // 3. Base factor 0.0 with positive opponent-class factor still applies to `attack_base`/`defence_base`,
    //    and negative combined factor clamps to 0.0.
    let zero_factor = Combat {
        attack: 0.0,
        defence: 0.0,
        attack_factor: 0.0,
        defence_factor: 0.0,
        ..unity
    };
    assert_eq!(zero_factor.striking_with(&plus_half).attack, 13.0);
    assert_eq!(zero_factor.struck_with(&plus_half).defence, 14.0);
    assert_eq!(zero_factor.striking_with(&minus_half).attack, 0.0);
    assert_eq!(zero_factor.struck_with(&minus_half).defence, 0.0);

    // 4. `disarmed` scales `attack_base` and `defence_base` alongside `attack` and `defence`.
    let stripped = disarmed(unity);
    assert!((stripped.attack_base - 26.5 * 0.2).abs() < 1e-4);
    assert!((stripped.defence_base - 28.4 * 0.333_333_34).abs() < 1e-4);
}

#[test]
fn combat_with_striking_with_and_struck_with_preserve_attack_and_defence_above_u16_max() {
    let base = Base {
        id: 1,
        attributes: [0; 6],
        ..Base::default()
    };
    let item = ItemValues {
        attack: 50_000.0,
        defence: 40_000.0,
        ..ItemValues::default()
    };
    let holds = Holds {
        items: vec![item],
        ..Holds::default()
    };
    let effects = [
        Effect::new(effects::ATTACK, 1.0),
        Effect::new(effects::DEFENCE, 1.5),
    ];
    let rules = Rules::default();
    let computed = combat_with(&base, 1, holds, &[], &effects, &rules);
    assert_eq!(computed.attack_base, 50_000.0);
    assert_eq!(computed.defence_base, 40_000.0);
    assert_eq!(computed.attack, 100_000.0);
    assert_eq!(computed.defence, 100_000.0);

    let add = AgainstClass {
        attack_factor: 0.5,
        defence_factor: 0.5,
        ..AgainstClass::default()
    };
    assert_eq!(computed.striking_with(&add).attack, 125_000.0);
    assert_eq!(computed.struck_with(&add).defence, 120_000.0);
}

#[test]
fn item_effect_enforces_is_marked_with_bonus_holds() {
    let mut alchemy = ItemValues::default();
    alchemy.bonuses[0] = Bonus {
        condition: 0,
        effect: ALCHEMY,
        value: 20,
    };
    // Unmarked alchemy alone returns 0.0.
    assert!(!is_marked(&[alchemy], 1));
    assert_eq!(item_effect(&[alchemy], 1, ALCHEMY, [0.0; 6], None), 0.0);

    // Opponent-classed marking slot (`condition = 5`, Undead) fails `Bonus::holds`, staying unmarked.
    let mut opp_mark = alchemy;
    opp_mark.bonuses[1] = Bonus {
        condition: 5,
        effect: LUCK,
        value: 10,
    };
    assert!(!is_marked(&[opp_mark], 1));
    assert_eq!(item_effect(&[opp_mark], 1, ALCHEMY, [0.0; 6], None), 0.0);

    // Wrong-class marking slot (`condition = 0x0200`, Gladiator on Seraphim `1`) fails `Bonus::holds`.
    let mut wrong_class = alchemy;
    wrong_class.bonuses[1] = Bonus {
        condition: 0x0200,
        effect: LUCK,
        value: 10,
    };
    assert!(!is_marked(&[wrong_class], 1));
    assert_eq!(item_effect(&[wrong_class], 1, ALCHEMY, [0.0; 6], None), 0.0);

    // Same slot on matching Gladiator (`holder = 2`) marks and returns alchemy value 20.0.
    assert!(is_marked(&[wrong_class], 2));
    assert_eq!(
        item_effect(&[wrong_class], 2, ALCHEMY, [0.0; 6], None),
        20.0
    );
}

#[test]
fn foes_of_animals_clock_rates_sight_bonus_and_concentration_enforce_holder_and_scaling() {
    let mut restricted = ItemValues::default();
    restricted.bonuses[0] = Bonus {
        condition: 0x0300,
        effect: ANIMALS_FOE,
        value: 1,
    };
    restricted.bonuses[1] = Bonus {
        condition: 0x0300,
        effect: DAY_SLOWER | 1 << 16,
        value: 5,
    };
    restricted.bonuses[2] = Bonus {
        condition: 0x0300,
        effect: NIGHT_SLOWER,
        value: 4,
    };
    restricted.bonuses[3] = Bonus {
        condition: 0x0300,
        effect: 853 | 4 << 16,
        value: 10,
    };
    assert!(!foes_of_animals(&[restricted], 2));
    assert!(foes_of_animals(&[restricted], 3));

    let attrs = [80.0, 0.0, 0.0, 120.0, 0.0, 0.0];
    assert_eq!(clock_rates(&[restricted], 2, attrs), [1.0, 1.0]);
    let rates = clock_rates(&[restricted], 3, attrs);
    assert!(
        (rates[0] - 0.6).abs() < 1e-6 && (rates[1] - 0.6).abs() < 1e-6,
        "{rates:?}"
    );

    let worn = crate::set_bonuses::Worn::of((0..3).map(|i| (7200 + i, 29)));
    let holds = Holds {
        items: vec![restricted],
        sets: crate::set_bonuses::stats(&worn, Difficulty::Bronze, false),
        ..Holds::default()
    };
    assert_eq!(sight_bonus(&holds, 2, attrs), 50.0);
    assert!((sight_bonus(&holds, 3, attrs) - 146.0).abs() < f32::EPSILON);

    let base = Base {
        id: 2,
        attributes: [20, 20, 20, 20, 20, 20],
        extras: [30, 0, 0, 0, 0, 0],
        ..Base::default()
    };
    assert_eq!(
        grown_attributes(&base, 2),
        [52.0, 22.0, 22.0, 22.0, 22.0, 22.0]
    );
    let mut conc = ItemValues::default();
    conc.bonuses[0] = Bonus {
        condition: 0,
        effect: CONCENTRATION,
        value: 10,
    };
    conc.bonuses[1] = Bonus {
        condition: 0,
        effect: CONCENTRATION,
        value: -5,
    };
    conc.bonuses[2] = Bonus {
        condition: 0,
        effect: CONCENTRATION,
        value: 200,
    };
    conc.bonuses[3] = Bonus {
        condition: 0,
        effect: CONCENTRATION,
        value: 100,
    };
    conc.bonuses[4] = Bonus {
        condition: 0x0300,
        effect: CONCENTRATION,
        value: 7,
    };
    let conc_holds = Holds {
        items: vec![conc],
        ..Holds::default()
    };
    assert_eq!(concentration(&base, 2, &conc_holds), vec![10, 200, 100]);
    let holder3 = Base { id: 3, ..base };
    assert_eq!(
        concentration(&holder3, 2, &conc_holds),
        vec![10, 200, 100, 7]
    );
}

#[test]
fn open_wounds_sums_raw_857_without_scaling_condition_or_marks() {
    // Item 1779-style 857 slot: attribute byte 1 (`a0`), wrong holder (`0x0200`) and opponent
    // class (`0x09`) so `is_marked` is false, yet raw `open_wounds` still sums `+10.0`.
    let mut item_1779 = ItemValues::default();
    item_1779.bonuses[0] = Bonus {
        condition: 0x0209,
        effect: OPEN_WOUNDS | 1 << 16,
        value: 10,
    };
    assert!(!is_marked(&[item_1779], 1));
    assert_eq!(open_wounds(&[item_1779]), 10.0);

    // Additional 857 slot adds raw value while non-857 slots (`LUCK`) are ignored.
    let mut second = ItemValues::default();
    second.bonuses[0] = Bonus {
        condition: 0,
        effect: OPEN_WOUNDS,
        value: 5,
    };
    second.bonuses[1] = Bonus {
        condition: 0,
        effect: LUCK,
        value: 99,
    };
    assert_eq!(open_wounds(&[item_1779, second]), 15.0);
}

#[test]
fn rules_read_min_level_factor_and_longevity_combat_factor_from_balance() {
    use opensacred_data::tables::{Balance, BalanceValue, BalanceVariable};

    let default_rules = Rules::default();
    assert_eq!(default_rules.min_level_factor(), 0.8);
    assert_eq!(default_rules.longevity_combat(), 0.5);

    let mut balance = Balance::default();
    balance.variables.push(BalanceVariable {
        name: "MinLevelFactor".into(),
        offset: 0,
        value: BalanceValue::F32(0.5),
    });
    balance.variables.push(BalanceVariable {
        name: "LongivityCombatFactor".into(),
        offset: 0,
        value: BalanceValue::F32(1.0),
    });
    let custom = Rules::of(Some(&balance));
    assert_eq!(custom.min_level_factor(), 0.5);
    assert_eq!(custom.longevity_combat(), 1.0);

    // Non-positive `MinLevelFactor` keeps default `0.8`.
    for bad in [0.0_f32, -0.5] {
        let mut b = Balance::default();
        b.variables.push(BalanceVariable {
            name: "MinLevelFactor".into(),
            offset: 0,
            value: BalanceValue::F32(bad),
        });
        assert_eq!(Rules::of(Some(&b)).min_level_factor(), 0.8);
    }

    assert!((survival_share(121, 10.0, default_rules.longevity_combat()) - 35.0).abs() < 1e-9);
    assert!((survival_raise(121, 10.0, default_rules.longevity_combat()) - 1.35).abs() < 1e-9);
    assert!((survival_share(121, 10.0, custom.longevity_combat()) - 60.0).abs() < 1e-9);
    assert!((survival_raise(121, 10.0, custom.longevity_combat()) - 1.60).abs() < 1e-9);
}

#[test]
fn combat_with_truncates_attack_speed_811_per_bonus_slot() {
    let rules = Rules::default();
    let base = Base {
        id: 1,                           // base attack speed 140
        attributes: [20, 0, 0, 0, 0, 0], // a0 = 20 at level 1
        ..Base::default()
    };

    // Two attribute-scaled 811 slots giving +1.6 each (`value = 8`, `a0 = 20` -> `8 * 20 / 100 = 1.6`):
    // per-slot truncation gives `(140 + 1.6).trunc() = 141`, then `(141 + 1.6).trunc() = 142` (not 143).
    let mut pos_item = ItemValues::default();
    pos_item.bonuses[0] = Bonus {
        condition: 0,
        effect: 811 | (1 << 16),
        value: 8,
    };
    pos_item.bonuses[1] = Bonus {
        condition: 0,
        effect: 811 | (1 << 16),
        value: 8,
    };
    let pos_holds = Holds {
        items: vec![pos_item],
        ..Default::default()
    };
    assert_eq!(
        combat_with(&base, 1, pos_holds, &[], &[], &rules).speed,
        142.0
    );

    // Two `-1.4` slots (`value = -7`, `a0 = 20` -> `-1.4`):
    // `(140 - 1.4).trunc() = 138`, then `(138 - 1.4).trunc() = 136` (not 137 or 138).
    let mut neg_item = ItemValues::default();
    neg_item.bonuses[0] = Bonus {
        condition: 0,
        effect: 811 | (1 << 16),
        value: -7,
    };
    neg_item.bonuses[1] = Bonus {
        condition: 0,
        effect: 811 | (1 << 16),
        value: -7,
    };
    let neg_holds = Holds {
        items: vec![neg_item],
        ..Default::default()
    };
    assert_eq!(
        combat_with(&base, 1, neg_holds, &[], &[], &rules).speed,
        136.0
    );

    // `Special::RangedCurves` raises `attack` and `speed` only when `holds.ranged` is true.
    let mut ranged_sets = crate::set_bonuses::Stats::default();
    ranged_sets
        .specials
        .push(crate::set_bonuses::Special::RangedCurves);
    let melee_rc = combat_with(
        &base,
        30,
        Holds {
            ranged: false,
            sets: ranged_sets.clone(),
            ..Default::default()
        },
        &[],
        &[],
        &rules,
    );
    let ranged_rc = combat_with(
        &base,
        30,
        Holds {
            ranged: true,
            sets: ranged_sets,
            ..Default::default()
        },
        &[],
        &[],
        &rules,
    );
    assert_eq!(melee_rc.speed, 140.0);
    assert_eq!(ranged_rc.speed, 140.0 + ranged_curves(&rules, 30).1);
    assert!(ranged_rc.attack > melee_rc.attack);

    // `effects::SLOWS` subtracts `whole` from `speed`, `pace`, and `cast`.
    let base_c = combat_with(&base, 1, Holds::default(), &[], &[], &rules);
    let slow = Effect {
        id: effects::SLOWS,
        whole: 10,
        value: 0.0,
        art: 0,
        level: 0,
    };
    let slowed = combat_with(&base, 1, Holds::default(), &[], &[slow], &rules);
    assert_eq!(slowed.speed, base_c.speed - 10.0);
    assert_eq!(slowed.pace, base_c.pace - 10.0);
    assert_eq!(slowed.cast, base_c.cast - 10.0);
}

#[test]
fn against_class_applies_creature_pak_opponent_class_bonuses() {
    let attrs = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0];
    let level = 70_u32;
    let one_hundredth = f64::from(0.01_f32);
    let ten_thousandth = f64::from(0.0001_f32);
    let base_with = |slots: &[(u8, u8, u8, u8)]| -> Base {
        let mut base = Base::default();
        for (i, &(class, kind, target, val)) in slots.iter().enumerate() {
            base.bonus_class[i] = class;
            base.bonus[i] = [kind, target];
            base.bonus_value[i] = val;
        }
        base
    };

    let pct = |v: f64| -> f32 { stored(v * one_hundredth) };
    let seeded = AgainstClass {
        multipliers: [0.5; 4],
        resistance_factors: [0.5; 4],
        ..AgainstClass::default()
    };
    // 1. Strict `bonus_class` equality (`0` is NOT a wildcard) and `(0, 0)` / kinds `1..=7` no-op.
    let strict = base_with(&[(0, 0, 1, 50), (5, 0, 2, 25), (5, 0, 0, 99), (5, 1, 1, 80)]);
    let vs_0 = seeded.with_creature_bonuses(&strict, (attrs, level, false), 0);
    assert_eq!(vs_0.multipliers, [0.5 + pct(50.0), 0.5, 0.5, 0.5]);
    let vs_5 = seeded.with_creature_bonuses(&strict, (attrs, level, false), 5);
    assert_eq!(vs_5.multipliers, [0.5, 0.5 + pct(25.0), 0.5, 0.5]);
    let vs_1 = seeded.with_creature_bonuses(&strict, (attrs, level, false), 1);
    assert_eq!(vs_1, seeded);

    // 2. Kind 0: targets 1..=4 add multipliers, 5..=8 add resistances, 9..=12 sub multipliers,
    // 13..=16 sub resistances; target 17 ignored.
    let k0_add = base_with(&[
        (2, 0, 1, 10),
        (2, 0, 4, 40),
        (2, 0, 5, 50),
        (2, 0, 8, 80),
        (2, 0, 17, 90),
    ]);
    let r_add = seeded.with_creature_bonuses(&k0_add, (attrs, level, false), 2);
    assert_eq!(
        r_add.multipliers,
        [0.5 + pct(10.0), 0.5, 0.5, 0.5 + pct(40.0)]
    );
    assert_eq!(
        r_add.resistance_factors,
        [0.5 + pct(50.0), 0.5, 0.5, 0.5 + pct(80.0)]
    );

    let k0_sub = base_with(&[
        (2, 0, 9, 15),
        (2, 0, 12, 35),
        (2, 0, 13, 25),
        (2, 0, 16, 45),
    ]);
    let r_sub = seeded.with_creature_bonuses(&k0_sub, (attrs, level, true), 2);
    assert_eq!(
        r_sub.multipliers,
        [0.5 - pct(15.0), 0.5, 0.5, 0.5 - pct(35.0)]
    );
    assert_eq!(
        r_sub.resistance_factors,
        [0.5 - pct(25.0), 0.5, 0.5, 0.5 - pct(45.0)]
    );

    // 3. Kinds 8..=14 (`!ranged` only): exact stat order [a0, a1, a3, a4, a2, a5, level] on
    // targets 1..=4 (multipliers) and 5..=8 (resistances); target 9 ignored; ranged ignored.
    let expected_stats = [10.0, 20.0, 40.0, 50.0, 30.0, 60.0, 70.0];
    for (offset, &stat_val) in expected_stats.iter().enumerate() {
        let kind = 8 + u8::try_from(offset).unwrap();
        let target_dmg = u8::try_from(offset % 4 + 1).unwrap();
        let target_res = u8::try_from(offset % 4 + 5).unwrap();
        let b = base_with(&[
            (3, kind, target_dmg, 20),
            (3, kind, target_res, 30),
            (3, kind, 9, 50),
        ]);
        let melee = seeded.with_creature_bonuses(&b, (attrs, level, false), 3);
        let ranged = seeded.with_creature_bonuses(&b, (attrs, level, true), 3);
        assert_eq!(ranged, seeded, "kind={kind}");
        let exp_dmg = stored(0.5 + 20.0 * stat_val * ten_thousandth);
        let exp_res = stored(0.5 + 30.0 * stat_val * ten_thousandth);
        assert!(
            (melee.multipliers[usize::from(target_dmg - 1)] - exp_dmg).abs() < 1e-6,
            "kind={kind} melee={:?} exp={exp_dmg}",
            melee.multipliers
        );
        assert!(
            (melee.resistance_factors[usize::from(target_res - 5)] - exp_res).abs() < 1e-6,
            "kind={kind} melee={:?} exp={exp_res}",
            melee.resistance_factors
        );
    }

    // 4. Kind 15 (`ranged` only): ignores target, adds val * 0.01 to all 4 multipliers only.
    let k15 = base_with(&[(4, 15, 0, 35)]);
    assert_eq!(
        seeded.with_creature_bonuses(&k15, (attrs, level, false), 4),
        seeded
    );
    let r15 = seeded.with_creature_bonuses(&k15, (attrs, level, true), 4);
    let exp_15 = stored(0.5 + 35.0 * one_hundredth);
    assert_eq!(r15.multipliers, [exp_15; 4]);
    assert_eq!(r15.resistance_factors, [0.5; 4]);

    // 5. Kinds 16..=22 (`ranged` only): exact stat order on targets 1..=4 only; target 5 and 0
    // ignored; melee ignored.
    for (offset, &stat_val) in expected_stats.iter().enumerate() {
        let kind = 16 + u8::try_from(offset).unwrap();
        let target_dmg = u8::try_from(offset % 4 + 1).unwrap();
        let b = base_with(&[
            (6, kind, target_dmg, 25),
            (6, kind, 5, 40),
            (6, kind, 0, 40),
        ]);
        assert_eq!(
            seeded.with_creature_bonuses(&b, (attrs, level, false), 6),
            seeded,
            "kind={kind}"
        );
        let ranged = seeded.with_creature_bonuses(&b, (attrs, level, true), 6);
        let exp_dmg = stored(0.5 + 25.0 * stat_val * ten_thousandth);
        assert!(
            (ranged.multipliers[usize::from(target_dmg - 1)] - exp_dmg).abs() < 1e-6,
            "kind={kind} ranged={:?} exp={exp_dmg}",
            ranged.multipliers
        );
        assert_eq!(ranged.resistance_factors, [0.5; 4]);
    }
}

#[test]
fn ridden_bridle_applies_recomputation_stats_and_excludes_slot_0_18_rare_effects() {
    let rules = Rules::default();
    let base = Base {
        id: 1,
        attributes: [20, 20, 20, 20, 20, 20],
        skills: slots([2, 11, 0, 0, 0, 0, 0, 0]),
        ..Base::default()
    };
    // Bridle carrying 0x5796A0 bonuses (847 resistances, 815 strength, 601 skill 2, 845
    // concentration, 850 night slower, 864 animals foe, class-6 armour level penalty) alongside
    // 0x570ED0 rare effects (843 experience, 858 magic defence) and an against-class slot.
    let mut bridle = ItemValues {
        resistance: [15.0, 0.0, 0.0, 0.0],
        class: 6,
        scale: 50,
        ..ItemValues::default()
    };
    bridle.bonuses[0] = Bonus {
        condition: 0,
        effect: RESISTANCES,
        value: 25,
    };
    bridle.bonuses[1] = Bonus {
        condition: 0,
        effect: 815,
        value: 10,
    };
    bridle.bonuses[2] = Bonus {
        condition: 0,
        effect: 601,
        value: 4,
    };
    bridle.bonuses[3] = Bonus {
        condition: 0,
        effect: CONCENTRATION,
        value: 3,
    };
    bridle.bonuses[4] = Bonus {
        condition: 0,
        effect: NIGHT_SLOWER,
        value: 2,
    };
    bridle.bonuses[5] = Bonus {
        condition: 0,
        effect: ANIMALS_FOE,
        value: 1,
    };
    bridle.bonuses[6] = Bonus {
        condition: 0,
        effect: EXPERIENCE,
        value: 30,
    };
    bridle.bonuses[7] = Bonus {
        condition: 0,
        effect: MAGIC_DEFENCE,
        value: 40,
    };

    let mut bridle_against = ItemValues::default();
    bridle_against.bonuses[0] = Bonus {
        condition: 5,
        effect: 801,
        value: 50,
    };

    let bare = Holds::default();
    let mounted = Holds {
        mounted: true,
        bridle: vec![bridle, bridle_against],
        bridle_levels: vec![30, 0],
        ..Holds::default()
    };

    // 0x5796A0 stats, health, skills, art bonuses, concentration, clock rates, animals foe, and
    // bridle level shortfall all read `holds.bridle` via `stat_items` / `stat_items_with_levels`.
    let bare_skills = hero_skills(&base, 5, &bare);
    let mounted_skills = hero_skills(&base, 5, &mounted);
    assert_eq!(mounted_skills[0].1, bare_skills[0].1 + 4);
    assert_eq!(art_bonuses(&base, 5, &mounted).len(), 1);
    assert_eq!(concentration(&base, 5, &mounted), vec![3]);
    assert!(
        hero_health_held(&base, 5, &mounted, &mounted_skills, &rules)
            > hero_health_held(&base, 5, &bare, &bare_skills, &rules)
    );

    let bare_combat = combat_with(&base, 5, bare.clone(), &bare_skills, &[], &rules);
    let mounted_combat = combat_with(&base, 5, mounted.clone(), &mounted_skills, &[], &rules);
    assert!(mounted_combat.resistance_factors[0] > bare_combat.resistance_factors[0] + 0.2);
    assert!(mounted_combat.attributes[0] >= bare_combat.attributes[0] + 10.0);
    // High `bridle_levels[0] = 30` slows pace against hero level 5 (unlike `bridle_levels = [1]`).
    let low_level_mounted = Holds {
        bridle_levels: vec![1, 0],
        ..mounted.clone()
    };
    let low_level_combat = combat_with(&base, 5, low_level_mounted, &mounted_skills, &[], &rules);
    assert!(mounted_combat.pace < low_level_combat.pace);

    let grown = grown_attributes(&base, 5);
    assert_eq!(clock_rates_held(&bare, base.id, grown), [1.0, 1.0]);
    assert!(clock_rates_held(&mounted, base.id, grown)[1] < 1.0);
    assert!(!foes_of_animals_held(&bare, base.id));
    assert!(foes_of_animals_held(&mounted, base.id));
    // Non-864 bridle bonuses and wrong-holder 864 bridle bonuses do not trigger `foes_of_animals_held`.
    assert!(!foes_of_animals_held(
        &Holds {
            bridle: vec![bridle_against],
            ..Holds::default()
        },
        base.id
    ));
    let mut wrong_holder_foe = ItemValues::default();
    wrong_holder_foe.bonuses[0] = Bonus {
        condition: 0x0200,
        effect: ANIMALS_FOE,
        value: 1,
    };
    assert!(!foes_of_animals_held(
        &Holds {
            bridle: vec![wrong_holder_foe],
            ..Holds::default()
        },
        base.id
    ));

    // 0x570ED0 rare effects and `is_marked` read only `holds.items` (slots 0..=18), ignoring bridle.
    assert!(!is_marked(&mounted.items, base.id));
    assert_eq!(
        items_experience(&mounted.items, base.id, mounted_combat.attributes),
        0.0
    );
    assert_eq!(
        item_effect(
            &mounted.items,
            base.id,
            MAGIC_DEFENCE,
            mounted_combat.attributes,
            None
        ),
        0.0
    );

    // `listed_bonuses_held` shows bridle's 0x5796A0 bonuses (847, 815, 601, 845, 850, 864) while
    // omitting bridle's 0x570ED0 rare effects (843, 858) and against-class slots (801 cond 5).
    let listed = listed_bonuses_held(&mounted, base.id, grown, mounted_combat.attributes);
    let ids: Vec<u32> = listed.iter().map(|b| b.effect).collect();
    assert!(ids.contains(&RESISTANCES), "{ids:?}");
    assert!(ids.contains(&ANIMALS_FOE), "{ids:?}");
    assert!(
        !ids.contains(&EXPERIENCE),
        "bridle 843 must not list: {ids:?}"
    );
    assert!(
        !ids.contains(&MAGIC_DEFENCE),
        "bridle 858 must not list: {ids:?}"
    );
    assert!(
        !ids.contains(&801),
        "bridle against-class 801 must not list: {ids:?}"
    );

    // When equipment slots 0..=18 carry a marking rare effect, bridle rare effects STILL do not
    // enter `listed_bonuses_held` or `item_effect`.
    let mut ring = ItemValues::default();
    ring.bonuses[0] = Bonus {
        condition: 0,
        effect: EXPERIENCE,
        value: 12,
    };
    let with_ring = Holds {
        items: vec![ring],
        ..mounted
    };
    assert!(is_marked(&with_ring.items, base.id));
    assert!(
        (items_experience(&with_ring.items, base.id, mounted_combat.attributes) - 0.12).abs()
            < 1e-6
    );
    assert_eq!(
        item_effect(
            &with_ring.items,
            base.id,
            MAGIC_DEFENCE,
            mounted_combat.attributes,
            None
        ),
        0.0
    );
    let listed_ring = listed_bonuses_held(&with_ring, base.id, grown, mounted_combat.attributes);
    let xp_entry = listed_ring.iter().find(|b| b.effect == EXPERIENCE).unwrap();
    assert!((xp_entry.value - 12.0).abs() < 1e-6);
    assert!(listed_ring.iter().all(|b| b.effect != MAGIC_DEFENCE));
}

#[test]
fn bonus_844_all_spells_applies_truncates_and_skips_dwarf_and_negatives() {
    // #7573 (`0x57AA63`–`0x57AAC2`): item bonus 844 (`ALL_SPELLS`) emits `ArtBonus::Spells`
    // truncated from attribute scaling, skips Dwarf (`base.id == 8`), drops negative values,
    // and truncates in `listed_bonuses`.
    let mut item = ItemValues::default();
    // Attribute-scaled by a0 (byte 2 = 1): with a0 = 15, value 18 -> 18 * 15 / 100 = 2.7 -> 2.
    item.bonuses[0] = Bonus {
        condition: 0,
        effect: (1 << 16) | ALL_SPELLS,
        value: 18,
    };
    item.bonuses[1] = Bonus {
        condition: 0,
        effect: ALL_SPELLS,
        value: -3,
    };
    let holds = Holds {
        items: vec![item],
        ..Holds::default()
    };
    let mage = Base {
        id: 3,
        attributes: [15, 0, 0, 0, 0, 0],
        ..Base::default()
    };
    assert_eq!(
        art_bonuses(&mage, 1, &holds),
        vec![arts::ArtBonus::Spells(2)]
    );

    // Dwarf (`id == 8`) skips bonus 844 completely in `art_bonuses`.
    let dwarf = Base {
        id: crate::horses::DWARF,
        ..mage
    };
    assert!(art_bonuses(&dwarf, 1, &holds).is_empty());

    // `listed_bonuses` truncates attribute-scaled 844 (2.7 -> 2.0) alongside 845.
    let mut single = ItemValues::default();
    single.bonuses[0] = item.bonuses[0];
    let grown = [15.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let listed = listed_bonuses(&[single], mage.id, grown, grown);
    let entry = listed.iter().find(|b| b.effect == ALL_SPELLS).unwrap();
    assert_eq!(entry.value, 2.0);
}

#[test]
fn combat_with_clamps_negative_g_truncates_815_820_sum_runs_class0_after_sets_and_keeps_zero_mult_bases()
 {
    let rules = Rules::default();

    // (a) Negative g_i (e.g. item 3316's -100 on a5) clamps at -(pre_item + set_attr) in W_k/R_k.
    let base = Base {
        id: 1,
        attributes: [10, 10, 10, 10, 10, 10],
        ..Base::default()
    };
    let mut cursed = ItemValues::default();
    cursed.bonuses[0] = Bonus {
        condition: 0,
        effect: 820,
        value: -100,
    };
    cursed.bonuses[1] = Bonus {
        condition: 0,
        effect: 817,
        value: -100,
    };
    let mut exact_clamp = ItemValues::default();
    exact_clamp.bonuses[0] = Bonus {
        condition: 0,
        effect: 820,
        value: -10,
    };
    exact_clamp.bonuses[1] = Bonus {
        condition: 0,
        effect: 817,
        value: -10,
    };
    let over = combat_with(
        &base,
        1,
        Holds {
            items: vec![cursed],
            ..Holds::default()
        },
        &[],
        &[],
        &rules,
    );
    let clamped = combat_with(
        &base,
        1,
        Holds {
            items: vec![exact_clamp],
            ..Holds::default()
        },
        &[],
        &[],
        &rules,
    );
    assert_eq!(over.multipliers, clamped.multipliers);
    assert_eq!(over.resistance_factors, clamped.resistance_factors);
    // With a +20 set bonus to a5, -100 clamps at -(10 + 20) = -30 rather than -10.
    let mut with_set = crate::set_bonuses::Stats::default();
    with_set.attributes[5] = 20.0;
    let over_set = combat_with(
        &base,
        1,
        Holds {
            items: vec![cursed],
            sets: with_set,
            ..Holds::default()
        },
        &[],
        &[],
        &rules,
    );
    assert!(
        over_set.multipliers[3] < over.multipliers[3],
        "set attribute bonus widens the negative g_i clamp bound"
    );

    // (b) 815–820 slots accumulate as `(sum + value).trunc()` in both `combat_with` and
    // `regenerations`: with a0 = 10, +16% -> +1.6 (sum=1.0), then -7% -> -0.7 ((1.0 - 0.7).trunc()
    // = 0.0), whereas per-slot `+= value.trunc()` would give 1.0 + 0.0 = 1.0.
    let mut mixed = ItemValues::default();
    mixed.bonuses[0] = Bonus {
        condition: 0,
        effect: (1 << 16) | 819,
        value: 16,
    };
    mixed.bonuses[1] = Bonus {
        condition: 0,
        effect: (1 << 16) | 819,
        value: -7,
    };
    let mixed_holds = Holds {
        items: vec![mixed],
        ..Holds::default()
    };
    let mixed_combat = combat_with(&base, 1, mixed_holds.clone(), &[], &[], &rules);
    assert_eq!(mixed_combat.attributes[4], 10.0);
    assert_eq!(regenerations(&base, 1, &mixed_holds).0, 10.0);

    // (c) Creature.pak class-0 bonuses run after items and Festive sets, seeing post-item `a`.
    let mut creature = Base {
        id: 76,
        attributes: [10, 10, 10, 10, 10, 10],
        ..Base::default()
    };
    creature.bonus[0] = [1, 1]; // kind 1 (a0) -> target 1 (physical damage, unarmed)
    creature.bonus_value[0] = 100;
    creature.bonus[1] = [2, 5]; // kind 2 (a1) -> target 5 (physical resistance)
    creature.bonus_value[1] = 100;
    let mut plus_attr = ItemValues::default();
    plus_attr.bonuses[0] = Bonus {
        condition: 0,
        effect: 815,
        value: 20,
    };
    plus_attr.bonuses[1] = Bonus {
        condition: 0,
        effect: 817,
        value: 20,
    };
    let unarmed_item = combat_with(
        &creature,
        1,
        Holds {
            items: vec![plus_attr],
            ..Holds::default()
        },
        &[],
        &[],
        &rules,
    );
    // Post-item a0 = 30 -> damage_base[0] = [30/2 + 1, 30] = [16, 30] (not pre-item [6, 10]).
    assert_eq!(unarmed_item.damage_base[0], [16.0, 30.0]);
    let mut festive_sets = crate::set_bonuses::Stats::default();
    festive_sets
        .specials
        .push(crate::set_bonuses::Special::Festive);
    let festive = combat_with(
        &creature,
        1,
        Holds {
            items: vec![plus_attr],
            sets: festive_sets,
            ..Holds::default()
        },
        &[],
        &[],
        &rules,
    );
    // Festive sets damage[0] = [5, 10] from pre_item a0=10, then class-0 bonus adds [16, 30].
    assert_eq!(festive.damage_base[0], [21.0, 40.0]);
    assert!(
        festive.resistance_base[0] > 40.0,
        "class-0 resistance bonus must survive Festive overwrite"
    );

    // (d) Zeroed multipliers/factors still preserve base ends/resistances in `striking_with` and
    // `struck_with`, clamped `attack_factor`/`defence_factor` do not stay negative, and `disarmed`
    // scales `resistance_base[0]`.
    let mut weapon = ItemValues {
        attack: 40.0,
        defence: 40.0,
        damage: [[10.0, 20.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance: [25.0, 0.0, 0.0, 0.0],
        ..ItemValues::default()
    };
    weapon.bonuses[0] = Bonus {
        condition: 0x4000,
        effect: 805,
        value: -500,
    };
    weapon.bonuses[1] = Bonus {
        condition: 0x8000,
        effect: 805,
        value: -500,
    };
    weapon.bonuses[2] = Bonus {
        condition: 0,
        effect: 810,
        value: -500,
    };
    let debuffs = [
        Effect::new(effects::ATTACK, -5.0),
        Effect::new(effects::DAMAGE, -5.0),
    ];
    let zeroed = combat_with(
        &base,
        1,
        Holds {
            weapon: true,
            items: vec![weapon],
            ..Holds::default()
        },
        &[],
        &debuffs,
        &rules,
    );
    assert_eq!(zeroed.attack_factor, 0.0);
    assert_eq!(zeroed.defence_factor, 0.0);
    assert_eq!(zeroed.multipliers[0], 0.0);
    assert_eq!(zeroed.damage[0], [0.0, 0.0]);
    assert_eq!(zeroed.damage_base[0], [10.0, 20.0]);
    assert_eq!(zeroed.resistance_factors[0], 0.0);
    assert_eq!(zeroed.resistance[0], 0.0);
    let add = AgainstClass {
        multipliers: [0.5, 0.0, 0.0, 0.0],
        resistance_factors: [0.5, 0.0, 0.0, 0.0],
        attack_factor: 0.5,
        defence_factor: 0.5,
        ..AgainstClass::default()
    };
    let struck_back = zeroed.striking_with(&add);
    assert_eq!(struck_back.damage[0], [5.0, 10.0]);
    assert!(struck_back.attack > 0.0);
    let defended = zeroed.struck_with(&add);
    assert!((defended.resistance[0] - zeroed.resistance_base[0] * 0.5).abs() < 1e-4);
    assert!(defended.defence > 0.0);

    let stripped = disarmed(zeroed);
    assert!((stripped.resistance_base[0] - zeroed.resistance_base[0] * 0.2).abs() < 1e-4);
}
