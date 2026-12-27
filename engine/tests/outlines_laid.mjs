// The outline as the page lays it out, held to what its picture says: `node outlines_laid.mjs PLAN_JS ELK_JS ASKED_JSON` reads a
// list of programs, each the page's data and the views it is asked for, lays out each view and every view with one more of its
// blocks opened, and with one in it and one beside it opened too (`outlineLaid` in `viewer/plan.js`, by the layout engine the page
// has and in the way the page asks it), and each view in a narrow window and as one of many blocks, and prints how many it laid out
// and what it found broken. Of each view it lays the blocks out beside one another too, closed and opened, and of programs made
// at random; and of each block that opens it puts a group in it, and holds the picture around it to what it was. A view may have groups.
// `engine/tests/outlines.rs` holds that to be nothing.
import fs from "node:fs";
import {createRequire} from "node:module";
import {limited} from "./outlines_end.mjs";

const [planJs, elkJs, askedJson] = process.argv.slice(2);
const elk = new (createRequire(import.meta.url)(elkJs))();
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, CUT, REST, outlineLaid, CARD, askedAs, withinOutline, outlinePlace, standOn, startsOn, READABLE, takeView, codeOf};";
// the page measures its letters; here each is as wide as the widest of its kind of text
const size = (role, text) => text.length * ({title: 9, name: 7.2, chip: 6.6, link: 6.6}[role] || 6);
const WIDE = {w: 1380, h: 620}, NARROW = {w: 580, h: 540};

