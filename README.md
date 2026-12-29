# keyfix

Fixes text you typed on the wrong keyboard layout (e.g. `akuo` -> `שלום`), automatically, for **whatever layouts you have installed**.
English+Hebrew picks between the two; English+French picks between those; three layouts pick among three.
English, Hebrew and Russian work out of the box, in any combination, and are measured together below.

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
- **Ctrl+Option+Z right after a fix** (before you type anything else) undoes it and restores your original layout. Those words are then
  left alone, unless they are part of a longer phrase that is clearly in the other language. Backspace only deletes.
- `--verbose` also prints, at every space, each word's reading and score in every layout (the evidence behind a fix or a miss). If a word is ever left unfixed, paste me that block.
- Every fix logs how long the engine and the whole replacement took (`engine N us, total N us`).

## How it works

1. At start it asks macOS for your enabled keyboard layouts and reads each layout's key map (`UCKeyTranslate`).
2. It keeps what you type as *key codes*, not characters. On every space it re-reads the last few words through every
   installed layout and scores each reading as a word of that layout's language (dictionary + character-trigram model).
3. Each reading gets a probability: word frequency, common affixes (Hebrew ו/ש/ה/ב/ל/מ/כ, English 's), a letter model for
   unknown words, and what punctuation and capitals usually do. If the last few words together are clearly more likely in
   another layout, it deletes them, types the other reading, and switches the layout. Changing words in the middle of a
   line needs more evidence than changing them from where you started typing. With three languages the target must also beat
   the third one clearly; if it does not, nothing happens until later words decide.
   If two installed layouts share a language ("Russian" and "Russian - PC"), it uses the one you used last, and before you
   used either, the one the words fit better.
4. Passwords (secure input), shortcuts, mouse clicks and layout switches you make yourself reset it. Numbers, code, links,
   addresses, file names and initials ("J.R.R.") are no reason to switch by themselves. Between wrong words they are retyped with
   them; a link, e-mail address or path right before the wrong words stays as it is.
5. Hebrew has no capitals, so a fix turns a letter typed with Shift into the plain letter (`Akuo` -> `שלום`).

Language packs live in `packs/` (English, Hebrew and Russian are compiled in; others are loaded from
`~/Library/Application Support/keyfix/packs/` or `./packs/`). Build more with:

```sh
pip install wordfreq
python3 tools/build_pack.py fr es de ru it pt     # any language wordfreq covers whose alphabet is <= 60 letters
```

A layout whose language has no pack is simply never auto-fixed.

## Tests

`cargo test --release` runs a typing simulator (fake screen, real engine, real packs), including sentences
like the ones in real text that earlier versions got wrong. `cargo check --features check_macos` type-checks the macOS shim on
non-Mac machines.

The numbers that count come from real text the engine was never tuned on:

```sh
python3 tools/real_cases.py bench            # downloads public corpora and writes bench/{dev,test}{,_ru,_sym}.tsv
# Hebrew + English, two layouts (also: same, mac = what Shift+letter types in Hebrew)
cargo run --release --example realtext -- bench/test.tsv pc
# Hebrew + Russian + English, real key maps of the macOS layouts (also: il-pc, ru-pc, ru-iso, ru-phonetic)
cargo run --release --example realtext -- bench/test.tsv bench/test_ru.tsv bench/test_sym.tsv us,il-mac,ru-mac --summary
```

`_ru` holds everything that involves Russian (news, wiki, reviews, questions and answers, social media comments), `_sym` the lines with
`@ # & % / < >` and the like, which the other files leave out. Emoji and @names are removed from the Russian comments.
Tune on the `dev` files only. The corpora are not part of this repository; each has its own licence.

### Hebrew + English

Held-out result on 2026-12-28 with the test set that the script builds now, text exactly as people wrote it, 5,600 sentences
(63,430 words), on the PC-style and the macOS Hebrew layout (the same unless noted):

| | now |
|---|---|
| wrong-layout sentences that end up fully right | 99.9% |
| wrong fixes in correctly typed text | 0 |
| the same text in lower case and with typos (44,763 words): sentences fully right / wrong fixes | 99.3% (macOS layout 99.4%) / 8 |
| only one or two words, typed on the wrong layout: Hebrew / English | 85.4% / 89.4% |

v0.1 was measured once, on an earlier build of this set (5,577 sentences, 63,388 words, PC-style layout): 96.0% fully right and
159 wrong fixes, 1 per ~400 words.

On the macOS "Hebrew" layout, Shift+letter types nothing (keyfix handles that), except A, C, K and U, which type a letter plus a
vowel point. Removing one takes two Backspaces in Word, Chromium and TextEdit, and keyfix assumes that everywhere (99.9% on this
layout too). If an app removes the whole letter at once, run with `--pointed-backspaces 1`.

(The text messages were split differently when the first version was tuned, so this `test.tsv` contains some that were used for that.)

### Hebrew + Russian + English, all three installed

Held-out result on 2026-12-28 with the macOS layouts U.S., Hebrew and Russian. "Before" is the engine that was tuned for Hebrew and
English only, with the Russian pack added. Sentences that end up fully right, as people wrote them:

| meant | typed on | sentences | before | now |
|---|---|---|---|---|
| Hebrew | English | 1,556 | 95.1% | 99.7% |
| Hebrew | Russian | 1,556 | 95.9% | 99.7% |
| Russian | English | 5,125 | 99.3% | 99.9% |
| Russian | Hebrew | 5,125 | 99.5% | 100.0% (2 wrong) |
| English | Hebrew | 4,044 | 99.7% | 99.8% |
| English | Russian | 4,044 | 99.8% | 99.8% |
| **all** | | 21,450 | 99.0% | 99.9% |
| lower case, with typos | | 25,938 | 98.9% | 99.6% |
| only one or two words | | 13,664 | 83.3% | 86.9% |
| language changes after 4 words, layout does not | | 12,223 | 91.3% | 98.0% |
| with symbols, links, addresses (`_sym`) | | 896 | 91.4% | 93.5% |

Wrong fixes in correctly typed text:

| | words | before | now |
|---|---|---|---|
| Hebrew | 18,447 | 128 | 0 |
| Russian | 52,119 | 12 | 0 |
| English | 44,983 | 1 | 0 |
| lower case, with typos (all three) | 130,233 | 99 | 6 |
| Hebrew and Russian with symbols, links, addresses | 1,149 | 2 | 0 |
| English with symbols, links, addresses | 3,915 | 0 | 2 |

(Part of the English text messages here were used to tune the first, two-language version; see the note above.)

The symbol lines are the weakest full-sentence case: 92% of the English ones end up right, and all of the Hebrew (13) and Russian
(71) ones. Lines with a character that the layout cannot type are skipped, not counted as failures: 23 of the 94 Russian symbol
lines, and a few sentences in the other rows.

The test was run again after each round of fixes; tuning used only the `dev` files. The "Russian - PC" and "Hebrew - PC" layouts give
the same totals to within 0.2 points. On the larger `dev` files, which the engine was tuned on, there are 9 wrong fixes in 399,000
correctly typed words as people wrote them, and 8 in 182,000 words in lower case with typos.

What a third language costs someone who types only Hebrew and English: one- and two-word messages typed on the wrong layout are
fixed a little less often (Hebrew 85.4% -> 82.5%, English 89.4% -> 87.6%), because there is one more way to read them. Longer
sentences lose 0.1 points.

## Known limits (v1)

- Acts on **space** only (never on Return/Tab: by then a chat app has already sent the message).
- No menu-bar UI yet; the app runs in the background.
- Dead-key layouts (accents typed with a prefix key) are not tracked precisely, so the character count of a fix can be off.
- Chinese/Japanese/Korean input methods and non-alphabetic scripts are not supported.
- One- and two-word messages are the weak spot: a short word that is real in both readings ("so"/דם, "to"/אם) is left alone
  until later words give evidence, so about 1 in 8 of them is not fixed (1 in 6 for Hebrew when Russian is installed too).
- Words spelled out letter by letter ("ב ה צ ל ח ה", "U P D A T E D") read as one-letter words in every language. With Russian
  installed they are often left as they are, and now and then turned into the wrong language.
- A web address without `www.` or `https://` typed on the wrong layout (`ynet.co.il` with Hebrew on) stays as it is.
- "Russian - Phonetic" does not work well: its letters sit where the similar Latin ones are, so names and shared words
  ("Manitoba"/"Манитоба") are the same keys in both languages. On the `dev` text about 1 correctly typed Russian word in 900 was
  changed, and that leaves out about a quarter of the sentences, which have characters this layout cannot type.
- Code and formulas read as Russian letters more often than as Hebrew ones. Terminals and code editors are excluded
  by default; in other apps, expect a wrong fix now and then.
- A correct number, symbol or abbreviation right before wrong-layout words is retyped with them: "$100 ghbdtn" becomes
  "%100 привет", "1,000 akuo kfuko" becomes "1ת000 שלום לכולם".
- An unknown name or slang as the very first word can be flipped by mistake (Ctrl+Option+Z undoes it).
- Shift+A, C, K and U on the macOS Hebrew layout are assumed to need two Backspaces. In an app where one is enough, fixing a word
  that starts with them would delete one character too many (see `--pointed-backspaces`).
- Keys you press during the few milliseconds of a replacement can land in the middle of it.
