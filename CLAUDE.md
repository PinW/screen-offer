# screen-offer

Rust Windows app — turns off displays via global hotkey with a system tray icon.

## Build

Build via Windows cargo (target-dir is a Windows path set in `.cargo/config.toml`):

```
cargo build --release
```

## Run

Default hotkey: `Ctrl+Shift+``. Config at `%APPDATA%\ScreenOffer\config.json`.
