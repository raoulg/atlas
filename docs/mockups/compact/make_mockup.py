# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Writes the mockup of the compact and the model view: `uv run docs/mockups/compact/make_mockup.py VIEWER_CSS NOW_PNG`.

VIEWER_CSS is the stylesheet of a page Atlas drew (its `<style>` block, fonts included), NOW_PNG a
screenshot of the same route as Atlas draws it today. The subject is `Beats.forward` of the course's
lesson 2 design (`notebooks/2_kernels_state_and_gates/exercises/designs.py`).
"""

import base64
import html
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
MONO, SANS = "var(--mono)", "var(--sans)"
GREEN = "var(--k-cmd)"


def tw(s: str, size: float = 11) -> float:
    return len(s) * size * 0.602


def esc(s: str) -> str:
    return html.escape(s, quote=False)


def text(x, y, s, size=11, fill="var(--ink)", weight=400, anchor="start", family=MONO, extra=""):
    return f'<text x="{x:.1f}" y="{y:.1f}" font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{fill}" text-anchor="{anchor}" {extra}>{esc(s)}</text>'


def line(points, color="var(--ink-2)", width=1.5, dash="", arrow=True):
    d = "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in points)
    marker = {"var(--ink-2)": "a", GREEN: "g", "var(--ink-3)": "m"}[color]
    return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}"{f" stroke-dasharray={chr(34)}{dash}{chr(34)}" if dash else ""}{f" marker-end={chr(34)}url(#{marker}){chr(34)}" if arrow else ""}/>'


def pill(x, y, name, rest="", option=False, w=None, opens=False):
    """A step: `name` in the weight of a step's title, `rest` in the grey of its suffix. Returns (svg, width)."""
    label = ("▸ " if opens else "") + name
    w = w or tw(label, 11) + (tw("  " + rest, 10) if rest else 0) + 26
    stroke = f'stroke="{GREEN}" stroke-width="1.5" stroke-dasharray="5 3"' if option else 'stroke="var(--ink-3)"'
    s = f'<g class="tstep" transform="translate({x:.1f},{y:.1f})"><rect class="bg" width="{w:.1f}" height="26" rx="13" fill="var(--panel-2)" {stroke}/>'
    s += f'<text class="title" x="13" y="17" font-family="{MONO}" font-size="11" font-weight="500" fill="var(--ink)">{esc(label)}'
    if rest:
        s += f'<tspan font-weight="400" font-size="10" fill="var(--ink-3)">  {esc(rest)}</tspan>'
    return s + "</text></g>", w


def cpill(cx, y, name, rest="", **kw):
    """A step centred on cx. Returns (svg, left, right)."""
    _, w = pill(0, 0, name, rest, **kw)
    s, w = pill(cx - w / 2, y, name, rest, **kw)
    return s, cx - w / 2, cx + w / 2


def place(x, y, title, sub, w=170):
    return (
        f'<g class="tnode" transform="translate({x:.1f},{y:.1f})"><rect class="bg" width="{w}" height="40" fill="var(--panel)" stroke="var(--line)"/><rect width="5" height="40" fill="var(--ink-3)"/>'
        + text(14, 17, title, 11.5, weight=600)
        + text(14, 32, sub, 10.5, "var(--ink-2)")
        + "</g>"
    )


def frame(x, y, w, h, title, sub="", dashed=False, color="var(--frame)"):
    s = f'<g class="frame"><rect class="bg" x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="color-mix(in oklab, var(--frame-fill) 55%, transparent)" stroke="{color}" stroke-width="1.5"{" stroke-dasharray=" + chr(34) + "6 4" + chr(34) if dashed else ""}/>'
    tcolor = color if dashed else "var(--ink)"
    s += f'<text x="{x + 10:.1f}" y="{y + 16:.1f}" font-family="{MONO}" font-size="11" font-weight="600" fill="{tcolor}">{esc(title)}<tspan font-weight="400" font-size="10" fill="var(--ink-3)">  {esc(sub)}</tspan></text></g>'
    return s


def junction(cx, cy, glyph, color="var(--ink-2)"):
    return f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="11" fill="var(--panel)" stroke="{color}" stroke-width="1.5"/>' + text(cx, cy + 4.5, glyph, 13, color, anchor="middle")


