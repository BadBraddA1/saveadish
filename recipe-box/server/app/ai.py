import base64
import json

import httpx

from . import db
from .config import GEMINI_MODEL
from .parse import extract_json_object, normalize_draft

PROMPT = """You clean up a family recipe. Return only JSON with these keys:
title, servings, prep_time, cook_time, total_time, ingredients, steps, notes, tags, warnings.
ingredients and steps are arrays of short strings. Keep every amount that is actually present.
If an amount is missing, do not invent one. Add a warning that says which amount is missing.
Do not add ingredients that are not in the source. Tags are optional short words.
"""


def reader_config() -> dict:
    settings = db.all_settings()
    provider = settings.get("ai_provider") or "gemini"
    return {
        "provider": provider,
        "gemini_key": settings.get("gemini_key", ""),
        "gemini_model": settings.get("gemini_model") or GEMINI_MODEL,
        "openai_key": settings.get("openai_key", ""),
        "openai_model": settings.get("openai_model") or "gpt-4.1-mini",
        "anthropic_key": settings.get("anthropic_key", ""),
        "anthropic_model": settings.get("anthropic_model") or "claude-sonnet-4-5",
        "local_url": settings.get("local_url") or "http://127.0.0.1:11434",
        "local_model": settings.get("local_model") or "llama3.2",
        "custom_url": settings.get("custom_url", ""),
        "custom_key": settings.get("custom_key", ""),
        "custom_model": settings.get("custom_model", ""),
    }


def reader_ready(config: dict | None = None) -> bool:
    config = config or reader_config()
    provider = config["provider"]
    if provider == "none":
        return False
    if provider == "gemini":
        return bool(config["gemini_key"])
    if provider == "openai":
        return bool(config["openai_key"])
    if provider == "anthropic":
        return bool(config["anthropic_key"])
    if provider == "local":
        return bool(config["local_url"] and config["local_model"])
    if provider == "custom":
        return bool(config["custom_url"] and config["custom_model"])
    return False


def public_reader_status() -> dict:
    config = reader_config()
    return {
        "provider": config["provider"],
        "ready": reader_ready(config),
        "favorite": "gemini",
        "gemini_model": config["gemini_model"],
        "gemini_key_set": bool(config["gemini_key"]),
        "openai_key_set": bool(config["openai_key"]),
        "anthropic_key_set": bool(config["anthropic_key"]),
        "local_url": config["local_url"],
        "local_model": config["local_model"],
        "custom_url": config["custom_url"],
        "custom_model": config["custom_model"],
        "custom_key_set": bool(config["custom_key"]),
        "openai_model": config["openai_model"],
        "anthropic_model": config["anthropic_model"],
    }


def _gemini(config: dict, text: str, image: bytes | None, mime: str) -> str:
    parts = [{"text": PROMPT + "\n\nSource:\n" + text}]
    if image:
        parts.append({"inlineData": {"mimeType": mime, "data": base64.b64encode(image).decode()}})
    url = (
        "https://generativelanguage.googleapis.com/v1beta/models/"
        f"{config['gemini_model']}:generateContent"
    )
    payload = {
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {"temperature": 0.2, "responseMimeType": "application/json"},
    }
    with httpx.Client(timeout=90.0) as client:
        response = client.post(url, params={"key": config["gemini_key"]}, json=payload)
    if response.status_code >= 400:
        raise RuntimeError("Google's reader could not read this recipe.")
    data = response.json()
    chunks = data["candidates"][0]["content"]["parts"]
    return "".join(part.get("text", "") for part in chunks)


def _openai_compatible(url: str, key: str, model: str, text: str, image: bytes | None, mime: str) -> str:
    content: list[dict] = [{"type": "text", "text": PROMPT + "\n\nSource:\n" + text}]
    if image:
        content.append(
            {
                "type": "image_url",
                "image_url": {"url": f"data:{mime};base64,{base64.b64encode(image).decode()}"},
            }
        )
    headers = {"Content-Type": "application/json"}
    if key:
        headers["Authorization"] = f"Bearer {key}"
    payload = {
        "model": model,
        "temperature": 0.2,
        "response_format": {"type": "json_object"},
        "messages": [{"role": "user", "content": content}],
    }
    endpoint = url.rstrip("/") + "/chat/completions"
    with httpx.Client(timeout=120.0) as client:
        response = client.post(endpoint, headers=headers, json=payload)
    if response.status_code >= 400:
        raise RuntimeError("The chosen reader could not read this recipe.")
    data = response.json()
    return data["choices"][0]["message"]["content"]


def _anthropic(config: dict, text: str, image: bytes | None, mime: str) -> str:
    content: list[dict] = [{"type": "text", "text": PROMPT + "\n\nSource:\n" + text}]
    if image:
        content.append(
            {
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": mime,
                    "data": base64.b64encode(image).decode(),
                },
            }
        )
    headers = {
        "x-api-key": config["anthropic_key"],
        "anthropic-version": "2023-06-01",
        "content-type": "application/json",
    }
    payload = {
        "model": config["anthropic_model"],
        "max_tokens": 4000,
        "temperature": 0.2,
        "messages": [{"role": "user", "content": content}],
    }
    with httpx.Client(timeout=90.0) as client:
        response = client.post("https://api.anthropic.com/v1/messages", headers=headers, json=payload)
    if response.status_code >= 400:
        raise RuntimeError("Anthropic could not read this recipe.")
    data = response.json()
    return "".join(part.get("text", "") for part in data.get("content", []) if part.get("type") == "text")


def read_recipe(text: str, image: bytes | None = None, mime: str = "image/jpeg", fallback: dict | None = None) -> dict:
    config = reader_config()
    if not reader_ready(config):
        raise RuntimeError("No recipe reader is configured.")
    provider = config["provider"]
    if provider == "gemini":
        raw = _gemini(config, text, image, mime)
    elif provider == "openai":
        raw = _openai_compatible(
            "https://api.openai.com/v1",
            config["openai_key"],
            config["openai_model"],
            text,
            image,
            mime,
        )
    elif provider == "anthropic":
        raw = _anthropic(config, text, image, mime)
    elif provider == "local":
        raw = _openai_compatible(
            config["local_url"].rstrip("/") + "/v1",
            "",
            config["local_model"],
            text,
            image,
            mime,
        )
    elif provider == "custom":
        raw = _openai_compatible(
            config["custom_url"],
            config["custom_key"],
            config["custom_model"],
            text,
            image,
            mime,
        )
    else:
        raise RuntimeError("No recipe reader is configured.")
    parsed = extract_json_object(raw)
    return normalize_draft(parsed, fallback)
