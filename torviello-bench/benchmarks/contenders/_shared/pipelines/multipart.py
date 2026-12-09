# Copyright (c) 2026 Torviello.
"""Minimal multipart/form-data parser: (name, content_type, bytes) parts in order."""

from __future__ import annotations

from dataclasses import dataclass

from .wire import PipelineError


@dataclass(frozen=True)
class Part:
    name: str
    content_type: str | None
    data: bytes

    def text(self) -> str:
        try:
            return self.data.decode("utf-8")
        except UnicodeDecodeError as error:
            raise PipelineError(400, "form field is not UTF-8") from error


def _boundary(content_type: str) -> bytes:
    pieces = [piece.strip() for piece in content_type.split(";")]
    if pieces[0].lower() != "multipart/form-data":
        raise PipelineError(415, "expected multipart/form-data")
    for piece in pieces[1:]:
        key, _, value = piece.partition("=")
        if key.strip().lower() == "boundary":
            return value.strip().strip('"').encode()
    raise PipelineError(415, "multipart boundary missing")


def _disposition_name(header: str) -> str:
    for piece in header.split(";"):
        key, _, value = piece.strip().partition("=")
        if key.lower() == "name":
            return value.strip().strip('"')
    return ""


def parse(body: bytes, content_type: str) -> list[Part]:
    delimiter = b"--" + _boundary(content_type)
    chunks = body.split(delimiter)
    parts: list[Part] = []
    for chunk in chunks[1:]:
        if chunk.startswith(b"--"):
            break
        if not chunk.startswith(b"\r\n"):
            raise PipelineError(400, "malformed multipart")
        head, separator, data = chunk[2:].partition(b"\r\n\r\n")
        if not separator or not data.endswith(b"\r\n"):
            raise PipelineError(400, "malformed multipart")
        name, part_type = "", None
        for line in head.decode("latin-1").split("\r\n"):
            key, _, value = line.partition(":")
            if key.lower() == "content-disposition":
                name = _disposition_name(value)
            elif key.lower() == "content-type":
                part_type = value.strip()
        parts.append(Part(name, part_type, data[:-2]))
    return parts
