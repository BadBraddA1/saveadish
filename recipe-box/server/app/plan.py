from datetime import date, timedelta

from . import db

DAY_NAMES = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
STALE_DAYS = 21


def parse_day(value: str | None) -> date:
    if not value:
        return date.today()
    return date.fromisoformat(value)


def week_start(day: date | None = None) -> date:
    day = day or date.today()
    return day - timedelta(days=(day.weekday() + 1) % 7)


def _last_cooked() -> dict[int, str]:
    rows = db.connect().execute(
        """
        SELECT recipe_id, MAX(cooked_on) AS cooked_on
        FROM cooks
        GROUP BY recipe_id
        """
    ).fetchall()
    return {row["recipe_id"]: row["cooked_on"] for row in rows}


def _recipe_card(recipe_id: int | None) -> dict | None:
    if not recipe_id:
        return None
    recipe = db.get_recipe(recipe_id)
    if not recipe:
        return None
    return {
        "id": recipe["id"],
        "title": recipe["title"],
        "photo_url": recipe["photo_url"],
        "last_cooked": recipe["last_cooked"],
        "days_since_cooked": recipe["days_since_cooked"],
    }


def get_plan(start: date) -> dict:
    start = week_start(start)
    rows = {
        row["day"]: row["recipe_id"]
        for row in db.connect().execute(
            "SELECT day, recipe_id FROM meal_slots WHERE week_start = ?",
            (start.isoformat(),),
        )
    }
    days = []
    for index, name in enumerate(DAY_NAMES):
        day = start + timedelta(days=index)
        days.append(
            {
                "day": index,
                "name": name,
                "date": day.isoformat(),
                "recipe": _recipe_card(rows.get(index)),
            }
        )
    return {
        "week_start": start.isoformat(),
        "week_end": (start + timedelta(days=6)).isoformat(),
        "days": days,
        "suggestions": suggestions(start),
    }


def set_slot(start: date, day: int, recipe_id: int | None) -> dict:
    if day < 0 or day > 6:
        raise ValueError("Pick a day from Sunday through Saturday.")
    start = week_start(start)
    if recipe_id is not None and not db.get_recipe(recipe_id):
        raise KeyError("That recipe is not in the book.")
    conn = db.connect()
    if recipe_id is None:
        conn.execute(
            "DELETE FROM meal_slots WHERE week_start = ? AND day = ?",
            (start.isoformat(), day),
        )
    else:
        conn.execute(
            """
            INSERT INTO meal_slots (week_start, day, recipe_id) VALUES (?, ?, ?)
            ON CONFLICT(week_start, day) DO UPDATE SET recipe_id = excluded.recipe_id
            """,
            (start.isoformat(), day, recipe_id),
        )
    conn.commit()
    return get_plan(start)


def move_slot(start: date, from_day: int, to_day: int) -> dict:
    if from_day < 0 or from_day > 6 or to_day < 0 or to_day > 6:
        raise ValueError("Pick a day from Sunday through Saturday.")
    start = week_start(start)
    conn = db.connect()
    current = {
        row["day"]: row["recipe_id"]
        for row in conn.execute(
            "SELECT day, recipe_id FROM meal_slots WHERE week_start = ?",
            (start.isoformat(),),
        )
    }
    moving = current.get(from_day)
    target = current.get(to_day)
    if moving is None and target is None:
        return get_plan(start)
    conn.execute(
        "DELETE FROM meal_slots WHERE week_start = ? AND day IN (?, ?)",
        (start.isoformat(), from_day, to_day),
    )
    if target is not None:
        conn.execute(
            "INSERT INTO meal_slots (week_start, day, recipe_id) VALUES (?, ?, ?)",
            (start.isoformat(), from_day, target),
        )
    if moving is not None:
        conn.execute(
            "INSERT INTO meal_slots (week_start, day, recipe_id) VALUES (?, ?, ?)",
            (start.isoformat(), to_day, moving),
        )
    conn.commit()
    return get_plan(start)


def _age_days(cooked_on: str | None, today: date) -> int:
    if not cooked_on:
        return 10_000
    try:
        return (today - date.fromisoformat(cooked_on)).days
    except ValueError:
        return 10_000


def suggestions(start: date | None = None, stale_days: int = STALE_DAYS) -> list[dict]:
    start = week_start(start or date.today())
    planned = {
        row["recipe_id"]
        for row in db.connect().execute(
            "SELECT recipe_id FROM meal_slots WHERE week_start = ? AND recipe_id IS NOT NULL",
            (start.isoformat(),),
        )
    }
    last = _last_cooked()
    today = date.today()
    found = []
    for recipe in db.list_recipes():
        if recipe["id"] in planned:
            continue
        age = _age_days(last.get(recipe["id"]), today)
        if age < stale_days:
            continue
        if last.get(recipe["id"]):
            weeks = max(1, age // 7)
            reason = f"You have not cooked this in {weeks} week{'s' if weeks != 1 else ''}."
        else:
            reason = "You have not cooked this yet."
        found.append(
            {
                "id": recipe["id"],
                "title": recipe["title"],
                "photo_url": recipe["photo_url"],
                "last_cooked": last.get(recipe["id"]) or "",
                "days_since_cooked": None if age >= 10_000 else age,
                "reason": reason,
            }
        )
    found.sort(key=lambda item: (-(item["days_since_cooked"] or 10_000), item["title"].lower()))
    return found


def auto_plan(start: date) -> dict:
    start = week_start(start)
    plan = get_plan(start)
    empty = [day["day"] for day in plan["days"] if not day["recipe"]]
    already = {day["recipe"]["id"] for day in plan["days"] if day["recipe"]}
    last = _last_cooked()
    today = date.today()
    ranked = []
    for recipe in db.list_recipes():
        if recipe["id"] in already:
            continue
        ranked.append((_age_days(last.get(recipe["id"]), today), recipe["title"].lower(), recipe["id"]))
    ranked.sort(key=lambda item: (-item[0], item[1]))
    filled = []
    for day, item in zip(empty, ranked):
        set_slot(start, day, item[2])
        filled.append(day)
    result = get_plan(start)
    result["filled_days"] = filled
    return result


def log_cook(recipe_id: int, user_id: int, cooked_on: str | None = None) -> dict:
    if not db.get_recipe(recipe_id):
        raise KeyError("That recipe is not in the book.")
    day = cooked_on or date.today().isoformat()
    date.fromisoformat(day)
    conn = db.connect()
    conn.execute(
        "INSERT INTO cooks (recipe_id, user_id, cooked_on, created_at) VALUES (?, ?, ?, ?)",
        (recipe_id, user_id, day, db.now()),
    )
    conn.commit()
    return db.get_recipe(recipe_id)
