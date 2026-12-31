<p align="center">
  <img src="assets/demos/hero.gif" alt="tslime growing the logo across the Organic, Constellation, Vinescii, and Trademark presets" width="50%">
</p>
<h1 align="center">TSLIME</h1>

A terminal screensaver, simulation playground and keyboard fidget toy. It runs a Physarum polycephalum (slime mold) transport-network
simulation. Tens of thousands of agents deposit and follow pheromone trails, and the
resulting network is drawn straight into your terminal. It ships as a single static
binary, runs on Linux, macOS, Windows, and over SSH. 

## Install

### cargo

```bash
cargo install tslime
```

Builds from source; requires Rust 1.70 or later.

### Try it without installing

With [Nix](https://nixos.org):

```bash
nix run github:tamirelazar/tslime
```

With Docker:

```bash
docker run --rm -it ghcr.io/tamirelazar/tslime
```

### macOS

```bash
brew install tamirelazar/tslime/tslime
```

### Linux

The Linux binary is statically linked and runs on any x86_64 distribution.
Install it to `~/.local/bin`:

```bash
mkdir -p ~/.local/bin
curl -fsSL https://github.com/tamirelazar/tslime/releases/latest/download/tslime-linux-x86_64 -o ~/.local/bin/tslime
chmod +x ~/.local/bin/tslime
```

If `~/.local/bin` isn't on your `PATH`, add it:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.profile && export PATH="$HOME/.local/bin:$PATH"
```

### Windows

In PowerShell:

```powershell
$dir = "$env:LOCALAPPDATA\Programs\tslime"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/tamirelazar/tslime/releases/latest/download/tslime-windows-x86_64.exe" -OutFile "$dir\tslime.exe"
Unblock-File "$dir\tslime.exe"
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $userPath) { $userPath = "" }
if ($userPath -notlike "*$dir*") {
    $newPath = if ($userPath) { "$userPath;$dir" } else { $dir }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
}
# Open a new terminal so the PATH change takes effect, then run: tslime
```

Then open a new terminal so the `PATH` change takes effect, and run `tslime`.

### From source

```bash
git clone https://github.com/tamirelazar/tslime.git
cd tslime
cargo build --release
./target/release/tslime
```

## Usage

Run with no arguments for the interactive mode:

```bash
tslime
```

Screensaver mode exits on the first keypress:

```bash
tslime -S
```

Some of the presets I use come pre-loaded and are bound to the `1`–`5` keys. You can bind any preset or saved-config to the number keys via a config file.

`tslime --help` lists every flag. `tslime --explain` walks through what each
simulation parameter does and how the parameters interact.

### Background

The window frame splits the terminal into two zones, and each takes its own
color: **inner** is everything inside the frame — the simulation and any matte
around it — and **outer** is the padding outside it.

```bash
tslime --bg-color-inner 0b100e --bg-color-outer 000000
```

`--bg-color` sets both at once; `--bg-color-inner` / `--bg-color-outer` (short:
`--bg-inner` / `--bg-outer`) override it per zone. Leave a zone out and your
terminal's own background shows through there. The split is geometric, so it
looks the same under every `--window-frame` mode and cycling the chrome with
`F10` never recolors a cell. On a terminal too small for padding the frame
fills the screen, so everything is inner and the outer color goes unused.

### Accent

The chrome — the window frame ring, title badges and key-binding highlights —
is drawn in one accent color, sampled from the active palette so it follows
the trails. `--accent-color` (short: `--accent`) replaces that sample:

```bash
tslime --palette forest --accent-color ffb347
```

With the two background zones this pins every color block on screen that is
not the simulation itself. Leave it out and the palette decides.

### Border Ring

`--border-ring` keeps the growth off the edges of the terminal. `bounce` lines
the border with circular obstacles the agents ricochet off; `repel` is a soft
cushion that steers them back inward as they approach a wall.

```bash
tslime --border-ring bounce --border-ring-radius 16 --border-ring-gap -8
tslime --border-ring repel --border-ring-radius 24 --border-ring-strength 3
```

`--border-ring-radius` sets the size of each element in simulation pixels (the
grid is 400×200 by default). `--border-ring-gap` spaces bounce circles apart;
a negative gap overlaps them, which closes the cusps between tangent circles
that agents otherwise slip through. `--border-ring-strength` only applies to
`repel`.

### Saved Configs

When you reach a configuration you like, press `Ctrl+S` to save it. You can load your configs with `Ctrl+L` or bind them to the numkeys as described in the next section.

### Custom Keybinds

Customize quick-keys `1`–`7` by creating a `~/.config/tslime/keybinds.toml` file with the following format:

```toml
[[keybind]]
key = "4"
preset = "fire"

