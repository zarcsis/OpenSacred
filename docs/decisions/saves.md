# Saves

The saves and their loads (docs/re/saves.md).

| Decision | Ours, against the original | Why | Kind | Issues |
|---|---|---|---|---|
| Cheater check left out | A save writes the hero's values as they stand (`saves::save_in`). The original's save first compares a few of the hero's values with a copy it keeps in a write-protected page and, where they differ, marks the hero a cheater and takes those values away (docs/re/saves.md, "The file"). | The game's console and commands change the hero's values openly, which such a check would punish, and a player who changes nothing never meets it; a protection of the network game is to be designed with it (#4842); the maintainer's choice (#4768). | simpler | #4768, #4842 |
