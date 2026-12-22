// The outline as the page lays it out, held to what its picture says: `node outlines_laid.mjs PLAN_JS ELK_JS ASKED_JSON` reads a
// list of programs, each the page's data and the views it is asked for, lays out each view and every view with one more of its
// blocks opened, and with one in it and one beside it opened too (`outlineLaid` in `viewer/plan.js`, by the layout engine the page
// has and in the way the page asks it), and each view in a narrow window and as one of many blocks, and prints how many it laid out
// and what it found broken. `engine/tests/outlines.rs` holds that to be nothing.
import fs from "node:fs";
import {createRequire} from "node:module";

const [planJs, elkJs, askedJson] = process.argv.slice(2);
const elk = new (createRequire(import.meta.url)(elkJs))();
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, CUT, outlineLaid, CARD};";
// the page measures its letters; here each is as wide as the widest of its kind of text
const size = (role, text) => text.length * ({title: 9, name: 7.2, chip: 6.6, link: 6.6}[role] || 6);
const WIDE = {w: 1380, h: 620}, NARROW = {w: 580, h: 540};

const faults = [];
let laid = 0, opened = 0;
const opening = ids => ({parts: ids.filter(id => id.startsWith("part:")).map(id => id.slice(5)), units: ids.filter(id => !id.startsWith("part:"))});
for (const {name, data, views} of JSON.parse(fs.readFileSync(askedJson, "utf8"))) {
  const M = new Function("D", "window", model)(data, {}), glance = M.CUT.glance;
  // the layouts as the page does them (`laidOut`): one graph at a time, and one answer for one graph, which it keeps. A graph it
  // has an answer for asks for no layout
  const answers = new Map();
  let running = false;
  const lay = graph => {
    const key = JSON.stringify(graph);
    if (answers.has(key)) return answers.get(key);
    if (running) faults.push(`${name}: a layout is asked for while another runs`);
    running = true;
    const done = elk.layout(graph).finally(() => { running = false; });
    answers.set(key, done);
    return done;
  };
  const draw = async (view, open, room = WIDE, many = glance) => {
    Object.assign(M.V, {route: null, kind: null, part: view.part || null, focus: new Set(view.focus || []), tests: false});
    for (const k of Object.keys(M.V.open)) M.V.open[k] = new Set(opening(open)[k] || []);
    M.CUT.glance = many;
    laid++;
    const P = await M.outlineLaid(size, lay, room), said = `${name} ${JSON.stringify(view)} open ${open.join(", ") || "none"} in ${room.w} by ${room.h}${many === glance ? "" : ` with ${many} at a glance`}`;
    faults.push(...broken(P, M.CARD, many).map(why => `${said}: ${why}`));
    return {...P, said};
  };
  // what is not opened keeps its row and its place in it, in every frame there was
  const kept = (P, Q) => {
    for (const [k, {rows, grid}] of P.stands) for (const row of [...rows, ...(grid?.rows || [])]) {
      const order = L => [...row].sort((x, y) => L.pos.get(x).x - L.pos.get(y).x).join(" ");
      if (order(P) !== order(Q)) faults.push(`${Q.said}: in \`${k}\` the order ${order(P)} became ${order(Q)}`);
      if (JSON.stringify(P.stands.get(k)) !== JSON.stringify(Q.stands.get(k))) faults.push(`${Q.said}: \`${k}\` stands in ${JSON.stringify(Q.stands.get(k))} and stood in ${JSON.stringify(P.stands.get(k))}`);
    }
  };
  for (const view of views) {
    const closed = await draw(view, []);
    await draw(view, [], NARROW);
    await draw(view, [], WIDE, 1);
    for (const b of closed.O.blocks.values()) {
      if (!b.opens) continue;
      opened++;
      const once = await draw(view, [b.id]), next = [...once.O.blocks.values()].find(c => c.opens);
      kept(closed, once);
      if (next) kept(once, await draw(view, [b.id, next.id]));
      // and with a block beside it: each stands as it did when it was opened alone, and the picture is the one an address opens
      // on, in a page that has laid out nothing yet
      const beside = [...closed.O.blocks.values()].find(c => c.opens && c.parent === b.parent && c.id < b.id);
      if (!beside) continue;
      const both = await draw(view, [b.id, beside.id]), drawn = P => JSON.stringify([[...P.pos], [...P.runs]]);
      kept(once, both);
      answers.clear();
      if (drawn(await draw(view, [b.id, beside.id])) !== drawn(both)) faults.push(`${both.said}: an address opens on another picture`);
    }
  }
}