def chip(x, y, name, option=False):
    w = tw(name, 10.5) + 14
    stroke = 'stroke="var(--focus)" stroke-width="1.4"' if option else 'stroke="var(--ink-2)" stroke-width="0.8"'
    return f'<g transform="translate({x:.1f},{y:.1f})"><rect width="{w:.1f}" height="20" fill="var(--panel)" {stroke}/>' + text(7, 14, name, 10.5, "var(--focus)" if option else "var(--ink-2)") + "</g>", w


def chips(x, y, names, from_x):
    """Config values beside the step that reads them, a dotted leader from the step."""
    s = f'<line x1="{from_x + 4:.1f}" y1="{y + 10}" x2="{x - 4}" y2="{y + 10}" stroke="var(--ink-3)" stroke-dasharray="2 3"/>'
    for n in names:
        c, w = chip(x, y, n.lstrip("*"), n.startswith("*"))
        s += c
        x += w + 6
    return s


def button(x, y, label, on=False, w=None):
    w = w or tw(label, 11) + 18
    fill, ink = ("var(--ink)", "var(--bg)") if on else ("var(--panel)", "var(--ink)")
    return f'<rect x="{x}" y="{y}" width="{w:.1f}" height="24" fill="{fill}" stroke="{"var(--ink)" if on else "var(--line)"}"/>' + text(x + w / 2, y + 16, label, 11, ink, anchor="middle", family=SANS), w


def chrome(w, h, mode, code=False, modes=("full", "compact", "model")):
    """The window: header, crumbs, the controls at the top right with the new switch."""
    s = f'<rect width="{w}" height="{h}" fill="var(--bg)" stroke="var(--frame)"/><rect width="{w}" height="46" fill="var(--panel)" stroke="var(--line)"/>'
    s += text(46, 28, "Atlas", 13, weight=500, family=SANS) + text(84, 28, "mockup", 10.5, "var(--ink-3)")
    s += text(368, 28, "Flowchart", 13, weight=500, family=SANS) + f'<rect x="356" y="44" width="83" height="2" fill="var(--accent)"/>'
    s += text(453, 28, "Type lattice", 13, "var(--ink-2)", 500, family=SANS) + text(545, 28, "Signature flow", 13, "var(--ink-2)", 500, family=SANS)
    s += text(14, 73, "exercises ›", 12, "var(--ink-2)") + f'<rect x="104" y="58" width="182" height="23" fill="var(--ink)"/>' + text(113, 74, "designs.Beats.forward", 12, "var(--bg)", 500)
    right = (w - 620 if code else w) - 14
    b, bw = button(right - 76, 60, "hide code" if code else "show code")
    s += b
    x = right - 76 - 10
    total = sum(tw(m, 11) + 18 for m in modes)
    x -= total
    sx = x
    for m in modes:
        b, bw = button(x, 60, m, on=(m == mode))
        s += b
        x += bw
    s += f'<rect x="{sx - 3:.1f}" y="57" width="{total + 6:.1f}" height="30" fill="none" stroke="var(--accent)" stroke-dasharray="3 3"/>' + text(sx + total / 2, 100, "new control · drawn as the line-style switch beside it", 10, "var(--accent)", anchor="middle", family=SANS)
    x = sx - 10 - 74
    s += f'<rect x="{x}" y="60" width="37" height="24" fill="var(--ink)"/><rect x="{x + 37}" y="60" width="37" height="24" fill="var(--panel)" stroke="var(--ink)"/>'
    s += f'<path d="M{x + 10},78 H{x + 18} V66 H{x + 27}" fill="none" stroke="var(--bg)" stroke-width="1.6"/><path d="M{x + 46},78 C{x + 58},78 {x + 54},66 {x + 66},66" fill="none" stroke="var(--ink)" stroke-width="1.6"/>'
    for label in ("+", "1:1", "fit", "−"):
        x -= 32 if label != "+" else 42
        b, _ = button(x, 60, label, w=28)
        s += b
    return s


def svg(w, h, body):
    defs = "".join(
        f'<marker id="{i}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="{c}"/></marker>'
        for i, c in (("a", "var(--ink-2)"), ("g", GREEN), ("m", "var(--ink-3)"))
    )
    return f'<svg viewBox="0 0 {w} {h}" width="{w}" height="{h}" xmlns="http://www.w3.org/2000/svg"><defs>{defs}</defs>{body}</svg>'


FRAME_SAYS = "self: Beats · guarded · +2 error types · Float Tensor"

# ---------------------------------------------------------------- A: rows, left to right, wrapped


