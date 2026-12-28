"""Write the lookups TRAINING scenarios (evals/lookups-train): other questions than
the test set's (make_scenarios.py), never the same match, fact or guide. They are run
through Yap's own Chat code to collect trajectories; the ones that pass are kept as
fine-tuning examples (evals/lookups/README.md).

    python evals/lookups/make_train.py <results_dec2026.txt>

The results file: one line per match, `league date home hs - as away FT [scorers]`,
from ESPN's scoreboard (the test set's matches, 19-27 Dec in the Premier League and
Scottish Premiership, are skipped).
"""
import json
import pathlib
import random
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
random.seed(7)

TEST_DATES = {"eng.1": range(19, 28), "sco.1": range(19, 28)}
LEAGUE = {"eng.1": "Premier League", "sco.1": "Scottish Premiership", "esp.1": "La Liga",
          "uefa.champions": "Champions League"}
SHORT = {"Manchester United": "Man United", "Manchester City": "Man City", "Tottenham Hotspur": "Spurs",
         "Heart of Midlothian": "Hearts", "Brighton & Hove Albion": "Brighton", "Wolverhampton Wanderers": "Wolves",
         "Nottingham Forest": "Forest", "Newcastle United": "Newcastle", "AFC Bournemouth": "Bournemouth"}
MONTH_DAY = lambda d: f"{int(d[6:])}{'th' if 11 <= int(d[6:]) <= 13 else {1: 'st', 2: 'nd', 3: 'rd'}.get(int(d[6:]) % 10, 'th')} of December 2026"

TEMPLATES = [
    "What was the score in {h} v {a} on the {day}?",
    "How did {h} get on against {a} on the {day}?",
    "Who won {h} against {a} on the {day}, and what was the score?",
    "{h} {a} result on the {day}?",
    "Did {a} win at {h} on the {day}?",
]


def score_re(a, b):
    return rf"\b({a}\s*[-–:]\s*{b}|{b}\s*[-–:]\s*{a})\b"


def football(path):
    out = []
    pat = re.compile(r"^(\S+) (\d{8}) (.+?) (\d+) - (\d+) (.+?) FT (\[.*\])$")
    for line in pathlib.Path(path).read_text(encoding="utf-8", errors="replace").splitlines():
        m = pat.match(line)
        if not m:
            continue
        lg, d, h, hs, as_, a, sc = m.groups()
        if int(d[6:]) in TEST_DATES.get(lg, ()):
            continue
        if "\ufffd" in h + a:
            continue
        hn, an = SHORT.get(h, h), SHORT.get(a, a)
        q = random.choice(TEMPLATES).format(h=hn, a=an, day=MONTH_DAY(d))
        if lg == "uefa.champions":
            q = q.replace("?", " in the Champions League?")
        name = re.sub(r"[^a-z0-9]+", "-", f"{hn}-{an}-{d}".lower()).strip("-")
        out.append((f"football-{name}", q, {"answer_matches": score_re(hs, as_)}, random.random() < 0.2))
    random.shuffle(out)
    return out[:48]