function broken({O, pos, runs, cards, links, stands, w}, CARD, glance) {
  const out = [], say = why => out.push(why), near = 1;
  const inside = (a, b) => a.x >= b.x - near && a.y >= b.y - near && a.x + a.w <= b.x + b.w + near && a.y + a.h <= b.y + b.h + near;
  const apart = (a, b) => a.x + a.w <= b.x + near || b.x + b.w <= a.x + near || a.y + a.h <= b.y + near || b.y + b.h <= a.y + near;
  // the blocks a line of the frame `f` touches
  const own = (k, f) => { while (k && (O.blocks.get(k) || O.frames.get(k))?.parent !== f) k = (O.blocks.get(k) || O.frames.get(k))?.parent; return k; };
  for (const F of O.frames.values()) {
    const {rows, grid} = stands.get(F.key), all = [...rows, ...(grid?.rows || [])];
    // each block of a frame stands in it once, in its frame, and no two boxes on one another
    if (JSON.stringify(all.flat().sort()) !== JSON.stringify([...F.held].sort())) say(`\`${F.key}\` holds ${F.held} and draws ${all.flat()}`);
    const boxes = [...all.flat(), ...(F.key ? [`title:${F.key}`] : [...pos.keys()].filter(k => k.startsWith("rest:")))];
    for (const [i, k] of boxes.entries()) {
      if (F.key && !inside(pos.get(k), pos.get(F.key))) say(`${k} runs out of ${F.key}`);
      for (const other of boxes.slice(0, i)) if (!apart(pos.get(k), pos.get(other))) say(`${k} stands on ${other}`);
    }
    // its rows stand one below another, each on one height, and those of the grid likewise
    for (const lines of [rows, grid?.rows || []]) {
      let under = -Infinity;
      for (const row of lines) {
        const tops = row.map(k => pos.get(k).y);
        if (Math.max(...tops) - Math.min(...tops) > near) say(`the row ${row.join(", ")} stands on several heights`);
        if (Math.min(...tops) < under) say(`the row ${row.join(", ")} stands beside the one above it`);
        under = Math.max(...row.map(k => pos.get(k).y + pos.get(k).h));
      }
    }
    // what stands in the grid has no line, and what has none stands there
    const tied = new Set(O.lines.flatMap(L => { const [a, b] = [own(L.from, F.key), own(L.to, F.key)]; return a === b ? [] : [a, b]; }));
    for (const k of F.held) if (tied.has(k) !== rows.flat().includes(k)) say(`${k} ${tied.has(k) ? "has a line" : "has no line"} and stands in the ${rows.flat().includes(k) ? "rows" : "grid"} of \`${F.key}\``);
    // a card among many blocks is a name; among few it says at the least what the block is for
    for (const k of F.held) if (O.blocks.has(k) && (cards.get(k).rows.length > 1) !== (F.held.length <= glance)) say(`${k} is one of ${F.held.length} blocks and says ${cards.get(k).rows.length} things`);
  }
  // the picture is as wide as what stands in it
  for (const q of [...pos.values(), ...[...runs.values()].flat()]) if (q.x < -near || q.x + (q.w || 0) > w + near) say(`something stands at ${q.x} in a picture ${w} wide`);
  // a line between two rows runs down, from the one block to the other, and crosses no other block, no title and no words of
  // another line, and no opened block it neither leaves nor enters; and it goes no way twice
  const around = k => { const out = new Set(); for (let f = (O.blocks.get(k) || O.frames.get(k))?.parent; f; f = O.frames.get(f).parent) out.add(f); return out; };
  for (const [id, {line, a, b}] of links) {
    const pts = runs.get(id), from = pos.get(a), to = pos.get(b), through = new Set([...around(a), ...around(b)]), legs = [];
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
      const along = (c, d) => Math.min(c.x + c.w, d.x + d.w) - Math.max(c.x, d.x), down = (c, d) => Math.min(c.y + c.h, d.y + d.h) - Math.max(c.y, d.y);
      if (legs.some(l => (leg.w > leg.h) === (l.w > l.h) && (leg.w > leg.h ? Math.abs(leg.y - l.y) <= near && along(leg, l) > near : Math.abs(leg.x - l.x) <= near && down(leg, l) > near))) say(`the line ${id} goes back the way it came`);
      legs.push(leg);
    }
  }
  // every word stands in its box
  const wide = {
    title: r => r.opens + size("title", r.text) + (r.open ? size("open", r.open.text) + (r.open.bar === null ? 0 : CARD.bar + 8) : 0), doc: r => size("doc", r.text), rest: r => size("rest", r.text),
    name: r => (r.x || 0) + size("name", r.text), kinds: r => Math.max(...r.chips.map(c => c.x + (c.text ? CARD.chip + size(c.role, c.text) : CARD.sign))),
  };
  for (const [k, card] of cards) {
    let under = 0;
    for (const r of card.rows || []) {
      if (wide[r.kind](r) > pos.get(k).w - 2 * CARD.pad + near || r.y + r.h > pos.get(k).h) say(`the words of ${k} run out of it: ${JSON.stringify(r)}`);
      if (r.y < under && !card.rest) say(`the words of ${k} stand on one another: ${JSON.stringify(r)}`);
      under = r.y + r.h;
      const chips = r.chips || [];
      if (chips.some((c, i) => i && c.x < chips[i - 1].x + (chips[i - 1].text ? CARD.chip + size(chips[i - 1].role, chips[i - 1].text) : CARD.sign))) say(`the signs of ${k} stand on one another: ${JSON.stringify(chips)}`);
    }
  }
  return [...new Set(out)];
}
process.stdout.write(JSON.stringify({laid, opened, faults}));
