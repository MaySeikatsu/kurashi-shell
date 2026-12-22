#!/usr/bin/env python3
"""Stands between this frontend and a daemon, with documents of its own: for states that no test daemon can be brought to
(a locked session, a wrong password). usage: relay.py <listen socket> <daemon socket> <dir>

<dir>/<document>.json replaces that document, again at each change of the file. Every message of the frontend is a line of
<dir>/sent."""
import json, os, socket, sys, threading, time

listen, daemon, folder = sys.argv[1:4]
own = lambda doc: os.path.join(folder, doc + ".json")


def serve(front):
    back = socket.socket(socket.AF_UNIX)
    back.connect(daemon)
    out, revs, subs, gone = threading.Lock(), {}, set(), threading.Event()

    def send(msg):
        with out:
            front.sendall((json.dumps(msg) + "\n").encode())

    def snap(doc):
        with open(own(doc)) as f:
            data = json.load(f)
        revs[doc] = revs.get(doc, 0) + 1
        send({"t": "snap", "doc": doc, "rev": revs[doc], "data": data})

    def down():
        for line in back.makefile("rb"):
            if json.loads(line).get("doc") in revs:
                continue
            with out:
                front.sendall(line)
        gone.set()

    def watch():
        seen = {}
        while not gone.wait(0.05):
            for doc in list(subs):
                at = os.stat(own(doc)).st_mtime_ns if os.path.exists(own(doc)) else 0
                if at and seen.get(doc) != at:
                    seen[doc] = at
                    snap(doc)

    threading.Thread(target=down, daemon=True).start()
    threading.Thread(target=watch, daemon=True).start()
    try:
        for line in front.makefile("rb"):
            with open(os.path.join(folder, "sent"), "ab") as f:
                f.write(line)
            msg = json.loads(line)
            if msg.get("t") == "sub":
                subs.add(msg["doc"])
            back.sendall(line)
    except OSError:
        pass
    gone.set()
    back.close()


if os.path.exists(listen):
    os.unlink(listen)
server = socket.socket(socket.AF_UNIX)
server.bind(listen)
server.listen()
while True:
    front, _ = server.accept()
    threading.Thread(target=serve, args=(front,), daemon=True).start()
