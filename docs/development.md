# Development

[Documentation index](README.md)

KeyFix is written in Rust and has no dependencies beyond the standard library and macOS itself. Run all commands on this page from the
root of the repository.

## Install and signing

`./tools/install_mac.sh` builds KeyFix, signs it, installs it as `/Applications/KeyFix.app` and opens it. Run it again to update: it
quits and replaces the installed copy.

macOS ties the permissions to the app's signature, so the certificate matters:

- **With a Developer ID certificate**, the script finds and uses it, and the permissions stay across updates.
- **Without one**, it signs ad hoc, and macOS may ask for the permissions again after each update.
- **To choose a certificate yourself**, set `SIGN_ID`: `SIGN_ID="..." ./tools/install_mac.sh`

## Run it from a terminal

Quit the app first with `pkill -x keyfix`. Two copies would both fix the same text.

```sh
cargo build --release
./target/release/keyfix layouts --keys   # your layouts, which have a language pack, and what each letter key types
./target/release/keyfix run --verbose    # start; Ctrl+C quits
```

macOS asks for Input Monitoring and Accessibility for the app you started it from, such as Terminal or iTerm. Allow both in System Settings >
Privacy & Security, then run it again. Test it in TextEdit or Notes, because terminals and code editors are excluded by default.

### Options

These go after `keyfix run`. Opening KeyFix.app uses the defaults.

| Option | What it does |
|---|---|
| `--verbose` | At every space, prints each recent word's reading and score in every layout. Also prints the text of each fix. **This shows what you type.** |
| `--exclude BUNDLE_ID` | Makes no fixes in this app. Can be repeated. An ID that ends in a period matches everything that starts with it, such as `com.jetbrains.` |
| `--no-default-excludes` | Allows fixes in terminals and code editors. Put it before any `--exclude`, because it clears the whole list. |
| `--pointed-backspaces 1` or `2` | How many Backspaces remove a Hebrew letter with a vowel point. The default is 2. Use 1 if an app removes the whole letter at once. |

Every fix prints how long it took: `engine N us, total N us`. `engine` includes asking macOS for the active layout and, when needed, the app in
front, so it is higher than the [benchmark figure](benchmarks.md#speed). `total` runs until KeyFix has sent its keys and switched the layout.

If a word is not fixed when it should be, or is changed by mistake, the `--verbose` lines for that word show why. They are useful in a
bug report, but check them for private text first.

## Tests

```sh
cargo test --release
```

The tests type into a simulated screen, using the real engine and language packs. They include sentences like the ones in real text that earlier
versions got wrong. The random sentences are drawn from the same word lists the engine uses, so they are an easy test.
The [benchmarks](benchmarks.md) on real text are the numbers that count.

On a computer that is not a Mac, this type-checks the macOS code without linking it:

```sh
cargo check --features check_macos
```

## Examples

| Example | What it does |
|---|---|
| `bench` | Times the engine for each key and each space |
| `explain` | Shows how every layout reads and scores a piece of text |
| `realtext` | Runs the real-text benchmark |

```sh
cargo run --release --example bench
cargo run --release --example explain -- us,il-mac,ru-pc ru "Большой дом"
cargo run --release --example realtext -- bench/dev.tsv pc --fails wrong_short_he 20
```

`explain` takes the layouts, the language the text is meant in (`us`, `il` or `ru`), and the text. `realtext` needs the files from
[`tools/real_cases.py`](benchmarks.md#run-it-yourself). Its `--summary` option groups the results, and `--fails KIND N` prints the first N
failures of one kind.

Layout names, joined with commas:

| Name | macOS layout |
|---|---|
| `us` | U.S. |
| `il-mac`, `il-pc` | Hebrew, Hebrew - PC |
| `ru-mac`, `ru-pc`, `ru-phonetic` | Russian, Russian - PC, Russian - Phonetic |
| `ru-iso` | Russian - PC on an ISO keyboard |

For Hebrew and English only, `realtext` also accepts one of three approximate Hebrew layouts. They differ in what Shift plus a letter types:
`pc` (the Latin capital), `mac` (mostly nothing) or `same` (the plain Hebrew letter).

## Build a language pack

```sh
pip install wordfreq
python3 tools/build_pack.py it pt
```

This writes `packs/it.kfpack` and `packs/pt.kfpack`. It works for languages that have a large word list in
[wordfreq](https://github.com/rspeer/wordfreq) and an alphabet of at most 60 letters. Naming a language that is already in `packs/`
overwrites its file.

To use a pack in the app, copy it to `~/Library/Application Support/keyfix/packs/` and restart KeyFix. A new pack is untested until you
measure it. The file format is described at the top of [`tools/build_pack.py`](../tools/build_pack.py).

## Icon

`swift tools/make_icon.swift` redraws `assets/KeyFix.icns`.

## Repository layout

| Path | Contents |
|---|---|
| `src/engine.rs` | Decides what to fix; does not depend on macOS |
| `src/pack.rs` | Reads language packs and scores words |
| `src/layout.rs` | Keyboard layouts |
| `src/macos.rs` | Reads layouts and keys from macOS, applies fixes, handles the command line |
| `src/bin/keyfix.rs` | The program's entry point |
| `packs/` | Language packs |
| `tests/` | Typing simulator, and key maps read from macOS |
| `examples/` | Speed, scoring and real-text tools |
| `tools/` | Install script, and the pack, benchmark and icon builders |
| `docs/` | This documentation and the website |
| `LICENSE`, `THIRD_PARTY.md` | Licence of the code; credits and terms of the word data |
