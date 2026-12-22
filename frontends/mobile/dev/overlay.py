#!/usr/bin/env python3
"""Shows the shell states a sandbox has no hardware for: stands between it and the real kurashid, and lays made-up
fields over the daemon's documents (a battery, networks, a player, a locked screen). Everything else passes through, so
launching, windows, looks and languages are the daemon's own. Development only; stdlib only.

  overlay.py <socket> <scenes.json> <state file>

Started before the daemon: when <socket> appears it is renamed to <socket>.real and this listens in its place. The state
file names the scenes to lay over, in order ("base media"); a change is shown at once. "@-300" in a scene is 300 s before
14:32 today, in ms: the time the scenes' clock shows.
"""
import asyncio
import json
import os
import sys
import time

SOCK, SCENES, STATE = sys.argv[1:4]
clients = set()


def merge(a, b):
    if not isinstance(b, dict):
        return b
    out = dict(a) if isinstance(a, dict) else {}
    for k, v in b.items():
        if v is None:
            out.pop(k, None)
        else:
            out[k] = merge(out.get(k), v)
    return out


def times(v):
    if isinstance(v, dict):
        return {k: times(x) for k, x in v.items()}
    if isinstance(v, list):
        return [times(x) for x in v]
    if isinstance(v, str) and v.startswith("@-"):
        return int((time.mktime(time.localtime()[:3] + (14, 32, 0, 0, 0, -1)) + float(v[1:])) * 1000)
    return v


def scene():
    try:
        with open(STATE) as f:
            names = f.read().split()
        with open(SCENES) as f:
            all_ = json.load(f)
    except (OSError, ValueError) as e:
        print("overlay:", e, file=sys.stderr)
        return {}
    out = {}
    for n in names:
        out = merge(out, times(all_[n]))
    return out


class Client:
    def __init__(self, down):
        self.down, self.docs, self.asked = down, {}, {}

    def say(self, m):
        self.down.write((json.dumps(m) + "\n").encode())

    def show(self, doc, rid=None):
        rev, data = self.docs[doc]
        m = {"t": "snap", "doc": doc, "rev": rev, "data": merge(data, over.get(doc, {}))}
        if rid is not None:
            m["id"] = rid
        self.say(m)

    def from_daemon(self, line):
        m = json.loads(line)
        t, doc = m.get("t"), m.get("doc")
        if t == "snap":
            self.docs[doc] = (m["rev"], m["data"])
            self.show(doc, m.get("id"))
        elif t == "patch" and doc in self.docs:
            self.docs[doc] = (m["rev"], merge(self.docs[doc][1], m["ops"]))
            self.show(doc) if doc in over else self.down.write(line)
        elif t == "err" and self.asked.get(m.get("id")) in over:
            doc = self.asked[m["id"]]
            self.docs[doc] = (1, {})
            self.show(doc, m["id"])
        else:
            self.down.write(line)

    def from_shell(self, line):
        m = json.loads(line)
        if m.get("t") == "sub":
            self.asked[m["id"]] = m["doc"]
        elif m.get("t") == "unsub":
            self.docs.pop(m["doc"], None)


async def serve(r, down):
    c = Client(down)
    try:
        ur, up = await asyncio.open_unix_connection(SOCK + ".real", limit=1 << 23)
    except OSError:
        down.close()
        return
    clients.add(c)

    async def pump(src, to, look):
        while line := await src.readline():
            look(line)
            if to:
                to.write(line)
        up.close()
        down.close()

    try:
        await asyncio.gather(pump(r, up, c.from_shell), pump(ur, None, c.from_daemon))
    except (OSError, asyncio.LimitOverrunError):
        pass
    clients.discard(c)
    up.close()
    down.close()


async def main():
    global over
    over = scene()
    while not os.path.exists(SOCK):
        await asyncio.sleep(0.05)
    os.rename(SOCK, SOCK + ".real")
    await asyncio.start_unix_server(serve, SOCK, limit=1 << 23)
    was = os.path.getmtime(STATE)
    while os.path.isdir(os.path.dirname(SOCK)):
        await asyncio.sleep(0.2)
        try:
            now = os.path.getmtime(STATE)
        except OSError:
            continue
        if now != was:
            was, before, over = now, over, scene()
            for c in list(clients):
                for doc in {*before, *over} & set(c.docs):
                    c.show(doc)


asyncio.run(main())
