#!/usr/bin/env python3
"""Films a surface's motion and measures it (W119, docs/ux/motion-engine.md section 13).

Runs against a nested niri started by tools/bench/niri-sandbox.sh (its KURASHI_NIRI_SB_NAME / _OUT name the sandbox), never
the user's display. Two passes, because an encoder beside the shell would be measured with it:

  motion_film.py film  <out dir> <case>…     wf-recorder on the host sway: every frame of the crop. Per clip: a contact sheet
                                            (<case>-<step>.png) and one line — frames that moved, frames that stood still in
                                            the middle of the motion (hitch), the largest single step and where it fell, and
                                            how much of the whole change the last moving frame made (a jump at landing)
  motion_film.py times <out dir> <case>…     the shell's own commits (WAYLAND_DEBUG): request to first frame, p50/p95/p99/max
                                            between frames, frames over 1.5 refreshes; "answer" lines: from a frame
                                            callback to the commit, the shell's own share of a frame. Needs the frontend started with
                                            KURASHI_NIRI_SB_WLDEBUG=1. A number counts only on a quiet machine: the load is
                                            printed with it, and --lock holds heavy.sh's lock meanwhile, so no build runs

A case is a name from CASES or name=open;close[;x,y wxh]. Steps: open, close, and back (closed again at a third of the
opening). A command starting with "act " goes to the kurashi CLI, "niri " to niri msg, "ptr x y" moves the pointer, anything
else runs in the sandbox's shell environment.
"""
import argparse, fcntl, json, os, pathlib, re, shlex, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[2]
SB = str(ROOT / "tools/bench/niri-sandbox.sh")
NAME = os.environ.get("KURASHI_NIRI_SB_NAME") or "niri-" + ROOT.name[:28]
SBOUT = pathlib.Path(os.environ.get("KURASHI_NIRI_SB_OUT") or f"/tmp/kurashi-niri-sb-out-{NAME}")
RUN = pathlib.Path(f"/tmp/kurashi-sb-{NAME}")

CASES = {
    "session": ("act act session.menu", "act act ui.close", "560,0 800x420"),
    "quick": ("act act quick.toggle", "act act ui.close", "1180,0 740x900"),
    "island": ("act act island.expand {\"face\":\"clock\"}", "act act ui.close", "560,0 800x620"),
    "launcher": ("act act launcher.toggle", "act act launcher.toggle", "480,0 960x760"),
    "centre": ("act act notifications.center", "act act notifications.center", "560,0 800x620"),
    "right": ("act act sidebar.right.toggle", "act act sidebar.right.toggle", "1320,0 600x1080"),
    "left": ("act act sidebar.left.toggle", "act act sidebar.left.toggle", "0,0 600x1080"),
    "toast": ("notify-send -t 1500 -a Film 'A toast' 'It comes, it stays, it goes.'", "true", "560,0 800x260"),
    "osd": ("act act osd.show {\"label\":\"Volume\",\"icon\":\"volume_up\",\"value\":0.6}", "true", "560,0 800x1080"),
    "look": ("act act appearance.open", "act act ui.close", "360,0 1200x900"),
    "bar": ("act act layout.toggle {\"target\":\"bar.top\"}", "act act layout.toggle {\"target\":\"bar.top\"}", "0,0 1920x120"),
}


def env_of(path):
    out = subprocess.run(["bash", "-c", f"set -a; . {shlex.quote(str(path))}; env -0"], capture_output=True, check=True)
    env = dict(p.split("=", 1) for p in out.stdout.decode().split("\0") if "=" in p)
    if not env.get("XDG_RUNTIME_DIR", "").startswith("/tmp/kurashi-sb-"):
        sys.exit(f"motion_film: refused: {path} is not a sandbox's environment")
    return env


def command(c):
    if c.startswith("act "):
        return [SB, "act"] + c[4:].split(" ", 2)
    if c.startswith("niri "):
        return [SB, "niri"] + shlex.split(c[5:])
    if c.startswith("ptr "):
        return [SB, "move"] + c[4:].split()
    return ["bash", "-c", c]


def run(c, env):
    subprocess.run(command(c), env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)


