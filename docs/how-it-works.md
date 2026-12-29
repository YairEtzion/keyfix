# How it works

[Documentation index](README.md)

## From key press to fix

1. **Read the layouts.** When KeyFix starts, it asks macOS which keyboard layouts are enabled and what every key types in each.
2. **Remember keys, not letters.** While you type, it keeps the physical keys you pressed. The same keys can then be read
   through any layout: the keys that type `akuo` in English type `שלום` in Hebrew.
3. **Score each reading.** At every space, it reads up to the last five words through each layout that has a language pack and
   estimates how likely each reading is in that language.
4. **Fix if the evidence is strong enough.** If another layout is clearly more likely, KeyFix deletes the wrong words,
   types the other reading and switches the layout.

## What counts as evidence

The score for a word combines:

- how common the word is in that language
- common additions to a word: the Hebrew prefixes ו, ש, ה, ב, ל, מ and כ, and the English `'s`
- for words not in the list, how typical the letter sequences are (a character-trigram model)
- what punctuation and capitals usually do

The words are judged together, so a short ambiguous word can be fixed later, when the next words make things clear. Some rules
make KeyFix more careful:

- **The middle of a line needs more evidence** than the place where you started typing. Forgetting to switch before you start
  is the usual mistake. A layout you have just picked yourself also needs more evidence before KeyFix changes it.
- **With three languages, the winner must also clearly beat the third.** If it does not, nothing happens until later words decide.
- **Numbers, code, links, addresses, file names and initials** ("J.R.R.") are no reason to switch by themselves. Between wrong
  words they are retyped along with them. A link, e-mail address or path just before the wrong words stays as it is.
- **Hebrew has no capitals**, so a letter typed with Shift becomes the plain letter: `Akuo` becomes `שלום`.

## What makes it start over

KeyFix forgets the words it was following when you click the mouse, use a shortcut, press a key such as Return, Tab or an arrow,
switch the layout yourself, enter a password field, or stop typing for more than 15 seconds.

## Undo and pause

**Ctrl+Option+Z** works right after a fix. It restores your text and the layout you were using. Typing another key, clicking,
switching the layout or waiting more than 15 seconds ends the chance to undo.

Undone words are left alone until KeyFix quits, unless they are part of a longer phrase that is clearly in the other language.
Backspace is not an undo: after a fix it only deletes, as usual.

**Ctrl+Option+K** pauses and resumes. While paused, KeyFix ignores what you type.

KeyFix listens to the keyboard without blocking any keys, so the app you are in receives these two shortcuts as well.

## Layouts

KeyFix needs at least two enabled layouts that have a language pack. With fewer, it exits. It reads the list only at startup, so
quit and reopen it after you add or remove a layout.

If two of your layouts share a language, such as "Russian" and "Russian - PC", KeyFix switches to the one you used last. If you
have used neither yet, it picks the one the words fit better.

A layout whose language has no pack is never fixed, and KeyFix never switches to it.

## Language packs

A pack holds one language's alphabet, letter model and list of words in order of frequency.

- **English, Hebrew and Russian** are built into the app.
- **French, German and Spanish** packs are in [`packs/`](../packs), but they are not built into the app and nobody has measured
  how well they work. To try one, copy it into the folder below and restart KeyFix.
- **Other languages** need a pack that you [build yourself](development.md#build-a-language-pack).

KeyFix looks for a pack first in `~/Library/Application Support/keyfix/packs/`, then in `packs/` inside the folder it was started
from, and then among the built-in ones. A pack of yours can therefore replace a built-in one.

[THIRD_PARTY.md](../THIRD_PARTY.md) says where the word data comes from and which licence the packs have.

## Permissions and privacy

KeyFix needs two macOS permissions:

- **Input Monitoring**, to see which keys you press
- **Accessibility** (**Device Control and Data Access** on macOS 27), to delete the wrong text and type the right one

An app with these permissions can see what you type, so here is what KeyFix does with it:

- **No network.** The app has no network code.
- **Nothing you type is saved to disk.** In memory, it holds the keys of up to five recent words plus the one you are typing, the text
  around its last fix, and the words you have undone. It is all gone when KeyFix quits.
- **Password fields are skipped.** When macOS reports secure input, KeyFix clears the recent words and records nothing. A password
  typed in a field that does not turn on secure input is treated like other text.
- **Excluded apps are not fixed, but their keys are still seen.** KeyFix checks which app is in front only when it is about to
  make a fix. Until then, keys typed there are held in memory like any others.
- **Messages.** For each fix, KeyFix writes a line with the number of characters, the layout and the timing, without the words.
- **`--verbose` prints what you type.** This terminal option shows your recent words at every space, in every app, except during
  secure input. It is off unless you ask for it. Avoid it when your terminal output is shared or saved.

## Apps where it makes no fixes

By default: Terminal, iTerm2, Warp, Ghostty, Alacritty, kitty, VS Code, Xcode and the JetBrains editors. When you run KeyFix from a
terminal, you can [change this list](development.md#options).
