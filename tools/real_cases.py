#!/usr/bin/env python3
"""Build the real-text benchmark for examples/realtext.rs.   usage: real_cases.py OUT_DIR

Downloads public corpora (news, wiki, email, reviews, Facebook comments, text messages) and writes dev.tsv / test.tsv.
Line format: kind <tab> layout active at the start <tab> (layout the user means <tab> text)+
"""
import os, random, re, sys, unicodedata, urllib.request

UD = "https://raw.githubusercontent.com/UniversalDependencies/"
FB = "https://raw.githubusercontent.com/omilab/Neural-Sentiment-Analyzer-for-Modern-Hebrew/master/data/"
SMS = "https://raw.githubusercontent.com/justmarkham/pycon-2016-tutorial/master/data/sms.tsv"
EWT, GUM, HTB, WIKI = (UD + x for x in ("UD_English-EWT/master/en_ewt-ud-", "UD_English-GUM/master/en_gum-ud-",
                                        "UD_Hebrew-HTB/master/he_htb-ud-", "UD_Hebrew-IAHLTwiki/master/he_iahltwiki-ud-"))
EN = re.compile(r"""^[A-Za-z0-9 .,!?'"():;\-]+$""")
HE = re.compile(r"""^[א-ת0-9 .,!?'"():;\-]+$""")

def get(url, cache):
    path = os.path.join(cache, url.rsplit("/", 1)[1])
    if not os.path.exists(path): urllib.request.urlretrieve(url, path)
    return open(path, encoding="utf8", errors="ignore").read().splitlines()

def norm(s):
    s = "".join(c for c in unicodedata.normalize("NFKC", s) if unicodedata.category(c) not in ("Mn", "Cf"))
    for a, b in zip("“”״׳’‘–—־", "\"\"\"'''---"): s = s.replace(a, b)
    s = re.sub(r"\s+([.,!?:;)])", r"\1", s.replace("…", "...")); s = re.sub(r"\(\s+", "(", s)
    s = re.sub(r'(^|\s)"\s+(.*?)\s*"(?=\s|$|[.,!?])', r'\1"\2"', s)
    if re.search("[א-ת]", s): s = re.sub(r"([.,!?])(?=[^\W\d_]{2})", r"\1 ", s)
    return re.sub(r"\s+", " ", s).strip()

def clean(lines, rx, lo=3, hi=25):
    out = {}
    for s in map(norm, lines):
        n = len(s.split())
        if rx.match(s) and lo <= n <= hi and sum(any(c.isalpha() for c in w) for w in s.split()) >= min(lo, 3): out[s] = 1
    out = list(out); random.shuffle(out); return out

def typo(s, p=0.06):
    out = []
    for w in s.split():
        if len(w) > 3 and random.random() < p:
            i, k = random.randrange(1, len(w) - 1), random.random()
            w = w[:i] + w[i+1] + w[i] + w[i+2:] if k < .4 else w[:i] + w[i+1:] if k < .7 else w[:i] + w[i] + w[i:]
        out.append(w)
    return " ".join(out)

def short(ss):
    cut = (" ".join(s.split()[:random.choice([1, 2])]) for s in ss)
    return [t for t in cut if any(c.isalpha() for c in t)]

def main(out):
    random.seed(7)
    cache = os.path.join(out, "corpora"); os.makedirs(cache, exist_ok=True)
    ud = lambda *urls: [l[9:] for u in urls for l in get(u + ".conllu", cache) if l.startswith("# text = ")]
    fb = lambda f: [l.rsplit("\t", 1)[0] for l in get(FB + f, cache)]
    sms = clean([l.split("\t", 1)[1] for l in get(SMS, cache) if l.startswith("ham")], EN, 1)
    half = len(sms) // 2
    sets = {
        "dev": dict(en=clean(ud(EWT + "train", EWT + "dev"), EN), sms=sms[:half], hechat=clean(fb("token_train.tsv"), HE),
                    heform=clean(ud(HTB + "train", WIKI + "train", HTB + "dev", WIKI + "dev"), HE)),
        "test": dict(en=clean(ud(EWT + "test", GUM + "test"), EN), sms=sms[half:], hechat=clean(fb("token_test.tsv"), HE),
                     heform=clean(ud(HTB + "test", WIKI + "test"), HE)),
    }
    seen = {s for v in sets["dev"].values() for s in v}
    for k, v in sets["test"].items(): sets["test"][k] = [s for s in v if s not in seen]
    for name, d in sets.items():
        d["sms_lower"] = [s.lower() for s in d["sms"]]
        d["sms_lower_typo"] = [typo(s) for s in d["sms_lower"]]
        d["he_typo"] = [typo(s) for s in d["hechat"]]
        d["short_en"], d["short_he"] = short(d["sms_lower"]), short(d["hechat"])
        with open(os.path.join(out, name + ".tsv"), "w", encoding="utf8") as f:
            for kind, ss in d.items():
                me, other = ("il", "us") if "he" in kind else ("us", "il")
                for s in ss: f.write(f"wrong_{kind}\t{other}\t{me}\t{s} \nok_{kind}\t{me}\t{me}\t{s} \n")
            he, en = d["hechat"] + d["heform"], d["en"]
            for i in range(min(len(he), len(en), 3000)):
                w = lambda s, n: " ".join(s.split()[:n])
                f.write(f"mix_he_then_en\til\til\t{w(he[i], 4)} \tus\t{w(en[i], 6)} \nmix_en_then_he\tus\tus\t{w(en[-i-1], 4)} \til\t{w(he[-i-1], 6)} \n")
        print(name, {k: len(v) for k, v in d.items()})

main(sys.argv[1] if len(sys.argv) > 1 else "bench")
