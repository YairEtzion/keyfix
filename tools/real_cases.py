#!/usr/bin/env python3
"""Build the real-text benchmark for examples/realtext.rs.   usage: real_cases.py OUT_DIR

Downloads public corpora (news, wiki, email, reviews, questions, social media comments, text messages) and writes, for dev and test:
  dev.tsv      Hebrew and English
  dev_ru.tsv   every case that involves Russian: Russian text, English and Hebrew typed on the Russian layout, mixes
  dev_sym.tsv  lines with @ # & % / < > { } ... (addresses, links, hashtags, code), which the other two files leave out
Line format: kind <tab> layout active at the start (us, il, ru) <tab> (layout the user means <tab> text)+
"""
import html, os, random, re, sys, unicodedata, urllib.request

UD = "https://raw.githubusercontent.com/UniversalDependencies/"
FB = "https://raw.githubusercontent.com/omilab/Neural-Sentiment-Analyzer-for-Modern-Hebrew/master/data/"
SMS = "https://raw.githubusercontent.com/justmarkham/pycon-2016-tutorial/master/data/sms.tsv"
EWT, GUM, HTB, WIKI = (UD + x for x in ("UD_English-EWT/master/en_ewt-ud-", "UD_English-GUM/master/en_gum-ud-",
                                        "UD_Hebrew-HTB/master/he_htb-ud-", "UD_Hebrew-IAHLTwiki/master/he_iahltwiki-ud-"))
GSD, TAIGA = (UD + x for x in ("UD_Russian-GSD/master/ru_gsd-ud-", "UD_Russian-Taiga/master/ru_taiga-ud-"))
EN = re.compile(r"""^[A-Za-z0-9 .,!?'"():;\-]+$""")
HE = re.compile(r"""^[א-ת0-9 .,!?'"():;\-]+$""")
RU = re.compile(r"""^[А-Яа-яЁё0-9 .,!?'"():;\-]+$""")
SYM = r"@#$%^&*+=_<>{}\[\]/\\|~"
EN_SYM, HE_SYM, RU_SYM = (re.compile(f"""^(?=.*[{SYM}])[{abc}0-9 .,!?'"():;{SYM}\\-]+$""") for abc in ("A-Za-z", "א-ת", "А-Яа-яЁё"))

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

def ru_text(cache, url, genres):
    """Sentences of a Russian treebank file whose genre matches, without user names, hashtag signs and emoji."""
    out, genre = [], ""
    for l in get(url + ".conllu", cache):
        if l.startswith("# genre = "): genre = l[10:]
        elif l.startswith("# text = ") and re.match(genres, genre):
            s = html.unescape(html.unescape(l[9:])).translate(str.maketrans("«»„“”", '"' * 5))
            s = re.sub(r"@[\w\-]+", " ", s) if genre == "social" else s
            out.append("".join(" " if unicodedata.category(c) in ("So", "Sk", "Co", "Cs") else c for c in s.replace("``", '"').replace("''", '"')).strip())
    return out

LAYOUT = dict(en="us", he="il", ru="ru")
def write_ru(out, name, d, ru):
    """d: the Hebrew and English sentences of dev.tsv / test.tsv, ru: chat-like and formal Russian"""
    ru["ruchat_lower"] = [s.lower() for s in ru["ruchat"]]
    ru["ruchat_typo"] = [typo(s) for s in ru["ruchat_lower"]]
    ru["short_ru"] = short(ru["ruchat_lower"])
    w = lambda s, n: " ".join(s.split()[:n])
    with open(os.path.join(out, name + "_ru.tsv"), "w", encoding="utf8") as f:
        for kind, ss in ru.items():
            for s in ss: f.write(f"wrong_{kind}@us\tus\tru\t{s} \nwrong_{kind}@il\til\tru\t{s} \nok_{kind}\tru\tru\t{s} \n")
        for kind, ss in d.items():
            me = "il" if "he" in kind else "us"
            for s in ss: f.write(f"wrong_{kind}@ru\tru\t{me}\t{s} \n")
        text = dict(en=d["en"] + d["sms"], he=d["hechat"] + d["heform"], ru=ru["ruchat"] + ru["ruform"])
        for ss in text.values(): random.shuffle(ss)
        for a, b in (("ru", "en"), ("en", "ru"), ("ru", "he"), ("he", "ru")):
            for x, y in list(zip(text[a], reversed(text[b])))[:3000]:
                f.write(f"mix_{a}_then_{b}\t{LAYOUT[a]}\t{LAYOUT[a]}\t{w(x, 4)} \t{LAYOUT[b]}\t{w(y, 6)} \n")
    print(name + "_ru", {k: len(v) for k, v in ru.items()})

def write_sym(out, name, sym):
    with open(os.path.join(out, name + "_sym.tsv"), "w", encoding="utf8") as f:
        for k, ss in sym.items():
            for s in ss:
                f.write(f"ok_sym_{k}\t{LAYOUT[k]}\t{LAYOUT[k]}\t{s} \n")
                for o in LAYOUT:
                    if o != k: f.write(f"wrong_sym_{k}@{LAYOUT[o]}\t{LAYOUT[o]}\t{LAYOUT[k]}\t{s} \n")
    print(name + "_sym", {k: len(v) for k, v in sym.items()})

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

    # Russian and symbols come after, with their own seed, so that dev.tsv and test.tsv stay what they were
    random.seed(11)
    chat, formal = "social|QA|review", "(?!social|QA|review)"
    read = lambda rx, genres, *urls: clean([s for u in urls for s in ru_text(cache, u, genres)], rx)
    # Taiga's train-a file is large: questions and answers in it are kept for the test set, comments and reviews for dev
    src = {"dev": ((TAIGA + "dev", chat), (TAIGA + "train-a", "social|review")), "test": ((TAIGA + "test", chat), (TAIGA + "train-a", "QA"))}
    form = {"dev": (GSD + "train", GSD + "dev", TAIGA + "dev"), "test": (GSD + "test", TAIGA + "test")}
    raw_en = {"dev": ud(EWT + "train", EWT + "dev"), "test": ud(EWT + "test", GUM + "test")}
    raw_sms = [html.unescape(l.split("\t", 1)[1]) for l in get(SMS, cache) if l.startswith("ham")]
    raw_he = {"dev": fb("token_train.tsv") + ud(HTB + "train", WIKI + "train"), "test": fb("token_test.tsv") + ud(HTB + "test", WIKI + "test")}
    seen_ru, seen_sym = set(), set()
    for name, d in sets.items():
        def fresh(ss, seen):
            ss = [s for s in ss if s not in seen]; seen.update(ss); return ss
        both = lambda rx: [s for u, g in src[name] for s in read(rx, g, u)]
        ru = dict(ruchat=fresh(both(RU)[:6000], seen_ru), ruform=fresh(read(RU, formal, *form[name]), seen_ru))
        write_ru(out, name, d, ru)
        sms_part = raw_sms[::2] if name == "dev" else raw_sms[1::2]
        write_sym(out, name, {k: fresh(v, seen_sym) for k, v in dict(en=clean(raw_en[name] + sms_part, EN_SYM, 1), he=clean(raw_he[name], HE_SYM, 1),
                                 ru=both(RU_SYM) + read(RU_SYM, formal, *form[name])).items()})

main(sys.argv[1] if len(sys.argv) > 1 else "bench")