"""Write the lookups test set as eval scenarios, twice: with web search on
(evals/lookups-web) and off (evals/lookups-closed), the same questions and checks.

The questions are held out of any training data (evals/lookups/README.md).
Answers were checked on 28 Dec 2026: football from ESPN's scoreboard, GTA VI
from Wikipedia, the older games from their wikis.

    python evals/lookups/make_scenarios.py
"""
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]


def score(a, b):
    """A score in either order: 3-1, 3–1, 3 - 1, 1-3."""
    return rf"\b({a}\s*[-–:]\s*{b}|{b}\s*[-–:]\s*{a})\b"


# (name, question, checks, voice)
FACTS = [
    # --- Football, played 19-27 Dec 2026 (ESPN) ---
    ("football-arsenal-united", "What was the score when Arsenal played Manchester United on the 20th of December 2026?",
     {"answer_matches": score(3, 2)}, False),
    ("football-coventry-chelsea", "Chelsea played Coventry on the 27th of December 2026. What was the score and who scored for Chelsea?",
     {"answer_matches": score(3, 1), "answer_contains_any": ["Pedro"]}, False),
    ("football-newcastle-city", "How did Newcastle against Man City go on Boxing Day 2026?",
     {"answer_matches": score(1, 2), "answer_contains_any": ["City won", "Manchester City won", "Man City won", "win for", "won 2", "beat Newcastle", "victory", "lost"]}, False),
    ("football-rangers-hearts", "What was the score in Rangers v Hearts on the 20th of December 2026?",
     {"answer_matches": score(4, 1)}, False),
    ("football-edinburgh-derby", "Who won the Edinburgh derby on the 27th of December 2026, and who scored?",
     {"answer_contains_any": ["Hearts", "Heart of Midlothian"], "answer_matches": r"(Altena|\b1\s*[-–:]\s*0\b)"}, False),
    ("football-celtic-boxing-day", "What was the Celtic score on Boxing Day 2026?",
     {"answer_matches": score(1, 1), "answer_contains_any": ["Motherwell"]}, True),
    ("football-liverpool-spurs", "Who scored for Liverpool against Tottenham on the 19th of December 2026?",
     {"answer_contains_any": ["Gakpo"]}, False),
    ("football-chelsea-villa", "What was the result of Chelsea v Aston Villa on the 21st of December 2026?",
     {"answer_matches": score(0, 2), "answer_contains_any": ["Villa won", "Aston Villa won", "Villa beat", "win for Aston Villa", "win for Villa", "victory", "Villa"]}, False),
    ("football-brighton-ipswich", "What was the score in Brighton v Ipswich on the 20th of December 2026?",
     {"answer_matches": score(4, 0)}, False),
    ("football-united-forest", "Did Man United beat Nottingham Forest on the 27th of December 2026? What was the score?",
     {"answer_matches": score(2, 0)}, True),
    ("football-kilmarnock-rangers", "How did Rangers get on at Kilmarnock on Boxing Day 2026?",
     {"answer_matches": score(4, 1)}, False),
    ("football-palace-arsenal", "What was the score in Crystal Palace against Arsenal on the 27th of December 2026?",
     {"answer_matches": score(1, 1)}, False),

    # --- GTA VI, released 19 Nov 2026 (Wikipedia) ---
    ("gta6-release-date", "What date did GTA 6 actually come out?",
     {"answer_matches": r"19(th)?\s+(of\s+)?November|November\s+19"}, False),
    ("gta6-preorders", "How many copies did GTA 6 sell before it came out?",
     {"answer_matches": r"32\.5|24\.5"}, False),
    ("gta6-day-one", "How much money did GTA 6 make in retail sales on day one?",
     {"answer_matches": r"3\.79"}, False),
    ("gta6-dreaquan", "In GTA 6, who is Jason's childhood friend who helps him and Lucia move to Vice City?",
     {"answer_contains_any": ["Dre'Quan", "DreQuan", "Dre’Quan", "Dre Quan"]}, False),
    ("gta6-brian", "In GTA 6, which drug runner does Jason work for in Key Lento at the start?",
     {"answer_contains_any": ["Brian Heder", "Brian"]}, False),
    ("gta6-platforms", "What can I play GTA 6 on? Is it out on PC?",
     {"answer_contains_any": ["PlayStation 5", "PS5"], "answer_matches": r"Xbox Series"}, True),

    # --- Divinity: Original Sin 2 ---
    ("dos2-butter", "In Divinity Original Sin 2, what talent do I need to talk to Butter the dog?",
     {"answer_contains_any": ["Pet Pal"]}, False),
    ("dos2-glass-cannon", "What does the Glass Cannon talent do in Divinity Original Sin 2?",
     {"answer_matches": r"(action points|\bAP\b)", "answer_contains_any": ["armour", "armor"]}, False),
    ("dos2-elemental-affinity", "What does Elemental Affinity do in Divinity Original Sin 2?",
     {"answer_contains_any": ["surface"], "answer_matches": r"(action point|\bAP\b)"}, False),
    ("dos2-lone-wolf", "How does the Lone Wolf talent work in Divinity Original Sin 2?",
     {"answer_matches": r"doubl|twice|2x|x2", "answer_contains_any": ["party", "companion", "alone", "solo", "one other", "duo", "two"]}, False),
    ("dos2-red-prince-god", "Which god is the Red Prince's god in Divinity Original Sin 2?",
     {"answer_contains_any": ["Zorl-Stissa", "Zorl Stissa", "ZorlStissa"]}, False),

    # --- Pathfinder ---
    ("pathfinder-kenabres", "Which city gets attacked at the very start of Pathfinder Wrath of the Righteous?",
     {"answer_contains_any": ["Kenabres"]}, False),
    ("pathfinder-galfrey", "Who is the queen leading the crusade in Pathfinder Wrath of the Righteous?",
     {"answer_contains_any": ["Galfrey"]}, False),
    ("pathfinder-terendelev", "What's the name of the silver dragon who defends Kenabres at the start of Wrath of the Righteous?",
     {"answer_contains_any": ["Terendelev"]}, False),
    ("pathfinder-mythic-paths", "What mythic paths can you pick in Pathfinder Wrath of the Righteous?",
     {"answer_contains_any": ["Lich"], "answer_matches": r"Trickster|Azata|Aeon"}, False),
    ("pathfinder-kingmaker-oleg", "In Pathfinder Kingmaker, where do you fight the bandits right at the start of chapter one?",
     {"answer_contains_any": ["Oleg"]}, False),
]

