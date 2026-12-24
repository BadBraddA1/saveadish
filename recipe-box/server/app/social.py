import json
import shutil
import subprocess
import tempfile
from pathlib import Path
from urllib.parse import urlparse

from . import db
from .config import IMPORT_DIR
from .net import FetchError, assert_public_url
from .parse import blank_draft, heuristic_recipe, normalize_draft
from .photos import save_image_bytes, save_remote_image


def _cookie_args() -> list[str]:
    cookie_text = db.setting("instagram_cookies")
    if not cookie_text.strip():
        return []
    path = IMPORT_DIR / "cookies.txt"
    path.write_text(cookie_text)
    path.chmod(0o600)
    return ["--cookies", str(path)]


def _yt_dlp() -> str:
    found = shutil.which("yt-dlp")
    if not found:
        raise FetchError("The video importer is not installed on this server.")
    return found


def extract_info(url: str) -> dict:
    assert_public_url(url)
    command = [
        _yt_dlp(),
        "--dump-single-json",
        "--no-warnings",
        "--skip-download",
        "--no-playlist",
        *_cookie_args(),
        url,
    ]
    try:
        result = subprocess.run(command, capture_output=True, text=True, timeout=90, check=False)
    except subprocess.TimeoutExpired as exc:
        raise FetchError("That video took too long to open. Try a screenshot or pasted text.") from exc
    if result.returncode != 0 or not result.stdout.strip():
        raise FetchError(
            "That social link could not be opened. Instagram and TikTok block downloads often. "
            "Take a screenshot or paste the caption instead."
        )
    try:
        return json.loads(result.stdout)
    except json.JSONDecodeError as exc:
        raise FetchError("The video importer returned something that was not a recipe.") from exc


def _subtitle_text(info: dict) -> str:
    for bucket_name in ("subtitles", "automatic_captions"):
        bucket = info.get(bucket_name) or {}
        langs = [lang for lang in bucket if lang == "en" or lang.startswith("en")]
        for lang in langs:
            tracks = bucket.get(lang) or []
            preferred = [track for track in tracks if track.get("ext") in {"vtt", "srt"} and track.get("url")]
            fallback = [track for track in tracks if track.get("ext") in {"srv3", "json3"} and track.get("url")]
            for track in preferred + fallback:
                return track["url"]
    return ""


def _download_text(url: str) -> str:
    from .net import fetch_bytes

    try:
        body, _ctype, _final = fetch_bytes(url, limit=1_500_000, accept="text/plain,*/*")
    except FetchError:
        return ""
    text = body.decode("utf-8", errors="replace").strip()
    if text.startswith("{"):
        try:
            payload = json.loads(text)
        except json.JSONDecodeError:
            payload = None
        if isinstance(payload, dict) and "events" in payload:
            parts = []
            for event in payload.get("events") or []:
                piece = "".join(seg.get("utf8", "") for seg in event.get("segs") or [])
                piece = " ".join(piece.split())
                if piece:
                    parts.append(piece)
            return " ".join(parts)
    lines = []
    for line in text.splitlines():
        clean = line.strip()
        if not clean or clean.startswith("WEBVTT") or "-->" in clean or clean.isdigit():
            continue
        lines.append(clean)
    return "\n".join(lines)


def transcribe_audio(url: str) -> str:
    try:
        from faster_whisper import WhisperModel
    except ImportError:
        return ""
    IMPORT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=IMPORT_DIR) as tmp:
        target = Path(tmp) / "audio"
        command = [
            _yt_dlp(),
            "-f",
            "bestaudio/best",
            "-o",
            str(target) + ".%(ext)s",
            "--no-playlist",
            *_cookie_args(),
            url,
        ]
        result = subprocess.run(command, capture_output=True, text=True, timeout=180, check=False)
        if result.returncode != 0:
            return ""
        files = list(Path(tmp).glob("audio.*"))
        if not files:
            return ""
        model = WhisperModel(db.setting("whisper_model") or "base", device="cpu", compute_type="int8")
        segments, _info = model.transcribe(str(files[0]))
        return " ".join(segment.text.strip() for segment in segments if segment.text.strip())


def _merge_spoken(draft: dict, spoken: str) -> dict:
    spoken_draft = heuristic_recipe(spoken)
    if not draft.get("ingredients") and spoken_draft.get("ingredients"):
        draft["ingredients"] = spoken_draft["ingredients"]
    if not draft.get("steps"):
        steps = spoken_draft.get("steps") or []
        if not steps:
            # Spoken recipes are usually a run of sentences, not a headed list.
            sentences = [part.strip() for part in spoken.replace("\n", " ").split(". ") if part.strip()]
            steps = [sentence if sentence.endswith(".") else sentence + "." for sentence in sentences if len(sentence) > 24]
        draft["steps"] = steps
    return draft


def import_social(url: str, progress) -> dict:
    progress("Opening the video")
    info = extract_info(url)
    title = str(info.get("title") or "").strip()
    description = str(info.get("description") or "").strip()
    caption_url = _subtitle_text(info)
    captions = _download_text(caption_url) if caption_url else ""
    source_text = description
    draft = heuristic_recipe(source_text) if source_text else blank_draft()
    # A caption that already lists the recipe beats the spoken audio.
    # If the description left out the steps, read the captions before listening.
    if not draft.get("ingredients") or not draft.get("steps"):
        progress("Reading the captions")
        if captions:
            source_text = (description + "\n\n" + captions).strip()
            draft = _merge_spoken(draft, captions)
        if not draft.get("ingredients") or not draft.get("steps"):
            progress("Listening to the video")
            spoken = transcribe_audio(url)
            if spoken:
                source_text = (source_text + "\n\n" + spoken).strip()
                draft = _merge_spoken(draft, spoken)
    if not source_text:
        raise FetchError(
            "The video opened, but it had no caption or transcript. Paste the caption or add a screenshot."
        )
    if title:
        draft["title"] = title
    draft["source_url"] = info.get("webpage_url") or url
    draft["source_name"] = urlparse(draft["source_url"]).hostname or ""
    draft["raw_import"] = source_text
    thumb = info.get("thumbnail") or ""
    if thumb:
        progress("Saving the photo")
        draft["photo_name"] = save_remote_image(thumb)
    draft["warnings"].append("Social videos often leave amounts out. Check every ingredient before saving.")
    return normalize_draft(draft, draft)


def import_photo_file(path: Path) -> tuple[bytes, str]:
    data = path.read_bytes()
    name = save_image_bytes(data)
    return (Path(db.photo_path(name)).read_bytes(), name)
