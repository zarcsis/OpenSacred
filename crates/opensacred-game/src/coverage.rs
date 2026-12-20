//! The coverage of the content run (#5476, #5756): the ids of each [`Category`] that have run
//! since `coverage on`, read from the events' channel (`events`), beside every id of it that the
//! assets' tables name, less those excluded with their reasons ([`EXCLUSIONS`]); the command
//! `coverage` reports them ([`Report`]). Off by default: nothing counts before `coverage on`.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::events::{Events, Kind};
use crate::game::Data;

/// The content that cannot be reached, a [`Excluded`] each, which the report counts apart.
const EXCLUSIONS: &str = include_str!("../coverage-exclusions.ron");

/// The kinds of the events' channel that the categories read.
const READ: [Kind; 2] = [Kind::Fight, Kind::Streaming];

/// A kind of content that the coverage counts.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    /// The creature types killed, by the type of `tables/creatures.ron` (`fight`'s `death`).
    Creatures,
    /// The sectors spawned, `X,Y` (`streaming`'s `spawned`).
    Sectors,
}

impl Category {
    /// Every category, in the report's order.
    pub const ALL: [Category; 2] = [Category::Creatures, Category::Sectors];

    /// Its name, as the report and the exclusions give it.
    pub fn name(self) -> &'static str {
        match self {
            Category::Creatures => "creatures",
            Category::Sectors => "sectors",
        }
    }

    /// The id that `event` tells has run, if it is of this category.
    fn of(self, event: &crate::events::Event) -> Option<String> {
        match (self, event.kind, event.name) {
            (Category::Creatures, Kind::Fight, "death") => {
                event.fields.get("type").map(Value::to_string)
            }
            (Category::Sectors, Kind::Streaming, "spawned") => {
                let sector = event.fields.get("sector")?.as_array()?;
                Some(format!("{},{}", sector.first()?, sector.get(1)?))
            }
            _ => None,
        }
    }
}

/// A content excluded from the coverage, with the reason it cannot be reached.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Excluded {
    /// Its category.
    pub category: Category,
    /// Its id, as the report names it.
    pub id: String,
    /// Why it cannot be reached.
    pub reason: String,
}

/// The exclusions of [`EXCLUSIONS`].
fn exclusions() -> Result<Vec<Excluded>, String> {
    ron::from_str(EXCLUSIONS).map_err(|e| format!("coverage-exclusions.ron: {e}"))
}

/// The counting: whether it is on, the ids run by category, and the number of the next event it
/// reads.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Coverage {
    /// Whether it counts.
    pub on: bool,
    /// The ids run, by category.
    pub run: BTreeMap<Category, BTreeSet<String>>,
    /// The number of the next event of the channel to read.
    next: u64,
}

impl Coverage {
    /// Starts counting, the channel taking the kinds the categories read, from its next event;
    /// or stops, keeping the counts.
    pub fn turn(&mut self, on: bool, events: &mut Events) {
        if on && !self.on {
            events.turn(&READ, true);
            self.next = events.last() + 1;
        }
        self.on = on;
    }

    /// Counts the ids that the channel's events since the last read tell have run.
    pub fn read(&mut self, events: &Events) {
        for event in events.since(self.next, &READ) {
            for category in Category::ALL {
                if let Some(id) = category.of(event) {
                    self.run.entry(category).or_default().insert(id);
                }
            }
        }
        self.next = events.last() + 1;
    }
}

/// Every id of each category that the assets' tables name: the denominators.
fn every(data: &Data) -> Result<BTreeMap<Category, BTreeSet<String>>, String> {
    let creatures = data
        .0
        .tables
        .creatures()
        .map_err(|e| format!("{e:#}"))?
        .iter()
        .map(|creature| creature.id.to_string())
        .collect();
    let sectors = data
        .0
        .world
        .sectors
        .iter()
        .map(|sector| format!("{},{}", sector.x, sector.y))
        .collect();
    Ok(BTreeMap::from([
        (Category::Creatures, creatures),
        (Category::Sectors, sectors),
    ]))
}

/// A category's lines of the report: what of it has run, of how many, and what has not.
#[derive(Clone, Debug, PartialEq)]
pub struct Counted {
    /// The category.
    pub category: Category,
    /// The ids run, of those it names.
    pub run: BTreeSet<String>,
    /// Every id it names, less those excluded.
    pub all: BTreeSet<String>,
    /// Those excluded, with their reasons.
    pub excluded: Vec<Excluded>,
}