def parse_case(c):
    if "=" not in c:
        if c not in CASES:
            sys.exit(f"motion_film: no case '{c}' (one of: {', '.join(CASES)}; or name=open;close;x,y wxh)")
        return (c,) + CASES[c]
    name, rest = c.split("=", 1)
    p = rest.split(";")
    return name, p[0], p[1], p[2] if len(p) > 2 else "0,0 1920x1080"


def steps(which, a, b, third):
    # name → [(delay before, command)], the state it leaves behind undone by the next step
    alls = {"open": [(0, a)], "close": [(0, b)], "back": [(0, a), (third, b)]}
    return [(s, alls[s]) for s in which]


# --- film -----------------------------------------------------------------------------------------------------------------
def film(args):
    import numpy as np
    sway, niri = env_of(SBOUT / "sway-env.sh"), env_of(SBOUT / "niri-env.sh")
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    for case in args.cases:
        name, a, b, crop = parse_case(case)
        for step, cmds in steps(args.steps.split(","), a, b, args.third):
            clip = out / f"{name}-{step}.mkv"
            clip.unlink(missing_ok=True)
            # (--no-damage: a frame per output refresh, so a still frame in the middle of a motion is seen as one)
            rec = subprocess.Popen(["wf-recorder", "-y", "-D", "-g", crop, "-c", "libx264rgb", "-p", "preset=ultrafast",
                                    "-p", "crf=0", "-f", str(clip)], env=sway, stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL)
            time.sleep(0.8)
            for wait, c in cmds:
                time.sleep(wait)
                run(c, niri)
            time.sleep(args.after)
            rec.send_signal(2)
            rec.wait(20)
            report(np, name, step, clip, crop, out, args)
            if not args.keep:
                clip.unlink(missing_ok=True)


def report(np, name, step, clip, crop, out, args):
    w, h = map(int, crop.split()[1].split("x"))
    sw, sh = w // 2, h // 2
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(clip), "-vf", f"scale={sw}:{sh}:flags=area", "-pix_fmt", "gray",
                          "-fps_mode", "passthrough", "-f", "rawvideo", "-"], capture_output=True).stdout
    pts = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "packet=pts_time", "-of",
                          "csv=p=0", str(clip)], capture_output=True, text=True).stdout.split()
    t = sorted(float(p.strip(",")) * 1000 for p in pts if p.strip(","))
    f = np.frombuffer(raw, np.uint8)
    n = min(len(f) // (sw * sh), len(t))
    if n < 4:
        print(f"{name:12} {step:6} no film")
        return
    f = f[: n * sw * sh].reshape(n, sh, sw).astype(np.int16)
    # A pixel moved when it changed by more than the encoder's and the dither's noise.
    d = np.array([0.0] + [float((np.abs(f[i] - f[i - 1]) > 3).mean() * np.abs(f[i] - f[i - 1]).mean()) for i in range(1, n)])
    moving = [i for i in range(1, n) if d[i] > 1e-7]
    if not moving:
        print(f"{name:12} {step:6} nothing moved ({n} frames)")
        return
    # The motion: the run of changes that moved the most, a run ending at a pause longer than `--pause` (a text cursor's
    # blink before it, a clock's tick after it are runs of their own).
    runs = [[moving[0]]]
    for i in moving[1:]:
        if t[i] - t[runs[-1][-1]] > args.pause:
            runs.append([])
        runs[-1].append(i)
    best = max(runs, key=lambda r: sum(d[i] for i in r))
    first, last = best[0], best[-1]
    span = last - first + 1
    still, runs = 0, []
    for i in range(first, last + 1):
        if d[i] <= 1e-7:
            still += 1
        else:
            if still > 0:
                runs.append((round(t[i - still] - t[first]), still))
            still = 0
    # Each frame's step as a share of the whole path, in absolute difference (a surface that moves on evenly makes even steps).
    step_of = np.array([float(np.abs(f[i] - f[i - 1]).mean()) for i in range(first, last + 1)])
    share = step_of / max(1e-9, step_of.sum())
    big = int(share.argmax())
    tail = share[-1]
    print(f"{name:12} {step:6} {t[last] - t[first]:5.0f} ms {span:3d} frames, still {sum(r[1] for r in runs):2d} "
          f"{str(runs[:6]):40} largest {share[big] * 100:4.1f} % at {t[first + big] - t[first]:4.0f} ms, last {tail * 100:4.1f} %")
    if args.trace:
        print("   " + " ".join(f"{s * 100:.1f}" for s in share))
    # The contact sheet: up to 24 frames of the motion, evenly, first and last always.
    pick = sorted(set(int(round(x)) for x in np.linspace(max(0, first - 1), min(n - 1, last + 1), args.tiles)))
    sel = "+".join(f"eq(n\\,{i})" for i in pick)
    cols = args.cols
    rows = -(-len(pick) // cols)
    tw = args.tile
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(clip), "-vf",
                    f"select='{sel}',scale={tw}:-2:flags=area,tile={cols}x{rows}:padding=3:color=red", "-fps_mode", "passthrough",
                    "-frames:v", "1", str(out / f"{name}-{step}.png")])