def rows():
    W, H = 1440, 520
    s = chrome(W, H, "compact")
    s += frame(24, 118, 1392, 380, "▾ designs.Beats.forward", FRAME_SAYS)
    y = 200  # the line of row 1
    lab = lambda x1, x2, t: text((x1 + x2) / 2, y - 7, t, 10, "var(--ink-2)", anchor="middle")
    s += place(44, y - 20, "beat", "3D", 120)
    p, w = pill(230, y - 13, "perturb")
    s += line([(164, y), (230, y)]) + p
    x = 230 + w
    s += line([(x, y), (x + 100, y)]) + lab(x, x + 100, "beat · 3D")
    bus = x + 50
    k, kw = pill(x + 100, y - 13, "kernel")
    s += k
    x += 100 + kw
    s += line([(x, y), (x + 110, y)]) + lab(x, x + 110, "features · 3D")
    par, pw = pill(x + 110, y - 13, "parallel", "if parallel", option=True)
    s += par
    px = x + 110
    x = px + pw
    jx = x + 240
    s += frame(jx - 130, y - 44, 170, 120, "if config.fold", dashed=True, color=GREEN)
    s += line([(x, y), (x + 229, y)]) + lab(x, x + 100, "features · 3D")
    s += junction(jx, y, "+")
    f, fw = pill(jx - 112, y + 42, "fold")
    s += f
    # beat goes on to parallel and to fold
    s += line([(bus, y), (bus, y + 55), (jx - 112, y + 55)], GREEN, 1.3) + line([(px + pw / 2, y + 55), (px + pw / 2, y + 13)], GREEN, 1.3)
    s += f'<circle cx="{bus}" cy="{y}" r="2.5" fill="var(--ink-2)"/>'
    s += line([(jx - 112 + fw, y + 55), (jx, y + 55), (jx, y + 11)], GREEN, 1.3)
    # the wrap: off the right end, back to the left of the next row
    y2 = 400
    s += line([(jx + 11, y), (1392, y), (1392, 300), (44, 300), (44, y2), (64, y2)])
    s += text(720, 293, "features · 3D", 10, "var(--ink-2)", anchor="middle") + text(1386, 293, "the row is full: the line goes on below", 10, "var(--accent)", anchor="end", family=SANS)
    y = y2
    lx = 64
    b, bw = pill(lx + 24, y - 13, "block")
    x = lx + 24 + bw
    sk, sw = pill(x + 104, y - 13, "skip", "if skip", option=True)
    ex_x = x + 104 + sw + 104
    ex, ew = pill(ex_x, y - 13, "excite", "if excite", option=True)
    d_x = ex_x + ew + 104
    d, dw = pill(d_x, y - 13, "downsample")
    fr = d_x + dw + 20
    s += frame(lx, y - 52, fr - lx, 96, "for i in range(config.depth)")
    s += b + sk + ex + d
    s += line([(lx, y), (lx + 24, y)], arrow=True)
    s += line([(x, y), (x + 104, y)]) + lab(x, x + 104, "block · 3D")
    s += line([(lx + 12, y), (lx + 12, y - 24), (x + 104 + sw / 2, y - 24), (x + 104 + sw / 2, y - 13)], GREEN, 1.3)
    s += line([(x + 104 + sw, y), (ex_x, y)]) + lab(x + 104 + sw, ex_x, "block · 3D")
    s += line([(ex_x + ew, y), (d_x, y)]) + lab(ex_x + ew, d_x, "block · 3D")
    x = d_x + dw
    st, stw = pill(x + 130, y - 13, "state", "if state", option=True)
    s += line([(x, y), (x + 130, y)]) + lab(x + 20, x + 130, "features · 3D") + st
    x += 130 + stw
    g, gw = pill(x + 34, y - 13, "gate", "if gate", option=True)
    s += line([(x, y), (x + 34, y)]) + g
    x += 34 + gw
    c, cw = pill(x + 34, y - 13, "classify")
    s += line([(x, y), (x + 34, y)]) + c
    x += 34 + cw
    s += line([(x, y), (x + 36, y)]) + place(x + 36, y - 20, "logits", "2D", 1392 - x - 36 - 0)
    return svg(W, H, s), x


# ---------------------------------------------------------------- B: top to bottom

FORWARD = """def forward(self, beat):
    beat = self.perturb(beat)
    features = self.kernel(beat)
    if self.config.parallel:
        features = self.parallel(beat, features)
    if self.config.fold:
        features = features + self.fold(beat)
    for i in range(self.config.depth):
        block = self.block(features, i)
        if self.config.skip:
            block = self.skip(features, block)
        if self.config.excite:
            block = self.excite(block, i)
        features = self.downsample(block, i)
    if self.config.state:
        features = self.state(features)
    if self.config.gate:
        features = self.gate(features)
    return self.classify(features)""".splitlines()


