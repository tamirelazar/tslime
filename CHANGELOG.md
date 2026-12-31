# Changelog

All notable changes to this project will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- BIGBANG (key `5`) starts agents in a broad annulus with a fresh seed. A
  stable ring shifts hue as it contracts, flashes at the burst, and returns
  to Warm as it disperses. Set `--bigbang-ring-share` from 0 to 100 to
  change the minimum share of visible trail. The default is 90%. (#135, #137)
- `--kitty-dots` interpolates color at each lit Braille dot in compatible
  Unix terminals. The default stays text-based. `--color-aa noise` adds an
  optional fixed pattern of brightness blends between neighboring cells.
- `--border-ring bounce|repel` lines the simulation border with repelling
  obstacles so the growth keeps a margin from the edges. `bounce` tiles the
  border with circular obstacles agents ricochet off (`--border-ring-radius`,
  `--border-ring-gap`; a negative gap overlaps the circles and closes the
  cusps between them); `repel` is a soft cushion that steers agents inward
  within one radius of a wall (`--border-ring-strength`).
- `--bg-color-inner` and `--bg-color-outer` (aliases `--bg-inner`,
  `--bg-outer`) set the background of the two zones the window frame divides
  the terminal into: inner is everything inside the frame rect (the simulation
  and its matte), outer is the padding around it. `--bg-color` still sets both
  and either specific flag overrides it. The split is geometric, so it is
  identical in every `--window-frame` mode and cycling chrome at runtime
  recolors nothing; where the frame fills the terminal, everything is inner and
  the outer color is unused. (#126)
- `--accent-color` (alias `--accent`) replaces the chrome accent — the window
  frame ring, title badges and key-binding highlights — that is otherwise
  sampled from the active palette. It is stored as `accent_color` in saved
  configs and shown by `--dump-config`. Unset, nothing changes. (#129)

### Changed
- Obstacle collision is now looked up through a spatial index instead of
  testing every obstacle for every agent. Presets with one to three obstacles
  are unaffected; a border ring of 70 circles is back within the frame budget
  (8 ms → 4 ms per step in release, 84 ms → 21 ms in debug).
- The frame matte is off by default, so the simulation now runs to the frame
  border instead of sitting inside a 4-column / 1-row background gap.
  `--window-frame glow` is the exception and keeps the old matte — it grades its
  shading from the border inward, and a border-only ring leaves nothing to grade
  — so cycling in or out of glow at runtime reflows the field. Setting
  `--frame-matte-cols` / `--frame-matte-rows` to a non-zero value overrides the
  gap in every mode, glow included.
- **Breaking:** a malformed `--bg-color` value is now a command-line error.
  Every background call site was `.and_then(hex_to_rgb)`, so `--bg-color zzz`
  silently meant "no background" and was indistinguishable from omitting the
  flag. The three background flags now validate their hex up front.
- Saved configs store `background_color_inner` / `background_color_outer`. An
  existing `background_color` key is still read and seeds both zones — a
  specific key in the same file wins — and is rewritten as the pair on the next
  save.
- `--time` is now a floor on the frame period rather than a cap on the
  inter-frame sleep, and defaults to `0`. As a cap it silently discarded any
  `--fps` below `1 / --time`, so `--fps 10` emitted ~22.

### Fixed
- Trail diffusion now reflects at Bounce walls. Deposits spread along the
  outer rows and columns, eliminating the speckled rim around smooth trails.
- The window frame's own cells dropped the background color, so the terminal's
  own background showed through behind them instead of the configured matte —
  visible behind `frame`'s thin box rules and `glow`'s shaded ring, hidden
  behind `accented`'s solid band.
- `--fps N` now emits N frames per second. Each frame's sleep was computed from
  the instant the loop woke up, so `thread::sleep` overshoot was never paid
  back and stretched the frame period — `--fps 30` emitted ~27. The frame
  deadline now accumulates, and a frame that overruns its budget starts the
  next one immediately. (#112)

## [0.1.2] - 2026-06-27

Windows distribution fix.

### Fixed
- Windows release binary is now statically linked against the MSVC C runtime
  (`+crt-static`). The previous build dynamically linked `vcruntime140.dll`, so
  `tslime.exe` failed to launch on a clean Windows without the VC++ 2015–2022
  redistributable — silently, with no error, making `tslime` appear to do
  nothing. This restores the single-static-binary guarantee on Windows.
- README Windows install snippet now handles an unset user `PATH` (avoids
  writing a leading `;`).

## [0.1.1] - 2026-06-26

Distribution and release-pipeline fixes.

### Changed
- Linux release binary is now statically linked (musl target), so the single
  `tslime-linux-x86_64` download runs on any x86_64 Linux distribution
  regardless of glibc version.
- Install documentation now leads with `cargo install` and a Homebrew tap;
  see the README for per-platform paths.

### Fixed
- macOS distribution: prebuilt macOS binaries are no longer published (the
  previous one was Gatekeeper-blocked and mislabeled as x86_64 while actually
  being arm64). Install on macOS via `brew install tamirelazar/tslime/tslime`
  or `cargo install tslime`, both of which avoid Gatekeeper.

### Added
- Homebrew tap `tamirelazar/homebrew-tslime` (source build).
- One-paste install blocks for Linux and Windows in the README: they fetch the
  latest release binary, install it to a user directory, put it on `PATH`, and
  (on Windows) clear the Mark-of-the-Web so SmartScreen stays quiet.
- Nix flake: `nix run github:tamirelazar/tslime` runs tslime ephemerally without
  installing; `nix build` and `nix profile install` are also supported.
- Docker image on GHCR: `docker run --rm -it ghcr.io/tamirelazar/tslime` runs
  tslime ephemerally without installing (published on release; linux/amd64).

## [0.1.0] - 2026-06-26

First public release.

### Added
- Physarum simulation (Jones 2010 model) with 31 presets and runtime parameter controls
- `trademark` preset (alias `logo`) — the tslime logo held as a stable figure (constellation re-stamp behavior with the embedded logo image as the template); bound to quick-key `4` by default
- Terminal rendering: half-block, ASCII, braille, quadrant, shade, points, and sculpted charsets; 22 OKLch-based color palettes
- Screensaver and interactive modes; pause, restart, preset/palette cycling at runtime
- GIF, PNG, and WebM export
- Window-frame display modes
- README hero demo: a looping montage that grows the tslime logo across the
  Organic, Constellation, Vinescii, and Trademark launch presets
- README gallery: six looping demos of the runtime controls — palette cycling,
  character sets, preset transitions, randomize, live parameter tuning, and the
  palette editor (replaces the earlier static preset stills)
- No-notifications mode: suppress transient toasts and ambient parameter
  readouts for a clean field. Start with `--no-notifications`; toggle live with
  `Ctrl+N`. User-opened overlays (controls, palette editor, dashboard, preset
  transitions) are unaffected.
- `vinescii` preset — the vines (flocking) pattern in pure ASCII
- Experimental: multi-species, choir audio, and GUI (feature-gated); WASM build (standalone crate)

### Changed
- Quick-keys `1`–`4` now switch the launch presets (Organic, Constellation, Vinescii, Trademark).
- Preset pass: renamed pulse→slime, flocking→vines, ripple→smoke, lumen→mold
  (old names still accepted as CLI aliases); per-preset visual tuning applied
  (braille/quadrant charsets, palette assignments, auto-normalize, window frames);
  constellation re-rolls its init layout on reset and auto-resets on collapse.
- Fixed the stale `--preset` help text (was listing removed presets).

### Added (Custom Keybinds)
- Custom key bindings via `~/.config/tslime/keybinds.toml`: bind keys `1`–`7` to any preset or
  saved config; user binds override the defaults. A/B compare (`Shift+1`–`7`) works for bound
  presets and configs. The `?` overlay shows live bindings.
