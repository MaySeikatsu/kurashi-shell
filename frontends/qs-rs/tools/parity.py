#!/usr/bin/env python3
"""What our QML uses of Quickshell, against what qs-rs has: the generated part of PARITY.md.

  parity.py --quickshell <quickshell package> --qs-rs <patched qs-rs source> [--write PARITY.md]

Quickshell's own type descriptions (its .qmltypes) say what a type has; our trees (frontend, settings, greeter, mods) say
what is used of it; qs-rs has no type descriptions, so its declarations are read: Q_PROPERTY and Q_INVOKABLE in its headers,
the cxx-qt bridges in its Rust files, and its QML types. Exits 1 while a used member is missing there.
A use is a name set or handled in a Quickshell type's block, read through that block's id, or read on the type itself
(singletons, attached types, enums). What reaches us as a plain value (a screen in a property) is found by its usual names.
"""
import argparse
import collections
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
TREES = ["frontend", "settings", "greeter", "mods"]
# Members every QML object or item has: not Quickshell's to give.
COMMON = {"id", "data", "children", "objectName", "destroy", "toString", "parent", "states", "transitions", "resources"}
# A value of this type goes by these names in our QML.
VALUES = {
    "ShellScreen": r"\bscreen",
    "QsWindow.window": r"\bQsWindow\.window",
    "PolkitAgent": r"\bagent",
    "AuthFlow": r"\bflow",
}


def upper(name):
    return name[:1].upper() + name[1:]


# ---- Quickshell: .qmltypes ------------------------------------------------------------------------------------------
def read_qmltypes(root):
    """QML name → (module, own C++ name); C++ name → (members, prototype, attached type)."""
    exports, classes = {}, {}
    for f in sorted(pathlib.Path(root).rglob("*.qmltypes")):
        text = f.read_text()
        for block in re.split(r"\n    Component \{", text)[1:]:
            head = {k: v for k, v in re.findall(r'\n        (\w+): "([^"]*)"', block)}
            members = set(re.findall(r'\n        (?:Property|Signal|Method) \{\s*name: "(\w+)"', block))
            for values in re.findall(r"values: \[(.*?)\]", block, re.S):
                members |= set(re.findall(r'"(\w+)"', values))
            for values in re.findall(r"values: \{(.*?)\}", block, re.S):
                members |= set(re.findall(r'"(\w+)"', values))
            classes[head.get("name", "")] = (members, head.get("prototype"), head.get("attachedType"))
            exported = re.search(r"\n        exports: \[(.*?)\]", block, re.S)
            for name in re.findall(r'"([\w./]+) ', exported.group(1) if exported else ""):
                module, qml = name.rsplit("/", 1)
                if qml[0].isupper():   # (box, margins …: value types, read through the window's own members)
                    exports[qml] = (re.sub(r"\._\w+$", "", module), head["name"])
    # Types written in QML there: their qmldir names them.
    for f in sorted(pathlib.Path(root).rglob("Quickshell/**/qmldir")):
        text = f.read_text()
        module = re.sub(r"\._\w+$", "", re.search(r"^module (\S+)", text, re.M).group(1))
        for qml, source in re.findall(r"^(\w+) [\d.]+ (\S+\.qml)$", text, re.M):
            own, parent = qml_type(f.parent / source)
            classes[f"qml:{qml}"] = (own, f"qml:{parent}" if parent in exports and exports[parent][1].startswith("qml:") else exports.get(parent, ("", parent))[1], None)
            exports[qml] = (module, f"qml:{qml}")
    return exports, classes


def qml_type(path):
    """(members, root type) of a type written in QML."""
    text = strip(path.read_text())
    depth, at_root = 0, []
    for line in text.splitlines():
        if depth <= 1:
            at_root.append(line)
        depth += line.count("{") - line.count("}")
    top = "\n".join(at_root)
    root = re.search(r"^\s*(?:\w+\.)?([A-Z]\w*)\s*\{", top, re.M)
    own = set(re.findall(r"\bproperty\s+(?:list<\w+>|[\w.]+)\s+(\w+)", top)) | set(re.findall(r"\bsignal\s+(\w+)", top))
    own |= set(re.findall(r"\bfunction\s+(\w+)", top))
    for values in re.findall(r"\benum\s+\w+\s*\{([^}]*)\}", text):
        own |= set(re.findall(r"(\w+)\s*(?:=|,|$|\})", values))
    return own, root.group(1) if root else None


def members_of(cls, classes):
    out = set()
    while cls in classes:
        own, proto, attached = classes[cls]
        out |= own
        if attached and attached != cls:
            out |= members_of(attached, classes)
        cls = proto
    return out