const faults = [];
let laid = 0, opened = 0, beside = 0, outside = 0, emptied = 0;
const opening = ids => ({parts: ids.filter(id => id.startsWith("part:")).map(id => id.slice(5)), units: ids.filter(id => !id.startsWith("part:"))});
const programs = JSON.parse(fs.readFileSync(askedJson, "utf8"));
const laysOut = async ({name, data, views}) => {
  const M = limited(new Function("D", "window", model)(data, {}), name), glance = M.CUT.glance;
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
    M.takeView({outline: true, part: view.part, focus: view.focus, beside: view.beside, groups: view.groups, open: opening(open)});
    M.CUT.glance = many;
    laid++;
    const P = await M.outlineLaid(size, lay, room), said = `${name} ${JSON.stringify({part: view.part, focus: view.focus, beside: view.beside, groups: view.groups})} open ${open.join(", ") || "none"} in ${room.w} by ${room.h}${many === glance ? "" : ` with ${many} at a glance`}`;
    faults.push(...[...broken(P, M.CARD, many), ...(P.O.place.beside ? inColumns(P, M) : [])].map(why => `${said}: ${why}`));
    if (![P.w, P.h, ...[...P.pos.values()].flatMap(q => [q.x, q.y, q.w, q.h])].every(Number.isFinite)) faults.push(`${said}: it is ${P.w} by ${P.h}, with ${[...P.pos].map(([k, q]) => `${k} ${q.w} by ${q.h}`)}`);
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
  const drawn = P => JSON.stringify([[...P.pos], [...P.runs]]);
  const placed = view => { M.takeView({outline: true, part: view.part, focus: view.focus, groups: view.groups}); return M.outlinePlace().blocks; };
  // the blocks `ids` beside one another: the columns are the same in whatever order they are asked for, and one that opens keeps its
  // place in the row and leaves every other as wide as it was; every one of them opened, and what stands in them
  const columns = async (several, groups) => {
    // two that hold the same code are one, a part and the one block in it
    const ids = [...new Map(several.map(id => [M.codeOf(id).join(), id])).values()];
    if (ids.length < 2) return;
    beside++;
    const view = {focus: ids.map(M.askedAs), beside: true, groups}, closed = await draw(view, []), opens = P => [...P.O.blocks.values()].filter(b => b.opens).map(b => b.id);
    if (!closed.O.place.beside) return faults.push(`${closed.said}: several blocks do not stand beside one another`);
    if (drawn(await draw({...view, focus: [...view.focus].reverse()}, [])) !== drawn(closed)) faults.push(`${closed.said}: asked for in another order the picture is another`);
    await draw(view, opens(closed), WIDE, 1);
    // where the whole row would be too small to read, the page stands on its first column at the size its names are read, and the row
    // runs on to the right, whichever columns the view has open
    for (const P of [closed, await draw(view, opens(closed))]) {
      const win = {x: 30, y: 120, w: 940, h: 640}, whole = {x: 0, y: -60, w: P.w, h: P.h + 60}, {k, x, y} = M.standOn(win, whole, M.startsOn(P.O, P.pos, whole)), first = P.pos.get(P.stands.get("").rows[0][0]);
      if (k < M.READABLE - 1e-9 || (P.w * k > win.w && Math.abs(first.x * k + x - win.x) > 1) || (first.h * k > win.h && Math.abs(whole.y * k + y - win.y) > 1)) faults.push(`${P.said}: the page stands at ${k}, its first column at ${first.x * k + x}`);
    }
    // the same names as one place stand in layers, as those of a folder do; a program made at random is asked for its columns alone
    if (!name.startsWith("random") && (await draw({focus: view.focus, groups}, [])).O.place.beside) faults.push(`${closed.said}: one place stands beside itself`);
    let open = [], P = closed;
    for (const id of opens(closed)) {
      const Q = await draw(view, open = [...open, id]);
      kept(P, Q);
      for (const k of P.stands.get("").rows[0]) if (Q.O.frames.get(k)?.id !== id && P.pos.get(k).w !== Q.pos.get(k).w) faults.push(`${Q.said}: ${k} is ${Q.pos.get(k).w} wide and was ${P.pos.get(k).w}`);
      P = Q;
    }
    // and what stands in them, twice
    for (let deeper = opens(P).slice(0, 4), depth = 0; deeper.length && depth < 2; depth++, deeper = opens(P).slice(0, 4)) { const Q = await draw(view, open = [...open, ...deeper]); kept(P, Q); P = Q; }
  };
  for (const view of views) {
    // all the blocks of the place; and one of them beside what stands in the next, and beside what stands in itself, but for the own code
    // of a module, which beside other blocks goes by the name of the module
    const ids = placed(view), first = id => [...M.withinOutline(id)].filter(k => M.askedAs(k) !== M.askedAs(id) && !M.CUT.bare.has(k) && !M.CUT.tests.has(k)).at(-1);
    await columns(ids.slice(0, 18), view.groups);
    if (ids.length > 1 && first(ids[1])) await columns([ids[0], first(ids[1])], view.groups);
    const holds = ids.find(id => first(id));
    if (holds) await columns([...ids.slice(0, 3).filter(id => id !== holds), holds, first(holds)], view.groups);
    if (name.startsWith("random")) continue;
    const closed = await draw(view, []);
    // outside a block that holds all of a group's code the picture is what it was: the same boxes, with the same words, in the same places
    const inner = b => [...M.withinOutline(b.id)].filter(k => k !== b.id && !M.CUT.bare.has(k)), wide = [...closed.O.blocks.values()].filter(b => b.opens && !b.id.startsWith("part:") && inner(b).length > 2);
    for (const b of view.groups ? [] : wide.slice(0, 1)) {
      const within = inner(b), [one, other] = [within[0], within.at(-1)];
      const P = await draw({...view, groups: [{name: "Runs", holds: [one, other]}]}, []), of = Q => JSON.stringify([[...Q.pos], [...Q.runs], [...Q.cards]]);
      outside++;
      if (of(P) !== of(closed)) faults.push(`${P.said}: with a group in ${b.id} the picture around it is another`);
    }
    // a place of which a group elsewhere has all is a picture without blocks, and has a size
    M.takeView({outline: true, part: view.part, focus: view.focus});
    const all = b => (M.CUT.inside[b.id] || []).filter(k => k !== b.id), full = view.groups ? null : wide.find(b => all(b).length), away = full && [...closed.O.blocks.values()].find(b => b.id && b !== full && !b.rest && !b.id.startsWith(full.id));
    if (away) {
      const P = await draw({focus: [full.id], groups: [{name: "Runs", holds: [...all(full), away.id]}]}, []);
      emptied += [...P.O.blocks.values()].every(b => b.rest);
    }
    M.takeView({outline: true, part: view.part, focus: view.focus});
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
      const both = await draw(view, [b.id, beside.id]);
      kept(once, both);
      answers.clear();
      if (drawn(await draw(view, [b.id, beside.id])) !== drawn(both)) faults.push(`${both.said}: an address opens on another picture`);
    }
  }
};
// the engine answers after a wait, so the programs wait beside one another, each for one graph at a time
const left = [...programs, ...random(programs[0].data)];
await Promise.all(Array.from({length: 8}, async () => { while (left.length) await laysOut(left.shift()); }));

