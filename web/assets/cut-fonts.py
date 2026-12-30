"""Cuts Baize's two typefaces for the web: only the weights we use, and two files each. The first holds the characters of
nearly every page, the second all others, such as the accents in a name; a browser fetches that one when it meets one.
No character and no shape is lost. index.css has the ranges, manifest.json the sizes and fingerprints.
usage, here: uv run --with fonttools --with brotli python cut-fonts.py"""
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

here = Path(__file__).parent
originals = here / "../../forge/requirements-261230-1357/design-system/fonts"
media = here / "../public/media"
WEIGHTS = {"Newsreader": (400, 600), "Montserrat": (400, 700)}
FIRST = {*range(0x20, 0x7F), 0xA0, 0x2019, 0x2026}


def saved(font: TTFont, flavor: str | None) -> bytes:
    font.flavor = flavor
    data = BytesIO()
    font.save(data)
    return data.getvalue()


def cut(narrow: bytes, characters: set[int]) -> bytes:
    options = Options(layout_features=["*"], name_IDs=["*"], notdef_outline=True)  # the licence is among the names
    font = TTFont(BytesIO(narrow), recalcTimestamp=False)
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=characters)
    subsetter.subset(font)
    return saved(font, "woff2")


for name, weights in WEIGHTS.items():
    font = TTFont(originals / f"{name}.woff2", recalcTimestamp=False)
    every = set(font.getBestCmap())
    narrow = saved(instancer.instantiateVariableFont(font, {"wght": weights}), None)
    for file, characters in {f"{name}.woff2": every & FIRST, f"{name}-more.woff2": every - FIRST}.items():
        data = cut(narrow, characters)
        kept = set(TTFont(BytesIO(data)).getBestCmap())
        assert kept == characters, f"{file} lost {characters - kept}"
        (media / file).write_bytes(data)
        print(file, len(data), "bytes", sha256(data).hexdigest())
