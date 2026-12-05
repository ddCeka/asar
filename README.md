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

Usage: asar [OPTIONS] <COMMAND>

Commands:
  pack          create asar archive
  list          list files of asar archive
  extract-file  extract one file from archive
  extract       extract archive
  help          Print this message or the help of the given subcommand(s)

Options:
  -v, --verbose  Print each file as it is processed
  -h, --help     Print help
  -V, --version  Print version
```

### Auto-Detection & In-Place Workflow

Passing a root application or game directory (e.g., `gamename`) automatically locates `app.asar` or its unpacked directory inside `gamename/resources/` or `gamename/resource/`:

```bash
# Extract gamename/resource/app.asar directly into gamename/resource/ (removes app.asar by default)
asar extract gamename

# Repack gamename/resource/ back into gamename/resource/app.asar (removes unpacked files by default)
asar pack gamename

# List files inside gamename/resource/app.asar
asar list gamename

# Extract a single file from gamename/resource/app.asar into gamename/resource/
asar extract-file gamename index.js
```

> **Note:** By default, `extract` deletes the source `.asar` file after extraction completes, and `pack` removes the unpacked source files after creating the archive. Pass `-k` or `--keep` to retain the original files:
> ```bash
> asar extract gamename --keep
> asar pack gamename -k
> ```

### Verbose Output

Pass `-v` or `--verbose` before or after any command to print each file as it is packed or extracted:

```bash
asar -v extract gamename
asar pack gamename --verbose
```

### Explicit Paths & Short Aliases

You can also pass direct file or folder paths and optional output destinations (defaulting to `.`):

```bash
# Pack a folder or glob into an archive
asar p ./app app.asar

# Extract an archive into the current working directory or a custom folder
asar e app.asar
asar e app.asar ./extracted

# Extract a single file into the current working directory or a custom folder
asar ef app.asar dir/file.txt ./out

# List archive contents
asar ls app.asar
```
