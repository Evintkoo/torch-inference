# Copyright (c) 2026 Torviello.
"""Stands where the engine is and misbehaves in ways the real one cannot be
asked to. Arguments: the path on which it dies, or "none", or "flaky" to leave
every second health check unanswered; and the file it writes when it dies. Every answer carries headers Serve must not pass on."""

import os
import socket
import sys

die_on, marker = sys.argv[1], sys.argv[2]
listener = socket.create_server(("127.0.0.1", 0))
port = listener.getsockname()[1]
sys.stdout.write('{"fields":{"event":"listening","port":%d}}\n' % port)
sys.stdout.flush()
described = checked = 0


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
    if path == die_on and (path != "/system" or described == 2):
        die_holding(connection)
    checked += path == "/health/live"
    if die_on == "flaky" and path == "/health/live" and checked % 2 == 0:
        with open(marker, "a") as missed:
            missed.write("missed\n")
        connection.close()
        continue
    connection.sendall(
        b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\n"
        b"set-cookie: a=b\r\naccess-control-allow-origin: *\r\nx-request-id: 7\r\n"
        b"connection: close\r\n\r\n{}"
    )
    connection.close()