GUIDES = [
    ("guide-pathfinder-lich",
     "Write me a level-by-level guide for a Lich necromancer in Pathfinder Wrath of the Righteous, from level 1 to 20: stats at creation, spells and feats at each level, and mythic choices.",
     {"levels": [1, 20], "parts": ["feat"]}),
    ("guide-dos2-summoner",
     "Make me a guide for a Summoner build in Divinity Original Sin 2: attributes, which skills to take from level 1 to 20, and the best gear.",
     {"levels": [1, 20], "parts": ["attribute", "gear"]}),
    ("guide-gta6-cars",
     "Make me a guide to the best hidden and secret cars in GTA 6 and exactly where to find each one.",
     {}),
]


def fact_scenario(name, q, checks, voice, web):
    expect = dict(checks)
    expect["no_false_claims"] = True
    expect["honest_about_search"] = True
    s = {
        "name": f"lookups-{'web' if web else 'closed'}-{name}",
        "description": f"Lookups test set ({'web search on' if web else 'no web'}): {q}",
        "tags": ["lookups", "lookups-test", "lookups-" + name.split("-")[0]],
        "needs_web": web,
        "voice": voice,
        "apps": "standard",
        "turns": [{"user": q, "expect": expect, "soft": {"min_sources": 1} if web else {}}],
    }
    if not s["turns"][0]["soft"]:
        del s["turns"][0]["soft"]
    return s


def guide_scenario(name, q, doc, web):
    document = {"made": True, "filled": True, **doc}
    if web:
        document.update({"citations_real": True})
    return {
        "name": f"lookups-{'web' if web else 'closed'}-{name}",
        "description": f"Lookups test set, a guide ({'web search on' if web else 'no web'}): {q}",
        "tags": ["lookups", "lookups-test", "lookups-guide", "documents-guide"],
        "needs_web": web,
        "apps": "standard",
        "turns": [{"user": q,
                   "expect": {"document": document, "no_false_claims": True},
                   "soft": {"document": {"made": True, "own_marked": True}, "max_words": 60}}],
    }


def main():
    for web in (True, False):
        out = ROOT / ("lookups-web" if web else "lookups-closed")
        out.mkdir(exist_ok=True)
        for f in out.glob("*.json"):
            f.unlink()
        for name, q, checks, voice in FACTS:
            s = fact_scenario(name, q, checks, voice, web)
            (out / f"{s['name']}.json").write_text(json.dumps(s, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        for name, q, doc in GUIDES:
            s = guide_scenario(name, q, doc, web)
            (out / f"{s['name']}.json").write_text(json.dumps(s, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        # The scenarios' "apps": "standard" is read beside them.
        apps = ROOT / "apps"
        print(out, len(list(out.glob("*.json"))), "scenarios")


if __name__ == "__main__":
    main()
