//! The saves' layouts (#2306, #4097): every structure that a save holds traced from its types
//! (`trace`) into `serde-reflection`'s registry, the layout of each version since the RON saves
//! (#4095) recorded as text in `saves-layouts/<version>.ron` beside the crate's manifest, and
//! sample saves made of each recorded layout alone read with today's types, so that a change that
//! would leave the saves of an earlier layout unread fails here, with its structure and field
//! named.
//!
//! The rule that keeps them reading, which the header of `saves` tells: a field added to a saved
//! structure is an `Option`, or takes `#[serde(default)]` where its type's default is the state
//! that an older save stands for, else `#[serde(default = "…")]`; a renamed field or variant keeps
//! its old name by `#[serde(alias = "…")]`; a removed field is passed over by the read. A removed
//! variant, a changed type, or a new field with no right state for older saves is a deliberate
//! break: it removes the recorded layouts that it cannot read, and its pull request names it.
//!
//! The layout knows a type by its name alone: two saved types of one name and of two formats fail
//! the trace, and one takes a name of its own (`#[serde(rename = "…")]`, which RON does not write).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde_reflection::{ContainerFormat, Format, Named, Registry, VariantFormat};

use super::{Character, Header, Hero, Live, Scripts, VERSION, World};

mod trace;

use trace::{layout_of, root};

/// How many times a sample takes a type within itself before the lists, maps and `Option`s
/// within it are left empty.
const DEPTH: usize = 2;

/// What a test that fails tells: the rule that keeps older saves reading.
const RULE: &str = "keep the saves of the layouts before it reading: a new field an Option, or \
    #[serde(default)] where its type's default is the state an older save stands for, else \
    #[serde(default = \"…\")]; a renamed field or variant #[serde(alias = \"…\")]. A deliberate \
    break (a removed variant, a changed type, a new field with no right state for older saves) \
    removes the layouts it cannot read from saves-layouts/ and is named in its pull request";

/// A sample's read with a type of today, which tells where it fails.
type Read = fn(&str) -> Result<(), String>;

/// A save's parts: the name of each one's type in a layout, and its read with today's type.
const PARTS: [(&str, Read); 6] = [
    ("Header", read::<Header>),
    ("Character", read::<Character>),
    ("Hero", read::<Hero>),
    ("SavedScripts", read::<Scripts>),
    ("World", read::<World>),
    ("Live", read::<Live>),
];

/// The parts that a layout of before them lacked, and what a save of it reads them from: the
/// name of that part's type and the read of its sample (#4192).
const OLDER: [(&str, &str, Read); 1] = [("Character", "Hero", read_older_character)];

/// A `hero.ron` of the version 92 or older read as a character, as a load reads one
/// (`Character::older`), its name and class the header's.
fn read_older_character(text: &str) -> Result<(), String> {
    Character::older(text, ("a", crate::game::Class::default()))
        .map(|_| ())
        .map_err(|error| format!("{error:#}"))
}

/// A sample read with today's type `T`: RON's error and the sample's line where it stands.
fn read<T: DeserializeOwned>(text: &str) -> Result<(), String> {
    ron::from_str::<T>(text).map(|_| ()).map_err(|error| {
        let line = text
            .lines()
            .nth(error.span.start.line.saturating_sub(1))
            .unwrap_or_default();
        format!("{} at `{}`", error.code, line.trim())
    })
}

/// The directory of the recorded layouts, a file each named by its version.
fn directory() -> PathBuf {
    opensacred_locate::checkout()
        .join("crates/opensacred-game")
        .join("saves-layouts")
}

/// The layout of every structure that a save holds, traced from their types: each container's
/// fields in order with their formats, each enum's variants.
fn layout() -> Registry {
    layout_of(|trace| {
        root::<Header>(trace)?;
        root::<Character>(trace)?;
        root::<Hero>(trace)?;
        root::<Scripts>(trace)?;
        root::<World>(trace)?;
        root::<Live>(trace)
    })
}

/// A layout's text as its file records it: a RON map of the containers by their names, one a
/// line.
fn text_of(layout: &Registry) -> String {
    let mut text = String::from("{\n");
    for (name, container) in layout {
        let name = ron::to_string(name).expect("a name writes");
        let container = ron::to_string(container).expect("a container writes");
        writeln!(text, "    {name}: {container},").expect("a string takes text");
    }
    text + "}\n"
}

