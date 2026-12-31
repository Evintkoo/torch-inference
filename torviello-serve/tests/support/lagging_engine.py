# Copyright (c) 2026 Torviello.
"""The real engine behind a door that keeps one answer back: once a model has
been unloaded, the question for the list of models gets none. Arguments: the
engine's program."""

import os
import socket
import subprocess
import sys
import threading

LISTENING = '"event":"listening"'
engine = subprocess.Popen([sys.argv[1]], stdout=subprocess.PIPE, text=True)
lagging = threading.Event()


def port_named():
    for line in engine.stdout:
        if LISTENING in line:
            return int(line.split('"port":')[1].split("}")[0].split(",")[0])
        sys.stdout.write(line)
    os._exit(1)


there = port_named()


def relay():
    for line in engine.stdout:
        sys.stdout.write(line)
        sys.stdout.flush()
    os._exit(engine.wait())


def pump(source, sink, asking):
    while data := source.recv(65536):
        if asking and b"/unload " in data:
            lagging.set()
        if asking and lagging.is_set() and data.startswith(b"GET /models "):
            continue
        sink.sendall(data)
    sink.shutdown(socket.SHUT_WR)


listener = socket.create_server(("127.0.0.1", 0))
sys.stdout.write('{"fields":{%s,"port":%d}}\n' % (LISTENING, listener.getsockname()[1]))
sys.stdout.flush()
threading.Thread(target=relay, daemon=True).start()
while True:
    near, _ = listener.accept()
    far = socket.create_connection(("127.0.0.1", there))
    for ends in ((near, far, True), (far, near, False)):
        threading.Thread(target=pump, args=ends, daemon=True).start()
