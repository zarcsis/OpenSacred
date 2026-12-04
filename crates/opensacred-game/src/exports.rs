//! The heroes' exports (#2551, a part of #2358; docs/re/underworld.md, "When the original writes
//! one"): a hero of a game written to one of the choice's eight slots, `heroes/hero%02d.hero`
//! beside the saves, in the game's own format (PLAN.md, ADR-08) in place of the original's
//! `Save\Hero%.2d.pax`: a ZIP of RON parts as a save is (#4095), its summary, which the choices'
//! pedestals read alone, and the hero as a save keeps it, whose character a game started with it
//! takes again. The console's
//! `export SLOT` writes one, and so does the menu over a game's Export through the choice in its
//! export mode (`choice`, #2554), whose Delete erases one (#2552).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use opensacred_data::archive::Archive;
use serde::{Deserialize, Serialize};

use crate::game::Class;
use crate::saves::{self, Hero};

/// The exports' directory beside the saves', the files' extension, and the slots of the
/// choice's pedestals.
const DIRECTORY: &str = "heroes";
const EXTENSION: &str = "hero";
pub const SLOTS: u8 = 8;
/// An exported hero's entries (#4095): its summary and the hero.
const SUMMARY: &str = "summary.ron";
const HERO: &str = "hero.ron";

/// What the choices' pedestals show of an exported hero (the original's summary `0xC3`, docs/02
/// §9): the version of the saves it was written by, a record that refuses nothing (#4095), its
/// name, class and level, the items in its
/// equipment's slots by the slots, what its figure wears (`0x6F4E60`), its wins of each
/// difficulty (#2464), which the choice offers the difficulties by (`0x6F4F20`), and its hardcore
/// mode, which the game does not have.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Summary {
    pub version: u32,
    pub name: String,
    pub class: Class,
    pub level: u32,
    pub equipment: Vec<(u8, u32)>,
    pub wins: [u8; 5],
    pub hardcore: bool,
}

/// The exports' directory: `heroes/` beside the saves' directory.
pub fn directory(world: &bevy::prelude::World) -> Option<PathBuf> {
    directory_of(world.get_resource::<crate::settings::SettingsFile>())
}

/// [`directory`] of the settings' file `settings`.
pub fn directory_of(settings: Option<&crate::settings::SettingsFile>) -> Option<PathBuf> {
    saves::directory(settings).and_then(|saves| saves.parent().map(|dir| dir.join(DIRECTORY)))
}

/// Erases the exported hero of the slot `slot` (`0x7F0CB0` with the slot + 1: its file's
/// attributes made normal and the file deleted, #2552).
pub fn erase(dir: &Path, slot: u8) -> Result<()> {
    let path = file(dir, slot);
    fs::remove_file(&path).with_context(|| format!("erasing {}", path.display()))
}

/// The file of the slot `slot` (`Save\Hero%.2d.pax`'s format, `0x95E4D4`).
pub fn file(dir: &Path, slot: u8) -> PathBuf {
    dir.join(format!("hero{slot:02}.{EXTENSION}"))
}

/// Writes the hero of the game in `world` to the slot `slot`, over what it held (the original's
/// action 6, `0x70E502`, after `UI_MSG_OVERWRITE_CHAR` on a taken slot): its summary and the
/// hero as a save keeps it.
pub fn export(world: &mut bevy::prelude::World, slot: u8) -> Result<PathBuf> {
    ensure!(slot < SLOTS, "a hero's slot is 0 to {}", SLOTS - 1);
    let dir = directory(world).context("no directory for the heroes")?;
    // Its effects go with no sources: an import puts none back.
    let (header, hero) = saves::gather(world, "export", &mut crate::names::Refs::default())?;
    let wins = world
        .get_resource::<crate::statistics::Wins>()
        .copied()
        .unwrap_or_default();
    let summary = Summary {
        version: saves::VERSION,
        name: header.hero,
        class: header.class,
        level: header.level,
        equipment: hero.pack.equipment(),
        wins: wins.0,
        hardcore: false,
    };
    let path = file(&dir, slot);
    write(&path, &summary, &hero)?;
    Ok(path)
}

