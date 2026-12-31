# Copyright (c) 2026 Torviello.
"""The real engine behind a door that misbehaves once. Arguments: the engine's
program, what to do, and the file written when it is done. "list": once a model
has been unloaded, the question for the list of models gets no answer. "hold":
the trial run gets none. "ids": the first question for the list of models gets
none. "delete": the first removal of a model reaches the engine 4 s late.
"die": the trial run ends the engine. It ends with the engine, and after two
minutes at the latest, so that no test leaves it behind."""

import os
import signal
import socket
import subprocess
import sys
import threading
import time

LISTENING = '"event":"listening"'
what, marker = sys.argv[2], sys.argv[3]
signal.alarm(120)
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
    try:
        for line in engine.stdout:
            sys.stdout.write(line)
            sys.stdout.flush()
    finally:
        # Also when whoever read these lines is gone.
        engine.kill()
        os._exit(engine.wait() & 0xFF)


def pump(source, sink, asking):
    while data := source.recv(65536):
        if asking and what == "list" and b"/unload " in data:
            lagging.set()
        if asking and lagging.is_set() and data.startswith(b"GET /models "):
            continue
        if asking and what == "ids" and data.startswith(b"GET /models "):
            if not os.path.exists(marker):
                open(marker, "w").close()
                continue
        if asking and what == "delete" and data.startswith(b"DELETE "):
            if not os.path.exists(marker):
                open(marker, "w").close()
                time.sleep(4)
        # Once: the next engine finds the file written and does none of it.
        trial = asking and data.startswith(b"POST /classify ")
        if trial and what in ("hold", "die") and not os.path.exists(marker):
            open(marker, "w").close()
            if what == "die":
                engine.kill()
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
