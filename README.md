# WinDirStat Rust

![icon](assets/icon-256.png)

Disk usage analyzer with a treemap view — see where your space went.
GUI + CLI, written in Rust, fully offline.

**Developed by Muhammad Hamza Mushtaq (mhmdeve)**

Clean-room rewrite inspired by [WinDirStat](https://windirstat.net), based on
static analysis of the original binary (Ghidra) and its documented behaviour.
Not affiliated with the WinDirStat team. No original code was used.

## Features

- Parallel directory scanning with live progress
- Squarified treemap: every file is a block, area = size, colour = file type
- Folder tree with size and percentage of total
- File-type statistics (size, percentage, file count per extension)
- Hover any treemap block to see its path and size
- CLI for terminals and scripts: `windirstat [PATH] [--depth N] [--min-pct P]`
- Dark GUI, app icon, About dialog

## Download

See [Releases](https://github.com/mhmdeve/windirstat-rust/releases):
Windows zip, Linux `.deb`, Linux tar.gz.

```bash
sudo apt install ./windirstat-rust_1.0.0_amd64.deb
windirstat-gui        # GUI
windirstat ~/         # CLI
```

## Build

```bash
cargo build --release                 # GUI + CLI
cargo build --release --no-default-features   # CLI only
```

Windows cross-compile from Linux and other platforms: see [BUILDING.md](BUILDING.md).

## Roadmap

- Cleanup actions (delete / move to trash from the treemap)
- Duplicate file detection
- Drive overview / free-space view

## License

Apache License 2.0 — Copyright 2026 Muhammad Hamza Mushtaq (mhmdeve).
See [LICENSE](LICENSE) and [NOTICE](NOTICE).
