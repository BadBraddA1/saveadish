import ipaddress
import socket
from urllib.parse import urljoin, urlparse

import httpx

from .config import MAX_HTML_BYTES, MAX_IMAGE_BYTES, USER_AGENT

BLOCKED_HOSTS = {
    "localhost",
    "localhost.localdomain",
    "metadata.google.internal",
}


class FetchError(Exception):
    pass


def _blocked_ip(ip: ipaddress.IPv4Address | ipaddress.IPv6Address) -> bool:
    return bool(
        ip.is_private
        or ip.is_loopback
        or ip.is_link_local
        or ip.is_multicast
        or ip.is_reserved
        or ip.is_unspecified
        or (ip.version == 4 and ip in ipaddress.ip_network("169.254.0.0/16"))
        or (ip.version == 6 and ip in ipaddress.ip_network("fc00::/7"))
    )


def assert_public_url(url: str) -> str:
    parsed = urlparse(url)
    if parsed.scheme not in {"http", "https"}:
        raise FetchError("Only http and https links can be imported.")
    host = (parsed.hostname or "").strip(".").lower()
    if not host or host in BLOCKED_HOSTS or host.endswith(".localhost"):
        raise FetchError("That address is not a public website.")
    if parsed.username or parsed.password:
        raise FetchError("Links with a username or password are not imported.")
    try:
        infos = socket.getaddrinfo(host, parsed.port or (443 if parsed.scheme == "https" else 80), type=socket.SOCK_STREAM)
    except socket.gaierror as exc:
        raise FetchError("That website could not be found.") from exc
    if not infos:
        raise FetchError("That website could not be found.")
    for info in infos:
        ip = ipaddress.ip_address(info[4][0])
        if _blocked_ip(ip):
            raise FetchError("That address points at a private network, so it was not fetched.")
    return url


def fetch_bytes(url: str, *, limit: int, accept: str) -> tuple[bytes, str, str]:
    current = assert_public_url(url)
    headers = {"User-Agent": USER_AGENT, "Accept": accept}
    with httpx.Client(follow_redirects=False, timeout=25.0, headers=headers) as client:
        for _ in range(6):
            assert_public_url(current)
            try:
                response = client.get(current)
            except httpx.HTTPError as exc:
                raise FetchError("The website did not answer.") from exc
            if response.status_code in {301, 302, 303, 307, 308}:
                location = response.headers.get("location")
                if not location:
                    raise FetchError("The website redirected without a new address.")
                current = urljoin(current, location)
                continue
            if response.status_code >= 400:
                raise FetchError(f"The website answered with status {response.status_code}.")
            body = response.content
            if len(body) > limit:
                raise FetchError("That page is too large to import.")
            content_type = response.headers.get("content-type", "").split(";")[0].strip().lower()
            return body, content_type, str(response.url)
    raise FetchError("The website redirected too many times.")


def fetch_html(url: str) -> tuple[str, str]:
    body, content_type, final_url = fetch_bytes(
        url,
        limit=MAX_HTML_BYTES,
        accept="text/html,application/xhtml+xml",
    )
    if content_type and "html" not in content_type and "xml" not in content_type and content_type != "text/plain":
        raise FetchError("That link did not return a web page.")
    return body.decode("utf-8", errors="replace"), final_url


def fetch_image(url: str) -> tuple[bytes, str]:
    body, content_type, _final = fetch_bytes(url, limit=MAX_IMAGE_BYTES, accept="image/*")
    if content_type and not content_type.startswith("image/"):
        raise FetchError("The photo link did not return an image.")
    return body, content_type or "image/jpeg"