def column(model: bool):
    """The route top to bottom. Compact: a stage is a step and a line says `name · rank`. Model: a stage also says
    the components it runs, a line says the shape its signature writes, a sum and a concatenation are a node on the
    line, and the config a stage reads stands beside it."""
    W, H = 1440, 900
    cx = 560 if model else 380
    head = chrome(W, H, "model" if model else "compact", code=not model)
    fl, fr = (40, 1400) if model else (40, 780)
    head += frame(fl, 112, fr - fl, 776, "▾ designs.Beats.forward", FRAME_SAYS)
    s = ""
    chip_x = cx + 300
    if model:
        s += text(chip_x, 158, "Config · beside the stage that reads it; boxed blue: an option", 10.5, "var(--ink-3)", family=SANS)
    shape = lambda name, rank, shp: f"{name}  {shp}" if model else f"{name} · {rank}"
    S3, SW, S2W = "batch × steps × 1", "batch × steps × width", "batch × steps × 2·width"

    def wire(y1, y2, label, at=None):
        return line([(cx, y1), (cx, y2)]) + (text(cx + 9, at or y1 + 13, label, 10, "var(--ink-2)") if label else "")

    def stage(y, name, rest="", cfg=(), **kw):
        p, l, r = cpill(cx, y, name, rest if model else kw.pop("cond", ""), **{k: v for k, v in kw.items() if k != "cond"})
        return p + (chips(chip_x, y + 3, cfg, r) if model and cfg else ""), l, r

    y = 134
    s += place(cx - 85, y, "beat", S3 if model else "3D")
    s += wire(y + 40, 196, "")
    p, l, r = stage(196, "perturb", "GaussianNoise σ", ("sigma",))
    s += p + wire(222, 246, shape("beat", "3D", S3))
    bus = cx - (470 if model else 250)
    s += f'<circle cx="{cx}" cy="234" r="2.5" fill="var(--ink-2)"/>'
    p, l, r = stage(246, "kernel", "Conv1D 1→width · k", ("kernel_size", "width"))
    s += p

    if model:
        # option parallel: a second kernel beside the first, concatenated on the channels, joined by a 1 × 1 kernel
        s += frame(bus + 30, 290, cx + 240 - bus - 30, 91, "option parallel", "if config.parallel", dashed=True, color=GREEN)
        s += wire(272, 311, shape("features", "", SW))
        s += junction(cx, 322, "⧺")
        w, wl, wr = cpill(cx - 190, 309, "wide", "Conv1D 1→width · wide_kernel")
        s += w + line([(bus, 234), (bus, 322), (wl, 322)], GREEN, 1.3) + line([(wr, 322), (cx - 11, 322)], GREEN, 1.3)
        s += line([(cx, 234), (bus, 234)], GREEN, 1.3, arrow=False)
        s += wire(333, 352, "  " + S2W)
        p, l, r = cpill(cx, 352, "join", "Conv1D 2·width→width · 1")
        s += p + chips(chip_x, 312, ("*parallel", "wide_kernel"), cx + 240)
        y = 378
    else:
        s += wire(272, 296, shape("features", "3D", SW))
        p, l, r = stage(296, "parallel", cond="if parallel", option=True)
        s += p + line([(cx, 234), (bus, 234), (bus, 309), (l, 309)], GREEN, 1.3)
        y = 322

    # option fold: features + fold(beat)
    fy = y + 22
    s += frame(bus + 30, fy, cx + 60 - bus - 30, 48, "option fold" if model else "if config.fold", "if config.fold" if model else "", dashed=True, color=GREEN)
    jy = fy + 33
    s += wire(y, jy - 11, shape("features", "3D", SW)) + junction(cx, jy, "+")
    f, fl_, fr_ = cpill(cx - (215 if model else 110), jy - 13, "fold", "reshape 11×17 → Conv2D 1→width · 3 → flatten" if model else "")
    s += f + line([(bus, 300), (bus, jy), (fl_, jy)], GREEN, 1.3) + line([(fr_, jy), (cx - 11, jy)], GREEN, 1.3)
    if model:
        s += chips(chip_x, jy - 10, ("*fold",), cx + 60)
    # the loop: what one turn does
    ly = jy + 33
    lh = 214
    s += frame(cx - 262, ly, 462, lh, "for i in range(config.depth)", "× depth" if model else "")
    s += wire(jy + 11, ly + 30, shape("features", "3D", SW), at=jy + 27)
    if model:
        s += chips(chip_x, ly + 3, ("depth",), cx + 200)
    by = ly + 30
    p, l, r = stage(by, "block", "Conv1D width→width · k → Norm → GELU", ("norm",))
    s += p
    sy = by + 50
    byp = cx + (190 if model else 150)
    if model:
        s += wire(by + 26, sy + 2, shape("block", "", SW)) + junction(cx, sy + 13, "+", GREEN) + text(cx - 18, sy + 17, "skip", 11, GREEN, 500, anchor="end")
        s += line([(cx, ly + 22), (byp, ly + 22), (byp, sy + 13), (cx + 11, sy + 13)], GREEN, 1.3, dash="5 3") + chips(chip_x, sy + 3, ("*skip",), byp)
    else:
        s += wire(by + 26, sy, shape("block", "3D", SW))
        p, l, r = stage(sy, "skip", cond="if skip", option=True)
        s += p + line([(cx, ly + 22), (byp, ly + 22), (byp, sy + 13), (r, sy + 13)], GREEN, 1.3)
    ey = sy + 50
    s += wire(sy + 26 - (2 if model else 0), ey, shape("block", "3D", SW))
    p, l, r = stage(ey, "excite", "SqueezeExcite", ("*excite",), cond="if excite", option=True, opens=model)
    s += p
    dy = ey + 50
    s += wire(ey + 26, dy, shape("block", "3D", SW))
    p, l, r = stage(dy, "downsample", "one of  Pool1D 2 | Conv1D stride 2", ("downsample",))
    s += p
    y = ly + lh
    ty = y + 26
    s += wire(dy + 26, ty, shape("features", "3D", "batch × shorter × width"), at=y + 14)
    p, l, r = stage(ty, "state", "Recurrent gru", ("*state",), cond="if state", option=True)
    s += p + wire(ty + 26, ty + 50, shape("features", "3D", "batch × short × width"))
    p, l, r = stage(ty + 50, "gate", "Gate", ("*gate",), cond="if gate", option=True)
    s += p + wire(ty + 76, ty + 100, shape("features", "3D", "batch × short × width"))
    p, l, r = stage(ty + 100, "classify", "flatten → Dropout → Linear short·width→n_classes", ("dropout",))
    s += p + wire(ty + 126, ty + 146, "")
    s += place(cx - 85, ty + 146, "logits", "batch × n_classes" if model else "2D")
    bottom = ty + 186
    k = 0.955 if model else 1
    s = head + f'<g transform="translate(0,{12 if model else 10}) scale({k})">{s}</g>'
    bottom = 12 + bottom * k

    if not model:
        px = W - 620
        s += f'<rect x="{px}" y="46" width="620" height="{H - 46}" fill="var(--panel)" stroke="var(--line)"/>'
        s += text(px + 20, 76, "designs.py", 12, weight=500) + text(px + 100, 76, "Beats.forward · the picture runs the way the code reads", 11, "var(--ink-3)", family=SANS)
        for i, c in enumerate(FORWARD):
            s += text(px + 20, 120 + i * 19, f"{249 + i}", 11, "var(--ink-3)") + text(px + 56, 120 + i * 19, c, 11.5, extra='xml:space="preserve"')
    return svg(W, H, s), bottom


