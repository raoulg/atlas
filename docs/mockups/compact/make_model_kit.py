# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Writes the mockup of the model view in the parts of the course's diagram kit: `uv run docs/mockups/compact/make_model_kit.py`.

The subject is `Beats.forward` of the course's lesson 2 design. The parts and their colours are those of
`pages/assets/nn-kit.css` in the course repository: a block mixes or changes the shape, a bar leaves the shape
alone, a circle joins two tensors, a dashed frame is an option, a solid frame a loop.
"""

import html
import pathlib

HERE = pathlib.Path(__file__).parent
MONO = "'JetBrains Mono', ui-monospace, monospace"
SANS = "Outfit, Arial, sans-serif"
INK, MUTED, PAPER, SURFACE, ORANGE = "#111", "#5a544d", "#f3f0eb", "#e8e4dc", "#c43a14"
KIND = {"mix": ("#0072B2", "#dbe9f4"), "state": ("#009E73", "#d7efe6"), "plain": ("#8a857c", SURFACE), "join": ("#E69F00", "#fbe6c8")}
CX = 560  # the line every tensor of the main route runs down
out: list[str] = []


def tw(s: str, size: float = 11) -> float:
    return len(s) * size * 0.602


def esc(s: str) -> str:
    return html.escape(s, quote=False)


def text(x, y, s, size=11, fill=INK, anchor="start", family=MONO, weight=400):
    out.append(f'<text x="{x}" y="{y}" font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{fill}" text-anchor="{anchor}">{esc(s)}</text>')


def arrow(points, color=INK, head=True):
    d = "M" + " L".join(f"{x},{y}" for x, y in points)
    marker = ' marker-end="url(#a)"' if head else ""
    out.append(f'<path d="{d}" fill="none" stroke="{color}" stroke-width="1.6"{marker}/>')


def tensor(y0, y1, shape="", x=CX, missing=False):
    """An arrow down the line, its shape beside it."""
    arrow([(x, y0), (x, y1 - 2)])
    if missing:
        text(x + 9, (y0 + y1) / 2 + 4, "shape?", 10.5, ORANGE, weight=500)
    elif shape:
        text(x + 9, (y0 + y1) / 2 + 4, shape, 10.5, MUTED)


def block(y, kind, name, sub="", x=CX, h=None):
    w = max(tw(name, 12), tw(sub, 10.5)) + 22
    h = h or (36 if sub else 26)
    line, fill = KIND[kind]
    out.append(f'<rect x="{x - w / 2}" y="{y}" width="{w}" height="{h}" rx="6" fill="{fill}" stroke="{line}" stroke-width="1.5"/>')
    text(x, y + (16 if sub else 17), name, 12, anchor="middle")
    if sub:
        text(x, y + 29, sub, 10.5, MUTED, "middle")
    return y + h, w


def bar(y, name, x=CX):
    w = tw(name, 10.5) + 26
    out.append(f'<rect x="{x - w / 2}" y="{y}" width="{w}" height="16" rx="4" fill="{SURFACE}" stroke="{KIND["plain"][0]}" stroke-width="1.5"/>')
    text(x, y + 12, name, 10.5, anchor="middle")
    return y + 16


def join(y, op, label="", x=CX):
    line, fill = KIND["join"]
    out.append(f'<circle cx="{x}" cy="{y + 14}" r="14" fill="{fill}" stroke="{line}" stroke-width="1.5"/>')
    text(x, y + 19.5, op, 15, anchor="middle")
    if label:
        text(x + 22, y + 18, label, 10.5, MUTED)
    return y + 28


def side(y, kind, name, sub, shape):
    """A second route into the join at (CX, y): a block to its left, its own arrow with its own shape."""
    w = max(tw(name, 12), tw(sub, 10.5)) + 22
    right = CX - 30 - tw(shape, 10.5)
    block(y - 4, kind, name, sub, x=right - w / 2)
    arrow([(right, y + 14), (CX - 16, y + 14)])
    text((right + CX - 14) / 2, y + 8, shape, 10.5, MUTED, "middle")
    return right - w


def frame(y0, y1, title, dashed, x0=CX - 352, x1=CX + 260):
    dash = ' stroke-dasharray="5 4"' if dashed else ""
    out.append(f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" rx="8" fill="none" stroke="{MUTED}" stroke-width="1.5"{dash}/>')
    w = tw(title, 10.5) + 16
    out.append(f'<path d="M{x0},{y0 + 8} a8,8 0 0 1 8,-8 h{w - 8} v10 a7,7 0 0 1 -7,7 h{-(w - 7)} z" fill="{INK}"/>')
    text(x0 + 8, y0 + 12, title, 10.5, PAPER)


def stage(y0, y1, name):
    """The author's name for the parts between y0 and y1, in the gutter."""
    out.append(f'<path d="M178,{y0} h-6 v{y1 - y0} h6" fill="none" stroke="{MUTED}" stroke-width="1"/>')
    text(164, (y0 + y1) / 2 + 4, name, 11.5, INK, "end")


