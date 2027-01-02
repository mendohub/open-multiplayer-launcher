"""Draws the chart of memory of the READMEs, in both languages, for light and dark pages.

    python docs/tools/chart.py OPEN MINIMIZED

OPEN and MINIMIZED are the MB of this launcher, from `launcher.py measure`.
The ones of the original launcher are below.
"""

import os
import sys

ORIGINAL = (170, 152)
TEXTS = {
    "es": ("Con la lista abierta", "Minimizado, mientras juegas", "Original", "Este launcher", ","),
    "en": ("With the list open", "Minimized, while you play", "Original", "This launcher", "."),
}
# Text, secondary text, line of the base, the original and this launcher.
COLORS = {
    "light": ("#1f2328", "#59636e", "#d1d9e0", "#9aa4af", "#6a58e8"),
    "dark": ("#f0f6fc", "#9198a1", "#3d444d", "#656d76", "#a195ff"),
}
LEFT, WIDTH, BAR = 124, 540, 24


def bar(y, mb, color, name, value, ink, muted, strong):
    width = mb / max(ORIGINAL) * WIDTH
    radius = min(4, width / 2)
    weight = ' font-weight="700"' if strong else ""
    return (
        f'<text x="{LEFT - 12}" y="{y + 17}" text-anchor="end" fill="{ink if strong else muted}"{weight}>{name}</text>'
        f'<path d="M{LEFT} {y}h{width - radius:.1f}a{radius:.1f} {radius:.1f} 0 0 1 {radius:.1f} {radius:.1f}'
        f"v{BAR - 2 * radius:.1f}a{radius:.1f} {radius:.1f} 0 0 1 -{radius:.1f} {radius:.1f}h-{width - radius:.1f}z\" "
        f'fill="{color}"/>'
        f'<text x="{LEFT + width + 10:.1f}" y="{y + 17}" fill="{ink}"{weight}>{value} MB</text>'
    )


def chart(texts, colors, ours):
    *titles, original, launcher, point = texts
    ink, muted, line, gray, accent = colors
    parts = []
    for group, title in enumerate(titles):
        y = group * 112
        value = f"{ours[group]:g}".replace(".", point)
        parts.append(f'<text x="{LEFT}" y="{y + 20}" fill="{ink}" font-size="15" font-weight="600">{title}</text>')
        parts.append(bar(y + 34, ORIGINAL[group], gray, original, ORIGINAL[group], ink, muted, False))
        parts.append(bar(y + 34 + BAR + 4, ours[group], accent, launcher, value, ink, muted, True))
        parts.append(f'<path d="M{LEFT} {y + 30}v{2 * BAR + 12}" stroke="{line}"/>')
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 212" width="760" height="212" '
        'font-family="Segoe UI, system-ui, sans-serif" font-size="14">' + "".join(parts) + "</svg>\n"
    )


def main():
    ours = [float(mb) for mb in sys.argv[1:3]]
    images = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "images")
    for language, texts in TEXTS.items():
        for page, colors in COLORS.items():
            path = os.path.join(images, language, f"memory-{page}.svg")
            with open(path, "w", encoding="utf-8", newline="\n") as file:
                file.write(chart(texts, colors, ours))


main()
