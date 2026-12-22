# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Writes a mockup of the outline: `uv run make_mockup.py VIEWER_CSS PICTURES_JSON OUT_HTML`.

VIEWER_CSS is the stylesheet of a page Atlas drew (its `<style>` block, fonts included). PICTURES_JSON holds the panels:
the blocks with their names, numbers and lines as counted on the graph of the program, and where each stands.
"""

import base64
import html
import json
import pathlib
import sys

MONO, SANS = "var(--mono)", "var(--sans)"
esc = lambda s: html.escape(str(s), quote=False)


def text(x, y, s, size=11, fill="var(--ink)", weight=400, anchor="start", family=MONO):
    return f'<text x="{x:.1f}" y="{y:.1f}" font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{fill}" text-anchor="{anchor}">{esc(s)}</text>'


def wrap(names, width, size):
    rows, row = [], ""
    for n in names:
        nxt = f"{row} · {n}" if row else n
        if len(nxt) * size * 0.602 > width and row:
            rows.append(row)
            row = n
        else:
            row = nxt
    return rows + [row] if row else rows


def block(b):
    """A closed block: its name, the names other blocks reach it by, how open it is, and the places it touches."""
    x, y, w = b["at"]
    names = wrap(b.get("names", []), w - 28, 11)
    h = b["h"] = 34 + 16 * len(names) + (18 if b.get("open") else 0) + (20 if b.get("world") else 0)
    outside = b.get("outside")
    s = f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{16 if not outside else 6}" fill="{"var(--panel)" if not outside else "none"}" stroke="{"var(--ink-2)" if not outside else "var(--frame)"}" stroke-width="{1.3 if not outside else 1}" {"stroke-dasharray=" + chr(34) + "4 3" + chr(34) if outside else ""}/>'
    s += text(x + 14, y + 22, b["name"], 14, weight=600, family=SANS)
    if b.get("holds"):
        s += text(x + w - 14, y + 22, b["holds"], 9.5, "var(--ink-3)", anchor="end")
    yy = y + 40
    for row in names:
        s += text(x + 14, yy, row, 11, "var(--ink)")
        yy += 16
    if b.get("open"):
        used, of = b["open"]
        s += f'<rect x="{x + 14}" y="{yy - 5}" width="60" height="5" rx="2.5" fill="var(--line)"/><rect x="{x + 14}" y="{yy - 5}" width="{max(3, 60 * used / of):.1f}" height="5" rx="2.5" fill="var(--focus)"/>'
        s += text(x + 82, yy, f"{used} of {of} used from outside", 9.5, "var(--ink-2)", family=SANS)
        yy += 18
    if b.get("world"):
        cx = x + 14
        for label, color in b["world"]:
            cw = len(label) * 9.5 * 0.602 + 14
            s += f'<rect x="{cx:.1f}" y="{yy - 10}" width="{cw:.1f}" height="16" rx="3" fill="none" stroke="var({color})"/>' + text(cx + 7, yy + 1.5, label, 9.5, f"var({color})")
            cx += cw + 6
    return s


def link(l):
    pts = l["pts"]
    r, d = 9, f"M{pts[0][0]},{pts[0][1]}"
    for (ax, ay), (bx, by), (cx, cy) in zip(pts, pts[1:], pts[2:]):
        sx, sy = (bx > ax) - (bx < ax), (by > ay) - (by < ay)
        tx, ty = (cx > bx) - (cx < bx), (cy > by) - (cy < by)
        d += f" L{bx - r * sx},{by - r * sy} Q{bx},{by} {bx + r * tx},{by + r * ty}"
    d += f" L{pts[-1][0]},{pts[-1][1]}"
    bad = l.get("bad")
    color, mark = ("var(--alert)", "bad") if bad else ("var(--ink-3)", "a")
    s = f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{l.get("w", 1.4)}" marker-end="url(#{mark})"/>'
    if l.get("says"):
        x, y, anchor = l["at"]
        w = max(len(t) for t in l["says"]) * 10 * 0.602 + 12
        left = {"start": x - 6, "end": x - w + 6, "middle": x - w / 2}[anchor]
        s += f'<rect x="{left}" y="{y - 13}" width="{w}" height="{14 * len(l["says"]) + 6}" rx="3" fill="var(--bg)"/>'
        s += "".join(text(x, y + 14 * i, t, 10, color if bad else "var(--ink-2)", anchor=anchor) for i, t in enumerate(l["says"]))
    return s


def panel(p):
    if p.get("png"):
        data = base64.b64encode((pathlib.Path(sys.argv[2]).parent / p["png"]).read_bytes()).decode()
        body = f'<img src="data:image/png;base64,{data}" alt="{esc(p["alt"])}">'
    else:
        w, h = p["size"]
        blocks = "".join(block(b) for b in p["blocks"])
        body = f'<svg viewBox="-12 -8 {w + 24} {h + 16}" role="img" aria-label="{esc(p["alt"])}"><defs>' + "".join(
            f'<marker id="{i}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto"><path d="M0,0.8 L7.5,4 L0,7.2z" fill="{c}"/></marker>'
            for i, c in (("a", "var(--ink-3)"), ("bad", "var(--alert)"))
        ) + "</defs>" + "".join(link(l) for l in p["links"]) + blocks + "</svg>"
    return f'<figure><figcaption><b>{esc(p["title"])}</b> {esc(p["count"])}</figcaption>{body}<p>{p["under"]}</p></figure>'


css, spec, out = pathlib.Path(sys.argv[1]).read_text(), json.loads(pathlib.Path(sys.argv[2]).read_text()), pathlib.Path(sys.argv[3])
rows = "".join(f'<section><h2>{esc(s["title"])}</h2><p class="lead">{s["lead"]}</p><div class="row">{"".join(panel(p) for p in s["panels"])}</div></section>' for s in spec["sections"])
out.write_text(f"""<!doctype html><html lang="{spec["lang"]}"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>{esc(spec["title"])}</title><style>{css}</style><style>
html,body{{height:auto;overflow:auto;display:block}} body{{margin:0;background:var(--bg);color:var(--ink);font-family:var(--sans)}}
main{{max-width:1360px;margin:0 auto;padding:36px 28px 60px}} h1{{font-size:27px;font-weight:600;margin:0 0 8px;text-wrap:balance}} h2{{font-size:19px;font-weight:600;margin:0 0 6px}}
main p{{font-size:14.5px;line-height:1.55;color:var(--ink-2);max-width:78ch;margin:0}} section{{margin-top:44px}} .lead{{margin-bottom:16px!important}}
.row{{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:22px;align-items:start}} @media(max-width:860px){{.row{{grid-template-columns:minmax(0,1fr)}}}}
figure{{margin:0;display:grid;gap:10px}} figcaption{{font-size:13.5px;color:var(--ink-2)}} figcaption b{{color:var(--ink);font-weight:600;margin-right:6px}}
figure img,figure svg{{width:100%;height:auto;display:block;border:1px solid var(--line);background:var(--bg)}} figure p{{font-size:13.5px}} code{{font-family:var(--mono);font-size:.92em}}
</style><main><h1>{esc(spec["title"])}</h1><p>{spec["lead"]}</p>{rows}</main></html>""")
print(out, out.stat().st_size)
