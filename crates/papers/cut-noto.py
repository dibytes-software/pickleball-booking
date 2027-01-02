"""Cuts the Noto fonts of `fonts` to the one weight the papers use. Each holds the letters that no font before it in
pdf.rs has, for names in that alphabet. usage, here: uv run --with fonttools python cut-noto.py"""
from io import BytesIO
from pathlib import Path
from urllib.parse import quote
from urllib.request import urlopen

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

COMMIT = "d50d12f162efc7bde4ce60f64b03949c56c9f317"
SOURCE = f"https://raw.githubusercontent.com/google/fonts/{COMMIT}/ofl"
SCRIPTS = """Arabic Armenian Bengali Ethiopic Georgian Gujarati Gurmukhi Hebrew Kannada Khmer Lao Malayalam Myanmar Sinhala
  Tamil Telugu Thai""".split()
FILES = {
    "Noto-Sans": "NotoSans[wdth,wght]",
    **{f"Noto-{script}": f"NotoSans{script}[wdth,wght]" for script in SCRIPTS},
    "Noto-Emoji": "NotoEmoji[wght]",
}
fonts = Path(__file__).parent / "fonts"


def fetched(folder: str, file: str) -> bytes:
    with urlopen(f"{SOURCE}/{folder}/{quote(file)}") as answer:
        return answer.read()


rights = []
for name, source in FILES.items():
    folder = source.split("[")[0].lower()
    font = TTFont(BytesIO(fetched(folder, f"{source}.ttf")), recalcTimestamp=False)
    regular = {axis.axisTag: 100 if axis.axisTag == "wdth" else 400 for axis in font["fvar"].axes}
    instancer.instantiateVariableFont(font, regular, inplace=True)
    font.save(fonts / f"{name}.ttf")
    first, rest = fetched(folder, "OFL.txt").decode().split("\n", 1)
    rights.append(first.strip())
    print(name, (fonts / f"{name}.ttf").stat().st_size, "bytes")
(fonts / "Noto-OFL.txt").write_text("\n".join(dict.fromkeys(rights)) + "\n" + rest, encoding="utf-8", newline="\n")
