# Benchmarks

[Documentation index](README.md)

## Summary

- Of full sentences typed on the wrong layout, 99.9% end up exactly right, with Hebrew and English or with Russian as well.
- Full sentences typed correctly, as people wrote them, had no wrong fixes. Other kinds of correct text had a few, listed below.
- One- and two-word messages are much harder: 82.5% to 89.4%, depending on the language and layouts.

**Dates.** The figures for the current engine were reproduced on 2026-12-29. Figures marked † were measured on 2026-12-28
and not run again: the earlier engines, the `dev` files and the other layout variants.

## Method

A program types real text into the real engine, key by key, and applies the fixes to a simulated screen. The simulated user never
switches layout. A sentence counts as **fully right** only if the final screen matches the intended text exactly. The one exception is
look-alike characters: Hebrew quotation marks count as equal to `"` and `'`, and Ë as equal to Ё.
A **wrong fix** is a fix made in text that was typed correctly.

The text comes from public collections:

| Language | Sources |
|---|---|
| English | web text and other genres (Universal Dependencies EWT and GUM), text messages |
| Hebrew | news and Wikipedia (Universal Dependencies HTB and IAHLTwiki), social media comments |
| Russian | news, wiki, reviews, questions and answers, social media comments (Universal Dependencies GSD and Taiga) |

It is split into `dev` files, used for tuning, and `test` files. All results below are for `test` unless they say `dev`.

What to keep in mind:

- **The text is filtered.** Each line uses one alphabet, has at most 25 words and contains only ordinary punctuation; lines with symbols are
  measured separately. Most lines have at least three words, but text messages can be shorter. Spacing and quotation marks are tidied.
- **Mixed text is barely covered.** Real lines that mix alphabets, such as a Hebrew sentence with an English word in it, were not measured.
  The only mixed lines are the ones built for the "language changes" rows.
- **Every line ends with a space.** KeyFix acts only on space, so a last word followed directly by Return would not be fixed. This
  matters most for the short messages.
- **The test was run again after each round of fixes.** Tuning used only the `dev` files.
- **Some test text messages are not fully held out.** They were split differently when the first version was tuned, so the test
  set contains some that were used for that.
- **Lines that the layout cannot type are skipped**, not counted as failures.
- **Emoji and @names are removed** from the Russian comments.
- **Only the engine is tested.** The runs do not cover how individual apps handle the replacement.

## Hebrew and English

5,600 sentences (63,430 words). The PC-style and the macOS Hebrew layouts give the same result unless noted. These runs use
approximate copies of the Hebrew layouts; the three-layout runs below use key maps read from macOS.

| Typed on the wrong layout | Fully right |
|---|---|
| Sentences as people wrote them | 99.9% |
| Lower case, some with typos (4,263 sentences, 44,763 words) | 99.3% (macOS layout 99.4%) |
| One or two words, Hebrew (807 messages) | 85.4% |
| One or two words, English (1,720 messages) | 89.4% |

| Typed on the correct layout | Words | Wrong fixes |
|---|---|---|
| Sentences as people wrote them | 63,430 | 0 |
| Lower case, some with typos | 44,763 | 8 |
| One or two words | 3,820 | 1 |

| Language changes after up to 4 words, layout does not | Sentences | Fully right |
|---|---|---|
| English, then Hebrew | 1,556 | 96.6% (macOS layout 96.5%) |
| Hebrew, then English | 1,556 | 99.0% |

### The first version †

The first version was measured once, on an earlier build of this test set (5,577 sentences, 63,388 words, PC-style layout). It got 96.0%
of sentences fully right and made 159 wrong fixes, about 1 per 400 words.

### Vowel points on the macOS Hebrew layout