// What a row of columns and a list say by where a thing stands: what uses stands before what it uses, and only a line of a cycle
// runs back; a list is as wide as a card and its lanes, or as what is opened in it and its lanes; and two lines run along one
// another only on the way out of one block or into one, beside a list only into one
function inColumns({O, pos, runs, links, stands}, {CARD, REST}) {
  const out = [], say = why => out.push(why), near = 1;
  for (const F of O.frames.values()) {
    const line = stands.get(F.key).rows.flat(), nth = new Map(line.map((k, i) => [k, i])), among = F.lines.filter(L => L.from !== REST && L.to !== REST);
    for (const L of among) if (!L.round && nth.get(L.from) > nth.get(L.to)) say(`${L.from} uses ${L.to} and stands after it`);
    for (const c of F.cycles) {
      const places = c.blocks.map(k => nth.get(k)).sort((a, b) => a - b), net = k => c.links.reduce((n, L) => n + (L.from === k ? L.uses : 0) - (L.to === k ? L.uses : 0), 0);
      if (places.at(-1) - places[0] !== places.length - 1) say(`the blocks ${c.blocks} use one another and stand at ${places}`);
      for (let i = places[0]; i < places.at(-1); i++) if (net(line[i]) < net(line[i + 1])) say(`${line[i]} stands before ${line[i + 1]}, which uses more of the others`);
    }
    if (!F.key) continue;
    // the lanes at each side of the cards, by the lines that run in them
    const {x, w} = pos.get(line[0]), at = side => new Set(among.map(L => runs.get(`${L.from}>${L.to}`)).filter(pts => pts.length > 2 && (side < 0 ? pts[1].x < x : pts[1].x > x + w)).map(pts => Math.round(pts[1].x)));
    const [left, right] = [at(-1).size, at(1).size], widest = Math.max(CARD.w, ...line.filter(k => O.frames.has(k)).map(k => width(O, k, stands, runs, pos, CARD)));
    if (Math.max(left, right) > line.length) say(`\`${F.key}\` holds ${line.length} blocks and has ${left} and ${right} lanes`);
    if (pos.get(F.key).w < widest + 36 + 7 * (left + right) - near) say(`\`${F.key}\` is ${pos.get(F.key).w} wide for ${left + right} lanes`);
    if (!O.frames.get(F.parent)?.key && Math.abs(pos.get(F.key).w - (widest + 36 + 7 * (left + right))) > near) say(`\`${F.key}\` is ${pos.get(F.key).w} wide for cards of ${widest} and ${left + right} lanes`);
    for (const k of line) if (pos.get(k).x !== x || pos.get(k).w !== w) say(`${k} stands at ${pos.get(k).x}, ${pos.get(k).w} wide, in a list of ${w}`);
  }
  const legs = [...links].flatMap(([id, {line: L}]) => runs.get(id).slice(1).map((q, i) => ({L, down: Math.abs(q.x - runs.get(id)[i].x) < near, p: runs.get(id)[i], q})));
  const list = L => O.frames.get((O.blocks.get(L.from) || O.frames.get(L.from)).parent).key;
  for (const [i, a] of legs.entries()) for (const b of legs.slice(0, i)) {
    if (a.L === b.L || a.down !== b.down || a.L.to === b.L.to) continue;
    const [u, v] = a.down ? ["x", "y"] : ["y", "x"], over = Math.min(Math.max(a.p[v], a.q[v]), Math.max(b.p[v], b.q[v])) - Math.max(Math.min(a.p[v], a.q[v]), Math.min(b.p[v], b.q[v]));
    if (Math.abs(a.p[u] - b.p[u]) <= near && over > near && (a.L.from !== b.L.from || (a.down && list(a.L)))) say(`the lines ${a.L.from} to ${a.L.to} and ${b.L.from} to ${b.L.to} run over one another`);
  }
  return out;
}
// how wide the list of the opened block `k` is by its cards and its lanes alone
function width(O, k, stands, runs, pos, CARD) {
  const F = O.frames.get(k), line = stands.get(k).rows.flat(), {x, w} = pos.get(line[0]), lanes = new Set(F.lines.map(L => runs.get(`${L.from}>${L.to}`)).filter(pts => pts.length > 2).map(pts => Math.round(pts[1].x)));
  return Math.max(CARD.w, ...line.filter(k => O.frames.has(k)).map(k => width(O, k, stands, runs, pos, CARD))) + 36 + 7 * lanes.size;
}

// Programs made at random, each the finest cut of one (`outline::cut::Cut`) in the data of another: packages, the modules in them and
// the classes in those, using one another in any direction, sparse and dense, and a name longer than a card
function random(data) {
  let seed = 11;
  const upTo = n => { seed = (seed * 48271) % 2147483647; return seed % n; }, some = n => Array.from({length: n}, (_, i) => i);
  return some(60).map(nth => {
    const inside = {}, pieces = [], top = some(2 + upTo(5)).map(p => `p${p}${p === 1 ? "_of_a_name_that_is_longer_than_a_card_is_wide_and_then_some" : ""}`);
    for (const p of top) {
      inside[p] = some(1 + upTo(nth % 7 ? 6 : 20)).map(m => `${p}.m${m}`);
      for (const m of inside[p]) {
        const classes = some(upTo(4)).map(c => `${m}.C${c}`);
        if (classes.length) inside[m] = [...classes, `${m}$`];
        for (const id of classes.length ? inside[m] : [m]) pieces.push({id, functions: upTo(4)});
      }
    }
    const pairs = new Map(some(upTo(pieces.length * (nth % 3 ? 2 : 6)) + 1).map(() => [upTo(pieces.length), upTo(pieces.length)]).filter(([a, b]) => a !== b && (nth % 2 || a < b)).map(([a, b]) => [`${a}>${b}`, [a, b]]));
    const uses = [...pairs.values()].map(([from, to], i) => ({from, to, names: [[0, 1 + upTo(9), 0]], telling: [i, 0, 0, 1]}));
    return {name: `random ${nth}`, data: {...data, outline: {pieces, uses, runs: [], names: [{said: "used", at: 0}], top, inside, parts: {}, tests: [], bare: [], glance: 15}}, views: [{}, ...(nth % 7 ? [] : top.map(p => ({focus: [p]})))]};
  });
}

