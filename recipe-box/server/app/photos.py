import io
import secrets

from PIL import Image, UnidentifiedImageError

from .config import PHOTO_DIR
from .net import FetchError, fetch_image


def save_image_bytes(data: bytes) -> str:
    try:
        image = Image.open(io.BytesIO(data))
        image.load()
    except (UnidentifiedImageError, OSError) as exc:
        raise FetchError("That file is not a photo the recipe box can keep.") from exc
    image = image.convert("RGB")
    image.thumbnail((1600, 1600))
    name = secrets.token_hex(16) + ".jpg"
    PHOTO_DIR.mkdir(parents=True, exist_ok=True)
    image.save(PHOTO_DIR / name, format="JPEG", quality=86, optimize=True)
    return name


def save_remote_image(url: str) -> str:
    if not url:
        return ""
    try:
        data, _content_type = fetch_image(url)
        return save_image_bytes(data)
    except FetchError:
        return ""
