//! The stand of the animations (#5748): the bare game that it stands in ([`Stand`], #5763), with
//! no script, sector, music or interface, held still on a backdrop of its own, the hero hidden at
//! its centre; and a creature type's clips listed from its model's file, each with its slots, its
//! length and its motion's own factor of speed ([`list`], [`Listing`]), which the command
//! `stage list` prints with no game played.

use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use serde_json::{Value, json};

use crate::cinema::Look;
use crate::daynight::Clock;
use crate::frame::{Playing, Step};
use crate::game::{AppState, NewGame, Request};
use crate::hero::Body;
use crate::motions;
use crate::pause::{Play, Still};
use crate::sectors::Shared;

/// The stand's backdrop, the colour that the camera clears its frame to while it stands.
pub const BACKDROP: Color = Color::srgb(0.3, 0.3, 0.3);

/// The camera's zoom on the stand, the game's at its start.
pub const ZOOM: f32 = 1.0;

/// The hour of the stand's clock, noon, whose light stands still.
const NOON: u32 = 12;

/// The bare game that the stand stands in while it is played (#5763): its game's
/// [`NewGame::bare`], held by the pause, and the backdrop's colour that it took the place of.
#[derive(Resource)]
pub struct Stand {
    /// The camera's clear colour before the stand's [`BACKDROP`], given back as the game ends.
    backdrop: Color,
}

/// The game that the command `stage` starts: the class's hero in a bare game, at noon and at the
/// stand's [`ZOOM`].
pub fn bare_game() -> NewGame {
    NewGame {
        bare: true,
        time: Some(Clock::at(NOON, 0)),
        zoom: Some(ZOOM),
        ..default()
    }
}

/// Sets the stand up as its bare game begins: its backdrop, and the world held still by the
/// pause without its menu, as `pause on` holds it.
fn begin(
    mut commands: Commands,
    request: Res<Request>,
    mut clear: ResMut<ClearColor>,
    mut still: ResMut<Still>,
    mut play: ResMut<NextState<Play>>,
) {
    if !request.0.bare {
        return;
    }
    commands.insert_resource(Stand { backdrop: clear.0 });
    clear.0 = BACKDROP;
    still.0 = true;
    play.set(Play::Paused);
}

/// Holds the stand's look at each frame: the interface hidden with no bars, as the cinema hides
/// it, and the hero hidden at the stand's centre, where the camera looks.
fn hold(look: Option<ResMut<Look>>, mut bodies: Query<&mut Visibility, With<Body>>) {
    if let Some(mut look) = look
        && !look.shown()
    {
        look.hold();
    }
    for mut visibility in &mut bodies {
        visibility.set_if_neq(Visibility::Hidden);
    }
}

/// Takes the stand down as its game ends: the backdrop's colour given back, and the system's
/// cursor shown again, which `held` hides while the stand stands.
fn end(
    mut commands: Commands,
    stand: Option<Res<Stand>>,
    mut clear: ResMut<ClearColor>,
    mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Some(stand) = stand else {
        return;
    };
    clear.0 = stand.backdrop;
    commands.remove_resource::<Stand>();
    for mut cursor in &mut cursors {
        cursor.visible = true;
    }
}

/// The stand of the animations.
pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), begin)
            .add_systems(OnExit(AppState::InGame), end)
            .add_systems(
                Update,
                hold.after(Step::Shadows)
                    .in_set(Playing)
                    .run_if(resource_exists::<Stand>),
            );
    }
}

/// A creature type's clips, as `stage list` gives them ([`list`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    /// The creature type.
    pub creature: u32,
    /// Its model's file, as the assets name it.
    pub model: String,
    /// Its model's clips, by their lowest slot, then their names, a clip without a slot last.
    pub clips: Vec<Listed>,
}

/// A clip of a [`Listing`].
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// The clip: its name, its slots and its length.
    pub clip: motions::Clip,
    /// Its motion's own factor of its speed, as `tables/motions.ron` gives it
    /// ([`motions::Factors::of_motions`]), 1 where none applies.
    pub factor: f32,
}

impl Listing {
    /// The listing of `clips` of the model `model` of the type `creature`, their factors by
    /// `factors`, ordered.
    fn of(
        creature: u32,
        model: String,
        clips: Vec<motions::Clip>,
        factors: &std::collections::HashMap<String, f32>,
    ) -> Self {
        let mut clips: Vec<Listed> = clips
            .into_iter()
            .map(|clip| Listed {
                factor: factors.get(&clip.name).copied().unwrap_or(1.0),
                clip,
            })
            .collect();
        clips.sort_by(|a, b| {
            let lowest = |listed: &Listed| listed.clip.slots.iter().min().copied();
            match (lowest(a), lowest(b)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
            .then_with(|| a.clip.name.cmp(&b.clip.name))
        });
        Self {
            creature,
            model,
            clips,
        }
    }

    /// The listing's lines: a head of the type, its model and its clips' count, then a line a
    /// clip of its name, its slots, its length in seconds and its factor where it is not 1.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "creature {}: {}, {} clips",
            self.creature,
            self.model,
            self.clips.len()
        )];
        for listed in &self.clips {
            let slots: Vec<String> = listed.clip.slots.iter().map(u16::to_string).collect();
            let mut line = format!(
                "  {}  slots {}  {:.2} s",
                listed.clip.name,
                if slots.is_empty() {
                    "none".to_owned()
                } else {
                    slots.join(" ")
                },
                listed.clip.length
            );
            if listed.factor != 1.0 {
                line.push_str(&format!("  factor {:.2}", listed.factor));
            }
            lines.push(line);
        }
        lines
    }

    /// The listing as the format `json` gives it: `creature`, `model` and `clips`, each of `name`,
    /// `slots`, `length` in seconds and `factor`, unrounded.
    pub fn json(&self) -> Value {
        json!({
            "creature": self.creature,
            "model": self.model,
            "clips": self
                .clips
                .iter()
                .map(|listed| json!({
                    "name": listed.clip.name,
                    "slots": listed.clip.slots,
                    "length": listed.clip.length,
                    "factor": listed.factor,
                }))
                .collect::<Vec<_>>(),
        })
    }
}

/// The clips of the creature type `creature`: its record of the items' table, whose name is its
/// model's (`npcs::model_files`), that model's clips ([`motions::clips`]), and their motions'
/// factors of `tables/motions.ron`. An error where the type is no creature's or has no model.
pub fn list(data: &Shared, creature: u32) -> Result<Listing, String> {
    let error = |e: anyhow::Error| format!("{e:#}");
    if !data
        .tables
        .creatures()
        .map_err(error)?
        .iter()
        .any(|record| record.id == creature)
    {
        return Err(format!("no creature type {creature}"));
    }
    let items = data.tables.items().map_err(error)?;
    let item = items
        .iter()
        .find(|item| item.slot == creature)
        .ok_or_else(|| format!("the creature type {creature} has no item's record"))?;
    let models = crate::npcs::model_files(&data.assets).map_err(error)?;
    let model = models
        .get(&item.name.to_ascii_uppercase())
        .ok_or_else(|| format!("the creature type {creature} has no model"))?;
    let clips = motions::clips(&data.assets.join(model)).map_err(error)?;
    let factors = motions::Factors::of_motions(data.tables.motions().map_err(error)?);
    Ok(Listing::of(creature, model.clone(), clips, &factors))
}

#[cfg(test)]
mod tests;
