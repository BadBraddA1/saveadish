from urllib.parse import urlparse

from recipe_scrapers import scrape_html
from recipe_scrapers._exceptions import WebsiteNotImplementedError

from .net import FetchError, fetch_html
from .parse import blank_draft, normalize_draft
from .photos import save_remote_image

SOCIAL_HOSTS = (
    "tiktok.com",
    "instagram.com",
    "youtube.com",
    "youtu.be",
    "facebook.com",
    "fb.watch",
    "fb.com",
)


def is_social(url: str) -> bool:
    host = (urlparse(url).hostname or "").lower()
    return any(host == item or host.endswith("." + item) for item in SOCIAL_HOSTS)


def _call(scraper, name, default=""):
    try:
        value = getattr(scraper, name)()
    except Exception:
        return default
    if value is None:
        return default
    return value


def import_website(url: str) -> dict:
    html, final_url = fetch_html(url)
    try:
        scraper = scrape_html(html, org_url=final_url, wild_mode=True)
    except WebsiteNotImplementedError as exc:
        raise FetchError("That page did not include a recipe the importer could read.") from exc
    except Exception as exc:
        raise FetchError("That page did not include a recipe the importer could read.") from exc

    ingredients = _call(scraper, "ingredients", []) or []
    instructions = _call(scraper, "instructions", "") or ""
    steps = [line.strip() for line in str(instructions).splitlines() if line.strip()]
    if not steps:
        raw_steps = _call(scraper, "instructions_list", []) or []
        steps = [str(item).strip() for item in raw_steps if str(item).strip()]
    image_url = _call(scraper, "image", "") or ""
    draft = blank_draft()
    draft.update(
        {
            "title": str(_call(scraper, "title", "") or "").strip(),
            "servings": str(_call(scraper, "yields", "") or "").strip(),
            "prep_time": _minutes(_call(scraper, "prep_time", None)),
            "cook_time": _minutes(_call(scraper, "cook_time", None)),
            "total_time": _minutes(_call(scraper, "total_time", None)),
            "ingredients": [str(item).strip() for item in ingredients if str(item).strip()],
            "steps": steps,
            "notes": "",
            "source_url": final_url,
            "source_name": urlparse(final_url).hostname or "",
            "raw_import": html[:200_000],
        }
    )
    if image_url:
        draft["photo_name"] = save_remote_image(str(image_url))
    if not draft["title"] and not draft["ingredients"]:
        raise FetchError("That page did not include a recipe the importer could read.")
    if not draft["ingredients"] or not draft["steps"]:
        draft["warnings"].append("The website recipe was incomplete. Fill any gaps before saving.")
    return normalize_draft(draft, draft)


def _minutes(value) -> str:
    if value in (None, "", 0):
        return ""
    try:
        number = int(value)
    except (TypeError, ValueError):
        return str(value)
    if number <= 0:
        return ""
    return f"{number} min"
