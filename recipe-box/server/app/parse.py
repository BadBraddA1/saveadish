import json
import re

RECIPE_SCHEMA = {
    "title": "",
    "servings": "",
    "prep_time": "",
    "cook_time": "",
    "total_time": "",
    "ingredients": [],
    "steps": [],
    "notes": "",
    "tags": [],
    "source_url": "",
    "source_name": "",
    "raw_import": "",
    "photo_name": "",
    "photo_url": "",
    "warnings": [],
}


def blank_draft() -> dict:
    return json.loads(json.dumps(RECIPE_SCHEMA))


def _lines(text: str) -> list[str]:
    return [line.strip(" \t-•*") for line in text.splitlines() if line.strip()]


HEADING = re.compile(
    r"^[\W_]*?(ingredients?|ingredient list|what you need|directions|instructions|method|steps|preparation|notes)\b",
    re.I,
)


def heuristic_recipe(text: str) -> dict:
    draft = blank_draft()
    draft["raw_import"] = text
    lines = _lines(text)
    if not lines:
        draft["warnings"].append("There was no text to read. Type the recipe on the review screen.")
        return draft
    draft["title"] = lines[0][:140]
    section = "notes"
    buckets = {"ingredients": [], "steps": [], "notes": []}
    for line in lines[1:]:
        heading = HEADING.match(line) if len(line) < 90 else None
        if heading:
            name = heading.group(1).lower()
            if name.startswith("ingredient") or name == "what you need":
                section = "ingredients"
            elif name in {"directions", "instructions", "method", "steps", "preparation"}:
                section = "steps"
            else:
                section = "notes"
            continue
        plain = re.sub(r"^[\W_]+", "", line)
        if section in {"ingredients", "steps"} and re.match(
            r"^(print this recipe|order my|always in my kitchen|fan mail|follow me)\b",
            plain,
            re.I,
        ):
            section = "notes"
        buckets[section].append(line)
    if not buckets["ingredients"] and not buckets["steps"]:
        # A caption often lists amounts first, then sentences.
        amount = re.compile(r"^(\d|½|¼|¾|⅓|⅔)")
        split_at = None
        for index, line in enumerate(lines[1:]):
            if amount.match(line):
                split_at = index
                break
        if split_at is not None:
            rest = lines[1:]
            ingredients = []
            steps = []
            mode = "ingredients"
            for line in rest:
                if mode == "ingredients" and (amount.match(line) or line.endswith(",")):
                    ingredients.append(line)
                else:
                    mode = "steps"
                    steps.append(line)
            buckets["ingredients"] = ingredients
            buckets["steps"] = steps
            buckets["notes"] = []
        else:
            buckets["notes"] = lines[1:]
            draft["warnings"].append(
                "The text did not separate ingredients and steps. Check both lists before saving."
            )
    draft["ingredients"] = buckets["ingredients"]
    draft["steps"] = buckets["steps"]
    draft["notes"] = "\n".join(buckets["notes"])
    if not draft["ingredients"] or not draft["steps"]:
        draft["warnings"].append("Some amounts or steps may be missing. Fill the gaps before saving.")
    return draft


def extract_json_object(text: str) -> dict:
    text = text.strip()
    if text.startswith("```"):
        text = re.sub(r"^```(?:json)?", "", text).strip()
        text = re.sub(r"```$", "", text).strip()
    start = text.find("{")
    end = text.rfind("}")
    if start < 0 or end < start:
        raise ValueError("The reader did not return a recipe.")
    data = json.loads(text[start : end + 1])
    if not isinstance(data, dict):
        raise ValueError("The reader did not return a recipe.")
    return data


def normalize_draft(data: dict, fallback: dict | None = None) -> dict:
    draft = blank_draft()
    if fallback:
        draft.update({key: fallback.get(key, draft[key]) for key in draft})
    for key in ("title", "servings", "prep_time", "cook_time", "total_time", "notes", "source_url", "source_name", "raw_import", "photo_name"):
        if data.get(key) not in (None, ""):
            draft[key] = str(data.get(key)).strip()
    for key in ("ingredients", "steps", "tags"):
        value = data.get(key)
        if isinstance(value, str):
            value = [line.strip() for line in value.splitlines() if line.strip()]
        if isinstance(value, list) and value:
            draft[key] = [str(item).strip() for item in value if str(item).strip()]
    warnings = data.get("warnings") or draft.get("warnings") or []
    if isinstance(warnings, str):
        warnings = [warnings]
    draft["warnings"] = [str(item) for item in warnings if str(item).strip()]
    if not draft["title"]:
        draft["warnings"].append("Add a title before saving.")
    if not draft["ingredients"] or not draft["steps"]:
        draft["warnings"].append("Ingredients or steps are incomplete. Fill the gaps before saving.")
    return draft
