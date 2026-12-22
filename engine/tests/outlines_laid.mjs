// The outline as the page lays it out, held to what its picture says: `node outlines_laid.mjs PLAN_JS ELK_JS ASKED_JSON` reads a
// list of programs, each the page's data and the views it is asked for, lays out each view and every view with one more of its
// blocks opened (`outlineLaid` in `viewer/plan.js`, by the layout engine the page has), and prints how many it laid out and what
// it found broken. `engine/tests/outlines.rs` holds that to be nothing.
import fs from "node:fs";
import {createRequire} from "node:module";

const [planJs, elkJs, askedJson] = process.argv.slice(2);
const elk = new (createRequire(import.meta.url)(elkJs))();
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, outlineLaid, CARD};";
// the page measures its letters; here each is as wide as the widest of its kind of text
const size = (role, text) => text.length * ({title: 9, name: 7.2, chip: 6.6, link: 6.6}[role] || 6);

const faults = [];
let laid = 0, opened = 0;
const opening = ids => ({parts: ids.filter(id => id.startsWith("part:")).map(id => id.slice(5)), units: ids.filter(id => !id.startsWith("part:"))});
for (const {name, data, views} of JSON.parse(fs.readFileSync(askedJson, "utf8"))) {
  const M = new Function("D", "window", model)(data, {});
  const draw = async (view, open) => {
    Object.assign(M.V, {route: null, kind: null, part: view.part || null, focus: new Set(view.focus || []), tests: false});
    for (const k of Object.keys(M.V.open)) M.V.open[k] = new Set(opening(open)[k] || []);
    laid++;
    const P = await M.outlineLaid(size, g => elk.layout(g)), said = `${name} ${JSON.stringify(view)} open ${open.join(", ") || "none"}`;
    faults.push(...broken(P, M.CARD).map(why => `${said}: ${why}`));
    return {...P, said};
  };
  // what is not opened keeps its place in the order of its layer, in every frame there was
  const kept = (P, Q) => {
    for (const [k, F] of P.O.frames) for (const layer of F.layers) {
      const order = L => [...layer].sort((x, y) => L.pos.get(x).x - L.pos.get(y).x).join(" ");
      if (order(P) !== order(Q)) faults.push(`${Q.said}: in \`${k}\` the order ${order(P)} became ${order(Q)}`);
    }
  };
  for (const view of views) {
    const closed = await draw(view, []);
    for (const b of closed.O.blocks.values()) {
      if (!b.opens) continue;
      opened++;
      const once = await draw(view, [b.id]), next = [...once.O.blocks.values()].find(c => c.opens);
      kept(closed, once);
      if (next) kept(once, await draw(view, [b.id, next.id]));
    }
  }
}

function broken({O, pos, runs, cards, links}, CARD) {
  const out = [], say = why => out.push(why), near = 1;
  const inside = (a, b) => a.x >= b.x - near && a.y >= b.y - near && a.x + a.w <= b.x + b.w + near && a.y + a.h <= b.y + b.h + near;
  const apart = (a, b) => a.x + a.w <= b.x + near || b.x + b.w <= a.x + near || a.y + a.h <= b.y + near || b.y + b.h <= a.y + near;
  // a frame's layers stand one below another, each on one height, in its frame, and no two boxes on one another
  for (const F of O.frames.values()) {
    const boxes = [...F.layers.flat(), ...(F.key ? [`title:${F.key}`] : [...pos.keys()].filter(k => k.startsWith("rest:")))];
    for (const [i, k] of boxes.entries()) {
      if (F.key && !inside(pos.get(k), pos.get(F.key))) say(`${k} runs out of ${F.key}`);
      for (const other of boxes.slice(0, i)) if (!apart(pos.get(k), pos.get(other))) say(`${k} stands on ${other}`);
    }
    let under = -Infinity;
    for (const layer of F.layers) {
      const tops = layer.map(k => pos.get(k).y);
      if (Math.max(...tops) - Math.min(...tops) > near) say(`the layer ${layer.join(", ")} stands on several heights`);
      if (Math.min(...tops) < under) say(`the layer ${layer.join(", ")} stands beside the one above it`);
      under = Math.max(...layer.map(k => pos.get(k).y + pos.get(k).h));
    }
  }
  // a line between two layers runs down, from the one block to the other, and crosses no other block, no title and no words of
  // another line, and no opened block it neither leaves nor enters
  const around = k => { const out = new Set(); for (let f = (O.blocks.get(k) || O.frames.get(k))?.parent; f; f = O.frames.get(f).parent) out.add(f); return out; };
  for (const [id, {line, a, b}] of links) {
    const pts = runs.get(id), from = pos.get(a), to = pos.get(b), through = new Set([...around(a), ...around(b)]);
    const on = (q, box, y) => q.x >= box.x - near && q.x <= box.x + box.w + near && Math.abs(q.y - y) <= near;
    if (!on(pts[0], from, from.y + from.h)) say(`the line ${id} does not leave ${a}`);
    if (!on(pts.at(-1), to, line.round ? to.y + to.h : to.y)) say(`the line ${id} does not reach ${b}`);
    if (!line.round && pts.some((q, i) => i && q.y < pts[i - 1].y - near)) say(`the line ${id} runs up`);
    for (const [i, q] of pts.entries()) {
      if (!i) continue;
      const p = pts[i - 1];
      if (Math.min(Math.abs(p.x - q.x), Math.abs(p.y - q.y)) > near) say(`the line ${id} runs askew`);
      const leg = {x: Math.min(p.x, q.x), y: Math.min(p.y, q.y), w: Math.abs(p.x - q.x), h: Math.abs(p.y - q.y)};
      for (const [k, box] of pos) if (k !== `turn:${id}` && !through.has(k) && !apart(leg, box)) say(`the line ${id} crosses ${k}`);
    }
  }
  // every word stands in its box
  const wide = {
    title: r => r.opens + size("title", r.text), doc: r => size("doc", r.text), name: r => (r.x || 0) + size("name", r.text),
    open: r => 82 + size("small", `${r.used} of ${r.of} used from outside`), kinds: r => Math.max(...r.chips.map(c => c.x + c.w)),
  };
  for (const [k, card] of cards) for (const r of card.rows || []) {
    if (wide[r.kind](r) > pos.get(k).w - 2 * CARD.pad + near || r.y + r.h > pos.get(k).h) say(`the words of ${k} run out of it: ${JSON.stringify(r)}`);
  }
  return [...new Set(out)];
}
process.stdout.write(JSON.stringify({laid, opened, faults}));
