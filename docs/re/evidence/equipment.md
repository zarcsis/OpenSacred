# The evidence of docs/re/equipment.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The weapons whose model lacks the left hand's socket

**Confirmed** on the data 2026-12-09 for #4762: a scan of the developer's GOG installation and of the converted script trees, no run of the original.

- The setup:
  - the items table as the client builds it: `PAK/Items.pak`'s used slots, then, in `Weapon.pak`'s order, each record's parent's entry copied into its child's, the child keeping its `+0x18` and its `+0x20` (`0x4257A0`);
  - each slot's `Weapon.pak` record, the one whose id (`+0x80`) is the slot (`0x434100`), its kind (`+0x1E`) and its flags (`+0x84`);
  - each type's model by the name at its entry's `+0x37`, its bones from `PAK/models.pak` and `PAK/models03.pak` as `tools/analysis/formats/grn_dump.py` reads their skeletons, the names compared with and without case;
  - the `CreateNPC` and `EquipNPC` item lists of the converted trees (`assets-src/netscript/`), each list's hands worked out by `0x54ACC0` and `0x54B130`, and the trees' `MakeGroup` rules by their three slots' pools of `wea.bin` (`tables/weapon_groups.ron`);
  - in `Sacred.exe`, the 59 instructions after each call of `0x434030` and after each load of the weapons' table's pointer (`+0x563004`), the registers that hold the record followed, for every access of its byte `+0x1E`.
- What was found:
  - 4,756 types have a record, 1,261 of them weapons (the category 5) and 170 shields (13); every shield has `Bone_weapon_02`, as the torches 5632 and 5633 have;
  - 199 weapons lack `Bone_weapon_02`, none of them holding it in another case: 13 ranged ones (7 of the kind 13, 6 of the kind 14) and 186 others of 24 models;
  - the 186: 41 fist weapons of the kind 0 (4067 to 4072 and the types derived from them), 140 of the kind 4 of 15 models, 1777 of the kind 0 and the record's flags `0x80001740`, and 1711, 1846, 3175 and 7087 of the kind 1 and the flags `0x80C0163F`, `0x80C0163F`, `0x80CE053F` and `0x80CF053F`;
  - `models.pak` holds `DWARF_WARHAMMER.GRN` twice (its records 726 and 1416), byte for byte the same;
  - the kinds of the 4,883 records: 0 3,701 times, 1 413, 2 85, 3 59, 4 252, 5 52, 6 3, 7 191, 10 55, 12 59, 13 7 and 14 6;
  - the heroes' models: both sockets in `GLADIATOR.GRN`, `ELVE_SORCERESS.GRN`, `dwarf.grn` (with its `Shildbone`) and `Daemonia.grn`, `Bone_weapon_01` alone in `SERAPHIM.GRN`, neither in `MAGICIAN.GRN`, `DARKELVE.GRN`, `VLADY_D.GRN` and `VLADY_N.GRN`;
  - of 27,036 item lists of the trees, 1,674 hold one of the 145 types that are not fist weapons, and 11 put one into the left hand: the creature 32's `CreateNPC` of 1722 (the kind 1, in the right hand) and 1775 (the kind 4, in the left);
  - the pools that hold one of the 145 types (72, 83, 114, 115, 116, 132, 133, 146, 209, 214 and 215; 209 holds 1711 and 1846) stand only in the first slot of the trees' `MakeGroup` rules;
  - the code's one store of a record's `+0x1E` is `0x555611`; its reads are those of the note's table, two of them in code that nothing calls (`0x42A160` and `0x42B5C0`, neither a call nor a pointer leading there).

The claims it bears: docs/re/equipment.md, "The bones" and "The move into the right hand"; docs/02 §6.2, the kinds on file.
