# printwire-label-tui

**English** · [Русский](README.ru.md)

Terminal label designer for **MXW01 / FunPrint** BLE thermal printers. No browser,
HTML or JavaScript: edit a product label, see it in the terminal, save a PNG, or
print it directly over BLE.

[![CI](https://github.com/softovick/printwire-label-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/softovick/printwire-label-tui/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## Features

- Product label with name, specifications, serial number and QR code.
- Label sizes: 50×30, 40×30 and 30×20 mm.
- Paper type: continuous roll or die-cut labels with gaps.
- Terminal preview through `ratatui-image`: Kitty, iTerm2 or Sixel graphics.
- `Ctrl+S` saves `labels/<serial>.png` without a printer.
- `Ctrl+P` connects to the first MXW01 and prints the current label.
- Automatic text wrapping and shrinking; no manual pixel positioning.
- Character-set independent rendering via an embedded Go font.

The TUI uses the Rust driver from
[`printwire-rs`](https://github.com/softovick/printwire-rs). The driver handles
BLE discovery, status, battery, image conversion, paper sizes and print jobs.

## Screenshots

<p align="center">
  <img src="assets/tui-layout.png" alt="printwire-label-tui layout with a live label preview" width="900">
</p>

Layout of the TUI with the actual label preview. In a real terminal the label
is drawn with Kitty/iTerm2 graphics; unsupported terminals fall back to
halfblocks.

<p align="center">
  <img src="assets/label-50x30.png" alt="Example 50x30 mm product label with a QR code" width="384">
</p>

Example 50×30 mm label rendered by the same code path used for printing.

## Requirements

- Rust 1.86 or newer.
- A terminal with a graphics protocol for a crisp preview. Ghostty, Kitty,
  WezTerm and iTerm2 work. Other terminals fall back to colored halfblocks.
- Linux BLE dependencies:

```bash
sudo apt install libdbus-1-dev pkg-config bluez
sudo systemctl enable --now bluetooth
```

- An MXW01 / FunPrint printer for direct printing. Designing and saving a PNG
  works without one.

## Install

Prebuilt binaries for Linux x86_64, Windows x86_64, macOS Apple Silicon and
Intel are attached to [Releases](https://github.com/softovick/printwire-label-tui/releases).
Download the archive for your platform, unpack it and run
`printwire-label-tui`. macOS builds are unsigned.

Or install from source:

```bash
cargo install --git https://github.com/softovick/printwire-label-tui
printwire-label-tui
```

Or build from source:

```bash
git clone https://github.com/softovick/printwire-label-tui
cd printwire-label-tui
cargo run --release
```

If the terminal does not answer the graphics-protocol query but is Ghostty:

```bash
cargo run --release -- --protocol kitty
```

Available values: `auto`, `kitty`, `iterm2`, `sixel`, `halfblocks`. `auto`
queries the terminal first, then forces Kitty for Ghostty/Kitty
(`TERM_PROGRAM=ghostty`, `KITTY_WINDOW_ID`) if the query failed. `halfblocks`
works in most modern terminals but looks blocky; it is only a fallback.

## Usage

```text
Tab / Shift+Tab   next / previous field
← / →             change label size, paper type or copy count
Ctrl+S            save PNG to labels/<serial>.png
Ctrl+P            connect to the printer and print
Ctrl+Q            quit
```

Specifications are entered on one line, with `;` separating lines:

```text
BLE 5.0 · 203 dpi;48 mm · USB-C
```

This produces two lines on the label.

### Save first, print through the CLI

Press `Ctrl+S`. The TUI shows the exact CLI command.

Install the CLI once:

```bash
cargo install --git https://github.com/softovick/printwire-rs
```

Then print the saved PNG:

```bash
printwire image --paper label50x30 --fit none --dither none labels/MXW01-2026-0001.png
```

`--fit none --dither none` are required: the PNG is already an exact-size
1-bit label and must not be scaled or dithered again.

### Print directly

Press `Ctrl+P`. Leave the “Printer” field empty to autodiscover the first
MXW01, or enter a MAC address. If the printer is off or still connected to the
FunPrint phone app, the TUI shows an error and stays responsive.

## Preview quality

`ratatui-image` sends the label as terminal graphics instead of resampling it
into character cells. The preview uses `FilterType::Nearest`. The saved and
printed image stays at the native 384-dot width, so QR modules remain exact.

A terminal can render image pixels only if it implements a graphics protocol;
the application cannot add that capability. `omp` has the same limitation: it
looks sharp in Ghostty because Ghostty supports Kitty, and falls back in
terminals without a protocol.

| Terminal | Protocol | Quality |
|---|---|---|
| Ghostty, Kitty | Kitty | exact |
| WezTerm, iTerm2, Rio, Konsole | iTerm2 | exact |
| xterm with `-ti 340`, foot, mlterm | Sixel | exact |
| Alacritty, Apple Terminal, bare conhost | halfblocks | blocky |
| Windows Terminal without Sixel/Kitty passthrough | halfblocks | blocky |
| tmux/screen without passthrough | depends | often blocky |

Konsole is detected by `KONSOLE_VERSION` and mapped to iTerm2 on purpose: its
Kitty mode lacks the Unicode placeholders required by `ratatui-image`, and its
Sixel implementation does not clear image cells correctly.

If automatic detection chooses `halfblocks`, the TUI warns about approximate
preview. Use `Ctrl+S` for an exact PNG, or run in a graphics-capable terminal.

## Why Rust for the TUI

| Criterion | Go TUI | Rust TUI |
|---|---|---|
| Forms | Bubble Tea / Bubbles provide inputs, lists and textareas | Ratatui requires manual field state and editing |
| Image preview | No mature `ratatui-image` equivalent; implement Kitty/iTerm2/Sixel or use `viuer`, which draws outside the layout | `ratatui-image`: Kitty, iTerm2, Sixel, halfblocks and terminal font-size query |
| Ghostty | Kitty protocol must be implemented manually | Supported directly, including unicode placeholders |
| Printing | `printwire-go` | `printwire-rs` |
| Build | Static binary and simple cross-compilation | Slower builds; Linux needs D-Bus headers for btleplug |
| Result | Better for browser forms | Chosen here for terminal preview quality |

## Repository layout

```text
src/main.rs    TUI state, input handling, print worker
src/render.rs  label renderer: font layout, wrapping, QR, paper sizes
assets/        embedded Go font, its license, TUI layout and label examples
Cargo.toml     application manifest; driver pinned by git revision
```

## Checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

The tests cover all three label sizes, ink presence, overflow rejection,
over-dense QR rejection, copy stacking and a TUI render smoke test. CI does not
access BLE.

## Releases

Releases are tag-driven. The tag must match `Cargo.toml`:

```bash
git push origin main
git tag -a v0.2.0 -m "v0.2.0"
git push origin v0.2.0
```

The `Release` workflow builds Linux x86_64, Windows x86_64, macOS Apple
Silicon and Intel archives, adds `SHA256SUMS`, and publishes a GitHub Release.

## Limitations

- A graphics-capable terminal is needed for a crisp preview; halfblocks is a
  fallback and cannot preserve QR module detail.
- Gap mode prints one job per label after F5 calibration; the printer stops at
  the next gap. Align the first label by hand.
- Close FunPrint on the phone before printing from the PC.
- Specifications use a single-line `;`-separated editor, not a multiline one.
- Physical printing on a real printer was not part of the automated checks.

## License

MIT — see [LICENSE](LICENSE). The embedded Go font is covered by
[assets/LICENSE-Go-Font.txt](assets/LICENSE-Go-Font.txt).
