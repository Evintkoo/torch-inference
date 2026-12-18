# Copyright (c) 2026 Torviello.
"""The loopback token minter must produce HS256 JWTs the engine's verifier accepts."""

import base64
import hashlib
import hmac
import json

import pytest
from torviello_engine import mint_token

SECRET = "x" * 40


def _b64decode(part: str) -> bytes:
    return base64.urlsafe_b64decode(part + "=" * (-len(part) % 4))


def test_token_is_a_verifiable_hs256_jwt_with_required_claims() -> None:
    token = mint_token.mint(
        SECRET, subject="evint", roles=["operator", "inference"], ttl=600, now=1000
    )
    header, payload, signature = token.split(".")
    assert json.loads(_b64decode(header)) == {"alg": "HS256", "typ": "JWT"}
    claims = json.loads(_b64decode(payload))
    assert claims == {"sub": "evint", "roles": ["operator", "inference"], "exp": 1600, "iat": 1000}
    expected = hmac.new(SECRET.encode(), f"{header}.{payload}".encode(), hashlib.sha256).digest()
    assert _b64decode(signature) == expected


def test_a_tampered_payload_fails_signature_comparison() -> None:
    token = mint_token.mint(SECRET, subject="a", roles=["admin"], ttl=60, now=1)
    header, _, signature = token.split(".")
    forged = base64.urlsafe_b64encode(b'{"sub":"a","roles":["admin"],"exp":9999999999}').rstrip(
        b"="
    )
    expected = hmac.new(
        SECRET.encode(), f"{header}.{forged.decode()}".encode(), hashlib.sha256
    ).digest()
    assert _b64decode(signature) != expected


@pytest.mark.parametrize(
    ("secret", "roles", "ttl"),
    [
        ("short", ["admin"], 60),
        (SECRET, [], 60),
        (SECRET, ["admin"], 0),
        (SECRET, ["admin"], 86401),
    ],
)
def test_unsafe_inputs_are_rejected(secret: str, roles: list[str], ttl: int) -> None:
    with pytest.raises(ValueError):
        mint_token.mint(secret, subject="a", roles=roles, ttl=ttl)
