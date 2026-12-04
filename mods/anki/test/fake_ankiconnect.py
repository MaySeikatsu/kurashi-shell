#!/usr/bin/env python3
"""A stand-in for AnkiConnect (add-on 2055492159, API 6) for the Anki mod's suite (W101, docs/ux/anki.md).

Serves the actions the mod uses, in AnkiConnect's own shapes (read from its 25.11.9.0 source), over a small collection:
a Japanese deck with a sub-deck, a German deck, notes with furigana, a pitch colour, a cloze, a sound, an image and a
type-in card. Its scheduler is just enough to follow a session: Again keeps a card learning for a minute, the rest send
it away. Every answer, add, edit and sync is appended to the log file (one JSON object a line) for the suite to read.

    fake_ankiconnect.py --port 8766 --media DIR --log FILE
"""

import argparse
import json
import os
import struct
import sys
import time
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CSS = (".card { font-family: arial; font-size: 20px; text-align: center; color: black; background-color: white; }"
       " .jp { font-size: 44px; } .pitch { color: #d33; }")

MODELS = {
    "Basic (type in the answer)": (["Front", "Back"], "{{Front}}<br>[[type:Back]]",
                                   "{{Front}}<hr id=answer>[[type:Back]]", 0),
    "Cloze": (["Text", "Extra"], "{{cloze:Text}}", "{{cloze:Text}}<br>{{Extra}}", 1),
    "Japanese": (["Expression", "Reading", "Meaning", "Audio", "Picture"],
                 "<span class=jp>{{Expression}}</span>",
                 "{{FrontSide}}<hr id=answer><span class=jp>{{furigana:Reading}}</span><br>{{Meaning}}<br>{{Audio}}{{Picture}}",
                 0),
}


def png(path, rgb):
    """A 64 × 40 one-colour PNG, written without a library."""
    w, h = 64, 40
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    data = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
    with open(path, "wb") as f:
        f.write(data)