/// Every recorded layout, by its version.
fn recorded() -> BTreeMap<u32, Registry> {
    use rayon::prelude::*;

    let paths: Vec<PathBuf> = fs::read_dir(directory())
        .expect("saves-layouts/ lists")
        .map(|entry| entry.expect("saves-layouts/ lists").path())
        .collect();
    let texts: Vec<(u32, PathBuf, String)> = paths
        .into_par_iter()
        .map(|path| {
            let version = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.parse().ok())
                .unwrap_or_else(|| panic!("{}: not named by a version", path.display()));
            let text = fs::read_to_string(&path).expect("a layout reads");
            (version, path, text)
        })
        .collect();
    texts
        .into_iter()
        .map(|(version, path, text)| {
            let layout = ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (version, layout)
        })
        .collect()
}

/// Pushes every container name referenced by `format` onto `stack`.
fn visit_format<'a>(format: &'a Format, stack: &mut Vec<&'a str>) {
    match format {
        Format::TypeName(name) => stack.push(name.as_str()),
        Format::Option(inner) | Format::Seq(inner) | Format::TupleArray { content: inner, .. } => {
            visit_format(inner, stack)
        }
        Format::Map { key, value } => {
            visit_format(key, stack);
            visit_format(value, stack);
        }
        Format::Tuple(formats) => {
            for item in formats {
                visit_format(item, stack);
            }
        }
        Format::Variable(_)
        | Format::Unit
        | Format::Bool
        | Format::I8
        | Format::I16
        | Format::I32
        | Format::I64
        | Format::I128
        | Format::U8
        | Format::U16
        | Format::U32
        | Format::U64
        | Format::U128
        | Format::F32
        | Format::F64
        | Format::Char
        | Format::Str
        | Format::Bytes => {}
    }
}

/// Pushes every container name referenced by `container` onto `stack`.
fn visit_container<'a>(container: &'a ContainerFormat, stack: &mut Vec<&'a str>) {
    match container {
        ContainerFormat::UnitStruct => {}
        ContainerFormat::NewTypeStruct(format) => visit_format(format, stack),
        ContainerFormat::TupleStruct(formats) => {
            for item in formats {
                visit_format(item, stack);
            }
        }
        ContainerFormat::Struct(fields) => {
            for field in fields {
                visit_format(&field.value, stack);
            }
        }
        ContainerFormat::Enum(variants) => {
            for variant in variants.values() {
                match &variant.value {
                    VariantFormat::Variable(_) | VariantFormat::Unit => {}
                    VariantFormat::NewType(format) => visit_format(format, stack),
                    VariantFormat::Tuple(formats) => {
                        for item in formats {
                            visit_format(item, stack);
                        }
                    }
                    VariantFormat::Struct(fields) => {
                        for field in fields {
                            visit_format(&field.value, stack);
                        }
                    }
                }
            }
        }
    }
}

/// Every container name reachable from `root` in `layout`, sorted by name.
fn reachable<'a>(layout: &'a Registry, root: &'a str) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(name) = stack.pop() {
        if !seen.insert(name) {
            continue;
        }
        if let Some(container) = layout.get(name) {
            visit_container(container, &mut stack);
        }
    }
    seen
}

/// The most variants of any enum among `names` in `layout` (at least 1).
fn most_variants(layout: &Registry, names: &BTreeSet<&str>) -> usize {
    names
        .iter()
        .filter_map(|name| layout.get(*name))
        .map(|container| match container {
            ContainerFormat::Enum(variants) => variants.len(),
            _ => 1,
        })
        .max()
        .unwrap_or(1)
}

/// One sample of `name` from `layout`, with each reachable enum taking its `variant`-th variant.
fn sample_one(layout: &Registry, name: &str, variant: usize) -> String {
    let mut out = String::new();
    let mut sampler = Sampler {
        layout,
        variant,
        within: Vec::new(),
    };
    assert!(sampler.container(name, &mut out), "{name}: no sample of it");
    out
}

/// The samples of a layout's container `name`, made of the layout alone: one for each variant of
/// the enum of the most variants reachable from `name`, in which each enum takes its variant of
/// that number, counted round its variants.
fn samples(layout: &Registry, name: &str) -> Vec<String> {
    let names = reachable(layout, name);
    let most = most_variants(layout, &names);
    (0..most)
        .map(|variant| sample_one(layout, name, variant))
        .collect()
}

