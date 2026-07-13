# asar

A tool to manipulate [@electron/asar](https://github.com/electron/asar) archive file written in Rust.

## Building

```bash
cargo build --release
```

## Usage

```txt
$ asar
A tool to manipulate asar archive file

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

# asar pack ...
$ asar p ./app app.asar

# asar extract ...
$ asar e app.asar ./app
```
