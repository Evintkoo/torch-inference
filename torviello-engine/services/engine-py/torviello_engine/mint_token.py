# Copyright (c) 2026 Torviello.
"""Mint a short-lived HS256 bearer token for a local engine.

    TORCH_AUTH_JWT_SECRET=<32+ chars> python3 -m torviello_engine.mint_token

The secret is read from the environment only and never printed. Local mode is
for loopback use; hosted deployments use OIDC and reject shared-secret tokens.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import hmac
import json
import os
import sys
import time

MIN_SECRET_BYTES = 32
MAX_TTL_SECONDS = 86_400


def _b64(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def mint(secret: str, *, subject: str, roles: list[str], ttl: int, now: int | None = None) -> str:
    """Return a signed token; reject weak secrets, empty roles, and unbounded lifetimes."""
    if len(secret.encode()) < MIN_SECRET_BYTES:
        raise ValueError("secret must be at least 32 bytes")
    if not subject or not roles or any(not role for role in roles):
        raise ValueError("subject and at least one role are required")
    if not 0 < ttl <= MAX_TTL_SECONDS:
        raise ValueError("ttl must be between 1 and 86400 seconds")
    issued = int(time.time()) if now is None else now
    header = _b64(json.dumps({"alg": "HS256", "typ": "JWT"}, separators=(",", ":")).encode())
    claims = {"sub": subject, "roles": roles, "exp": issued + ttl, "iat": issued}
    payload = _b64(json.dumps(claims, separators=(",", ":")).encode())
    signature = hmac.new(secret.encode(), f"{header}.{payload}".encode(), hashlib.sha256).digest()
    return f"{header}.{payload}.{_b64(signature)}"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--subject", default="local-operator")
    parser.add_argument("--roles", default="operator,inference")
    parser.add_argument("--ttl", type=int, default=3600)
    args = parser.parse_args(argv)
    secret = os.environ.get("TORCH_AUTH_JWT_SECRET", "")
    try:
        token = mint(
            secret,
            subject=args.subject,
            roles=[role for role in args.roles.split(",") if role],
            ttl=args.ttl,
        )
    except ValueError as error:
        sys.stderr.write(f"error: {error}\n")
        return 2
    sys.stdout.write(token + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
