<p align="center">
  <img src="docs/assets/icon-256.png" width="128" height="128" alt="KeyFix icon">
</p>

<h1 align="center">KeyFix</h1>

<p align="center">
  A free macOS app that fixes text you typed on the wrong keyboard layout, as you type.<br>
  <a href="https://yairetzion.github.io/keyfix/">Website</a> · <a href="docs/README.md">Documentation</a>
</p>

You start typing, look up, and it says `akuo` because the English layout was still on. KeyFix notices when you press space,
replaces the word with `שלום`, and switches the layout so you can carry on.

| You meant | Without KeyFix | With KeyFix |
|---|---|---|
| Hebrew | `akuo` | `שלום` |
| Hebrew | `cuer yuc` | `בוקר טוב` |
| English | `עםםג צםרמןמע` | `good morning` |
| Russian | `ghbdtn` | `привет` |
| English | `руддщ` | `hello` |

## Why use it

- **Automatic.** It checks at every space. There is no shortcut to remember and nothing to select.
- **Uses the layouts you already have.** It reads them from macOS when it starts.
- **English, Hebrew and Russian are built in**, in any combination, including all three at once.
- **Stays on your Mac.** The app has no network code. [What it sees and keeps](docs/how-it-works.md#permissions-and-privacy)
- **Easy to undo.** One shortcut brings back what you typed, and KeyFix remembers to leave those words alone.

## Install

There is no download yet, so you build it from source. You need:

- a Mac with at least two keyboard layouts enabled, in two of the built-in languages
- Rust, from [rustup.rs](https://rustup.rs)
- the Xcode Command Line Tools (`xcode-select --install`)

```sh
git clone https://github.com/YairEtzion/keyfix.git
cd keyfix
./tools/install_mac.sh
```

This builds KeyFix, puts it in `/Applications` and opens it. Then:

1. In System Settings > Privacy & Security, allow **KeyFix** under **Input Monitoring** and **Accessibility**
   (on macOS 27, Accessibility is called **Device Control and Data Access**).
2. Quit it with `pkill -x keyfix` and open it again from Applications.
3. To start it with your Mac, add it in System Settings > General > Login Items.

KeyFix has no window or menu bar icon. To try it, open TextEdit, type a word on the wrong layout and press space.
To update, run `git pull` and the install script again. Without a Developer ID certificate, macOS may ask for the permissions
again after an update ([more on signing](docs/development.md#install-and-signing)).

## Everyday use

| Shortcut | What it does |
|---|---|
| **Ctrl+Option+Z** | Undoes a fix, right after it happens and before you type anything else |
| **Ctrl+Option+K** | Pauses or resumes KeyFix |

It ignores password fields that use macOS secure input. By default it makes no fixes in common terminals and code editors.

## How well it works

Measured by simulating the typing of real text from a separate test set, with a space after the last word:

- **99.9%** of full sentences typed on the wrong layout end up exactly right, with two layouts or all three.
- **No wrong fixes** in full sentences typed correctly, as people wrote them: 63,430 words with Hebrew and English, 115,549 with
  all three. Lower-case text with typos had 8 and 6.
- **85 to 89%** of one- and two-word messages are fixed with Hebrew and English installed.
- The decision at a space takes a median of **1.6 µs** on the developer's Mac, not counting the time to replace the text.

[All results, the method and how to reproduce them](docs/benchmarks.md)

## Main limits

- **Very short messages are the weak spot.** Some short words are real in both languages (`so` is also `דם`), so KeyFix waits for more words.
- **It only acts on space.** If you press Return straight after the last word, that word is not checked.
- **Wrong fixes can happen**, for example with an unknown name or slang as the first word. Ctrl+Option+Z undoes them.
- **Other languages need a language pack**, and only the three built-in ones have been measured.

[All known limits](docs/limitations.md)

## Learn more

- [How it works](docs/how-it-works.md): detection, layouts, language packs, permissions and privacy
- [Benchmarks](docs/benchmarks.md): every table, and what the numbers do not cover
- [Development](docs/development.md): terminal use, options, tests and building language packs

## Licence

KeyFix is free to use, change and share. The code is under the [MIT licence](LICENSE). The language packs are made from
[wordfreq](https://github.com/rspeer/wordfreq) data and are under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
[Credits and third-party terms](THIRD_PARTY.md)
