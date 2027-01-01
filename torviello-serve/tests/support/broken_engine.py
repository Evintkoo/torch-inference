# Copyright (c) 2026 Torviello.
"""Stands where the engine is and misbehaves in ways the real one cannot be
asked to. Arguments: the path on which it dies ("/system" only once the file
<marker>.now is there), or "describe" to die when first asked what it is, or
"none", or "old" to say it is an earlier engine, or
"nameless" to say no version, "late" to say its version only after a while,
"busy" to refuse to say it, or "flaky" to leave every second health check unanswered, or "record" to
keep what a download asks; and the file it writes then. Every answer carries
headers Serve must not pass on.
It ends when its standard input closes, as the engine does, and after two minutes
at the latest, so that no test leaves it behind."""

import os
import signal
import socket
import sys
import threading
import time

die_on, marker = sys.argv[1], sys.argv[2]
listener = socket.create_server(("127.0.0.1", 0))
port = listener.getsockname()[1]
sys.stdout.write(f'{{"fields":{{"event":"listening","port":{port}}}}}\n')
sys.stdout.flush()
described = checked = 0


def told_to_die():
    """A check after the first description, once the test has said so."""
    return described > 1 and os.path.exists(marker + ".now")


def end_with_input():
    while os.read(0, 4096):
        pass
    os._exit(0)


signal.alarm(120)
threading.Thread(target=end_with_input, daemon=True).start()


def die_holding(connection):
    """Ends, but leaves the asked connection open: the question gets neither an
    answer nor an end, as long as whoever asked waits."""
    if os.fork() == 0:
        listener.close()
        for stream in (0, 1, 2):
            os.close(stream)
        connection.settimeout(60)
        try:
            while connection.recv(4096):
                pass
        finally:
            os._exit(0)
    with open(marker + ".part", "w") as part:
        part.write("died\n")
    os.replace(marker + ".part", marker)
    os._exit(1)


while True:
    connection, _ = listener.accept()
    request = connection.recv(65536).decode("latin-1")
    path = request.split(" ")[1] if " " in request else ""
    described += path == "/system"
    # The first description is asked for when the engine became ready.
    if (path == die_on and (path != "/system" or told_to_die())) or (
        die_on == "describe" and path == "/system"
    ):
        die_holding(connection)
    if die_on == "record" and "/download" in path:
        head, _, body = request.partition("\r\n\r\n")
        length = [h for h in head.split("\r\n") if h.lower().startswith("content-length:")]
        while length and len(body) < int(length[0].split(":")[1]):
            body += connection.recv(65536).decode("latin-1")
        with open(marker, "w") as kept:
            kept.write(head + "\r\n\r\n" + body)
    checked += path == "/health/live"
    if die_on == "flaky" and path == "/health/live" and checked % 2 == 0:
        with open(marker, "a") as missed:
            missed.write("missed\n")
        connection.close()
        continue
    version = {"old": b'"1.3.0"', "nameless": b"null"}.get(die_on, b'"999.0.0"')
    body = b'{"version":%s}' % version if path == "/system" else b"{}"
    if die_on == "late" and path == "/system":
        time.sleep(1.5)
    if die_on == "busy" and path == "/system":
        connection.sendall(b"HTTP/1.1 503 Busy\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
        connection.close()
        continue
    connection.sendall(
        b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n"
        b"content-length: %d\r\n"
        % len(body)
        + b"set-cookie: a=b\r\naccess-control-allow-origin: *\r\nx-request-id: 7\r\n"
        b"connection: close\r\n\r\n" + body
    )
    connection.close()
