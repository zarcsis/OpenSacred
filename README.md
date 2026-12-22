# OpenSacred

An open-source engine for **Sacred Gold** (Sacred and its expansion Underworld, the GOG or Steam release 2.28), written in Rust on [Bevy](https://bevyengine.org/).
The goal is to play Sacred and Underworld comfortably on modern hardware: Windows 11 x64 at 4K first, later Linux, macOS on Apple silicon, Android and the browser (WebAssembly + WebGPU).

OpenSacred contains none of the game's files.
You need your own copy of Sacred Gold from GOG or Steam: the game reads it once, at its first start, and makes its own assets from it in open formats.

It is a version before 1.0, and you will meet bugs.

## Playing

Take `OpenSacred-vX.Y.Z-windows-x64.7z` from the [Releases](https://github.com/zarcsis/OpenSacred/releases) page, unpack it into a folder of its own and run `opensacred-game.exe`.
[Playing OpenSacred](docs/14-playing.md) tells the rest: what it needs, what to expect before version 1.0, and the unofficial builds from source on Linux and macOS.

## Helping

Reports of what goes wrong in play help most; questions and ideas go to [Discussions](https://github.com/zarcsis/OpenSacred/discussions).
[CONTRIBUTING.md](CONTRIBUTING.md) tells how to report a problem, what the project cannot accept and how a pull request is made; everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Development

[PLAN.md](PLAN.md) holds the plan, the decisions and the index of the documents.
[AGENTS.md](AGENTS.md) holds the rules and the conventions of the work, for AI agents' sessions and for people alike.

## License

The code is licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
Notices of the community projects whose facts the readers follow are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Legal

OpenSacred is not affiliated with, endorsed by or sponsored by THQ Nordic, Ascaron Entertainment or GOG.
"Sacred" and "Sacred Gold" are trademarks of their owner.
The repository contains no files of the game and does not quote its texts; it records facts about the formats and the game's behavior.
Details: [docs/08-risks-legal.md](docs/08-risks-legal.md).
