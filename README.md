# asar

A tool to manipulate [@electron/asar](https://github.com/electron/asar) archive files written in Rust.

## Building

Requires Rust 1.85 or newer:

```bash
cargo build --release
```

## Usage

```txt
$ asar
A tool to manipulate asar archive files

Usage: asar <COMMAND>

Commands:
  pack          create asar archive
  list          list files of asar archive
  extract-file  extract one file from archive
  extract       extract archive
  help          Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

### Auto-Detection for Game / Electron Directories

Instead of specifying full paths to `app.asar`, you can pass a root application or game directory directly. `asar` automatically resolves standard layouts (`<dir>/resources/app.asar`, `<dir>/resource/app.asar`, or `<dir>/app.asar`) and operates in place:

```bash
# Extracts gamename/resource/app.asar directly into gamename/resource/ (removes app.asar)
asar extract gamename

# Repacks gamename/resource/ back into gamename/resource/app.asar (removes unpacked files)
asar pack gamename

# Lists entries inside gamename/resource/app.asar
asar list gamename

# Extracts a single file into gamename/resource/
asar extract-file gamename index.js
```

> **Note:** By default, `extract` deletes the source `.asar` archive after extracting, and `pack` deletes the unpacked source files after creating the archive. Pass `--keep` (`-k`) to preserve the original files.

### Explicit Paths & Options

```bash
# Pack a directory or glob (keep original files with -k)
asar pack ./app app.asar -k

# List files in an archive
asar list app.asar

# Extract an archive to the current directory (or a custom destination)
asar extract app.asar -k
asar extract app.asar ./out

# Extract a single file to the current directory (or a custom destination)
asar extract-file app.asar dir/file.txt
asar extract-file app.asar dir/file.txt ./out
```
