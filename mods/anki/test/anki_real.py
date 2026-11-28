#!/usr/bin/env python3
"""A real Anki for the Anki mod's opt-in check (W101b, mods/anki/test/test-anki-real.sh): never the user's.

    anki_real.py seed BASE            a base folder Anki starts in without its first-run language dialog
    anki_real.py fill URL             the test collection: decks, a Japanese note type with furigana, notes with a
                                      cloze, an image, a sound and a type-in, through AnkiConnect
    anki_real.py login BASE URL [KEY]  a sync login (Anki closed): a fake one, or a real host key of a local server
    anki_real.py capture URL FILE    the answers the mod reads, for the crate's fixture
    anki_real.py call URL ACTION [PARAMS-JSON]   one AnkiConnect call; its answer as JSON
    anki_real.py wait URL SECONDS     until AnkiConnect answers `version` (exit 1 if it never did)

A fresh base folder (no `prefs21.db`) makes Anki ask for its language in a modal dialog before it loads a profile, and a
hidden Anki (QT_QPA_PLATFORM=offscreen) waits on it for ever: `seed` writes the `_global` row Anki's ProfileManager
writes after that dialog (aqt/profiles.py `_loadMeta`, `setLang`; pickle protocol 4).
"""

import base64
import json
import os
import pickle
import sqlite3
import struct
import sys
import time
import urllib.request
import wave
import zlib


def call(url, action, params=None):
    body = json.dumps({"action": action, "version": 6, "params": params or {}}).encode()
    with urllib.request.urlopen(urllib.request.Request(url, body), timeout=60) as r:
        return json.loads(r.read())


def ok(url, action, params=None):
    a = call(url, action, params)
    if a.get("error"):
        raise SystemExit("%s: %s" % (action, a["error"]))
    return a["result"]


def seed(base, lang="en_US"):
    os.makedirs(base, exist_ok=True)
    db = sqlite3.connect(os.path.join(base, "prefs21.db"))
    db.execute("create table if not exists profiles (name text primary key collate nocase, data blob not null)")
    meta = dict(ver=0, updates=False, created=int(time.time()), id=1, lastMsg=0, suppressUpdate=True,
                firstRun=True, defaultLang=lang)
    db.execute("insert or replace into profiles values ('_global', ?)", (pickle.dumps(meta, protocol=4),))
    db.commit()


def login(base, url, key="kurashi-test", profile="User 1"):
    """A login to the sync server at `url`: the profile's `syncKey`, `currentSyncUrl` and `customSyncUrl`. With no
    server there (a fake key), `sync` meets what offline is; with Anki's own (`anki --syncserver`, SYNC_USER1=user:pass)
    and its host key, a real sync. Anki must be closed."""
    db = sqlite3.connect(os.path.join(base, "prefs21.db"))
    data = db.execute("select cast(data as blob) from profiles where name = ?", (profile,)).fetchone()[0]
    prof = pickle.loads(data)
    prof.update(syncKey=key, syncUser="test", currentSyncUrl=url, customSyncUrl=url)
    db.execute("update profiles set data = ? where name = ?", (pickle.dumps(prof, protocol=4), profile))
    db.commit()


def png(rgb):
    w, h = 64, 40
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def wav():
    """0.3 s of a quiet 440 Hz tone, so mpv has something real to play."""
    import io
    import math
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(8000)
        w.writeframes(b"".join(struct.pack("<h", int(2000 * math.sin(i * 440 * 2 * math.pi / 8000)))
                               for i in range(2400)))
    return buf.getvalue()


JP_FRONT = "<span class=jp>{{Expression}}</span>"
JP_BACK = ("{{FrontSide}}<hr id=answer><span class=jp>{{furigana:Reading}}</span><br>{{Meaning}}<br>{{Audio}}"
           "{{Picture}}")
JP_CSS = (".card { font-family: arial; font-size: 20px; text-align: center; color: black; background-color: white; }"
          " .jp { font-size: 44px; } .pitch { color: #d33; }")


