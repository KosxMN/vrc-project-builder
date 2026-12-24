# VRC Project Builder

A fast, native Windows app that turns `.unitypackage` avatar files into ready-to-upload VRChat avatar Unity projects — built in Rust with [egui](https://github.com/emilk/egui).

## What it does

1. **Pick a project** (or create one with a custom name)
2. **Add .unitypackage files** — your avatar's mesh, textures, materials, animations
3. **Select VPM packages** — Poiyomi, lilToon, VRCFury, Modular Avatar, GoGoLoco, etc. from 15+ community registries
4. **Click "Open in Unity"** — builds the full project (template scaffold + SDK embedded + avatar extracted + dependencies resolved) and launches it in Unity Hub automatically

No manual Unity setup. No VCC required. One click → upload-ready project.

## Features

- **Per-project package selections** — each avatar project remembers its own packages and versions
- **Auto-sync** — toggling a package instantly updates the built project folder (no rebuild needed)
- **Verify before open** — checks all selected packages are embedded before launching Unity
- **Additive builds** — rebuilding adds/updates on top of existing content, never wipes your Assets/
- **Dark/Light theme** — matches the VRChat Creator Companion aesthetic
- **VPM registry management** — add/remove community registries, refresh indexes
- **Unity version picker** — detects all installed Unity versions + VCC's preferred editors
- **Custom .unitypackage extraction** — single-pass tar.gz reader with path-traversal protection

## Installation

### Option A: Installer (recommended)

Download `VRCProjectBuilderSetup-1.0.0.exe` from the releases page and run it. Per-user install, no admin required. Creates Start Menu + optional Desktop shortcut.

### Option B: Portable

Download `VRCProjectBuilder.exe`, place it in any folder **alongside** a `template/` directory, and double-click to run.

## Building from source

```bash
# Requires Rust (rustup) + Visual Studio Build Tools on Windows
git clone https://github.com/KosxMN/vrc-project-builder.git
cd vrc-project-builder
cargo build --release
# → target/release/VRCProjectBuilder.exe
```

To build the installer (requires [Inno Setup](https://jrsoftware.org/isinfo.php)):

```bash
ISCC installer\ProjectBuilder.iss
# → dist\VRCProjectBuilderSetup-1.0.0.exe
```

## Data locations

| Path | Contents |
|------|----------|
| `%LOCALAPPDATA%\VRCProjectBuilder\projects.json` | Project list + per-project state |
| `%LOCALAPPDATA%\VRCProjectBuilder\registries.json` | Custom/disabled VPM registries |
| `%LOCALAPPDATA%\VRCProjectBuilder\Cache\` | Downloaded VPM package cache |
| `Documents\Prepared Avatars\<name>\` | Built Unity projects |

## Tech stack

- **Rust** + [eframe/egui](https://github.com/emilk/egui) (immediate-mode GUI)
- **ureq** for HTTP (VPM registry fetching)
- **zip / tar / flate2** for package extraction
- **chrono** for local-time timestamps
- **Inno Setup** for the Windows installer

## License

MIT — see [LICENSE](LICENSE).