# Language packs

Each `.kfpack` file holds one language: its alphabet, a letter model (character trigrams) and a ranked word list.
English, Hebrew and Russian are compiled into KeyFix. French, German and Spanish are here to try, but have not been measured.

[`tools/build_pack.py`](../tools/build_pack.py) builds them and describes the file format.

**Licence:** the packs are derived from [wordfreq](https://github.com/rspeer/wordfreq) by Robyn Speer and are under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), not MIT like the code.
See [THIRD_PARTY.md](../THIRD_PARTY.md) for the sources to credit and the changes made.
