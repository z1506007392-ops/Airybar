# Credits

## Lucent Obsidian

Airybar is a fork of [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) by Ayoub-Yone, MIT license
([LICENSE](LICENSE)). Most of its code comes from there.

Code in Lucent Obsidian came from these people, through pull requests:

[levox00](https://github.com/levox00) · [Torfiy](https://github.com/Torfiy) · [74benet](https://github.com/74benet) · [xzcrpw](https://github.com/xzcrpw) · [Rutra09](https://github.com/Rutra09) · [gomeslxy](https://github.com/gomeslxy) · [QJChen-CN](https://github.com/QJChen-CN) · [enwying](https://github.com/enwying)

To everyone who reported bugs and tested fixes on GitHub:

[antocaffa](https://github.com/antocaffa) · [Danat3](https://github.com/Danat3) · [danielc1304](https://github.com/danielc1304) · [DejaVuDarren](https://github.com/DejaVuDarren) · [dxrksin](https://github.com/dxrksin) · [F1nty-tech](https://github.com/F1nty-tech) · [gethetheh](https://github.com/gethetheh) · [IMMENSE-BUILDER](https://github.com/IMMENSE-BUILDER) · [Itsdawid14](https://github.com/Itsdawid14) · [knmaomao](https://github.com/knmaomao) · [Mete682](https://github.com/Mete682) · [mitoisgrowing](https://github.com/mitoisgrowing) · [ppholl](https://github.com/ppholl) · [SifouByte](https://github.com/SifouByte) · [tideter](https://github.com/tideter) · [TotallyNotSeif](https://github.com/TotallyNotSeif) · [worldwide22](https://github.com/worldwide22) · [xoteqh](https://github.com/xoteqh) · [zoyadzaka](https://github.com/zoyadzaka)

## Orchard Core (concepts only)

The module vocabulary borrows ideas from [Orchard Core](https://github.com/OrchardCMS/OrchardCore),
the open-source .NET CMS by the .NET Foundation and contributors, licensed under the BSD 3-Clause License
([LICENSE.txt](https://github.com/OrchardCMS/OrchardCore/blob/main/LICENSE.txt)).

Ideas taken, re-implemented from scratch:

- **Modules you can switch on and off** (Orchard "features"): Settings › Modules hides a widget module from the
  dock and the picker without losing its place in the layout (`disabledModules`).
- **Recipes**: a JSON file that sets up a site in one step in Orchard; here a JSON file holds a dock
  layout and its look.
- **Declared capabilities per module** (Orchard module manifests): each widget lists what it reads or changes on
  the PC (`capabilities`), shown as badges in Settings › Modules.

No Orchard Core source code, assets or text are included.

## Libraries

Dependencies keep their own licenses, listed in `Cargo.toml` and the crates' manifests (winit, wgpu, the `windows`
crate, rusqlite, reqwest and the others). `vendor/glyphon` is a patched copy of
[glyphon](https://github.com/grovesNL/glyphon) (MIT, Apache 2.0 or zlib). The Inter typeface is under the SIL Open Font
License (`crates/lucent-render/fonts/Inter-LICENSE.txt`). Glyphs come from [Lucide](https://lucide.dev) (ISC).
Brand logos belong to their owners.