# ---------------------------------------------------------------- the rules, each as a pair


def rules():
    W, H = 1440, 250
    s = ""
    col = [20, 450, 1010]
    heads = [
        ("1 · A value passed on stands on its line", "A place of the world (a file, the screen) and a route's two ends stay boxes."),
        ("2 · What every step shares is said once", "The receiver, the guard, the error types, the type family: on the frame."),
        ("3 · A frame that holds one step is that step", "A choice around one step is the step, dashed, with its condition."),
    ]
    for x, (h, sub) in zip(col, heads):
        s += text(x, 18, h, 13, weight=500, family=SANS) + text(x, 36, sub, 11, "var(--ink-3)", family=SANS)
        s += text(x, 78, "full", 10, "var(--ink-3)") + text(x, 178, "compact", 10, "var(--ink-3)")
    # 1
    x = col[0] + 60
    p, w = pill(x, 62, "kernel")
    s += p + line([(x + w, 75), (x + w + 26, 75)]) + place(x + w + 26, 55, "features", "Float Tensor · 3D", 150) + line([(x + w + 176, 75), (x + w + 202, 75)])
    q, qw = pill(x + w + 202, 62, "block")
    s += q
    p, w = pill(x, 162, "kernel")
    s += p + line([(x + w, 175), (x + w + 110, 175)]) + text(x + w + 55, 168, "features · 3D", 10, "var(--ink-2)", anchor="middle")
    q, qw = pill(x + w + 110, 162, "block")
    s += q
    # 2
    x = col[1] + 60
    s += place(x, 55, "Beats (7)", "one line to every step", 150)
    p, w = pill(x + 176, 62, "Beats.perturb", "guarded +2 error types")
    s += line([(x + 150, 75), (x + 176, 75)]) + p
    s += frame(x, 142, 380, 62, "▾ Beats.forward", "self: Beats · guarded · +2 error types")
    p, w = pill(x + 16, 168, "perturb")
    s += p
    # 3
    x = col[2] + 60
    s += frame(x, 48, 250, 56, "only when self.config.state", dashed=True, color="var(--ink-3)")
    p, w = pill(x + 14, 72, "Beats.state", "guarded +2 error types")
    s += p
    p, w = pill(x, 162, "state", "if state", option=True)
    s += p
    return svg(W, H, s)