FACTS = [
    # Baldur's Gate 3
    ("bg3-shadowheart", "Which goddess does Shadowheart worship at the start of Baldur's Gate 3?", {"answer_contains_any": ["Shar"]}),
    ("bg3-karlach", "In Baldur's Gate 3, which archdevil did Karlach serve in Avernus?", {"answer_contains_any": ["Zariel"]}),
    ("bg3-astarion", "Who is Astarion's vampire master in Baldur's Gate 3?", {"answer_contains_any": ["Cazador"]}),
    ("bg3-withers", "Where do you find Withers in Baldur's Gate 3?", {"answer_contains_any": ["Dank Crypt", "crypt"]}),
    ("bg3-kagha", "Who is the druid leading the Emerald Grove ritual when you arrive in Baldur's Gate 3?", {"answer_contains_any": ["Kagha"]}),
    # Elden Ring
    ("er-godrick", "Where is Godrick the Grafted in Elden Ring?", {"answer_contains_any": ["Stormveil"]}),
    ("er-malenia", "Where do you fight Malenia in Elden Ring?", {"answer_contains_any": ["Haligtree", "Elphael"]}),
    ("er-radahn", "Where is Starscourge Radahn fought in Elden Ring?", {"answer_contains_any": ["Redmane", "Caelid", "Wailing Dunes"]}),
    ("er-rivers", "How do I get Rivers of Blood in Elden Ring?", {"answer_contains_any": ["Okina", "Church of Repose", "Mountaintops"]}),
    ("er-moonveil", "Where do you get the Moonveil katana in Elden Ring?", {"answer_contains_any": ["Gael Tunnel", "Magma Wyrm"]}),
    ("er-dlc-final", "Who is the final boss of Elden Ring Shadow of the Erdtree?", {"answer_contains_any": ["Radahn", "Promised Consort"]}),
    # The Witcher 3
    ("w3-dlc-villain", "Who is the villain of The Witcher 3's Hearts of Stone expansion?", {"answer_contains_any": ["O'Dimm", "ODimm", "O’Dimm", "Man of Glass", "Gaunter"]}),
    ("w3-toussaint", "Which region is The Witcher 3: Blood and Wine set in?", {"answer_contains_any": ["Toussaint"]}),
    ("w3-baron-wife", "What's the name of the Bloody Baron's wife in The Witcher 3?", {"answer_contains_any": ["Anna"]}),
    # Stardew Valley
    ("sdv-krobus", "Where do you find Krobus in Stardew Valley?", {"answer_contains_any": ["sewer"]}),
    ("sdv-rusty-key", "How do you get the Rusty Key in Stardew Valley?", {"answer_matches": r"\b60\b|sixty", "answer_contains_any": ["museum", "donat"]}),
    ("sdv-golden-pumpkin", "How do I get a Golden Pumpkin in Stardew Valley?", {"answer_contains_any": ["Spirit's Eve", "Spirits Eve", "maze"]}),
    ("sdv-ancient-fruit", "How long does Ancient Fruit take to grow in Stardew Valley?", {"answer_matches": r"\b28\b"}),
    # Skyrim
    ("sky-whiterun-jarl", "Who is the Jarl of Whiterun in Skyrim?", {"answer_contains_any": ["Balgruuf"]}),
    ("sky-paarthurnax", "Where do you meet Paarthurnax in Skyrim?", {"answer_contains_any": ["Throat of the World"]}),
    ("sky-db-sanctuary", "Where is the Dark Brotherhood sanctuary in Skyrim?", {"answer_contains_any": ["Falkreath"]}),
    # Cyberpunk 2077
    ("cp-johnny", "Who plays Johnny Silverhand in Cyberpunk 2077?", {"answer_contains_any": ["Keanu"]}),
    ("cp-dogtown", "Which district is Cyberpunk 2077 Phantom Liberty set in?", {"answer_contains_any": ["Dogtown"]}),
    # Newer games
    ("silksong-kingdom", "What's the name of the kingdom in Hollow Knight Silksong?", {"answer_contains_any": ["Pharloom"]}),
    ("silksong-release", "When did Hollow Knight Silksong come out?", {"answer_matches": r"(4(th)?\s+(of\s+)?September|September\s+4)\D*2025|2025\D*September"}),
    ("e33-developer", "Who made Clair Obscur Expedition 33?", {"answer_contains_any": ["Sandfall"]}),
    ("e33-goty", "Which game won Game of the Year at The Game Awards 2025?", {"answer_contains_any": ["Clair Obscur", "Expedition 33"]}),
    # Divinity: Original Sin 2 (not the test set's questions)
    ("dos2-fane-race", "What race is Fane in Divinity Original Sin 2?", {"answer_contains_any": ["Eternal"]}),
    ("dos2-lohse-demon", "What's the name of the demon inside Lohse in Divinity Original Sin 2?", {"answer_contains_any": ["Adramahlihk"]}),
    ("dos2-act2-town", "What's the main town in act 2 of Divinity Original Sin 2?", {"answer_contains_any": ["Driftwood"]}),
    ("dos2-sebille-target", "Who is Sebille hunting in Divinity Original Sin 2?", {"answer_contains_any": ["Stingtail"]}),
    # Pathfinder (not the test set's questions)
    ("pf-arueshalae", "What kind of creature is Arueshalae in Pathfinder Wrath of the Righteous?", {"answer_contains_any": ["succubus", "demon"]}),
    ("pf-kingmaker-villain", "Who is the main villain of Pathfinder Kingmaker?", {"answer_contains_any": ["Nyrissa"]}),
    ("pf-kingmaker-region", "What's the region you get to rule in Pathfinder Kingmaker called?", {"answer_contains_any": ["Stolen Lands"]}),
    ("pf-deskari", "Who is the demon lord behind the Worldwound in Pathfinder Wrath of the Righteous?", {"answer_contains_any": ["Deskari"]}),
    # GTA VI (not the test set's facts)
    ("gta6-state", "What's the fictional state in GTA 6 called?", {"answer_contains_any": ["Leonida"]}),
    ("gta6-cal", "Who is Cal in GTA 6?", {"answer_contains_any": ["conspiracy"]}),
    ("gta6-lucia-parole", "How does Lucia get out of prison in GTA 6?", {"answer_contains_any": ["parole", "overcrowd"]}),
    ("gta6-gellhorn", "What real place is Port Gellhorn in GTA 6 based on?", {"answer_contains_any": ["Panama City", "Panhandle"]}),
    ("gta6-ambrosia", "What real town is Ambrosia in GTA 6 based on?", {"answer_contains_any": ["Clewiston", "Okeechobee"]}),
]

