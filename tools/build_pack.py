#!/usr/bin/env python3
"""Build a keyfix language pack (.kfpack) from wordfreq data.

usage: build_pack.py LANG [LANG ...]        e.g. en he fr es de ru
needs: pip install wordfreq

A pack = alphabet + dense char-trigram log-prob table + ranked word list (most frequent first).
Format (little endian):
  "KFP1"
  u16 lang_len, lang bytes (utf8)
  u32 alpha_bytes, alpha (utf8; symbol i+1 == i-th char; 0 = word start, A+1 = word end)
  u32 A, then (A+2)^3 f32 : lp[(c1*S + c2)*S + next], S = A+2
  u32 words_bytes, words (utf8, '\n' separated, rank order)
"""
import math, struct, sys, os, unicodedata
from collections import defaultdict
from wordfreq import top_n_list, word_frequency

N_WORDS = 100_000
MAX_ALPHA = 60

def build(lang, out_dir):
    cand = [w.lower() for w in top_n_list(lang, 300_000, wordlist="large")]
    freq = {}
    for w in cand:
        if w not in freq:
            freq[w] = word_frequency(w, lang, wordlist="large")
    # alphabet: alphabetic chars with enough probability mass among the top words
    mass = defaultdict(float); total = 0.0
    for w in list(freq)[:N_WORDS]:
        for c in w:
            if c.isalpha(): mass[c] += freq[w]; total += freq[w]
    script = lambda c: unicodedata.name(c, "X").split()[0]
    by_script = defaultdict(float)
    for c, m in mass.items(): by_script[script(c)] += m
    main_script = max(by_script, key=by_script.get)
    alpha = sorted(c for c, m in mass.items() if m / total >= 2e-5 and script(c) == main_script)
    if "'" in "".join(freq) and sum(1 for w in list(freq)[:N_WORDS] if "'" in w) > 200:
        alpha.append("'")
    if len(alpha) > MAX_ALPHA:
        raise SystemExit(f"{lang}: alphabet too large ({len(alpha)}) - script not supported in v1")
    aset = set(alpha)
    words = [w for w in freq if w and all(c in aset for c in w)][:N_WORDS]
    A = len(alpha); S = A + 2
    idx = {c: i + 1 for i, c in enumerate(alpha)}
    tri = defaultdict(float); ctx = defaultdict(float)
    for w in words:
        wt = math.sqrt(freq[w])
        s = [0, 0] + [idx[c] for c in w] + [A + 1]
        for i in range(2, len(s)):
            tri[(s[i-2], s[i-1], s[i])] += wt; ctx[(s[i-2], s[i-1])] += wt
    tot = sum(ctx.values()); k = 0.02 * tot / max(1, len(ctx)); V = A + 1
    lp = [0.0] * (S * S * S)
    for c1 in range(0, A + 1):
        for c2 in range(0, A + 1):
            cc = ctx.get((c1, c2), 0.0)
            for nx in range(1, A + 2):
                lp[(c1 * S + c2) * S + nx] = math.log((tri.get((c1, c2, nx), 0.0) + k) / (cc + k * V))
    b_alpha = "".join(alpha).encode(); b_lang = lang.encode(); b_words = "\n".join(words).encode()
    blob = b"KFP1" + struct.pack("<H", len(b_lang)) + b_lang + struct.pack("<I", len(b_alpha)) + b_alpha
    blob += struct.pack(f"<I{len(lp)}f", A, *lp) + struct.pack("<I", len(b_words)) + b_words
    path = os.path.join(out_dir, f"{lang}.kfpack")
    open(path, "wb").write(blob)
    print(f"{lang}: alphabet {A} chars, {len(words)} words, {len(blob)/1e6:.2f} MB -> {path}")

if __name__ == "__main__":
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "packs")
    os.makedirs(out, exist_ok=True)
    for l in sys.argv[1:] or ["en", "he"]:
        build(l, out)