[[keybind]]
key = "5"
config = "my-night-config"
```

- **Keys**: Bind to any digit `1`–`7`. Keys `1`–`5` default to Organic, Constellation, Vinescii, Trademark, and BIGBANG. User entries override these defaults.
- **Targets**: Bind to either a `preset` (any named preset) or a `config` (any saved configuration from `Ctrl+S`).
- **Comparison**: Press `Shift+1` through `Shift+7` to compare the bound preset or config against the current settings (A/B mode).
- **Live bindings**: The `?` overlay shows current key bindings and their targets.

In general, mature (= fun to play with) features will have runtime controls, while experimental features will be reachable through cli flags. I try to keep the really nascent stuff behind a compilation flag as well, but be aware that if something is not in the control console (reachable by pressing `h`) - it is not guaranteed to work.

## Gallery

<table>
<tr>
<td width="50%"><img src="assets/demos/palette-cycle.gif" width="100%"><br><b>Palette cycling</b> — press <code>c</code> to sweep through palettes; the whole field recolors instantly.</td>
<td width="50%"><img src="assets/demos/charset-cycle.gif" width="100%"><br><b>Character sets</b> — press <code>`</code> to re-render the same growth in a different glyph language.</td>
</tr>
<tr>
<td width="50%"><img src="assets/demos/preset-transition.gif" width="100%"><br><b>Preset transitions</b> — quick-keys <code>1</code>–<code>7</code> switch presets with an optional figlet announcement.</td>
<td width="50%"><img src="assets/demos/randomize.gif" width="100%"><br><b>Randomize</b> — press <code>8</code> to scramble every parameter into a fresh organism.</td>
</tr>
<tr>
<td colspan="2" align="center"><img src="assets/demos/palette-editor.gif" width="50%"><br><b>Palette editor</b> — press <code>p</code> to reshape a palette by lightness, chroma, and hue.</td>
</tr>
</table>

The named presets include network, exploratory, tendrils, organic, fire, river,
petri, vortex, lightning, chaosedge, blob, slime, vines, vinescii, smoke, vortex36,
dynamictendrils, mold, etching, drift, constellation, mosaic, marble, prism, vellum,
forge, wane, gossamer, codex, tide, trademark, and bigbang. Palettes and character sets are independent of
the preset and can be cycled at runtime. Preset parameters are defined in
`src/simulation/config.rs` and `src/preset_sim_defaults.rs`. Please note that a lot of them are WIP that is seeking feedback (from you!). Other than the five presets bound to `1`–`5`, which are the ones I actually use, I consider none of them to be "ready".

### BIGBANG

<p align="center">
  <img src="assets/demos/bigbang.gif" width="400" alt="Scattered trails gather into a golden ring, turn green, collapse to a white core and burst outward in four jets.">
</p>

Press `5` or run `tslime --preset bigbang`. Each fresh start scatters 10,000
agents across a broad circular band. A single ring forms as they follow one
another’s trails. On the default 400×200 grid, expect the first burst in about
ten seconds at normal speed. The time between later bursts varies with the seed.