def config(y, names, option=False):
    x = CX + 330
    out.append(f'<path d="M{CX + 270},{y} H{x - 6}" fill="none" stroke="{MUTED}" stroke-width="1" stroke-dasharray="1 4"/>')
    for n in names:
        w = tw(n, 10.5) + 12
        edge = KIND["mix"][0] if option and n == names[0] else MUTED
        out.append(f'<rect x="{x}" y="{y - 9}" width="{w}" height="18" fill="#fff" stroke="{edge}" stroke-width="{1.5 if edge != MUTED else 1}"/>')
        text(x + 6, y + 4, n, 10.5)
        x += w + 6


def draw() -> int:
    y = 40
    text(CX, y, "beat", 13, anchor="middle")
    tensor(y + 8, y + 40, "B × steps × 1")
    y += 40
    stage(y, bar(y, "GaussianNoise σ"), "perturb")
    config(y + 8, ["sigma"])
    y += 16
    tensor(y, y + 30, "B × steps × 1")
    trunk = y + 12
    y += 30
    e, _ = block(y, "mix", "Conv1D", "1 → width · k")
    stage(y, e, "kernel")
    config(y + 18, ["kernel_size", "width"])
    y = e
    tensor(y, y + 70, "B × steps × width")

    # option: a second kernel beside the first, concatenated and mixed back to width
    y += 70
    f0 = y - 24
    left = side(y, "mix", "Conv1D", "1 → width · wide_kernel", "B × steps × width")
    arrow([(CX, trunk), (194, trunk), (194, y + 14), (left - 2, y + 14)])
    y = join(y, "‖")
    tensor(y, y + 30, "B × steps × 2·width")
    y += 30
    e, _ = block(y, "mix", "Conv1D", "2·width → width · 1")
    frame(f0, e + 12, "option · parallel", True)
    stage(f0 + 4, e + 8, "parallel")
    config(f0 + 40, ["parallel", "wide_kernel"], True)
    y = e + 12
    tensor(y, y + 70, "B × steps × width")

    # option: the beat folded to a grid, added
    y += 70
    f0 = y - 24
    left = side(y, "mix", "reshape → Conv2D → flatten", "11 × 17 · 1 → width · 3", "B × steps × width")
    arrow([(194, trunk), (194, y + 14), (left - 2, y + 14)])
    y = join(y, "+")
    frame(f0, y + 12, "option · fold", True)
    stage(f0 + 4, y + 8, "fold")
    config(f0 + 28, ["fold"], True)
    y += 12
    tensor(y, y + 44, "B × steps × width")

    # the loop, drawn once
    y += 44
    l0 = y - 14
    y += 14
    s0 = y
    e, w = block(y, "mix", "Conv1D", "width → width · k")
    b0 = y
    y = e
    tensor(y, y + 16)
    y = bar(y + 16, "Norm")
    config(y - 8, ["norm"])
    tensor(y, y + 14)
    y = bar(y + 14, "GELU")
    stage(b0, y, "block")
    tensor(y, y + 30, "B × L × width")
    y += 30
    # the skip: the input goes round the block into a +
    line = KIND["join"][0]
    out.append(f'<path d="M{CX},{s0 - 10} H{CX + 150} a10,10 0 0 1 10,10 V{y + 4} a10,10 0 0 1 -10,10 H{CX + 16}" fill="none" stroke="{line}" stroke-width="1.5" stroke-dasharray="5 4" marker-end="url(#j)"/>')
    y = join(y, "+", "")
    text(CX - 22, y - 9, "option · skip", 10.5, MUTED, "end")
    stage(y - 28, y, "skip")
    config(y - 14, ["skip"], True)
    tensor(y, y + 34, "B × L × width")
    y += 34
    left = side(y, "mix", "mean → linear → σ", "over the positions", "B × 1 × width")
    y = join(y, "×")
    text(CX + 22, y - 10, "option · excite", 10.5, MUTED)
    stage(y - 32, y + 4, "excite")
    config(y - 14, ["excite"], True)
    tensor(y, y + 34, "B × L × width")
    y += 34
    d0 = y
    out.append(f'<rect x="{CX - 150}" y="{y}" width="300" height="62" rx="8" fill="none" stroke="{MUTED}" stroke-width="1.5" stroke-dasharray="5 4"/>')
    text(CX - 142, y + 14, "one of · config.downsample", 10.5, MUTED)
    block(y + 24, "plain", "Pool1D 2", x=CX - 70)
    block(y + 24, "mix", "Conv1D stride 2", x=CX + 60)
    y += 62
    stage(d0, y, "downsample")
    config(d0 + 30, ["downsample"])
    frame(l0, y + 14, "loop × depth · L halves", False)
    config(l0 + 8, ["depth"])
    y += 14
    tensor(y, y + 44, "B × short × width")

    y += 44
    f0 = y - 14
    e, _ = block(y + 12, "state", "GRU", "over the positions")
    frame(f0, e + 10, "option · state", True, CX - 110, CX + 110)
    stage(f0 + 4, e + 6, "state")
    config(f0 + 30, ["state"], True)
    y = e + 10
    tensor(y, y + 40, "B × short × width")
    y += 40
    left = side(y, "mix", "linear → σ", "the gate", "B × short × width")
    y = join(y, "×")
    text(CX + 22, y - 10, "option · gate", 10.5, MUTED)
    stage(y - 32, y + 4, "gate")
    config(y - 14, ["gate"], True)
    tensor(y, y + 34, "B × short × width")

    y += 34
    c0 = y
    e, _ = block(y, "plain", "flatten")
    tensor(e, e + 30, "B × short·width")
    y = bar(e + 30, "Dropout")
    config(y - 8, ["dropout"])
    tensor(y, y + 16)
    e, _ = block(y + 16, "mix", "Linear", "short·width → n_classes")
    stage(c0, e, "classify")
    y = e
    tensor(y, y + 36, "B × n_classes")
    text(CX, y + 52, "logits", 13, anchor="middle")
    return y + 70


