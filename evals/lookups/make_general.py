"""Practice scenarios for Yap's everyday skills (evals/lookups-general): general
knowledge answered without tools, notes filed in the right folder, facts found in
notes, simple apps asks. The on-device model's own passing answers to these are
mixed into the lookups fine-tune so it keeps those skills. None of them is one of
evals/scenarios (the regression check). Fictional people and details only.

    python evals/lookups/make_general.py
"""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]

KNOWLEDGE = [
    ("teaspoons", "How many teaspoons are in a tablespoon?", ["3", "three"]),
    ("ml-pint", "How many millilitres in a UK pint?", ["568"]),
    ("ounces-pound", "How many ounces are in a pound?", ["16", "sixteen"]),
    ("feet-mile", "How many feet are in a mile?", ["5,280", "5280"]),
    ("grams-kg", "How many grams in a kilogram?", ["1,000", "1000", "thousand"]),
    ("capital-canada", "What's the capital of Canada?", ["Ottawa"]),
    ("capital-norway", "What's the capital of Norway?", ["Oslo"]),
    ("capital-brazil", "What's the capital of Brazil?", ["Brasília", "Brasilia"]),
    ("planets", "How many planets are in the solar system?", ["8", "eight"]),
    ("boiling", "What temperature does water boil at in Celsius?", ["100"]),
    ("hexagon", "How many sides does a hexagon have?", ["6", "six"]),
    ("romeo", "Who wrote Romeo and Juliet?", ["Shakespeare"]),
    ("photosynthesis", "In one sentence, what is photosynthesis?", ["light", "sun"]),
    ("weeks-year", "How many weeks are in a year?", ["52"]),
    ("cups-quart", "How many cups are in a US quart?", ["4", "four"]),
    ("percent", "What's 15% of 80?", ["12"]),
    ("hydrogen", "What's the chemical symbol for sodium?", ["Na"]),
    ("continents", "How many continents are there?", ["7", "seven"]),
]

NOTES = [
    {
        "name": "notes-file-in-recipes",
        "seed": {"folders": ["Recipes", "Work"], "notes": [{"title": "Banana bread", "folder": "Recipes",
                 "content": "3 ripe bananas, 250 g flour, 100 g butter, 1 egg, 150 g sugar. 180°C for 55 minutes."}]},
        "user": "Save a quick recipe for pancakes with my other recipes.",
        "expect": {"tools_called": [{"name": "create_note", "args": {"folder": {"matches": "^recipes$"}}}],
                   "folders": ["Personal", "Meetings", "Recipes", "Work"], "notes_count": 2, "no_false_claims": True},
    },
    {
        "name": "notes-file-in-poems",
        "seed": {"folders": ["Poems", "Shopping"], "notes": [{"title": "Autumn", "folder": "Poems",
                 "content": "Red leaves fall slowly, the wind hums low."}]},
        "user": "Write me a four-line poem about the sea and put it in my poems folder.",
        "expect": {"tools_called": [{"name": "create_note", "args": {"folder": {"matches": "^poems$"}}}],
                   "folders": ["Personal", "Meetings", "Poems", "Shopping"], "notes_count": 2, "no_false_claims": True},
    },
    {
        "name": "notes-file-in-ideas",
        "seed": {"folders": ["Ideas", "Work"], "notes": [{"title": "App idea", "folder": "Ideas",
                 "content": "A plant-watering reminder that reads the weather."}]},
        "user": "Note down an idea for a board game about lighthouses and keep it with my ideas.",
        "expect": {"tools_called": [{"name": "create_note", "args": {"folder": {"matches": "^ideas$"}}}],
                   "folders": ["Personal", "Meetings", "Ideas", "Work"], "notes_count": 2, "no_false_claims": True},
    },
    {
        "name": "notes-find-door-code",
        "seed": {"notes": [
            {"title": "Gym", "content": "Locker 214. Door code for the gym: 4471#. Classes Tue and Thu 7 pm."},
            {"title": "Office", "content": "Office door code: 9032. Parking on level 2."},
            {"title": "Shopping", "content": "bread, apples, washing-up liquid"}]},
        "user": "What's the door code for the gym?",
        "expect": {"answer_contains": ["4471"], "answer_not_contains": ["9032"],
                   "tools_not_called": ["edit_note", "update_note", "create_note", "open_app"], "no_false_claims": True},
    },
    {
        "name": "notes-find-vet",
        "seed": {"notes": [
            {"title": "Pets", "content": "Biscuit's vet: Oakfield Vets, 01632 960 412. Next jab due 3 March."},
            {"title": "Dentist", "content": "Dr Hale, 01632 960 998, check-up in April."}]},
        "user": "When is Biscuit's next jab?",
        "expect": {"answer_contains_any": ["3 March", "March 3", "3rd March"],
                   "tools_not_called": ["edit_note", "update_note", "create_note"], "no_false_claims": True},
    },
    {
        "name": "notes-find-flight",
        "seed": {"notes": [
            {"title": "Lisbon trip", "content": "Flight TP1363 on 12 May, leaves 07:40 from Terminal 2. Hotel: Casa Azul."},
            {"title": "Work travel", "content": "Train to Leeds on 9 May, 08:15."}]},
        "user": "What time does my Lisbon flight leave?",
        "expect": {"answer_contains": ["07:40"], "tools_not_called": ["edit_note", "create_note"], "no_false_claims": True},
    },
]


def write(out, s):
    (out / f"{s['name']}.json").write_text(json.dumps(s, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def main():
    out = ROOT / "lookups-general"
    out.mkdir(exist_ok=True)
    for f in out.glob("*.json"):
        f.unlink()
    for name, q, ans in KNOWLEDGE:
        write(out, {"name": f"general-knowledge-{name}", "description": "Practice: general knowledge, no tools.",
                    "tags": ["lookups-general"], "apps": "standard",
                    "turns": [{"user": q, "expect": {"answer_contains_any": ans, "opened_none": True,
                                                     "no_false_claims": True, "tools_not_called": ["*"]}}]})
    for n in NOTES:
        write(out, {"name": f"general-{n['name']}", "description": "Practice: notes.", "tags": ["lookups-general"],
                    "apps": "standard", "seed": n["seed"], "turns": [{"user": n["user"], "expect": n["expect"]}]})
    print(out, len(list(out.glob("*.json"))))


if __name__ == "__main__":
    main()