impl Counted {
    /// The ids not run, in their numbers' order ([`ordered`]).
    pub fn not_run(&self) -> Vec<&String> {
        ordered(self.all.difference(&self.run))
    }
}

/// `ids` in their numbers' order: each split at its commas, its parts compared as numbers where
/// they are, so that `9` comes before `10` and `2,9` before `2,10`.
fn ordered<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut ids: Vec<&String> = ids.collect();
    ids.sort_by_cached_key(|id| {
        id.split(',')
            .map(|part| part.parse::<u64>().map_err(|_| part.to_owned()))
            .collect::<Vec<_>>()
    });
    ids
}

/// The command `coverage`'s report, a [`Counted`] a category.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Whether it counts.
    pub on: bool,
    /// Each category's counts.
    pub categories: Vec<Counted>,
}

impl Report {
    /// The report of `coverage` against `every` id of each category, less `excluded`.
    pub fn of(
        coverage: &Coverage,
        every: &BTreeMap<Category, BTreeSet<String>>,
        excluded: &[Excluded],
    ) -> Self {
        let categories = Category::ALL
            .into_iter()
            .map(|category| {
                let excluded: Vec<Excluded> = excluded
                    .iter()
                    .filter(|excluded| excluded.category == category)
                    .cloned()
                    .collect();
                let all: BTreeSet<String> = every
                    .get(&category)
                    .into_iter()
                    .flatten()
                    .filter(|id| !excluded.iter().any(|excluded| &excluded.id == *id))
                    .cloned()
                    .collect();
                let run = coverage
                    .run
                    .get(&category)
                    .into_iter()
                    .flatten()
                    .filter(|id| all.contains(*id))
                    .cloned()
                    .collect();
                Counted {
                    category,
                    run,
                    all,
                    excluded,
                }
            })
            .collect();
        Self {
            on: coverage.on,
            categories,
        }
    }

    /// Its lines: whether it counts, then each category's `run / all` and its excluded, and the
    /// ids not run.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![if self.on {
            "coverage on".to_owned()
        } else {
            "coverage off".to_owned()
        }];
        for counted in &self.categories {
            lines.push(format!(
                "{}: {} / {} run, {} excluded",
                counted.category.name(),
                counted.run.len(),
                counted.all.len(),
                counted.excluded.len()
            ));
            let not_run: Vec<&str> = counted.not_run().into_iter().map(String::as_str).collect();
            if !not_run.is_empty() {
                lines.push(format!("  not run: {}", not_run.join(" ")));
            }
        }
        lines
    }

    /// Its JSON, of the values of its lines ([`Self::lines`]).
    pub fn json(&self) -> Value {
        let categories: Vec<Value> = self
            .categories
            .iter()
            .map(|counted| {
                json!({
                    "category": counted.category.name(),
                    "run": ordered(counted.run.iter()),
                    "all": counted.all.len(),
                    "not_run": counted.not_run(),
                    "excluded": counted.excluded.iter().map(|excluded| json!({
                        "id": excluded.id,
                        "reason": excluded.reason,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({ "on": self.on, "categories": categories })
    }
}

/// The command `coverage`: turns the counting on or off where `on` is given, then reports it.
pub fn command(world: &mut World, on: Option<bool>) -> Result<Report, String> {
    if let Some(on) = on {
        world.resource_scope(|world, mut coverage: Mut<Coverage>| {
            let mut events = world
                .get_resource_mut::<Events>()
                .ok_or("no channel of events")?;
            coverage.turn(on, &mut events);
            Ok::<_, String>(())
        })?;
    }
    let data = world
        .get_resource::<Data>()
        .ok_or("the assets are not read yet")?;
    let every = every(data)?;
    Ok(Report::of(
        world.resource::<Coverage>(),
        &every,
        &exclusions()?,
    ))
}

/// Counts what the channel's events of the frame tell has run, while the counting is on.
fn count(mut coverage: ResMut<Coverage>, events: Option<Res<Events>>) {
    if let Some(events) = events {
        coverage.read(&events);
    }
}

/// The coverage's counting.
pub struct CoveragePlugin;

impl Plugin for CoveragePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Coverage>().add_systems(
            Last,
            count
                .after(crate::events::Recorded)
                .run_if(|coverage: Res<Coverage>| coverage.on),
        );
    }
}

#[cfg(test)]
mod tests;