/// Writes `summary` and `hero` at `path` (#4095), the summary first, which a pedestal reads
/// alone.
fn write(path: &Path, summary: &Summary, hero: &Hero) -> Result<()> {
    let summary = saves::text_of(summary).context("writing the summary")?;
    let hero = saves::text_of(hero).context("writing the hero")?;
    saves::write_parts(
        path,
        &[(SUMMARY, summary.as_bytes()), (HERO, hero.as_bytes())],
    )
}

/// The exported hero's archive at `path`.
fn archive(path: &Path) -> Result<Archive> {
    Archive::open(path).with_context(|| format!("reading {}", path.display()))
}

/// The summary of the exported hero at `path`, read alone (#4095), of whatever version of the
/// saves.
fn summary_of(path: &Path) -> Result<Summary> {
    saves::part_of(&archive(path)?, SUMMARY).with_context(|| path.display().to_string())
}

/// The exported hero at `path`: its summary and the hero, refused where a part does not read
/// (#4095), the error naming the file, the part and RON's place and message.
pub fn read(path: &Path) -> Result<(Summary, Hero)> {
    let archive = archive(path)?;
    let parts = || -> Result<_> {
        Ok((
            saves::part_of(&archive, SUMMARY)?,
            saves::part_of(&archive, HERO)?,
        ))
    };
    parts().with_context(|| path.display().to_string())
}

/// The exported heroes of `dir`, each slot's summary; a slot whose file does not read is left
/// out, its error in the log (#4095).
pub fn list(dir: &Path) -> Vec<(u8, Summary)> {
    (0..SLOTS)
        .filter_map(|slot| {
            let path = file(dir, slot);
            if !path.is_file() {
                return None;
            }
            match summary_of(&path) {
                Ok(summary) => Some((slot, summary)),
                Err(e) => {
                    bevy::log::warn!("exports: the slot {slot}: {e:#}");
                    None
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_hero_is_read_back_with_its_summary_and_listed_by_its_slot() {
        let dir = std::env::temp_dir().join(format!("opensacred-exports-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let hero = saves::tests::hero();
        let summary = Summary {
            version: saves::VERSION,
            name: "Elda".to_owned(),
            class: Class::Seraphim,
            level: 25,
            equipment: vec![(0, 1712), (13, 2080)],
            wins: [0, 1, 0, 0, 0],
            hardcore: false,
        };
        write(&file(&dir, 3), &summary, &hero).unwrap();
        let (read_summary, read_hero) = read(&file(&dir, 3)).unwrap();
        assert_eq!(read_summary, summary);
        assert_eq!(read_hero.experience, hero.experience);
        assert_eq!(list(&dir), vec![(3, summary.clone())]);
        // One of another version is listed and read (#4095).
        let old = Summary {
            version: saves::VERSION - 1,
            ..summary.clone()
        };
        write(&file(&dir, 5), &old, &hero).unwrap();
        assert_eq!(list(&dir), vec![(3, summary), (5, old.clone())]);
        assert_eq!(read(&file(&dir, 5)).unwrap().0, old);
        // One whose hero does not read is refused by its file and its part, and one of the
        // postcard before is not listed.
        let text = saves::text_of(&old).unwrap();
        let path = file(&dir, 6);
        saves::write_parts(&path, &[(SUMMARY, text.as_bytes()), (HERO, b"(at: ")]).unwrap();
        let error = format!("{:#}", read(&path).unwrap_err());
        assert!(
            error.contains("hero06.hero") && error.contains(HERO),
            "{error}"
        );
        fs::write(file(&dir, 7), postcard::to_stdvec(&old).unwrap()).unwrap();
        assert_eq!(list(&dir).len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }
}
