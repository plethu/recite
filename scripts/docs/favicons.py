#!/usr/bin/env python3
"""Rebuild the docs site's favicon set from Writer's icon, which is the editable source.

Tabs show the mark at 16 and 32 pixels, so the favicon enlarges the r and colon in their tile and
snaps the print offset to whole pixels there. The 16-pixel ICO frame drops the offset entirely; the
48-pixel frame and the touch icon keep the brand's own offset. Needs resvg, ImageMagick and
dprint.
"""

import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "apps/writer/packaging/icons/recite-writer.svg"
PUBLIC = ROOT / "docs-site/public"
SCALE = 1.18
CENTRE = (661.2, -443.4)  # The tile's centre in the icon's viewBox.
SHADOW = 'transform="translate(56.0 56.0)"'


def replace_once(svg, old, new):
    # The source is hand-drawn artwork; fail loudly when it stops matching what this expects.
    if svg.count(old) != 1:
        raise SystemExit(f"{SOURCE.name}: expected one {old!r}")
    return svg.replace(old, new)


def variant(offset, *, rounded=True):
    """The tab artwork with the shadow `offset` viewBox units away, or none when it is None."""
    svg = SOURCE.read_text()
    svg = replace_once(svg, 'aria-label="Recite Writer"', 'aria-label="Recite"')
    svg = replace_once(svg, "<title>Recite Writer</title>", "<title>Recite</title>")
    svg = replace_once(svg, 'width="512"', 'width="32"')
    svg = replace_once(svg, 'height="512"', 'height="32"')
    if offset is None:
        shadow = rf'<g fill="#00838a" {re.escape(SHADOW)}>.*?</g>\s*'
        svg, count = re.subn(shadow, "", svg, flags=re.S)
        if count != 1:
            raise SystemExit(f"{SOURCE.name}: expected one shadow group")
    else:
        # The glyphs are scaled, so the translate is too.
        inner = round(offset / SCALE, 1)
        svg = replace_once(svg, SHADOW, f'transform="translate({inner} {inner})"')
    if not rounded:
        svg = replace_once(svg, ' rx="448.5"', "")
    start = svg.index('<g fill="#')
    end = svg.rindex("</g>") + len("</g>")
    x, y = CENTRE
    group = f'<g transform="translate({x} {y}) scale({SCALE}) translate({-x} {-y})">'
    return svg[:start] + group + svg[start:end] + "</g>" + svg[end:]


def render(svg, size, path):
    with tempfile.NamedTemporaryFile("w", suffix=".svg") as file:
        file.write(svg)
        file.flush()
        subprocess.run(
            ["resvg", "-w", str(size), "-h", str(size), file.name, str(path)], check=True
        )


def main():
    # 128 units is one pixel at 16 and two at 32. The brand's 0.028 em is 56 units in the glyphs,
    # 66 once they are scaled.
    tab, brand = variant(128), variant(66)
    (PUBLIC / "favicon.svg").write_text(tab)
    # The repository formats SVG with dprint; keep the generated file in that form.
    subprocess.run(["dprint", "fmt", str(PUBLIC / "favicon.svg")], check=True, capture_output=True)
    with tempfile.TemporaryDirectory() as scratch:
        frames = [Path(scratch, f"{size}.png") for size in (16, 32, 48)]
        render(variant(None), 16, frames[0])
        render(tab, 32, frames[1])
        render(brand, 48, frames[2])
        subprocess.run(["magick", *map(str, frames), str(PUBLIC / "favicon.ico")], check=True)
    render(variant(66, rounded=False), 180, PUBLIC / "apple-touch-icon.png")


if __name__ == "__main__":
    main()
