//! Operand decoding, `+Var(...)` expansion, and `IF` condition evaluation for script records
//! ([`Tags`], [`expanded_tags`], [`expand`], [`int`]): reads typed values, cells, `CPOS:<name>`
//! spots, and tag lists from Luau operand tables, expands `ConstructVar` strings (`0x460720`),
//! and evaluates `IF` conditions (`0x4987B0`; docs/re/netscript.md, "Variables and groups";
//! docs/re/containers.md, "The triggers and the locks"; docs/decisions/netscript.md, "Only a held
//! item answers 0x3A", "Places' cells drawn by their records").

use std::collections::{BTreeMap, HashMap, HashSet};

use opensacred_rules::quests;
use opensacred_scripts::{Handled, Operand};

/// Resolves one cell, `CPOS:<name>`, or `DefPos` operand to `(x, y, layer)`.
pub(super) fn spot_of(
    operand: &Operand,
    positions: &quests::Positions,
    spots: Option<&HashMap<String, (i32, i32, i32)>>,
) -> Option<(i32, i32, i32)> {
    match operand {
        Operand::Text(name) => {
            let lower = name.to_ascii_lowercase();
            if let Some(target) = lower.strip_prefix("cpos:") {
                return spots.and_then(|spots| spots.get(target).copied());
            }
            let place = positions.place(name)?;
            Some((place.cell.0, place.cell.1, place.level))
        }
        Operand::List(list) => {
            let numbers: Vec<i32> = list
                .iter()
                .map(|v| match v {
                    Operand::Number(n) => int(*n),
                    _ => None,
                })
                .collect::<Option<_>>()?;
            match numbers.as_slice() {
                [x, y] => Some((*x, *y, 0)),
                [x, y, layer, ..] => Some((*x, *y, *layer)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A record's operands by their tags, none for a record of none.
pub(super) struct Tags<'a>(pub(super) Option<&'a BTreeMap<String, Operand>>);

impl Tags<'_> {
    /// The values of the tag `key`: one, or each of a tag that repeats.
    pub(super) fn values(&self, key: &str) -> Vec<&Operand> {
        match self.0.and_then(|tags| tags.get(key)) {
            Some(Operand::List(list))
                if list
                    .iter()
                    .all(|v| matches!(v, Operand::Number(_) | Operand::Text(_))) =>
            {
                list.iter().collect()
            }
            Some(one) => vec![one],
            None => Vec::new(),
        }
    }

    /// The whole numbers of the tag `key`.
    pub(super) fn numbers(&self, key: &str) -> Vec<i32> {
        self.values(key)
            .into_iter()
            .filter_map(|v| match v {
                Operand::Number(n) => int(*n),
                _ => None,
            })
            .collect()
    }

    /// The numeric tuples of a tuple-valued tag `key` in record order, supporting both a single
    /// `{ a, b, … }` table and repeated `{ { a, b }, { c, d } }` lists (`0x48BB40`).
    pub(super) fn tuples(&self, key: &str) -> Vec<Vec<i32>> {
        let Some(Operand::List(list)) = self.0.and_then(|tags| tags.get(key)) else {
            return Vec::new();
        };
        let nums = |items: &[Operand]| -> Option<Vec<i32>> {
            let out: Vec<i32> = items
                .iter()
                .filter_map(|v| match v {
                    Operand::Number(n) => int(*n),
                    _ => None,
                })
                .collect();
            (!out.is_empty() && out.len() == items.len()).then_some(out)
        };
        if let Some(one) = nums(list) {
            return vec![one];
        }
        list.iter()
            .filter_map(|item| match item {
                Operand::List(inner) => nums(inner),
                _ => None,
            })
            .collect()
    }

    /// The variables' names of the tag `key`, as the engine expands them ([`expand`]).
    pub(super) fn names(&self, key: &str, variables: &quests::Variables) -> Vec<String> {
        self.texts(key)
            .into_iter()
            .map(|name| expand(name, variables))
            .collect()
    }

    /// The cell of the tag `key`: its numbers `(x, y)` or `(x, y, layer)`, a `CPOS:<name>`
    /// creature or object's cell and floor (`0x474222`, `0x474295`), or the cell and the level of
    /// the place its `DefPos` name names (`quests::Place`), as the operand reader gives a cell
    /// (`+0xA860` to `+0xA868`), the layer 0 where it is missing. A place's radius is not drawn
    /// here: a `Teleport` or an `NPC_Goto` to one goes to its cell (docs/decisions/netscript.md,
    /// "Places' cells drawn by their records").
    pub(super) fn spot(
        &self,
        key: &str,
        positions: &quests::Positions,
        spots: Option<&HashMap<String, (i32, i32, i32)>>,
    ) -> Option<(i32, i32, i32)> {
        self.spots(key, positions, spots).into_iter().next()
    }

    /// Every cell, `CPOS:<name>`, or `DefPos` spot of the tag `key` in record order, keeping one
    /// entry per operand (`None` for an unresolved name) so callers walking `order` stay aligned.
    pub(super) fn raw_spots(
        &self,
        key: &str,
        positions: &quests::Positions,
        spots: Option<&HashMap<String, (i32, i32, i32)>>,
    ) -> Vec<Option<(i32, i32, i32)>> {
        let Some(operand) = self.0.and_then(|tags| tags.get(key)) else {
            return Vec::new();
        };
        if let Some(one) = spot_of(operand, positions, spots) {
            return vec![Some(one)];
        }
        match operand {
            Operand::List(list) => list
                .iter()
                .map(|item| spot_of(item, positions, spots))
                .collect(),
            _ => vec![None],
        }
    }

    /// Every resolved cell, `CPOS:<name>`, or `DefPos` spot of the tag `key` in record order,
    /// supporting both single operands and repeated lists of names or `[x, y(, layer)]` tuples
    /// (#6005).
    pub(super) fn spots(
        &self,
        key: &str,
        positions: &quests::Positions,
        spots: Option<&HashMap<String, (i32, i32, i32)>>,
    ) -> Vec<(i32, i32, i32)> {
        self.raw_spots(key, positions, spots)
            .into_iter()
            .flatten()
            .collect()
    }

    /// A list of tag bytes stored under a metadata key such as `order` or `marks`.
    pub(super) fn tag_list(&self, key: &str) -> Option<Vec<u8>> {
        let Operand::List(list) = self.0.and_then(|tags| tags.get(key))? else {
            return None;
        };
        list.iter()
            .map(|item| match item {
                Operand::Number(n) => u8::try_from(int(*n)?).ok(),
                _ => None,
            })
            .collect()
    }

    /// The texts of the tag `key`.
    pub(super) fn texts(&self, key: &str) -> Vec<&str> {
        self.values(key)
            .into_iter()
            .filter_map(|v| match v {
                Operand::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// An `IF`'s answer, every test of it to hold (`0x4987B0`): `0x48` a variable equal to the
    /// number, `0x6D` greater, `0x6E` less, `0x49` its bit set and `0x4A` clear, each false for a
    /// missing variable; `0x52` the hero's tree, `tree`, named (**hypothesis**: the hero's type, by
    /// the name of its script, `TYPE_NPC_GLADIATOR`, which the quests' `OnEnter` ask before they
    /// place a class's own NPCs); `0x3A` the hero holding the named object in its list of the main
    /// quest's items (#1257) or among the items it carries, `carried` (#3147), never another
    /// creature; `0x81` (`IsLocked`) every named object locked or triggerless; `0x96` to `0x9A`
    /// the game on bronze to niobium, and `0x9B` and `0x9C` the hero's quest bit of the number
    /// set and clear, of the difficulty played ([`quests::QuestBits::holds`]); `0x40` the named
    /// creature among `party`, the hero's followers and its horse, not known at the start (#2440);
    /// `0xA0` a game of one player, which holds, and `0x91` a network game, which does not
    /// (`0x182EBEC`, #1946); a test of any other tag has no meaning yet.
    pub(super) fn test(
        &self,
        tree: &str,
        state: &quests::Scripts,
        (party, carried, locked): LiveSets<'_>,
    ) -> Handled {
        let Some(tags) = self.0 else {
            return Handled::Unknown;
        };
        let (variables, difficulty) = (&state.variables, state.difficulty);
        for (key, operand) in tags {
            // `0x81` (`IsLocked`, `0x4987B0`; docs/re/containers.md, "The triggers and the
            // locks"): every named object must exist and either have no trigger or have trigger
            // bar bit `0x8000` set.
            if key == "_81" {
                let Some(locked) = locked else {
                    return Handled::Unknown;
                };
                let items: &[Operand] = match operand {
                    Operand::List(list) if !list.is_empty() => list.as_slice(),
                    one => std::slice::from_ref(one),
                };
                for item in items {
                    let Operand::Text(name) = item else {
                        return Handled::Unknown;
                    };
                    let is_locked = locked.contains(&name.to_ascii_lowercase());
                    bevy::log::debug!("scripts: object {name} is locked: {is_locked}");
                    if !is_locked {
                        return Handled::Answer(false);
                    }
                }
                continue;
            }
            // `0x40`: the named creature in the hero's list of followers (`+0x39C`) or its horse
            // (`+0x570`, `0x55C630`); a name that no creature has is false (#2440).
            if key == "_40" {
                let (Operand::Text(name), Some(party)) = (operand, party) else {
                    return Handled::Unknown;
                };
                let follows = party.contains(&name.to_lowercase());
                bevy::log::debug!("scripts: {name} follows the hero: {follows}");
                if !follows {
                    return Handled::Answer(false);
                }
                continue;
            }
            // `0x3A`: the creature holds the named object, the hero by its list of the main
            // quest's items (#1257) or its 256 slots, the items it carries (#3147); every repeated
            // `0x3A` pair must hold (`0x4987B0`), and non-hero creatures are omitted
            // (docs/decisions/netscript.md, "Only a held item answers 0x3A").
            if key == "_3A" {
                let pairs: Vec<&Operand> = match operand {
                    Operand::List(list) if list.iter().all(|t| matches!(t, Operand::List(_))) => {
                        list.iter().collect()
                    }
                    one => vec![one],
                };
                for pair in pairs {
                    let Operand::List(pair) = pair else {
                        return Handled::Unknown;
                    };
                    let [Operand::Text(creature), Operand::Text(name)] = pair.as_slice() else {
                        return Handled::Unknown;
                    };
                    let holds = creature.eq_ignore_ascii_case("hero")
                        && (state.items.holds(name)
                            || carried
                                .is_some_and(|carried| carried.contains(&name.to_lowercase())));
                    bevy::log::debug!("scripts: {creature} holds {name}: {holds}");
                    if !holds {
                        return Handled::Answer(false);
                    }
                }
                continue;
            }
            if let Some(on) = DIFFICULTY_TESTS.iter().position(|&tag| tag == key) {
                if usize::from(difficulty) != on {
                    return Handled::Answer(false);
                }
                continue;
            }
            if let Some(wanted) = [("_9B", true), ("_9C", false)]
                .iter()
                .find(|&&(tag, _)| tag == key)
                .map(|&(_, set)| set)
            {
                let items: &[Operand] = match operand {
                    Operand::List(list) if !list.is_empty() => list.as_slice(),
                    one => std::slice::from_ref(one),
                };
                for item in items {
                    let Operand::Number(n) = item else {
                        return Handled::Unknown;
                    };
                    let Some(n) = int(*n) else {
                        return Handled::Unknown;
                    };
                    if state.quest_bits.holds(difficulty, n) != wanted {
                        return Handled::Answer(false);
                    }
                }
                continue;
            }
            // `0xA0` holds in a game of one player and `0x91` in a network game (`0x182EBEC`), and
            // the game is one player's (#1946).
            if key == "_A0" {
                continue;
            }
            if key == "_91" {
                return Handled::Answer(false);
            }
            if key == "_52" {
                let hero = hero_type(tree);
                match operand {
                    Operand::Text(name) if name.eq_ignore_ascii_case(hero) => continue,
                    Operand::Text(_) => return Handled::Answer(false),
                    _ => return Handled::Unknown,
                }
            }
            let tests: Vec<&Operand> = match operand {
                Operand::List(list) if list.iter().all(|t| matches!(t, Operand::List(_))) => {
                    list.iter().collect()
                }
                one => vec![one],
            };
            for test in tests {
                let Operand::List(pair) = test else {
                    return Handled::Unknown;
                };
                let [Operand::Number(n), Operand::Text(name)] = pair.as_slice() else {
                    return Handled::Unknown;
                };
                let expanded = expand(name, variables);
                // `0x48` with a `LOC_RG*` name (case-insensitive, 6 bytes) looks up `DefPos`
                // (`+0x334`) instead of `Variables`: holds when missing, else holds when `x == n`
                // (`0x4987B0`; docs/re/netscript.md, "Variables and groups").
                if key == "_48"
                    && expanded
                        .get(..6)
                        .is_some_and(|head| head.eq_ignore_ascii_case("loc_rg"))
                {
                    let Some(n) = int(*n) else {
                        return Handled::Answer(false);
                    };
                    if let Some(numbers) = state.positions.get(&expanded)
                        && numbers.first().copied() != Some(n)
                    {
                        return Handled::Answer(false);
                    }
                    continue;
                }
                let (Some(n), Some(value)) = (int(*n), variables.get(&expanded)) else {
                    return Handled::Answer(false);
                };
                let bits = u32::from_ne_bytes(value.to_ne_bytes());
                let bit = 1_u32 << n.rem_euclid(32);
                let holds = match key.as_str() {
                    "_48" => value == n,
                    "_6D" => value > n,
                    "_6E" => value < n,
                    "_49" => bits & bit != 0,
                    "_4A" => bits & bit == 0,
                    _ => return Handled::Unknown,
                };
                if !holds {
                    return Handled::Answer(false);
                }
            }
        }
        Handled::Answer(true)
    }
}

/// Live world name sets passed into [`Tags::test`] (`party`, `carried`, `locked_objects`).
pub(super) type LiveSets<'a> = (
    Option<&'a HashSet<String>>,
    Option<&'a HashSet<String>>,
    Option<&'a HashSet<String>>,
);

/// The `IF`s' tags that hold on bronze to niobium (`0x4987B0`).
const DIFFICULTY_TESTS: [&str; 5] = ["_96", "_97", "_98", "_99", "_9A"];
/// The name that sets and clears the hero's quest bits in place of a variable's (`0x94F504`),
/// and the variable that kept them in a save of the version 98 or older.
pub(crate) const QUEST_BITS: &str = "HeroQBit";

/// The tags whose strings the engine expands as it reads them, wherever a string holds a `+`
/// ([`expand`]): the strings' handlers of `01 29 63 68 69 6A 9D` (`ConstructVar` `0x460720`) and
/// of the texts `1E` (#2468). The gravestones' dialogue shows the text `GRAB_+Var(GNr)`, and its
/// `grab_ok` opens `grabsteintext_+Var(GTO)`.
const EXPANDED: [&str; 8] = ["_01", "_1E", "_29", "_63", "_68", "_69", "_6A", "_9D"];

/// A record's tags `tags` with their strings of [`EXPANDED`] expanded by `variables`; none where
/// no such string holds a `+`, the record's own tags serving then.
pub(super) fn expanded_tags(
    tags: &BTreeMap<String, Operand>,
    variables: &quests::Variables,
) -> Option<BTreeMap<String, Operand>> {
    fn holds(operand: &Operand) -> bool {
        match operand {
            Operand::Text(text) => text.contains('+'),
            Operand::List(items) => items.iter().any(holds),
            _ => false,
        }
    }
    fn expand_in(operand: &mut Operand, variables: &quests::Variables) {
        match operand {
            Operand::Text(text) => *text = expand(text, variables),
            Operand::List(items) => {
                for item in items {
                    expand_in(item, variables);
                }
            }
            _ => {}
        }
    }
    if !EXPANDED.iter().any(|key| tags.get(*key).is_some_and(holds)) {
        return None;
    }
    let mut tags = tags.clone();
    for key in EXPANDED {
        if let Some(operand) = tags.get_mut(key) {
            expand_in(operand, variables);
        }
    }
    Some(tags)
}

/// A name as the engine expands it as it runs: each `+Var(NAME)` the value of `NAME` when set or
/// empty when unset (`grabstein_dialog_+Var(grvarNr)`, docs/re/netscript.md, "Operand reader
/// `FUN_00472BC0`"; `opensacred_scripts::expand`).
pub(super) fn expand(name: &str, variables: &quests::Variables) -> String {
    opensacred_scripts::expand(name, |variable| variables.get(variable))
}

/// A whole number of the scripts, if it is one an `i32` holds.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a number of the scripts is whole and within an i32, which the test before it checks"
)]
pub(super) fn int(n: f64) -> Option<i32> {
    (n.fract() == 0.0 && n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)).then_some(n as i32)
}

/// The hero's creature-type name for `_52` tests (`0x43CED0`; docs/re/underworld.md, "The
/// engine's start"): strips the `"addon-"` prefix carried by Underworld's converted script trees.
fn hero_type(tree: &str) -> &str {
    const PREFIX: &str = "addon-";
    match tree.get(..PREFIX.len()) {
        Some(head) if head.eq_ignore_ascii_case(PREFIX) => &tree[PREFIX.len()..],
        _ => tree,
    }
}
