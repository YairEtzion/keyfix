# keyfix

Fixes text you typed on the wrong keyboard layout (e.g. `akuo` -> `שלום`), automatically, for **whatever layouts you have installed**.
English+Hebrew picks between the two; English+French picks between those; three layouts pick among three.

## Install it as an app

```sh
./tools/install_mac.sh    # builds, signs, installs /Applications/KeyFix.app and opens it; run again to update
```

It signs with your Developer ID certificate (`SIGN_ID="..."` picks another one), so macOS keeps the permissions across updates.
On first run allow **KeyFix** in System Settings > Privacy & Security, under **Input Monitoring** and **Accessibility** (called
**Device Control and Data Access** on macOS 27), then quit it (`pkill -x keyfix`) and open it again.
It runs in the background with no window or menu-bar icon. `swift tools/make_icon.swift` redraws the icon.

## Run it from a terminal

Quit the app first: two copies would both fix the same text.

```sh
cd ~/Documents/github/keyfix
cargo build --release
./target/release/keyfix layouts --keys # which installed layouts have a language pack, and what each key types
./target/release/keyfix run --verbose  # start (Ctrl+C to quit)
```

First run: macOS asks for **Input Monitoring** and **Accessibility** for the app you launched it from (Terminal/iTerm/...).
Grant both in System Settings > Privacy & Security, then run again.

Try it in **TextEdit or Notes**. Terminals and code editors are excluded by default (`--no-default-excludes` to allow).

- **Ctrl+Option+K** pauses / resumes.
- **Backspace right after a fix** undoes it, restores your original layout, and that word is never "fixed" again (this session).
- `--verbose` also prints, at every space, each word's reading and score in every layout (the evidence behind a fix or a miss). If a word is ever left unfixed, paste me that block.
- Every fix logs how long the engine and the whole replacement took (`engine N us, total N us`).

## How it works

1. At start it asks macOS for your enabled keyboard layouts and reads each layout's key map (`UCKeyTranslate`).
2. It keeps what you type as *key codes*, not characters. On every space it re-reads the last few words through every
   installed layout and scores each reading as a word of that layout's language (dictionary + character-trigram model).
3. Each reading gets a probability: word frequency, common affixes (Hebrew ו/ש/ה/ב/ל/מ/כ, English 's), a letter model for
   unknown words, and what punctuation and capitals usually do. If the last few words together are clearly more likely in
   another layout, it deletes them, types the other reading, and switches the layout. Changing words in the middle of a
   line needs more evidence than changing them from where you started typing.
4. Passwords (secure input), URLs, numbers, shortcuts, mouse clicks and layout switches you make yourself reset it.

Language packs live in `packs/` (English and Hebrew are compiled in; others are loaded from
`~/Library/Application Support/keyfix/packs/` or `./packs/`). Build more with:

```sh
pip install wordfreq
python3 tools/build_pack.py fr es de ru it pt     # any language wordfreq covers whose alphabet is <= 60 letters
```

A layout whose language has no pack is simply never auto-fixed.

## Tests

`cargo test --release` runs a typing simulator (fake screen, real engine, real packs), including lines from real text that
v0.1 got wrong. `cargo check --features check_macos` type-checks the macOS shim on non-Mac machines.

The numbers that count come from real text the engine was never tuned on:

```sh
python3 tools/real_cases.py bench            # downloads public corpora and writes bench/dev.tsv and bench/test.tsv
cargo run --release --example realtext -- bench/test.tsv pc    # also: same, mac (what Shift+letter types in Hebrew)
```

Held-out result on 2026-12-28, text exactly as people wrote it (5,577 sentences, 63,388 words), PC-style layout:

| | v0.1 | now |
|---|---|---|
| wrong-layout sentences that end up fully right | 96.0% | 99.9% |
| wrong fixes in correctly typed text | 159 (1 per ~400 words) | 0 |

On the macOS "Hebrew" layout, Shift+letter types nothing (keyfix handles that), except A, C, K and U, which type a letter plus a
vowel point. Removing one takes two Backspaces in Word, Chromium and TextEdit, and keyfix assumes that everywhere (99.9% on this
layout too). If an app removes the whole letter at once, run with `--pointed-backspaces 1`.

(The text messages were split at random for that run, so a rebuilt `test.tsv` contains some that were used for tuning.)
Tune on `dev.tsv` only. The corpora are not part of this repository; each has its own licence.

## Known limits (v1)

- Acts on **space** only (never on Return/Tab: by then a chat app has already sent the message).
- No menu-bar UI yet; the app runs in the background.
- Dead-key layouts (accents typed with a prefix key) are not tracked precisely, so the character count of a fix can be off.
- Chinese/Japanese/Korean input methods and non-alphabetic scripts are not supported.
- One- and two-word messages are the weak spot: a short word that is real in both readings ("so"/דם, "to"/אם) is left alone
  until later words give evidence, so about 1 in 8 of them is not fixed.
- An unknown name or slang as the very first word can be flipped by mistake (Backspace undoes it).
- Shift+A, C, K and U on the macOS Hebrew layout are assumed to need two Backspaces. In an app where one is enough, fixing a word
  that starts with them would delete one character too many (see `--pointed-backspaces`).
- Keys you press during the few milliseconds of a replacement can land in the middle of it.
