# screen-offer

Windows utility to turn off your screens without turning off your computer or touching physical buttons. Press a hotkey, screens go dark. Move your mouse or press a key to wake them.

## Why

- Multiple monitors with no single off switch
- Power button hidden behind the monitor
- Can't use Windows sleep because your crappy LG monitor doesn't always wake back up

## Usage

Run `screen-offer.exe`. First launch prompts for a hotkey (default: `Ctrl+Shift+``).

A tray icon appears. Left-click it or press your hotkey to turn off screens. Right-click for options.

## Build

Requires Rust. Build with Windows cargo:

```
cargo build --release
```