def lanes(y, xs, count):
    """Experts side by side between two rails: the input reaches each lane, a Σ sums what they give."""
    top, bottom = y, y + 118
    arrow([(xs[0], top), (xs[-1], top)], head=False)
    arrow([(xs[0], bottom), (xs[-1], bottom)], head=False)
    for i, x in enumerate(xs):
        if i == len(xs) - 2:
            text(x, top + 58, "⋯", 18, MUTED, "middle")
            text(x, top + 76, f"{count} ×", 10.5, INK, "middle")
            continue
        nr = str(i + 1) if i < len(xs) - 2 else count
        text(x + 7, top + 13, nr, 9.5, MUTED)
        arrow([(x, top), (x, top + 22)])
        e, _ = block(top + 24, "mix", "Linear", x=x)
        arrow([(x, e), (x, e + 14)])
        e = bar(e + 16, "GELU", x=x)
        arrow([(x, e), (x, bottom)], head=False)
    return bottom


def draw_experts() -> int:
    """A mixture of experts in the model view: `experts = ModuleList(Expert() for _ in range(config.experts))`."""
    global CX
    keep, CX = CX, 430
    y = 30
    text(CX, y, "features", 13, anchor="middle")
    tensor(y + 8, y + 46, "B × width", x=CX)
    y += 46
    b = lanes(y, [250, 370, 490, 610], "experts")
    stage(y, b, "experts")
    tensor(b, b + 40, "B × width", x=CX)
    y = b + 40
    arrow([(205, 62), (205, y + 14), (222, y + 14)])
    out.append(f'<path d="M{CX},62 H205" fill="none" stroke="{INK}" stroke-width="1.6"/>')
    block(y - 4, "mix", "Linear → softmax", "the router", x=290)
    arrow([(358, y + 14), (CX - 16, y + 14)])
    text(386, y + 8, "B × n", 10.5, MUTED, "middle")
    y = join(y, "Σ", "top k of experts", x=CX)
    stage(y - 32, y + 4, "route")
    tensor(y, y + 36, "B × width", x=CX)
    text(CX, y + 52, "mixed", 13, anchor="middle")
    CX = keep
    return y + 66


def main():
    h = draw()
    body = "\n".join(out)
    out.clear()
    eh = draw_experts()
    experts = "\n".join(out)
    legend = "".join(
        f'<span><i style="background:{KIND[k][1]};border-color:{KIND[k][0]}"></i>{says}</span>'
        for k, says in [("mix", "blue: mixes with learned weights"), ("state", "green: carries a state over positions"), ("plain", "grey: no weights"), ("join", "amber: joins two tensors")]
    )
    page = f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Mockup · the model view in the parts of the diagram kit</title>