# ---- qs-rs: its sources ---------------------------------------------------------------------------------------------
def read_qsrs(root):
    """QML name → members (inherited ones included)."""
    own, base = collections.defaultdict(set), {}
    for f in sorted(pathlib.Path(root).glob("crates/*/qml/*.qml")):
        members, base[f.stem] = qml_type(f)
        own[f.stem] |= members
    for f in sorted(pathlib.Path(root).glob("crates/*/include/*.h")):
        text = re.sub(r"//[^\n]*", "", f.read_text())
        heads = [(m.start(), m.group(1), m.group(2)) for m in
                 re.finditer(r"^(?:class|namespace|struct)\s+(\w+)(?:\s*:\s*public\s+(\w+))?[^;{]*\{", text, re.M)]
        for i, (start, cls, parent) in enumerate(heads):
            body = text[start:heads[i + 1][0] if i + 1 < len(heads) else len(text)]
            named = re.search(r"QML_NAMED_ELEMENT\((\w+)\)", body)
            if parent:
                base[cls] = parent
            members = set(re.findall(r"Q_PROPERTY\(\s*[\w:<>*, ]+?[\s*&]+(\w+)\s+(?:READ|MEMBER|BINDABLE)", body))
            members |= set(re.findall(r"Q_INVOKABLE[^;{(]*?(\w+)\s*\(", body))
            for part in re.findall(r"\bsignals:(.*?)(?=\n(?:public|private|protected)|\Z)", body, re.S):
                members |= set(re.findall(r"\bvoid\s+(\w+)\s*\(", part))
            for values in re.findall(r"\benum\s+\w+[^{]*\{([^}]*)\}", body):
                members |= set(re.findall(r"\b([A-Z]\w*)\b\s*(?:=|,|$)", values.strip()))
            own[cls] |= members
            if named and named.group(1) != cls:
                base[named.group(1)] = cls
                own[named.group(1)] |= set()
    for f in sorted(pathlib.Path(root).glob("crates/*/src/*.rs")):
        text = f.read_text()
        for m in re.finditer(r"((?:\s*#\[[^\n]*\]\n)+)\s*type\s+(\w+)\s*=\s*super::", text):
            attrs, rust = m.groups()
            named = re.search(r'qml_element\s*=\s*"(\w+)"', attrs)
            name = named.group(1) if named else rust
            for args in re.findall(r"#\[qproperty\((.*)\)\]", attrs):
                cxx = re.search(r'cxx_name\s*=\s*"(\w+)"', args)
                own[name].add(cxx.group(1) if cxx else args.split(",")[1].strip())
            for fn_attrs, fn, on in re.findall(r"((?:\s*#\[[^\n]*\]\n)+)\s*(?:unsafe )?fn\s+(\w+)\(self:\s*(?:Pin<)?&(?:mut )?(\w+)", text):
                if on == rust and re.search(r"qinvokable|qsignal", fn_attrs):
                    cxx = re.search(r'cxx_name\s*=\s*"(\w+)"', fn_attrs)
                    own[name].add(cxx.group(1) if cxx else fn)

    def resolve(name, seen=()):
        if name is None or name in seen:
            return set()
        return own.get(name, set()) | resolve(base.get(name), (*seen, name))

    return {name: resolve(name) for name in set(own) | set(base)}


# ---- our QML --------------------------------------------------------------------------------------------------------
def strip(text):
    """Comments and string contents out, lines kept."""
    def blank(m):
        s = m.group(0)
        return s[0] + s[-1] if s[0] in "\"'" else re.sub(r"[^\n]", "", s)
    return re.sub(r'"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|/\*.*?\*/|//[^\n]*', blank, text, flags=re.S)


HEAD = re.compile(r"(?:(\w+)\.)?([A-Z]\w*)\s*\{|\{|\}")


def blocks(text):
    """(type, body without nested object blocks' lines) of every object block."""
    stack, out = [], []
    pos = 0
    for m in HEAD.finditer(text):
        if stack:
            stack[-1][1].append(text[pos:m.start()])
        pos = m.end()
        if m.group(0) == "}":
            if stack:
                kind, body = stack.pop()
                if kind:
                    out.append((kind, "".join(body)))
                elif stack:   # a function's or a grouped property's block belongs to its object for reads only
                    pass
        else:
            stack.append((m.group(2), []))
    return out