def main():
    css = pathlib.Path(sys.argv[1]).read_text()
    now = base64.b64encode(pathlib.Path(sys.argv[2]).read_bytes()).decode()
    a, _ = rows()
    b, bottom_b = column(False)
    m, bottom_m = column(True)
    print("compact column ends at", bottom_b, "· model column ends at", bottom_m, "· window 900")
    h2 = lambda t, sub: f'<h2>{esc(t)}</h2><p class="sub">{sub}</p>'
    page = f"""<!doctype html><html data-theme="light"><head><meta charset="utf-8"><title>Mockup: compact and model</title><style>{css}
html,body{{height:auto}} body{{overflow:auto;padding:22px 26px 60px;width:1500px}}
h1{{font:500 20px var(--sans);margin:0 0 4px}} h2{{font:500 16px var(--sans);margin:44px 0 3px}}
p.sub{{font:400 12.5px var(--sans);color:var(--ink-2);margin:0 0 12px;max-width:1300px}} .tag{{font:11px var(--mono);color:var(--ink-3);margin:0 0 10px}}
img.now{{display:block;border:1px solid var(--frame);width:1440px}} b{{font-weight:500;color:var(--ink)}}
</style></head><body>
<div class="tag">MOCKUP · drawn with the viewer's own stylesheet · not built · each window is 1440 px wide, a laptop</div>
<h1>One route, three densities: full, compact, model</h1>
<p class="sub">The subject is <b>Beats.forward</b>, the design of the course's lesson 2: twelve stages, six of them options, one loop.</p>
{h2("0 · Today: full", "Atlas 0.74 nightly, the same window. The route is <b>6936 × 461</b> units, so it is drawn at a fifth of its size and its text is <b>4 px</b>. Each value has a layer of its own, each step repeats <code>guarded +2 error types</code>, and the receiver sends a line to every stage.")}
<img class="now" src="data:image/png;base64,{now}">
{h2("The three rules of compact", "Each is the same fact drawn once instead of many times. Nothing leaves the graph: full draws it all again, and a click on a line's label selects the value as a click on its box does.")}
{rules()}
{h2("A · Compact, left to right, wrapped where the row is full", "The reading direction Atlas has now. Two rows fill the width; the lower half of the window stays empty. A shape on a line (<code>batch × steps × width</code>) would need every line to be twice as long.")}
{a}
{h2("B · Compact, top to bottom", "The picture runs the way the code reads, so it stands beside the code. A label is wide and low: stacked, a layer costs 50 px instead of 300. Branches go sideways, where the room is. It fills the window's height at full size, text 11 px.")}
{b}
{h2("Model · compact, for a torch module", "What it adds to compact, each from what Atlas already knows of torch: <b>a line says the shape</b> its signature writes; <b>a stage says the components it runs</b>, a chain on one line (<code>Conv1D → Norm → GELU</code>), and opens into them; <b>a sum and a concatenation are a node on the line</b> (<code>+</code>, <code>⧺</code>), so a skip is a line around a block; <b>the config</b> a stage reads stands beside it. Drawn top to bottom at 0.96 of full size; it follows the direction chosen for compact.")}
{m}
</body></html>"""
    (HERE / "compact-model.html").write_text(page)


main()
