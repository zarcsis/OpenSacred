//! Tests of [`Templates::make`], [`Templates::make_with_kind`] and [`Templates::raise`] (docs/re/items.md, "The item maker `0x5D5080`").

use opensacred_data::tables::{BalanceValue, BalanceVariable};

use super::*;

#[test]
fn templates_raise_sets_difficulty_and_both_make_and_raise_use_balance_spawn_and_word_38() {
    let mut template = dagger_template();
    template.words[38] = 31;
    let mut record = opensacred_data::tables::Weapon {
        id: 1712,
        parent: 0,
        name: String::new(),
        floats_00: [0.0; 5],
        bytes_14: [0; 4],
        float_18: 0.0,
        bytes_1c: [0; 8],
        words_84: blade(),
    };
    // Explicit family byte `+0x85 = 0` in Weapon.pak so `make` must take template `words[38]`.
    record.words_84[0] = 0;

    let balance = Balance {
        variables: vec![
            BalanceVariable {
                name: "SpawnWeaponMin".to_owned(),
                offset: 0,
                value: BalanceValue::F32(50.0),
            },
            BalanceVariable {
                name: "SpawnWeaponMax".to_owned(),
                offset: 0,
                value: BalanceValue::F32(350.0),
            },
        ],
        ..Balance::default()
    };
    let default_templates = Templates::new(&[template.clone()], &[record.clone()]);
    let custom_templates = Templates::new(&[template], &[record]).with_balance(Some(&balance));

    // `make` reads template `words[38]` low byte for `values.family` and uses `self.spawn`.
    let made_default = default_templates
        .make(1712, 20, (Difficulty::Bronze, 0), &mut Rng::of(51, 39, 0))
        .unwrap();
    let made_custom = custom_templates
        .make(1712, 20, (Difficulty::Bronze, 0), &mut Rng::of(51, 39, 0))
        .unwrap();
    assert_eq!(made_default.family, 31);
    assert_eq!(made_custom.family, 31);
    let default_sum: f32 = made_default.damage.iter().map(|d| d[1]).sum();
    let custom_sum: f32 = made_custom.damage.iter().map(|d| d[1]).sum();
    assert!(
        custom_sum > default_sum * 1.3,
        "custom spawn bounds must raise budget: {custom_sum} vs {default_sum}"
    );

    // `raise` sets `values.difficulty` (`1..=5`) and scales by `self.spawn` using `half + resistances`.
    let base = ItemValues {
        damage: [[20.0, 30.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance: [10.0, 0.0, 0.0, 0.0],
        scale: 50,
        ..ItemValues::default()
    };
    for (difficulty, expected_code) in [
        (Difficulty::Bronze, 1),
        (Difficulty::Silver, 2),
        (Difficulty::Gold, 3),
        (Difficulty::Platinum, 4),
        (Difficulty::Niobium, 5),
    ] {
        let (raised, _) = default_templates
            .raise(1712, &base, (10, 40, difficulty))
            .unwrap();
        assert_eq!(raised.difficulty, expected_code);
    }
    let (raised_default, _) = default_templates
        .raise(1712, &base, (10, 40, Difficulty::Gold))
        .unwrap();
    // `f = 25 + 250 * 0.40 = 125`, `budget = 62.5`, `before = 25 + 10 = 35`, `r = 62.5 / 35`.
    assert_eq!(raised_default.damage[0], [36.0, 54.0]);
    assert_eq!(raised_default.resistance[0], 18.0);
    let (raised_custom, _) = custom_templates
        .raise(1712, &base, (10, 40, Difficulty::Gold))
        .unwrap();
    assert_eq!(raised_custom.difficulty, 3);
    assert!(
        raised_custom.damage[0][1] > raised_default.damage[0][1],
        "custom spawn bounds must raise scaled damage: {:?} vs {:?}",
        raised_custom.damage[0],
        raised_default.damage[0]
    );
}

#[test]
fn make_with_kind_collapses_all_four_most_damages_into_one_kind() {
    // Force multiple damage kinds (physical + fire + magic, and physical + poison) plus
    // non-zero resistance so collapse across every kind is clearly observable.
    let mut template = dagger_template();
    template.words[8..11].copy_from_slice(&[100, 30, 30]);
    template.words[11..14].copy_from_slice(&[100, 20, 20]);
    template.words[14..17].copy_from_slice(&[100, 25, 25]);
    template.words[17..20].copy_from_slice(&[0, 0, 0]);
    template.words[20..23].copy_from_slice(&[100, 10, 10]);
    let templates = Templates::new(&[template.clone()], &[]);

    let plain = templates
        .make_with_kind(
            1712,
            20,
            (Difficulty::Bronze, 0),
            0,
            &mut Rng::of(51, 39, 0),
        )
        .unwrap();
    let expected_sum: f32 = plain.damage.iter().map(|d| d[1]).sum();
    assert!(
        plain.damage[0][1] > 0.0 && plain.damage[1][1] > 0.0 && plain.damage[2][1] > 0.0,
        "{:?}",
        plain.damage
    );
    assert!(plain.resistance[0] > 0.0);

    for (damage_kind, target_index) in [(1_u8, 0_usize), (2, 1), (3, 2), (4, 3), (5, 0)] {
        let collapsed = templates
            .make_with_kind(
                1712,
                20,
                (Difficulty::Bronze, 0),
                damage_kind,
                &mut Rng::of(51, 39, 0),
            )
            .unwrap();
        for (i, &pair) in collapsed.damage.iter().enumerate() {
            // Least damages and resistances stay untouched.
            assert_eq!(pair[0], plain.damage[i][0], "kind {damage_kind} least[{i}]");
            if i == target_index {
                assert_eq!(pair[1], expected_sum, "kind {damage_kind} most[{i}]");
            } else {
                assert_eq!(pair[1], 0.0, "kind {damage_kind} zeroed most[{i}]");
            }
        }
        assert_eq!(collapsed.resistance, plain.resistance);
    }

    // Also verify poison most damage (`damage[3][1]`) contributes to the collapsed sum.
    template.words[11..14].copy_from_slice(&[0, 0, 0]);
    template.words[14..17].copy_from_slice(&[0, 0, 0]);
    template.words[17..20].copy_from_slice(&[100, 40, 40]);
    let poison_templates = Templates::new(&[template], &[]);
    let plain_poison = poison_templates
        .make_with_kind(
            1712,
            20,
            (Difficulty::Bronze, 0),
            0,
            &mut Rng::of(51, 39, 0),
        )
        .unwrap();
    assert!(plain_poison.damage[0][1] > 0.0 && plain_poison.damage[3][1] > 0.0);
    let collapsed_poison = poison_templates
        .make_with_kind(
            1712,
            20,
            (Difficulty::Bronze, 0),
            2,
            &mut Rng::of(51, 39, 0),
        )
        .unwrap();
    assert_eq!(
        collapsed_poison.damage[1][1],
        plain_poison.damage[0][1] + plain_poison.damage[3][1]
    );
    assert_eq!(collapsed_poison.damage[3][1], 0.0);
    assert_eq!(collapsed_poison.damage[3][0], plain_poison.damage[3][0]);
}