<style>
body{{margin:0;background:{PAPER};color:{INK};font-family:{SANS};font-size:15px;line-height:1.45}}
main{{max-width:1560px;margin:0 auto;padding:28px 24px 48px}}
.kick{{font-family:{MONO};font-size:11px;letter-spacing:1.5px;text-transform:uppercase;color:{MUTED};margin:0 0 6px}}
h1{{font-size:24px;font-weight:500;margin:0 0 6px}} h2{{font-size:17px;font-weight:500;margin:0 0 6px}}
p{{margin:0 0 10px;max-width:92ch}} code{{font-family:{MONO};font-size:.88em}}
.cols{{display:grid;grid-template-columns:1090px 1fr;gap:28px;align-items:start;margin-top:18px}}
.pic{{background:#efeae3;border:1px solid #b9b1a6}}
.kinds{{display:flex;flex-wrap:wrap;gap:6px 20px;font-size:13px;color:{MUTED};margin:0 0 4px}}
.kinds i{{display:inline-block;width:13px;height:13px;margin-right:6px;vertical-align:-2px;border:1.5px solid;border-radius:3px}}
table{{border-collapse:collapse;font-size:13.5px}} td,th{{text-align:left;vertical-align:top;padding:5px 12px 5px 0;border-top:1px solid #cfc8bd}}
th{{font-weight:500}} .q{{color:{ORANGE};font-family:{MONO};font-size:.9em}}
</style></head><body><main>
<p class="kick">Mockup · not built · #490</p>
<h1>The model view, drawn in the parts of the course's diagram kit</h1>
<p>The subject is <code>Beats.forward</code> of lesson 2. A student draws their model by hand with the kit; Atlas draws the same parts from the code, top to bottom as the compact view runs. A part Atlas cannot read is drawn as the kit draws a part the student left out.</p>
<p class="kinds">{legend}</p>
<div class="cols">
<div class="pic"><svg viewBox="0 0 1090 {h}" width="1090" height="{h}" xmlns="http://www.w3.org/2000/svg">
<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="{INK}"/></marker>
<marker id="j" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="{KIND['join'][0]}"/></marker></defs>
{body}
</svg></div>
<div>
<h2>Where each part comes from</h2>
<table>
<tr><th>Kit</th><th>In Atlas</th><th>Read from</th></tr>
<tr><td>arrow with its shape</td><td>a value on its line (compact), the shapes fold open</td><td>the annotation; none: <span class="q">shape?</span></td></tr>
<tr><td>block: mix, state, plain</td><td>a member of a stage (#479), coloured by its kind</td><td>a table per library class; none: <span class="q">kind?</span></td></tr>
<tr><td>bar</td><td>a member that gives the shape it takes</td><td>the same table</td></tr>
<tr><td>join <code>+ × ‖</code></td><td>an operator that makes one value of two (#483)</td><td>the operator, or a table (<code>torch.cat</code>)</td></tr>
<tr><td>side stream</td><td>the second route into a join</td><td>the calls</td></tr>
<tr><td>skip</td><td>a line round a block into a <code>+</code></td><td>written by hand or a library's <code>Skip</code>: one picture</td></tr>
<tr><td>opt frame</td><td>a choice with one arm, named by its option</td><td>the condition on the config</td></tr>
<tr><td>experts</td><td>members that each take the same value, side by side, into a <code>Σ</code></td><td>who takes what; a library's parallel component from a table</td></tr>
<tr><td>loop frame</td><td>a loop's frame (#485), with how often</td><td><code>range(config.depth)</code></td></tr>
<tr><td>gained badge</td><td>not drawn</td><td>a measurement is no fact of the code</td></tr>
</table>
<h2 style="margin-top:22px">What Atlas adds to the kit</h2>
<table>
<tr><td>the author's names</td><td>each stage of <code>forward</code> in the gutter, a bracket over the parts it runs; a click closes it to one box</td></tr>
<tr><td>the config</td><td>the values a stage reads beside it; boxed blue: one that decides an option</td></tr>
<tr><td>one of</td><td>a choice between two members (<code>Pool1D</code> or <code>Conv1D</code>), which the kit has no part for</td></tr>
</table>
<h2 style="margin-top:22px">A mixture of experts is lanes, never a loop</h2>
<p>A loop composes: each round takes what the round before gave. Experts are a product: each takes the same input, and a Σ sums what they give with the router's weights. So each expert stands on its own lane. Up to eight are all drawn; with more, or where the number is a config value, the first two and the last stand for the rest, with ⋯ and the number.</p>
<div class="pic"><svg viewBox="80 0 600 {eh}" style="width:100%;height:auto;display:block" xmlns="http://www.w3.org/2000/svg">{experts}</svg></div>
<h2 style="margin-top:22px">What differs from the kit</h2>
<table>
<tr><td>direction</td><td>top to bottom, as chosen for compact (#489); a bar lies across the line</td></tr>
<tr><td>labels</td><td>the class the code names (<code>Conv1D</code>), where a student writes <code>kernel 9</code></td></tr>
<tr><td>colour</td><td>in this view colour is the kind of operation; the arms of a choice are told apart by their frame, never by colour</td></tr>
</table>
</div></div>
</main></body></html>"""
    (HERE / "model-kit.html").write_text(page)


if __name__ == "__main__":
    main()
