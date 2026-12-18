# Copyright (c) 2026 Torviello.
"""One real HTTP request to a contender (parity checks and warm-up probes)."""

from __future__ import annotations

import http.client


def post(
    port: int,
    route: str,
    body: bytes,
    content_type: str,
    timeout: float = 60,
    headers: dict[str, str] | None = None,
) -> tuple[int, bytes, str]:
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    try:
        sent = {"content-type": content_type, **(headers or {})}
        connection.request("POST", route, body=body, headers=sent)
        response = connection.getresponse()
        return response.status, response.read(), response.getheader("content-type", "")
    finally:
        connection.close()
