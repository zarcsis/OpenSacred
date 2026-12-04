//! The heroes' folder (#2551, #4192; docs/re/underworld.md, "When the original writes one"): a
//! hero of a game written to one of the choice's eight slots, `heroes/hero%02d.ron` beside the
//! saves, its character (`saves::Character`) in RON as a save's `character.ron` is (PLAN.md,
//! ADR-08), in place of the original's `Save\Hero%.2d.pax`; the choices' pedestals show it, and a
//! game started with it takes its character again. The console's `export SLOT` writes one, and so
//! does the menu over a game's Export through the choice in its export mode (`choice`, #2554),
//! whose Delete erases one (#2552). A slot's `hero%02d.hero` of the format before (#2551, #4095),
//! a ZIP of its summary and its hero, is written again as its `.ron` where the slot holds none, as
//! the folder is read, and is left in place until the slot's hero is erased.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use opensacred_data::archive::Archive;
use serde::Deserialize;

use crate::game::Class;
use crate::saves::{self, Character};

/// The heroes' directory beside the saves', the files' extension, that of the format before, and
/// the slots of the choice's pedestals.
const DIRECTORY: &str = "heroes";
const EXTENSION: &str = "ron";
const OLDER_EXTENSION: &str = "hero";
pub const SLOTS: u8 = 8;
/// The entries of a hero of the format before (#4095): its summary and the hero.
const OLDER_SUMMARY: &str = "summary.ron";
const OLDER_HERO: &str = "hero.ron";

/// What a hero of the format before tells of its name and class in its summary, which its hero's
/// part did not hold; the rest of the summary is passed over.
#[derive(Deserialize)]
struct OlderSummary {
    name: String,
    class: Class,
}

/// The heroes' directory: `heroes/` beside the saves' directory.
pub fn directory(world: &bevy::prelude::World) -> Option<PathBuf> {
    directory_of(world.get_resource::<crate::settings::SettingsFile>())
}

/// [`directory`] of the settings' file `settings`.
pub fn directory_of(settings: Option<&crate::settings::SettingsFile>) -> Option<PathBuf> {
    saves::directory(settings).and_then(|saves| saves.parent().map(|dir| dir.join(DIRECTORY)))
}

/// Erases the hero of the slot `slot` (`0x7F0CB0` with the slot + 1: its file's attributes made
/// normal and the file deleted, #2552), and its file of the format before, which the folder's
/// read would write again.
pub fn erase(dir: &Path, slot: u8) -> Result<()> {
    let path = file(dir, slot);
    fs::remove_file(&path).with_context(|| format!("erasing {}", path.display()))?;
    let older = older_file(dir, slot);
    if older.is_file() {
        fs::remove_file(&older).with_context(|| format!("erasing {}", older.display()))?;
    }
    Ok(())
}

/// The file of the slot `slot` (`Save\Hero%.2d.pax`'s name, `0x95E4D4`).
pub fn file(dir: &Path, slot: u8) -> PathBuf {
    dir.join(format!("hero{slot:02}.{EXTENSION}"))
}

/// The file of the slot `slot` in the format before (#2551, #4095).
fn older_file(dir: &Path, slot: u8) -> PathBuf {
    dir.join(format!("hero{slot:02}.{OLDER_EXTENSION}"))
}

/// Writes the character of the game's hero in `world` to the slot `slot`, over what it held (the
/// original's action 6, `0x70E502`, after `UI_MSG_OVERWRITE_CHAR` on a taken slot).
pub fn export(world: &mut bevy::prelude::World, slot: u8) -> Result<PathBuf> {
    ensure!(slot < SLOTS, "a hero's slot is 0 to {}", SLOTS - 1);
    let dir = directory(world).context("no directory for the heroes")?;
    let (_, character, _) = saves::gather(world, "export", &mut crate::names::Refs::default())?;
    let path = file(&dir, slot);
    write(&path, &character)?;
    Ok(path)
}

/// Writes `character` at `path` as a save's `character.ron` is: into a file beside it first,
/// renamed over it once whole, so that a write that fails leaves what `path` held as it was.
fn write(path: &Path, character: &Character) -> Result<()> {
    let text = saves::text_of(character).context("writing the character")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    let written = fs::write(&partial, text).and_then(|()| fs::rename(&partial, path));
    if written.is_err() {
        fs::remove_file(&partial).ok();
    }
    written.with_context(|| format!("writing {}", path.display()))
}