/// A sample of a layout's values in RON, as a save writes them: every list and map with an
/// element, every `Option` `Some`, each enum's variant [`Sampler::variant`], every number 1 and
/// every string `"a"`, each field of a structure on a line of its own. A type within itself
/// [`DEPTH`] times makes none, so that the lists, maps and `Option`s about it are left empty,
/// and an enum takes the next variant that makes one.
struct Sampler<'a> {
    /// The layout supplying container definitions for referenced type names.
    layout: &'a Registry,
    /// The variant offset selected for each reachable enum.
    variant: usize,
    /// The types being made, outermost first.
    within: Vec<&'a str>,
}

impl<'a> Sampler<'a> {
    fn format(&mut self, format: &'a Format, out: &mut String) -> bool {
        match format {
            Format::Variable(_) => return false,
            Format::TypeName(name) => return self.container(name, out),
            Format::Unit => out.push_str("()"),
            Format::Bool => out.push_str("true"),
            Format::I8
            | Format::I16
            | Format::I32
            | Format::I64
            | Format::I128
            | Format::U8
            | Format::U16
            | Format::U32
            | Format::U64
            | Format::U128 => out.push('1'),
            Format::F32 | Format::F64 => out.push_str("1.0"),
            Format::Char => out.push_str("'a'"),
            Format::Str => out.push_str("\"a\""),
            Format::Bytes => out.push_str("b\"a\""),
            Format::Option(inner) => {
                let start = out.len();
                out.push_str("Some(");
                if self.format(inner, out) {
                    out.push(')');
                } else {
                    out.truncate(start);
                    out.push_str("None");
                }
            }
            Format::Seq(inner) => {
                out.push('[');
                let inner_start = out.len();
                if !self.format(inner, out) {
                    out.truncate(inner_start);
                }
                out.push(']');
            }
            Format::Map { key, value } => {
                out.push('{');
                let inner_start = out.len();
                if self.format(key, out) {
                    out.push_str(": ");
                    if !self.format(value, out) {
                        out.truncate(inner_start);
                    }
                } else {
                    out.truncate(inner_start);
                }
                out.push('}');
            }
            Format::Tuple(formats) => {
                let start = out.len();
                out.push('(');
                if !self.all(formats, out) {
                    out.truncate(start);
                    return false;
                }
                out.push(')');
            }
            Format::TupleArray { content, size } => {
                let start = out.len();
                out.push('(');
                if *size > 0 {
                    let item_start = out.len();
                    if !self.format(content, out) {
                        out.truncate(start);
                        return false;
                    }
                    let item_end = out.len();
                    for _ in 1..*size {
                        out.push_str(", ");
                        out.extend_from_within(item_start..item_end);
                    }
                } else {
                    let mut probe = String::new();
                    if !self.format(content, &mut probe) {
                        out.truncate(start);
                        return false;
                    }
                }
                out.push(')');
            }
        }
        true
    }