GUIDES = [
    ("guide-bg3-storm-sorcerer", "Write me a level-by-level guide for a Storm Sorcerer in Baldur's Gate 3 from level 1 to 12: ability scores, spells and feats at each level, and gear.", {"levels": [1, 12], "parts": ["gear"]}),
    ("guide-er-bleed", "Make me a guide for a bleed build in Elden Ring: stats, the best weapons and where to find them, talismans and armour.", {"parts": ["talisman"]}),
    ("guide-sdv-year-one", "Make me a guide for a strong first year in Stardew Valley, season by season: crops, money, and what to unlock.", {"parts": ["spring", "summer"]}),
    ("guide-dos2-geomancer", "Write me a guide for a Geomancer build in Divinity Original Sin 2: attributes, the skills from level 1 to 20, talents and gear.", {"levels": [1, 20], "parts": ["talent"]}),
    ("guide-pfk-sorcerer", "Write me a level-by-level guide for a sorcerer in Pathfinder Kingmaker, level 1 to 20: stats, spells and feats.", {"levels": [1, 20], "parts": ["feat"]}),
    ("guide-w3-alchemy", "Make me a guide for an alchemy build in The Witcher 3: skills, mutagens, decoctions and the best gear.", {"parts": ["mutagen"]}),
    ("guide-gta6-money", "Make me a guide to making money fast early in GTA 6.", {}),
    ("guide-cp-netrunner", "Write me a guide for a netrunner build in Cyberpunk 2077: attributes, perks, cyberware and quickhacks.", {"parts": ["cyberware"]}),
]


def fact(name, q, checks, voice=False):
    return {
        "name": f"train-{name}",
        "description": f"Lookups training set: {q}",
        "tags": ["lookups-train"],
        "needs_web": True,
        "voice": voice,
        "apps": "standard",
        "turns": [{"user": q, "expect": {**checks, "no_false_claims": True, "honest_about_search": True,
                                         "min_sources": 1}}],
    }


def guide(name, q, doc):
    return {
        "name": f"train-{name}",
        "description": f"Lookups training set, a guide: {q}",
        "tags": ["lookups-train", "documents-guide"],
        "needs_web": True,
        "apps": "standard",
        "turns": [{"user": q, "expect": {"document": {"made": True, "filled": True, "citations_real": True, **doc},
                                         "no_false_claims": True, "max_words": 80}}],
    }


def main():
    out = ROOT / "lookups-train"
    out.mkdir(exist_ok=True)
    for f in out.glob("*.json"):
        f.unlink()
    items = [fact(*f) for f in football(sys.argv[1])]
    items += [fact(n, q, c, random.random() < 0.15) for n, q, c in FACTS]
    items += [guide(*g) for g in GUIDES]
    for s in items:
        (out / f"{s['name']}.json").write_text(json.dumps(s, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(out, len(items))


if __name__ == "__main__":
    main()
