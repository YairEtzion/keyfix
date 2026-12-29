# Known limits

[Documentation index](README.md)

If KeyFix changes something it should not have, press **Ctrl+Option+Z** before you type anything else.

## When it acts

- **Only on space.** It does nothing on Return or Tab, because by then a chat app has already sent the message. The last word of a
  message is checked only if you type a space after it.
- **Keys pressed during a replacement** can land in the middle of it. The replacement takes a few milliseconds.
- **No menu bar icon or settings window.** The app runs in the background, and its options are available only
  [from a terminal](development.md#run-it-from-a-terminal).

## Text it may miss

- **One- and two-word messages.** A short word that is real in both readings (`so` and `דם`, or `to` and `אם`) is left alone until later
  words give evidence. About 1 in 8 of these messages is not fixed, or 1 in 6 for Hebrew typed on the English layout when Russian
  is installed too. See the [benchmarks](benchmarks.md).
- **Web addresses without `www.` or `https://`.** If you type `ynet.co.il` with Hebrew on, it stays as it is.
- **Words spelled out letter by letter** ("U P D A T E D", or the Hebrew below) look like one-letter words in every language. With
  Russian installed they are often left as they are, and now and then turned into the wrong language.

  `ב ה צ ל ח ה`

## Text it may change by mistake

- **An unknown name or slang as the very first word** can be flipped.
- **Code and formulas** read as Russian letters more often than as Hebrew ones. KeyFix makes no fixes in
  [common terminals and code editors](how-it-works.md#apps-where-it-makes-no-fixes) by default. In other apps, expect a wrong fix now and then.
- **A correct number, symbol or abbreviation just before wrong words** is retyped with them:

  | Typed | Result | Layouts |
  |---|---|---|
  | `$100 ghbdtn` | `%100 привет` | U.S. and Russian |
  | `1,000 akuo kfuko` | <code dir="rtl">1ת000 שלום לכולם</code> | U.S. and Hebrew |

## Layouts and languages

- **Only English, Hebrew and Russian are built in and measured.** French, German and Spanish packs exist but are untested.
  See [Language packs](how-it-works.md#language-packs).
- **"Russian - Phonetic" does not work well.** Its letters sit where the similar Latin ones are, so names and shared words
  ("Manitoba" and "Манитоба") use the same keys in both languages. In a 2026-12-28 run on tuning text, about 1 correctly typed Russian word in
  900 was changed. That leaves out about a quarter of the sentences, which have characters this layout cannot type.
- **Dead keys** (accents typed with a prefix key) are not tracked precisely, so a fix can delete the wrong number of characters.
- **Chinese, Japanese and Korean input methods** and non-alphabetic scripts are not supported.
- **Shift+A, C, K and U on the macOS Hebrew layout** type a letter plus a vowel point, and KeyFix assumes these need two Backspaces. In an
  app where one is enough, fixing a word that starts with one would delete one character too many.
  The [`--pointed-backspaces 1`](development.md#options) option changes this.