# --- times ----------------------------------------------------------------------------------------------------------------
STAMP = re.compile(rb"^\[\s*([0-9:.]+)\]")


def stamp(line):
    m = STAMP.match(line)
    if not m:
        return None
    s = m.group(1).decode()
    if ":" in s:
        hh, mm, ss = s.split(":")
        return (int(hh) * 3600 + int(mm) * 60 + float(ss)) * 1000
    return float(s)


def commits(log, since):
    """(ms, surface id) of every commit with a new buffer after byte `since`, and the layer names of the surfaces."""
    data = log.read_bytes()
    names = {}
    for m in re.finditer(rb"get_layer_surface\([^)]*?wl_surface[@#](\d+)[^)]*?\"([^\"]+)\"", data):
        names[m.group(1).decode()] = m.group(2).decode()
    out, buf = [], set()
    for line in data[since:].splitlines():
        line = re.sub(rb"\x1b\[[0-9;]*m", b"", line)
        i = line.find(b"wl_surface")
        if i < 0 or b"-> " not in line:
            continue
        m = re.match(rb"wl_surface[@#](\d+)\.(\w+)\(", line[i:])
        if not m:
            continue
        sid = m.group(1).decode()
        if m.group(2) == b"attach":
            buf.add(sid)
        elif m.group(2) == b"commit" and sid in buf:
            buf.discard(sid)
            t = stamp(line[line.find(b"["):])
            if t is not None:
                out.append((t, sid))
    return out, names


def answers(log, since):
    """How long the shell took to draw a frame: from the compositor's frame callback to its next commit, per surface (ms),
    inside a motion (the commit before was under 60 ms ago). What the compositor's own pacing adds is not in it."""
    data = re.sub(rb"\x1b\[[0-9;]*m", b"", log.read_bytes()[since:])
    asked, ready, last, out = {}, {}, {}, {}
    for m in re.finditer(rb"^(\[[^\]]*\]).*?(?:wl_surface[@#](\d+)\.(?:frame\(new id wl_callback[@#](\d+)|(commit)\()|"
                         rb"wl_callback[@#](\d+)\.done)", data, re.M):
        t, sid, new, commit, done = stamp(m.group(1)), m.group(2), m.group(3), m.group(4), m.group(5)
        if new:
            asked[new] = sid
        elif done:
            if done in asked:
                ready.setdefault(asked.pop(done), t)
        elif commit:
            if sid in ready and t - last.get(sid, -1e9) < 60:
                out.setdefault(sid.decode(), []).append(t - ready[sid])
            ready.pop(sid, None)
            last[sid] = t
    return out


def clock_like(ms_log):
    """The log's clock now, for the request's own time: libwayland prints the wall clock (µs mod 2^32, or h:m:s)."""
    now = time.time()
    if ms_log > 86400000 or ms_log < 0:
        return (int(now * 1e6) % (1 << 32)) / 1000
    days = [(t.tm_hour * 3600 + t.tm_min * 60 + t.tm_sec + now % 1) * 1000 for t in (time.localtime(now), time.gmtime(now))]
    return min(days + [(int(now * 1e6) % (1 << 32)) / 1000], key=lambda c: abs(c - ms_log))