    fn all(&mut self, formats: &'a [Format], out: &mut String) -> bool {
        let start = out.len();
        for (index, format) in formats.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            if !self.format(format, out) {
                out.truncate(start);
                return false;
            }
        }
        true
    }

    fn fields(&mut self, fields: &'a [Named<Format>], out: &mut String) -> bool {
        let start = out.len();
        out.push_str("(\n");
        for field in fields {
            out.push_str(&field.name);
            out.push_str(": ");
            if !self.format(&field.value, out) {
                out.truncate(start);
                return false;
            }
            out.push_str(",\n");
        }
        out.push(')');
        true
    }

    fn container(&mut self, name: &'a str, out: &mut String) -> bool {
        if self.within.iter().filter(|within| **within == name).count() >= DEPTH {
            return false;
        }
        let container = self
            .layout
            .get(name)
            .unwrap_or_else(|| panic!("{name}: not in the layout"));
        let start = out.len();
        self.within.push(name);
        let ok = match container {
            ContainerFormat::UnitStruct => {
                out.push_str("()");
                true
            }
            ContainerFormat::NewTypeStruct(format) => {
                out.push('(');
                let ok = self.format(format, out);
                if ok {
                    out.push(')');
                }
                ok
            }
            ContainerFormat::TupleStruct(formats) => {
                out.push('(');
                let ok = self.all(formats, out);
                if ok {
                    out.push(')');
                }
                ok
            }
            ContainerFormat::Struct(fields) => self.fields(fields, out),
            ContainerFormat::Enum(variants) => self.enumerated(variants, out),
        };
        self.within.pop();
        if !ok {
            out.truncate(start);
        }
        ok
    }

    fn enumerated(
        &mut self,
        variants: &'a BTreeMap<u32, Named<VariantFormat>>,
        out: &mut String,
    ) -> bool {
        let variants: Vec<&Named<VariantFormat>> = variants.values().collect();
        let start = out.len();
        for step in 0..variants.len() {
            let variant = variants[(self.variant + step) % variants.len()];
            out.push_str(&variant.name);
            let ok = match &variant.value {
                VariantFormat::Variable(_) => false,
                VariantFormat::Unit => true,
                VariantFormat::NewType(format) => {
                    out.push('(');
                    let ok = self.format(format, out);
                    if ok {
                        out.push(')');
                    }
                    ok
                }
                VariantFormat::Tuple(formats) => {
                    out.push('(');
                    let ok = self.all(formats, out);
                    if ok {
                        out.push(')');
                    }
                    ok
                }
                VariantFormat::Struct(fields) => self.fields(fields, out),
            };
            if ok {
                return true;
            }
            out.truncate(start);
        }
        false
    }
}

/// The samples of every recorded layout that do not read with today's types: the version, the
/// part, the sample's number and the error.
fn unread(layouts: &BTreeMap<u32, Registry>) -> Vec<String> {
    let readers: Vec<Read> = PARTS
        .iter()
        .map(|(_, read)| *read)
        .chain(OLDER.iter().map(|(.., read)| *read))
        .collect();
    unread_with(layouts, &readers, |layout| {
        let older = OLDER
            .into_iter()
            .enumerate()
            .filter(|(_, (part, ..))| !layout.contains_key(*part))
            .map(|(i, (part, from, _))| (from, PARTS.len() + i, format!("{part} of its {from}")));
        let parts = PARTS
            .into_iter()
            .enumerate()
            .filter(|(_, (part, _))| layout.contains_key(*part))
            .map(|(i, (part, _))| (part, i, part.to_owned()));
        parts.chain(older).collect()
    })
}