/// The hero at `path`, refused where it does not read, the error naming the file and RON's place
/// and message.
pub fn read(path: &Path) -> Result<Character> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    ron::from_str(&text).with_context(|| format!("reading {}", path.display()))
}

/// The hero of the format before at `path` (#2551, #4095): its hero's part read as a character
/// (`saves::Character::older`), its name and class its summary's.
fn read_older(path: &Path) -> Result<Character> {
    let archive = Archive::open(path).with_context(|| format!("reading {}", path.display()))?;
    let parts = || -> Result<Character> {
        let summary: OlderSummary = saves::part_of(&archive, OLDER_SUMMARY)?;
        let bytes = archive
            .read(OLDER_HERO)
            .with_context(|| format!("no {OLDER_HERO}"))?
            .with_context(|| format!("reading {OLDER_HERO}"))?;
        let text = String::from_utf8(bytes).with_context(|| format!("reading {OLDER_HERO}"))?;
        Character::older(&text, (&summary.name, summary.class))
            .with_context(|| format!("reading {OLDER_HERO}"))
    };
    parts().with_context(|| path.display().to_string())
}

/// The heroes of `dir`, each slot's character; a slot's hero of the format before written again
/// in the folder's where the slot holds none; a slot whose file does not read is left out, its
/// error in the log (#4095).
pub fn list(dir: &Path) -> Vec<(u8, Character)> {
    (0..SLOTS)
        .filter_map(|slot| {
            let path = file(dir, slot);
            let older = older_file(dir, slot);
            if !path.is_file() && older.is_file() {
                match read_older(&older).and_then(|character| write(&path, &character)) {
                    Ok(()) => bevy::log::info!(
                        "exports: {} written again as {}",
                        older.display(),
                        path.display()
                    ),
                    Err(e) => bevy::log::warn!("exports: the slot {slot}: {e:#}"),
                }
            }
            if !path.is_file() {
                return None;
            }
            match read(&path) {
                Ok(character) => Some((slot, character)),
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

    /// A directory of the test's own, empty.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("opensacred-exports-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_hero_is_read_back_and_listed_by_its_slot_and_one_that_does_not_read_is_not() {
        let dir = scratch("listed");
        let character = saves::tests::character();
        write(&file(&dir, 3), &character).unwrap();
        let read_back = read(&file(&dir, 3)).unwrap();
        assert_eq!(
            saves::text_of(&read_back).unwrap(),
            saves::text_of(&character).unwrap()
        );
        let listed = list(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!((listed[0].0, listed[0].1.name.as_str()), (3, "Elda"));
        // One that does not read is refused by its file and leaves its slot free.
        fs::write(file(&dir, 6), "(name: ").unwrap();
        let error = format!("{:#}", read(&file(&dir, 6)).unwrap_err());
        assert!(error.contains("hero06.ron"), "{error}");
        assert_eq!(list(&dir).len(), 1);
        // The erase takes the slot's file away.
        erase(&dir, 3).unwrap();
        assert!(list(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hero_of_the_format_before_is_written_again_in_the_folders() {
        let dir = scratch("older");
        let character = saves::tests::character();
        // The format of #4095: a ZIP of a summary and a hero whose part held the character with
        // the game's state, its name and class the summary's alone.
        let summary = "(\n    version: 92,\n    name: \"Elda\",\n    class: Seraphim,\n    level: \
                       25,\n    equipment: [],\n    wins: (0, 1, 0, 0, 0),\n    hardcore: \
                       false,\n)";
        let hero = saves::tests::older_hero_text(&character);
        let older = older_file(&dir, 5);
        saves::write_parts(
            &older,
            &[
                (OLDER_SUMMARY, summary.as_bytes()),
                (OLDER_HERO, hero.as_bytes()),
            ],
        )
        .unwrap();
        let listed = list(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].0, 5);
        assert_eq!(
            saves::text_of(&listed[0].1).unwrap(),
            saves::text_of(&character).unwrap()
        );
        assert!(file(&dir, 5).is_file() && older.is_file());
        // The erase takes both away, so that the next read does not bring it back.
        erase(&dir, 5).unwrap();
        assert!(!older.is_file() && list(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