def times(args):
    niri = env_of(SBOUT / "niri-env.sh")
    log = RUN / "qs.log"
    lock = None
    if args.lock:
        lock = open(os.path.expanduser("~/.cache/kurashi-agents-target/heavy.lock"), "w")
        fcntl.flock(lock, fcntl.LOCK_EX)
    rows = {}
    began = log.stat().st_size
    print(f"load {os.getloadavg()[0]:.1f}")
    for case in args.cases:
        name, a, b, _ = parse_case(case)
        for r in range(args.runs):
            for step, cmds in steps(args.steps.split(","), a, b, args.third):
                off = log.stat().st_size
                for wait, c in cmds:
                    time.sleep(wait)
                    asked = time.time()
                    run(c, niri)
                time.sleep(args.after)
                got, names = commits(log, off)
                if not got:
                    continue
                lag = clock_like(got[0][0]) - time.time() * 1000
                per = {}
                for t, sid in got:
                    per.setdefault(sid, []).append(t)
                # The surface that moved: the one with the most frames.
                sid = max(per, key=lambda s: len(per[s]))
                ts = per[sid]
                run_, best = [ts[0]], []
                for x in ts[1:]:
                    if x - run_[-1] > args.pause:
                        best = max(best, run_, key=len)
                        run_ = []
                    run_.append(x)
                ts = max(best, run_, key=len)
                # (the window given back after a close: its last commits follow an empty picture, not a motion)
                if step != "open":
                    late = [i for i in range(max(1, len(ts) - 4), len(ts)) if ts[i] - ts[i - 1] > 40]
                    ts = ts[:late[0]] if late else ts
                gaps = [y - x for x, y in zip(ts, ts[1:])]
                if len(gaps) < 3:
                    continue
                key = (name, step)
                e = rows.setdefault(key, {"gaps": [], "first": [], "n": [], "who": names.get(sid, sid), "others": {}})
                e["gaps"] += gaps
                e["first"].append(ts[0] - (asked * 1000 + lag))
                e["n"].append(len(ts))
                for s, v in per.items():
                    if s != sid:
                        w = names.get(s, s)
                        e["others"][w] = e["others"].get(w, 0) + len([x for x in v if ts[0] <= x <= ts[-1]])
    print(f"load {os.getloadavg()[0]:.1f}")
    pct = lambda v, q: sorted(v)[min(len(v) - 1, int(len(v) * q))]
    result = {}
    for (name, step), e in rows.items():
        g = e["gaps"]
        slow = [round(x) for x in g if x > 25]
        others = {k: round(v / len(e["n"])) for k, v in e["others"].items() if v}
        result[f"{name}-{step}"] = {"first": pct(e["first"], .5), "p50": pct(g, .5), "p95": pct(g, .95), "p99": pct(g, .99),
                                    "max": max(g), "slow": len(slow), "frames": sum(e["n"])}
        print(f"{name:12} {step:6} {e['who'][:22]:22} first {pct(e['first'], .5):5.0f} ms  p50 {pct(g, .5):5.1f}  p95 {pct(g, .95):5.1f}"
              f"  p99 {pct(g, .99):5.1f}  max {max(g):5.1f}  >25 ms {len(slow):2d}/{len(g)} {slow[:8]} also {others}")
    names = commits(log, began)[1]
    for sid, v in sorted(answers(log, began).items()):
        if len(v) >= 50:
            print(f"answer {names.get(sid, sid):24} {len(v):5} frames  p50 {pct(v, .5):5.1f}  p95 {pct(v, .95):5.1f}"
                  f"  p99 {pct(v, .99):5.1f}  max {max(v):5.1f}  over 16.6 ms: {sum(x > 16.6 for x in v)}")
    pathlib.Path(args.out).mkdir(parents=True, exist_ok=True)
    (pathlib.Path(args.out) / "times.json").write_text(json.dumps(result, indent=1))


ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("mode", choices=["film", "times"])
ap.add_argument("out")
ap.add_argument("cases", nargs="+")
ap.add_argument("--steps", default="open,close")
ap.add_argument("--third", type=float, default=0.16, help="seconds from the opening to the way back (step back)")
ap.add_argument("--after", type=float, default=1.6, help="seconds filmed after the command")
ap.add_argument("--pause", type=float, default=250, help="ms without a change that end a motion")
ap.add_argument("--runs", type=int, default=5)
ap.add_argument("--tiles", type=int, default=24)
ap.add_argument("--cols", type=int, default=8)
ap.add_argument("--tile", type=int, default=220)
ap.add_argument("--trace", action="store_true", help="every frame's share of the change")
ap.add_argument("--keep", action="store_true", help="keep the clips")
ap.add_argument("--lock", action="store_true", help="hold heavy.sh's lock while measuring (no build runs beside it)")
a = ap.parse_args()
(film if a.mode == "film" else times)(a)