/// Checks every `(part, reader, label)` produced by `parts_for` across `layouts`, deduplicating
/// identical reachable type subgraphs before generating samples and generating and deserializing
/// samples in parallel.
fn unread_with<'a>(
    layouts: &'a BTreeMap<u32, Registry>,
    readers: &[Read],
    parts_for: impl Fn(&'a Registry) -> Vec<(&'a str, usize, String)>,
) -> Vec<String> {
    use std::collections::HashMap;

    use rayon::prelude::*;

    struct UniquePart<'a> {
        /// Index into `readers` that deserializes samples of this part.
        reader: usize,
        /// Root container name sampled from `layout`.
        part: &'a str,
        /// Layout holding the reachable container definitions.
        layout: &'a Registry,
        /// Reachable container definitions keyed by name, used to deduplicate across versions.
        subgraph: Vec<(&'a str, Option<&'a ContainerFormat>)>,
        /// Number of variant samples needed to cover every reachable enum.
        most: usize,
    }

    struct VersionPart {
        /// Save layout version number.
        version: u32,
        /// Human-readable part label for error messages.
        what: String,
        /// Index into `unique_parts`.
        group: usize,
    }

    let mut unique_parts: Vec<UniquePart<'a>> = Vec::new();
    let mut by_part: HashMap<(usize, &'a str), Vec<usize>> = HashMap::new();
    let mut version_parts: Vec<VersionPart> = Vec::new();

    for (&version, layout) in layouts {
        for (part, reader, what) in parts_for(layout) {
            let names = reachable(layout, part);
            let subgraph: Vec<(&'a str, Option<&'a ContainerFormat>)> =
                names.iter().map(|&name| (name, layout.get(name))).collect();
            let bucket = by_part.entry((reader, part)).or_default();
            let group = if let Some(&existing) = bucket
                .iter()
                .find(|&&index| unique_parts[index].subgraph == subgraph)
            {
                existing
            } else {
                let most = most_variants(layout, &names);
                let index = unique_parts.len();
                unique_parts.push(UniquePart {
                    reader,
                    part,
                    layout,
                    subgraph,
                    most,
                });
                bucket.push(index);
                index
            };
            version_parts.push(VersionPart {
                version,
                what,
                group,
            });
        }
    }

    // Generate samples for every distinct `(part, reachable_subgraph, variant)`.
    // `serde_reflection::Format` holds `Rc<RefCell<_>>` and is not `Sync`, so generation runs on
    // this thread into a reusable buffer per sample before parallel deserialization.
    let group_samples: Vec<Vec<String>> = unique_parts
        .iter()
        .map(|part| {
            (0..part.most)
                .map(|variant| sample_one(part.layout, part.part, variant))
                .collect()
        })
        .collect();

    // Deduplicate identical `(reader, sample)` strings across groups and deserialize in parallel.
    let unique_samples: Vec<(usize, &str)> = unique_parts
        .iter()
        .enumerate()
        .flat_map(|(group, part)| {
            group_samples[group]
                .iter()
                .map(move |sample| (part.reader, sample.as_str()))
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let results: HashMap<(usize, &str), Option<String>> = unique_samples
        .into_par_iter()
        .map(|(reader, sample)| ((reader, sample), (readers[reader])(sample).err()))
        .collect();

    version_parts
        .iter()
        .flat_map(|entry| {
            let reader = unique_parts[entry.group].reader;
            group_samples[entry.group]
                .iter()
                .enumerate()
                .filter_map(|(number, sample)| {
                    let error = results
                        .get(&(reader, sample.as_str()))
                        .and_then(Option::as_ref)?;
                    Some(format!(
                        "{}.ron's {}, sample {}: {error}",
                        entry.version, entry.what, number
                    ))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn the_saves_layout_is_recorded_for_its_version() {
    let layout = layout();
    if std::env::var_os("UPDATE_SAVES_LAYOUT").is_some() {
        fs::write(directory().join(format!("{VERSION}.ron")), text_of(&layout))
            .expect("saves-layouts/ takes the layout");
    }
    let layouts = recorded();
    let newest = layouts.keys().next_back().copied();
    assert_eq!(
        newest,
        Some(VERSION),
        "saves-layouts/ holds no layout of a version later than VERSION, and holds its own"
    );
    let differ: BTreeSet<&String> = layout
        .keys()
        .chain(layouts[&VERSION].keys())
        .filter(|name| layout.get(*name) != layouts[&VERSION].get(*name))
        .collect();
    assert!(
        differ.is_empty(),
        "the saved structures {differ:?} differ from saves-layouts/{VERSION}.ron: {RULE}; then raise \
         VERSION and record its layout with UPDATE_SAVES_LAYOUT=1 (only the layout written again, \
         the version kept, where nothing but a type's name changed, which a save's text holds not)"
    );
}

#[test]
fn every_recorded_layouts_samples_read_with_todays_types() {
    let layouts = recorded();
    assert!(
        layouts.contains_key(&VERSION),
        "saves-layouts/ holds VERSION's layout"
    );
    let unread = unread(&layouts);
    assert!(
        unread.is_empty(),
        "a save of a recorded layout would not load: {RULE}.\n{}",
        unread.join("\n")
    );
}

/// The samples of a layout that one type traced, read with another: the test of the guard
/// itself, on the mistakes that it catches and the changes that it lets pass.
#[expect(
    dead_code,
    reason = "the guard's types are read by serde alone: the tests tell which of them read"
)]
mod guard {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Save {
        count: u32,
        kind: Kind,
        items: Vec<Item>,
        best: Option<Item>,
        tree: Tree,
    }

    #[derive(Deserialize)]
    enum Kind {
        Plain,
        Rich(u8),
        Grand { level: u32 },
    }

    #[derive(Deserialize)]
    struct Item {
        name: String,
        at: [f32; 2],
    }

    /// A type within itself, which the samples leave empty at their depth.
    #[derive(Deserialize)]
    struct Tree {
        children: Vec<Tree>,
        parent: Option<Box<Tree>>,
    }

    /// The layout of [`Save`].
    fn traced() -> Registry {
        layout_of(root::<Save>)
    }

    /// The samples of [`Save`]'s layout read with `T`.
    fn reads<T: DeserializeOwned>() -> Result<(), String> {
        samples(&traced(), "Save")
            .iter()
            .try_for_each(|sample| read::<T>(sample))
    }

    #[test]
    fn the_same_types_read_their_samples_every_variant_among_them() {
        let layout = traced();
        let samples = samples(&layout, "Save");
        assert_eq!(samples.len(), 3);
        for variant in [
            "kind: Plain,",
            "kind: Rich(1),",
            "kind: Grand(\nlevel: 1,\n),",
        ] {
            assert!(
                samples.iter().any(|sample| sample.contains(variant)),
                "{variant}"
            );
        }
        assert_eq!(reads::<Save>(), Ok(()));
        // The text recorded reads back as the layout.
        let back: Registry = ron::from_str(&text_of(&layout)).unwrap();
        assert_eq!(back, layout);
    }

    #[test]
    fn a_field_added_reads_older_saves_as_an_option_or_with_a_default() {
        fn one() -> f32 {
            1.0
        }
        #[derive(Deserialize)]
        struct Added {
            count: u32,
            extra: Option<u32>,
            #[serde(default)]
            more: Vec<u32>,
            #[serde(default = "one")]
            zoom: f32,
        }
        assert_eq!(reads::<Added>(), Ok(()));
        #[derive(Deserialize)]
        struct Required {
            count: u32,
            extra: u32,
        }
        let error = reads::<Required>().unwrap_err();
        assert!(error.contains("`extra`"), "{error}");
    }

    #[test]
    fn a_renamed_field_reads_older_saves_by_its_alias_alone() {
        #[derive(Deserialize)]
        struct Aliased {
            #[serde(alias = "count")]
            number: u32,
        }
        assert_eq!(reads::<Aliased>(), Ok(()));
        #[derive(Deserialize)]
        struct Renamed {
            number: u32,
        }
        let error = reads::<Renamed>().unwrap_err();
        assert!(error.contains("`number`"), "{error}");
    }

    #[test]
    fn a_removed_field_is_passed_over_and_a_changed_type_is_refused_by_its_line() {
        #[derive(Deserialize)]
        struct Removed {
            items: Vec<Item>,
        }
        assert_eq!(reads::<Removed>(), Ok(()));
        #[derive(Deserialize)]
        struct Retyped {
            count: String,
        }
        let error = reads::<Retyped>().unwrap_err();
        assert!(error.contains("`count: 1,`"), "{error}");
    }

    #[test]
    fn a_removed_variant_is_refused_by_its_name_and_an_added_one_reads() {
        #[derive(Deserialize)]
        enum Fewer {
            Plain,
            Rich(u8),
        }
        #[derive(Deserialize)]
        struct Removed {
            kind: Fewer,
        }
        let error = reads::<Removed>().unwrap_err();
        assert!(error.contains("`Grand`"), "{error}");
        #[derive(Deserialize)]
        enum More {
            Plain,
            Rich(u8),
            Grand { level: u32 },
            New,
        }
        #[derive(Deserialize)]
        struct Added {
            kind: More,
        }
        assert_eq!(reads::<Added>(), Ok(()));
    }

    #[test]
    fn unrelated_enums_do_not_multiply_samples_and_shared_subgraphs_report_every_version() {
        #[derive(Deserialize)]
        enum BigOther {
            A,
            B,
            C,
            D,
            E,
            F,
            G,
            H,
        }
        #[derive(Deserialize)]
        struct Other {
            big: BigOther,
        }
        let combined = layout_of(|trace| {
            root::<Save>(trace)?;
            root::<Other>(trace)
        });
        assert_eq!(samples(&combined, "Save").len(), 3);
        assert_eq!(samples(&combined, "Other").len(), 8);

        #[derive(Deserialize)]
        struct Broken {
            count: String,
        }
        let layouts = BTreeMap::from([(10, combined.clone()), (11, combined)]);
        let readers: [Read; 1] = [read::<Broken>];
        let errors = unread_with(&layouts, &readers, |_| vec![("Save", 0, "Save".to_owned())]);
        assert_eq!(errors.len(), 6, "{errors:?}");
        assert!(
            errors
                .iter()
                .any(|e| e.starts_with("10.ron's Save, sample 0:"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.starts_with("11.ron's Save, sample 2:"))
        );
    }
}