function broken({O, pos, runs, cards, links, stands, w}, CARD, glance) {
  const out = [], say = why => out.push(why), near = 1;
  const inside = (a, b) => a.x >= b.x - near && a.y >= b.y - near && a.x + a.w <= b.x + b.w + near && a.y + a.h <= b.y + b.h + near;
  const apart = (a, b) => a.x + a.w <= b.x + near || b.x + b.w <= a.x + near || a.y + a.h <= b.y + near || b.y + b.h <= a.y + near;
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
    // what stands in the grid has no line of its frame, and what has none stands there
    const tied = new Set(F.lines.flatMap(L => [L.from, L.to]));
    if (!O.place.beside) for (const k of F.held) if (tied.has(k) !== rows.flat().includes(k)) say(`${k} ${tied.has(k) ? "has a line" : "has no line"} and stands in the ${rows.flat().includes(k) ? "rows" : "grid"} of \`${F.key}\``);
    // a card among many blocks is a name; among few it says at the least what the block is for
    for (const k of F.held) if (O.blocks.has(k) && (cards.get(k).rows.length > 1) !== (F.held.length <= glance)) say(`${k} is one of ${F.held.length} blocks and says ${cards.get(k).rows.length} things`);
  }
  // the picture is as wide as what stands in it
  for (const q of [...pos.values(), ...[...runs.values()].flat()]) if (q.x < -near || q.x + (q.w || 0) > w + near) say(`something stands at ${q.x} in a picture ${w} wide`);
  // each line of a frame is in the picture, and no other is; between two rows it runs down, from the one block to the other, and
  // crosses no other block, no title, no words of another line and no border of an opened block; and it goes no way twice
  const drawn = [...O.frames.values()].flatMap(F => F.lines.map(L => `${L.from}>${L.to}`));
  // the link that runs against the order says in the layers which use it is, and no other line has words
  if (!O.place.beside) for (const [id, {line, text}] of links) if ((text || []).join(" ") !== (line.against && ![line.from, line.to].some(k => k.startsWith("group:")) ? `${line.telling.user} → ${line.telling.used}` : "")) say(`the line ${id} has the words ${text}`);
  if (JSON.stringify([...links.keys()].sort()) !== JSON.stringify(drawn.sort())) say(`the picture has the lines ${[...links.keys()]} for ${drawn}`);
  const around = k => { const out = new Set(); for (let f = (O.blocks.get(k) || O.frames.get(k))?.parent; f; f = O.frames.get(f).parent) out.add(f); return out; };
  for (const [id, {line, a, b}] of links) {
    const pts = runs.get(id), from = pos.get(a), to = pos.get(b), through = around(a), legs = [];
    const on = (q, box, y) => q.x >= box.x - near && q.x <= box.x + box.w + near && Math.abs(q.y - y) <= near, beside = (q, box) => q.y > box.y && q.y < box.y + box.h && Math.min(Math.abs(q.x - box.x), Math.abs(q.x - box.x - box.w)) <= near;
    if (!on(pts[0], from, from.y + from.h) && !(O.place.beside && beside(pts[0], from))) say(`the line ${id} does not leave ${a}`);
    if (!on(pts.at(-1), to, line.round && !O.place.beside ? to.y + to.h : to.y) && !(O.place.beside && beside(pts.at(-1), to))) say(`the line ${id} does not reach ${b}`);
    // of a row of columns the lines run above them, and to the right (`inColumns`)
    if (!line.round && !(O.place.beside && around(a).size === 0) && pts.some((q, i) => i && q.y < pts[i - 1].y - near)) say(`the line ${id} runs up`);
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
    title: r => r.opens + size("title", r.text) + (r.open ? size("open", r.open.text) + (r.open.bar === null ? 0 : CARD.bar + 8) : 0), doc: r => size("doc", r.text), holds: r => size("doc", r.text), without: r => size("doc", r.text), rest: r => size("rest", r.text),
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
process.stdout.write(JSON.stringify({laid, opened, beside, outside, emptied, faults}));