Once a dominant ring holds for 1.5 simulation seconds, its hue shifts at
15°/s and accelerates to 45°/s as the ring closes. The core brightens to
white as it bursts, then the jets cool back to Warm over one simulation
second. Small detached trails stay warm throughout. Press `o` to take manual
control or use `--palette-shift 0` to keep the colors fixed.

Use `--bigbang-ring-share PERCENT` to set how much of the visible trail a ring
must contain before its colors can shift. The default is 90%. The detector
weights samples by brightness and caps bright spots so they cannot dominate.

```sh
tslime --live --preset bigbang --bigbang-ring-share 60
tslime --live --preset bigbang --bigbang-ring-share 0
```

Values from 0 to 100 are inclusive. At 0%, any broad, stable ring can qualify,
even beside a heavier patch. The 1.5-second hold still applies. If several
loops qualify, the heaviest one gets the effect and the others stay warm.
During contraction, the minimum drops by 20 percentage points, down to zero.
This setting only changes the color cue. It leaves the simulation and random
seed selection alone.

For smooth color within each Braille character, try the experimental
`--kitty-dots` flag in Rex or another terminal with Kitty graphics support.

```sh
tslime --live --preset bigbang --colors true --color-aa strong --kitty-dots
```

The renderer keeps the lit dots and uses Oklab interpolation to color each
one separately. It draws square dots, so the spacing may differ from the
terminal font. The simulation grid, random seeds and ring selection stay
unchanged. Sending images uses extra CPU and terminal bandwidth.

The flag applies to interactive truecolor Braille on Unix. If the terminal
doesn't confirm support at startup, tSlime keeps the regular text renderer.
Omit the flag to use text alone. Press `"` to cycle color AA independently.
The optional `--color-aa noise` mode uses a fixed pattern to blend brightness
between adjacent cells and leaves dot positions intact.

## Experimental Features 

Most features aren't ready for the default experience. Each has a tracking issue describing current state (I hope) - which, in some cases, explains what's needed to make it work. 

| Feature | Try it | Issue |
|---|---|---|
| Multi-species simulation | `cargo install tslime --features multi-species`, then `--species 'red:20k:ff0000' --species 'blue:20k:0000ff' --species-colors` | #8 |
| Choir mode (audio) | `cargo install tslime --features audio`, then `--choir` | #9 |
| GUI mode | `cargo build --features gui` | #10 |
| WASM build | `tslime-wasm/` (standalone crate) | #11 |
| Dithering | hidden flags: `--dither-mode ordered` (and `d`/`D`/`{`/`}` keys once enabled) | #12 |

## Contributing

Bug reports, terminal compatibility notes, and work on the experimental features
are all welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, testing, and
the lay of the codebase, or pick up one of the open
[issues](https://github.com/tamirelazar/tslime/issues). We're clanker-friendly, up to a point - I probably won't read long slop PRs, and bad/weird code will be rejected (I HOPE).

## License

[MIT](LICENSE).

## Citations

1. Jones, J. (2010). "Characteristics of Pattern Formation and Evolution in Approximations of Physarum Transport Networks." *Artificial Life*, 16(2), 127-153. doi:10.1162/artl.2010.16.2.16202
2. Miranda, E. R., Adamatzky, A., & Jones, J. (2011). "Sounds Synthesis with Slime Mould of Physarum Polycephalum." *Journal of Bionic Engineering*, 8(2), 107-113. doi:10.1016/S1672-6529(11)60016-4
3. Ottosson, B. (2020). "A perceptual color space for image processing." https://bottosson.github.io/posts/oklab/

## Software Inspirations
- [cbonsai](https://gitlab.com/jallbrit/cbonsai)
- [asciiquarium](https://github.com/cmatsuoka/asciiquarium)
- [astroterm](https://github.com/da-luce/astroterm)
- [crossterm](https://github.com/crossterm-rs/crossterm)