def read_uses(known, module):
    """QML name → member → files. A file uses a module's types only where it imports it."""
    uses = collections.defaultdict(lambda: collections.defaultdict(set))
    texts, imports = {}, {}
    for tree in TREES:
        for f in sorted((ROOT / tree).rglob("*.qml")) + sorted((ROOT / tree).rglob("*.js")):
            if not f.is_symlink() and "/tests/" not in str(f):
                raw = f.read_text()
                name = f.relative_to(ROOT).as_posix()
                texts[name] = strip(raw)
                imports[name] = set(re.findall(r"^\s*import\s+(Quickshell[\w.]*)", raw, re.M))
    # A file whose root is a Quickshell type, and an inline "component X: PanelWindow", are that type too.
    alias = {k: k for k in known}
    for _ in range(3):
        for name, text in texts.items():
            root = re.search(r"^(?:\w+\.)?([A-Z]\w*)\s*\{", text, re.M)
            if root and root.group(1) in alias:
                alias.setdefault(pathlib.Path(name).stem, alias[root.group(1)])
            for sub, sup in re.findall(r"\bcomponent\s+(\w+)\s*:\s*(\w+)", text):
                if sup in alias:
                    alias.setdefault(sub, alias[sup])
    for name, text in texts.items():
        if name.endswith(".qml"):
            for kind, body in blocks(text):
                direct, kind = kind, alias.get(kind)
                if not kind or (direct == kind and module[kind] not in imports[name]):
                    continue
                uses[kind][""].add(name)
                own = known[kind]
                names = set(re.findall(r"(?:^|[;\n{])\s*(\w+)(?:\.\w+)*\s*:", body))
                for n in names:
                    handler = re.fullmatch(r"on([A-Z]\w*)", n)
                    if handler:
                        sig = handler.group(1)[0].lower() + handler.group(1)[1:]
                        prop = re.sub(r"Changed$", "", sig)
                        n = sig if sig in own else prop
                    if n in own:
                        uses[kind][n].add(name)
                ident = re.search(r"(?:^|[;\n])\s*id\s*:\s*(\w+)", body)
                if ident:
                    for n in set(re.findall(rf"\b{ident.group(1)}\.(\w+)", text)):
                        if n in own:
                            uses[kind][n].add(name)
        for kind in known:
            if module[kind] not in imports[name]:
                continue
            for n in re.findall(rf"(?<![\w.]){kind}\.(\w+)", text):
                if n in known[kind]:
                    uses[kind][n].add(name)
            if re.search(rf"\btarget\s*:\s*{kind}\b", text):
                for n in re.findall(r"\bfunction\s+on([A-Z]\w*)\s*\(", text):
                    n = n[0].lower() + n[1:]
                    if n in known[kind]:
                        uses[kind][n].add(name)
        for kind, pattern in VALUES.items():
            kind = "ProxyWindowBase" if kind == "QsWindow.window" else kind
            if module.get(kind) not in imports[name] and kind != "ShellScreen":
                continue
            for n in re.findall(rf"{pattern}\.(\w+)", text):
                if n in known.get(kind, ()):
                    uses[kind][n].add(name)
    return uses


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--quickshell", required=True)
    ap.add_argument("--qs-rs", required=True)
    ap.add_argument("--write", help="PARITY.md: the part between its markers is replaced")
    args = ap.parse_args()
    exports, classes = read_qmltypes(args.quickshell)
    known = {qml: members_of(cls, classes) - COMMON for qml, (_, cls) in exports.items()}
    module = {qml: mod for qml, (mod, _) in exports.items()}
    # What a window hands out through QsWindow.window: every window type's members.
    known["ProxyWindowBase"] = set().union(*(known.get(t, set()) for t in ("PanelWindow", "FloatingWindow", "PopupWindow", "QsWindow")))
    module["ProxyWindowBase"] = "Quickshell"
    has = read_qsrs(args.qs_rs)
    has.setdefault("ProxyWindowBase", set())
    has["ProxyWindowBase"] |= has.get("PanelWindow", set()) | has.get("FloatingWindow", set()) | has.get("QsWindow", set())
    uses = read_uses(known, module)
    lines = ["| Type | Module | Used by | Members used | Missing in qs-rs |", "|---|---|---|---|---|"]
    missing_all = []
    for kind in sorted(uses, key=lambda k: (module[k], k)):
        members = sorted(m for m in uses[kind] if m)
        files = set().union(*uses[kind].values())
        if kind not in has:
            missing = ["the type"]
        else:
            # (a property's change signal comes with the property)
            missing = [m for m in members if m not in has[kind] and re.sub(r"Changed$", "", m) not in has[kind]]
        missing_all += [f"{kind}.{m}" for m in missing]
        shown = ", ".join(f"`{m}`" for m in members) or "—"
        lines.append(f"| `{kind}` | {module[kind]} | {len(files)} | {shown} | {', '.join(missing) or 'none'} |")
    table = "\n".join(lines)
    if args.write:
        p = pathlib.Path(args.write)
        text = p.read_text()
        p.write_text(re.sub(r"(<!-- parity:begin[^\n]*-->\n).*?(<!-- parity:end -->)", lambda m: m.group(1) + table + "\n" + m.group(2), text, flags=re.S))
    else:
        print(table)
    print(f"parity: {len(uses)} types used, {len(missing_all)} missing: {', '.join(missing_all) or 'none'}", file=sys.stderr)
    return 1 if missing_all else 0


if __name__ == "__main__":
    sys.exit(main())