def fill(url):
    ok(url, "storeMediaFile", {"filename": "tori.png", "data": base64.b64encode(png((90, 140, 200))).decode()})
    ok(url, "storeMediaFile", {"filename": "tori.wav", "data": base64.b64encode(wav()).decode()})
    for d in ("日本語", "日本語::文法", "Deutsch"):
        ok(url, "createDeck", {"deck": d})
    if "Japanese" not in ok(url, "modelNames"):
        ok(url, "createModel", {"modelName": "Japanese",
                                "inOrderFields": ["Expression", "Reading", "Meaning", "Audio", "Picture"],
                                "css": JP_CSS,
                                "cardTemplates": [{"Name": "Card 1", "Front": JP_FRONT, "Back": JP_BACK}]})
    notes = [
        ("日本語", "Japanese", {"Expression": "猫", "Reading": "猫[ねこ]",
                              "Meaning": "cat <span style=\"color: rgb(221, 51, 51);\">ね</span>こ"}),
        ("日本語", "Japanese", {"Expression": "犬", "Reading": "犬[いぬ]", "Meaning": "dog"}),
        ("日本語", "Japanese", {"Expression": "鳥", "Reading": "鳥[とり]", "Meaning": "<b>bird</b>",
                              "Audio": "[sound:tori.wav]",
                              "Picture": "<img src=\"tori.png\"><img src=\"https://example.com/x.png\">"}),
        ("日本語", "Japanese", {"Expression": "日本語", "Reading": "日本語[にほんご]を 話[はな]す",
                              "Meaning": "to speak <i>Japanese</i>"}),
        ("日本語::文法", "Cloze", {"Text": "{{c1::食べる::verb}} to eat", "Back Extra": "<i>ichidan</i>"}),
        ("Deutsch", "Basic (type in the answer)", {"Front": "Haus", "Back": "house"}),
        ("Deutsch", "Basic", {"Front": "Baum", "Back": "tree"}),
    ]
    out = []
    for deck, model, fields in notes:
        a = call(url, "addNote", {"note": {"deckName": deck, "modelName": model, "fields": fields, "tags": ["kurashi"],
                                           "options": {"allowDuplicate": False, "duplicateScope": "deck"}}})
        out.append(a)
    return out


def capture(url):
    """The answers the mod reads, from this real Anki, for the crate's fixture (tests/golden/anki-26.09.json)."""
    names = ok(url, "deckNames")
    cards = ok(url, "findCards", {"query": "deck:*"})
    notes = ok(url, "findNotes", {"query": "deck:*"})
    models = ok(url, "modelNames")
    out = {
        "anki": "26.09.3", "ankiconnect": "25.11.9.0",
        "version": ok(url, "version"),
        "deckNames": names,
        "deckNamesAndIds": ok(url, "deckNamesAndIds"),
        "getDeckStats": ok(url, "getDeckStats", {"decks": names}),
        "cardsInfo": ok(url, "cardsInfo", {"cards": cards}),
        "notesInfo": ok(url, "notesInfo", {"notes": notes}),
        "findModelsByName": ok(url, "findModelsByName", {"modelNames": models}),
        "canAddNotesWithErrorDetail": ok(url, "canAddNotesWithErrorDetail", {"notes": [
            {"deckName": "日本語", "modelName": "Japanese", "fields": {"Expression": "猫"}},
            {"deckName": "日本語", "modelName": "Japanese", "fields": {"Expression": ""}},
            {"deckName": "日本語", "modelName": "Japanese", "fields": {"Expression": "魚"}}]}),
        "sync": call(url, "sync"),
    }
    return out


def main():
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "seed":
        seed(args[0], args[1] if len(args) > 1 else "en_US")
    elif cmd == "login":
        login(*args[:3])
    elif cmd == "fill":
        print(json.dumps(fill(args[0]), ensure_ascii=False))
    elif cmd == "capture":
        with open(args[1], "w") as f:
            json.dump(capture(args[0]), f, ensure_ascii=False, indent=1)
            f.write("\n")
    elif cmd == "call":
        print(json.dumps(call(args[0], args[1], json.loads(args[2]) if len(args) > 2 else None), ensure_ascii=False))
    elif cmd == "wait":
        end = time.time() + float(args[1])
        while time.time() < end:
            try:
                if call(args[0], "version").get("result") == 6:
                    print("up after %.1fs" % (float(args[1]) - (end - time.time())))
                    return 0
            except OSError:
                pass
            time.sleep(0.5)
        return 1
    else:
        raise SystemExit(__doc__)
    return 0


if __name__ == "__main__":
    sys.exit(main())