On the macOS "Hebrew" layout, Shift with most letters types nothing, which KeyFix handles. Shift with A, C, K or U types a letter plus a
vowel point. Removing one took two Backspaces in Word, Chromium and TextEdit †, and KeyFix assumes the same everywhere. See
[`--pointed-backspaces`](development.md#options) for apps that behave differently.

## Hebrew, Russian and English together

All three layouts installed, using the macOS key maps for U.S., Hebrew and Russian. "Before †" is the engine tuned for Hebrew and English
only, with the Russian pack added.

### Typed on the wrong layout

Sentences as people wrote them:

| Meant | Typed on | Sentences | Before † | Now |
|---|---|---|---|---|
| Hebrew | English | 1,556 | 95.1% | 99.7% |
| Hebrew | Russian | 1,556 | 95.9% | 99.7% |
| Russian | English | 5,125 | 99.3% | 99.9% |
| Russian | Hebrew | 5,125 | 99.5% | 99.96% (all but 2) |
| English | Hebrew | 4,044 | 99.7% | 99.8% |
| English | Russian | 4,044 | 99.8% | 99.8% |
| **All** | | 21,450 | 99.0% | 99.9% |

Harder text, all directions together:

| Kind of text | Lines | Before † | Now |
|---|---|---|---|
| Lower case, some with typos | 25,938 | 98.9% | 99.6% |
| One or two words | 13,664 | 83.3% | 86.9% |
| Language changes after up to 4 words, layout does not | 12,223 | 91.3% | 98.0% |
| With symbols, links or addresses | 896 | 91.4% | 93.5% |

Lines with symbols are the weakest full-sentence case. About 92% of the English ones end up right, and all of the Hebrew (13) and Russian
(71) ones. Another 23 of the 94 Russian symbol lines were skipped because the layout cannot type them, as were a few sentences
in the other rows.

### Typed on the correct layout

| Text | Words | Wrong fixes before † | Wrong fixes now |
|---|---|---|---|
| Hebrew sentences | 18,447 | 128 | 0 |
| Russian sentences | 52,119 | 12 | 0 |
| English sentences | 44,983 | 1 | 0 |
| **All sentences as people wrote them** | 115,549 | 141 | 0 |
| Lower case, some with typos, all three | 130,233 | 99 | 6 |
| One or two words, all three | 10,319 | not recorded | 1 |
| Hebrew and Russian with symbols, links or addresses | 1,149 | 2 | 0 |
| English with symbols, links or addresses | 3,915 | 0 | 2 |

### What a third language costs

If you type only Hebrew and English, having Russian installed gives every word one more possible reading. Results for text typed on the
other of your two layouts:

| | Two layouts | Three layouts |
|---|---|---|
| One or two words, Hebrew | 85.4% | 82.5% |
| One or two words, English | 89.4% | 87.6% |

Longer sentences lose about 0.1 points.

### Other layouts and the `dev` files †

- "Russian - PC" and "Hebrew - PC" gave the same totals to within 0.2 points.
- "Russian - Phonetic" does not work well. On the `dev` text, about 1 correctly typed Russian word in 900 was changed. That leaves out
  about a quarter of the sentences, which have characters this layout cannot type.
- The `dev` files are larger, but the engine was tuned on them. They had 9 wrong fixes in 399,000 correctly typed words as people
  wrote them, and 8 in 182,000 words in lower case with typos.

## Speed

On the developer's Mac on 2026-12-29, the engine's decision at a space took a median of 1.6 µs, and 3.1 µs at the 99th percentile. This is
only the decision. It leaves out asking macOS for the active layout and app, deleting and retyping the text, and the
time the app you are typing in needs to show it.

```sh
cargo run --release --example bench
```

## Run it yourself

Run these from the root of the repository. The first command downloads the text; it needs Python 3 and a network connection.

```sh
python3 tools/real_cases.py bench

# Hebrew and English: PC-style layout, then the macOS layout
cargo run --release --example realtext -- bench/test.tsv pc
cargo run --release --example realtext -- bench/test.tsv mac

# Hebrew, Russian and English
cargo run --release --example realtext -- bench/test.tsv bench/test_ru.tsv bench/test_sym.tsv us,il-mac,ru-mac --summary
```

The script writes a `dev` and a `test` version of three files:

| File | Contents |
|---|---|
| `test.tsv` | Hebrew and English |
| `test_ru.tsv` | Everything that involves Russian |
| `test_sym.tsv` | Lines with `@ # & % / < >` and similar characters, which the other two leave out |

In the output, `exact%` is the share of lines that end up fully right. In rows for correctly typed text, `fixes` is the number of wrong
fixes. [Development](development.md#examples) lists the other layouts and options.

If you change the engine, tune on the `dev` files only. The text collections are not part of this repository, and each has [its own licence](../THIRD_PARTY.md#benchmark-text-not-included).
