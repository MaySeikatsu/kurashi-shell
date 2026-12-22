#!/usr/bin/env python3
"""tools/bench/wl_keys.py with the two keys a pad's L1 and R1 become (docs/CONTRACT-CHANGE.md 912): pageup, pagedown.
Speaks to the sandbox's socket only, as that does. Usage: keys.py --serve, or keys.py <key…>.
"""
import pathlib
import sys

src = pathlib.Path(__file__).resolve().parents[3] / "tools/bench/wl_keys.py"
code = src.read_text().replace('"menu": (127, "Menu"),', '"menu": (127, "Menu"), "pageup": (104, "Prior"), "pagedown": (109, "Next"),')
assert "pagedown" in code, "wl_keys.py has another table of keys now"
exec(compile(code, str(src), "exec"), {"__name__": "__main__", "__file__": str(src)})