class Collection:
    def __init__(self, media, log):
        self.media = media
        self.log = log
        self.now = int(time.time())
        self.notes = {}
        self.cards = []
        self.undo = []
        self.answered = 0
        self.next_id = 1_800_000_000_000
        add = self._add
        add(100, "Japanese", "日本語", {"Expression": "猫", "Reading": "猫[ねこ]",
            "Meaning": "cat <span class=pitch>ね</span>こ", "Audio": "", "Picture": ""}, 2)
        add(200, "Japanese", "日本語", {"Expression": "犬", "Reading": "犬[いぬ]", "Meaning": "dog",
            "Audio": "", "Picture": ""}, 1)
        add(300, "Japanese", "日本語", {"Expression": "鳥", "Reading": "鳥[とり]", "Meaning": "<b>bird</b>",
            "Audio": "[sound:tori.mp3]", "Picture": "<img src=\"tori.png\"><img src=\"https://example.com/x.png\">"}, 0)
        add(400, "Cloze", "日本語::文法", {"Text": "{{c1::食べる::verb}} to eat", "Extra": "<i>ichidan</i>"}, 2)
        add(500, "Basic (type in the answer)", "Deutsch", {"Front": "Haus", "Back": "house"}, 2)
        self.days = [[time.strftime("%Y-%m-%d", time.localtime(self.now - 86400 * i - 4 * 3600)), n]
                     for i, n in ((1, 30), (2, 12), (3, 22))]
        os.makedirs(media, exist_ok=True)
        png(os.path.join(media, "tori.png"), (90, 140, 200))
        with open(os.path.join(media, "tori.mp3"), "wb") as f:
            f.write(b"ID3")

    def _add(self, nid, model, deck, fields, queue):
        self.notes[nid] = {"id": nid, "model": model, "fields": fields, "tags": []}
        self.cards.append({"id": nid + 1, "nid": nid, "deck": deck, "queue": queue, "reps": 0 if queue == 0 else 3,
                           "due": self.now - 30 if queue == 1 else 0, "due_now": queue == 2})

    def record(self, **kw):
        with open(self.log, "a") as f:
            f.write(json.dumps(kw, ensure_ascii=False) + "\n")

    def inside(self, c, name):
        return c["deck"] == name or c["deck"].startswith(name + "::")

    def deck_of(self, q):
        if q.startswith('deck:"'):
            return q[6:].split('"', 1)[0].replace("\\", "")
        return None

    @staticmethod
    def furigana(s):
        out, rest = "", s
        while "[" in rest and "]" in rest:
            o = rest.index("[")
            c = rest.index("]", o)
            before = rest[:o]
            start = before.rfind(" ") + 1
            out += before[:start] + "<ruby><rb>%s</rb><rt>%s</rt></ruby>" % (before[start:], rest[o + 1:c])
            rest = rest[c + 1:]
        return out + rest

    def card_info(self, c):
        n = self.notes[c["nid"]]
        f = n["fields"]
        sounds = 0
        def play(text):
            nonlocal sounds
            out = ""
            while "[sound:" in text:
                i = text.index("[sound:")
                out += text[:i] + "[anki:play:a:%d]" % sounds
                sounds += 1
                text = text[text.index("]", i) + 1:]
            return out + text
        if n["model"] == "Japanese":
            q = "<span class=jp>%s</span>" % f["Expression"]
            a = q + "<hr id=answer><span class=jp>%s</span><br>%s<br>%s%s" % (
                self.furigana(f["Reading"]), f["Meaning"], play(f["Audio"]), f["Picture"])
        elif n["model"] == "Cloze":
            q = '<span class="cloze" data-cloze="食べる" data-ordinal="1">[verb]</span> to eat'
            a = '<span class="cloze" data-ordinal="1">食べる</span> to eat<br>\n' + f["Extra"]
        else:
            q = "%s<br>[[type:Back]]" % f["Front"]
            a = "%s<hr id=answer>[[type:Back]]" % f["Front"]
        keys = MODELS[n["model"]][0]
        return {"cardId": c["id"], "note": c["nid"], "deckName": c["deck"], "modelName": n["model"], "ord": 0,
                "question": "<style>%s</style>%s" % (CSS, q), "answer": "<style>%s</style>%s" % (CSS, a), "css": CSS,
                "fields": {k: {"value": f.get(k, ""), "order": i} for i, k in enumerate(keys)}, "fieldOrder": 0,
                "queue": c["queue"], "type": max(0, c["queue"]), "due": c["due"], "reps": c["reps"], "interval": 3,
                "factor": 2500, "lapses": 0, "left": 0, "mod": 0, "flags": 0,
                # As Anki 26.09 words them: each number in Fluent's isolates (U+2068 … U+2069).
                "nextReviews": ["<⁨1⁩m", "<⁨6⁩m", "<⁨10⁩m", "⁨4⁩d"]}

    def note_info(self, n):
        keys = MODELS[n["model"]][0]
        return {"noteId": n["id"], "modelName": n["model"], "tags": n["tags"], "profile": "User 1", "mod": 0,
                "fields": {k: {"value": n["fields"].get(k, ""), "order": i} for i, k in enumerate(keys)},
                "cards": [c["id"] for c in self.cards if c["nid"] == n["id"]]}

    def dupe(self, note):
        fields = note.get("fields", {})
        keys = MODELS.get(note.get("modelName"), ([],))[0]
        first = fields.get(keys[0], "") if keys else ""
        if not first.strip():
            return "cannot create note because it is empty"
        for n in self.notes.values():
            if n["model"] == note.get("modelName") and n["fields"].get(keys[0]) == first and any(
                    c["nid"] == n["id"] and c["deck"] == note.get("deckName") for c in self.cards):
                return "cannot create note because it is a duplicate"
        return None

    def handle(self, req):
        action, p = req.get("action", ""), req.get("params", {}) or {}
        try:
            return {"result": self.do(action, p), "error": None}
        except Exception as e:  # AnkiConnect answers every failure as its error string
            return {"result": None, "error": str(e)}

    def do(self, action, p):
        now = int(time.time())
        if action == "multi":
            return [self.handle(a) for a in p["actions"]]
        if action == "version":
            return 6
        decks = sorted({c["deck"] for c in self.cards} | {"Default"})
        if action == "deckNames":
            return decks
        if action == "deckNamesAndIds":
            return {d: i + 1 for i, d in enumerate(decks)}
        if action == "getDeckStats":
            # As Anki 26.09: keyed by deck id, each deck named by its last part only; an empty Default left out.
            out = {}
            for name in p["decks"]:
                if name not in decks:
                    continue
                i = decks.index(name)
                cs = [c for c in self.cards if self.inside(c, name)]
                if name == "Default" and not cs:
                    continue
                out[str(i + 1)] = {"deck_id": i + 1, "name": name.split("::")[-1],
                                   "new_count": sum(c["queue"] == 0 for c in cs),
                                   "learn_count": sum(c["queue"] == 1 and c["due"] <= now for c in cs),
                                   "review_count": sum(c["queue"] == 2 and c["due_now"] for c in cs),
                                   "total_in_deck": len(cs)}
            return out
        if action == "getNumCardsReviewedByDay":
            today = time.strftime("%Y-%m-%d", time.localtime(now - 4 * 3600))
            return ([[today, self.answered]] if self.answered else []) + self.days
        if action == "getNumCardsReviewedToday":
            return self.answered
        if action == "getMediaDirPath":
            return self.media
        if action == "modelNames":
            return sorted(MODELS)
        if action == "findModelsByName":
            out = []
            for name in p["modelNames"]:
                if name not in MODELS:
                    raise Exception("model was not found: " + name)
                flds, q, a, kind = MODELS[name]
                out.append({"name": name, "type": kind, "css": CSS,
                            "flds": [{"name": f, "ord": i} for i, f in enumerate(flds)],
                            "tmpls": [{"name": "Card 1", "ord": 0, "qfmt": q, "afmt": a}]})
            return out
        if action == "findCards":
            q = p.get("query", "")
            deck = self.deck_of(q)
            def ok(c):
                if deck and not self.inside(c, deck):
                    return False
                if "is:new" in q:
                    return c["queue"] == 0
                if "is:due is:learn" in q:
                    return c["queue"] == 1 and c["due"] <= now
                if "is:due -is:learn" in q:
                    return c["queue"] == 2 and c["due_now"]
                if "is:learn" in q:
                    return c["queue"] == 1
                return True
            return [c["id"] for c in self.cards if ok(c)]
        if action == "cardsInfo":
            by = {c["id"]: c for c in self.cards}
            return [self.card_info(by[i]) if i in by else {} for i in p["cards"]]
        if action == "answerCards":
            out = []
            for a in p["answers"]:
                c = next((c for c in self.cards if c["id"] == a["cardId"]), None)
                if not c or c["queue"] < 0:
                    out.append(False)
                    continue
                self.undo.append(dict(c))
                c["reps"] += 1
                if a["ease"] == 1:
                    c["queue"], c["due"] = 1, now + 60
                else:
                    c["queue"], c["due_now"] = 2, False
                self.answered += 1
                self.record(event="answer", card=c["id"], ease=a["ease"])
                out.append(True)
            return out
        if action == "guiUndo":
            if self.undo:
                prev = self.undo.pop()
                for c in self.cards:
                    if c["id"] == prev["id"]:
                        c.update(prev)
                self.answered -= 1
                self.record(event="undo", card=prev["id"])
            return True
        if action == "suspend":
            for c in self.cards:
                if c["id"] in p["cards"]:
                    c["queue"] = -1
            return True
        if action == "sync":
            self.record(event="sync")
            return None
        if action in ("guiDeckBrowser", "guiExitAnki"):
            # guiExitAnki as in Anki 26.09: answered, and nothing happens (its QTimer is collected before it fires).
            # The mod closes the Anki it started with SIGTERM, which ends this stand-in too.
            self.record(event=action)
            return None
        if action == "findNotes":
            q = p.get("query", "")
            if q.startswith("nid:"):
                return [n for n in self.notes if str(n) == q[4:]]
            return [n["id"] for n in self.notes.values()
                    if q in ("deck:*", "") or any(q in v for v in n["fields"].values())]
        if action == "notesInfo":
            return [self.note_info(self.notes[i]) if i in self.notes else {} for i in p["notes"]]
        if action == "updateNote":
            n = self.notes.get(p["note"]["id"])
            if not n:
                raise Exception("Note was not found")
            n["fields"].update(p["note"].get("fields", {}))
            if "tags" in p["note"]:
                n["tags"] = p["note"]["tags"]
            self.record(event="update", note=n["id"], fields=p["note"].get("fields", {}))
            return None
        if action == "canAddNotesWithErrorDetail":
            out = []
            for note in p["notes"]:
                e = self.dupe(note)
                out.append({"canAdd": False, "error": e} if e else {"canAdd": True})
            return out
        if action == "addNote":
            note = p["note"]
            e = self.dupe(note)
            if e:
                raise Exception(e)
            self.next_id += 10
            nid = self.next_id
            keys = MODELS[note["modelName"]][0]
            self._add(nid, note["modelName"], note["deckName"], {k: note["fields"].get(k, "") for k in keys}, 0)
            self.record(event="add", note=nid, fields=note["fields"], deck=note["deckName"])
            return nid
        raise Exception("unsupported action")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8766)
    ap.add_argument("--media", required=True)
    ap.add_argument("--log", required=True)
    args = ap.parse_args()
    col = Collection(args.media, args.log)

    class H(BaseHTTPRequestHandler):
        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("content-length", "0")))
            out = json.dumps(col.handle(json.loads(body or b"{}")), ensure_ascii=False).encode()
            self.send_response(200)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(out)))
            self.end_headers()
            self.wfile.write(out)

        def log_message(self, *a):
            pass

    srv = ThreadingHTTPServer(("127.0.0.1", args.port), H)
    print("ready", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    sys.exit(main())
