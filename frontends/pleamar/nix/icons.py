"""icons.py <variable font> <out dir>: the outlined and the filled instance, each a family of its own."""

import sys

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

source, out = sys.argv[1:]
for family, fill in (("Kurashi Icons", 0), ("Kurashi Icons Filled", 1)):
    font = instantiateVariableFont(
        TTFont(source), {"FILL": fill, "GRAD": 0, "opsz": 24, "wght": 400}
    )
    names = font["name"]
    file = family.replace(" ", "")
    for record in list(names.names):
        if record.nameID not in (1, 2, 4, 6):
            names.removeNames(nameID=record.nameID)
    for name_id, text in ((1, family), (2, "Regular"), (4, family), (6, file)):
        names.removeNames(nameID=name_id)
        names.setName(text, name_id, 3, 1, 0x409)
    font.save(f"{out}/{file}.ttf")
