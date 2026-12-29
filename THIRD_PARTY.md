# Third-party material

KeyFix's own code is under the [MIT licence](LICENSE). It uses no third-party code packages; the compiled app contains only KeyFix and
the Rust standard library (MIT or Apache 2.0, © The Rust Project contributors).

The language packs are different: they are made from other people's word data.

## Language packs: CC BY-SA 4.0

The `.kfpack` files in [`packs/`](packs), including the English, Hebrew and Russian ones built into the app, are derived from the data of
[wordfreq](https://github.com/rspeer/wordfreq) by Robyn Speer. They are available under the
[Creative Commons Attribution-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-sa/4.0/) licence, not under MIT.

**Changes made:** the word lists were filtered, limited to one alphabet, ranked and shortened, and a letter model (character trigrams) was
computed from them. [`tools/build_pack.py`](tools/build_pack.py) is the exact procedure.

wordfreq combines many sources and asks for these to be credited:

- [Google Books Ngrams](http://books.google.com/ngrams)
- [Wikipedia](https://www.wikipedia.org), the free encyclopedia
- The Leeds Internet Corpus, University of Leeds Centre for Translation Studies
- [ParaCrawl](https://paracrawl.eu), a multilingual web crawl
- OpenSubtitles 2018 from [OPUS](https://opus.nlpl.eu/), with data from [OpenSubtitles](https://www.opensubtitles.org/)
- The [SUBTLEX](https://www.ugent.be/pp/experimentele-psychologie/en/research/documents/subtlexus) word lists (SUBTLEX-US, -UK, -CH, -DE and -NL) by Marc Brysbaert
  and colleagues. SUBTLEX is freely available data.

The wordfreq README has the [full list of sources and citations](https://github.com/rspeer/wordfreq#license).
Citation: Robyn Speer. (2022). rspeer/wordfreq: v3.0 (v3.0.2). Zenodo. <https://doi.org/10.5281/zenodo.7199437>

If you share a changed pack, credit these sources too and keep it under CC BY-SA 4.0 or a compatible licence.

## Benchmark text: not included

[`tools/real_cases.py`](tools/real_cases.py) downloads these collections to test and tune KeyFix. They are not part of this repository or the
app. If you download them, their own terms apply, and some do not allow commercial use:

| Collection | Licence |
|---|---|
| [UD English EWT](https://github.com/UniversalDependencies/UD_English-EWT) | CC BY-SA 4.0 |
| [UD English GUM](https://github.com/UniversalDependencies/UD_English-GUM) | CC BY-NC-SA 4.0 |
| [UD Hebrew HTB](https://github.com/UniversalDependencies/UD_Hebrew-HTB) | CC BY-NC-SA 4.0 |
| [UD Hebrew IAHLTwiki](https://github.com/UniversalDependencies/UD_Hebrew-IAHLTwiki) | CC BY-SA 4.0 |
| [UD Russian GSD](https://github.com/UniversalDependencies/UD_Russian-GSD) | CC BY-SA 4.0 |
| [UD Russian Taiga](https://github.com/UniversalDependencies/UD_Russian-Taiga) | CC BY-SA 4.0 |
| [Hebrew sentiment data](https://github.com/omilab/Neural-Sentiment-Analyzer-for-Modern-Hebrew), OMILab | repository under MIT |
| SMS Spam Collection, from [this copy](https://github.com/justmarkham/pycon-2016-tutorial) | see its authors' terms |

## Trademarks

macOS and Mac are trademarks of Apple Inc. KeyFix is not affiliated with Apple.
