// What an outline does and says as a person uses it, held to what the picture and the uses are: `node outlines_held.mjs PLAN_JS
// ASKED_JSON` reads a list of programs, each the page's data and the views it is asked for, reaches from each view the views a
// person comes to by opening one block after another, asks the laws of each and prints how many views it asked and what it found
// broken. A program may come with `groupings` too, each a list of groups, and the places it is then asked at. `engine/tests/outlines.rs`
// holds what is broken to be nothing, law by law.
import fs from "node:fs";
import {limited} from "./outlines_end.mjs";

const [planJs, askedJson] = process.argv.slice(2);
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {titleOf, takenOn, groupsSaid, putInFocus, keepOpenIn, plan, turned, V, CUT, REST, idStandsIn, outlinePlace, focusBlocks, focusNames, blocksNamed, letGo, outlineOf, drawnAs, addressed, viewSaid, openOutline, closeOutline, outlineOpen, lastOpened, rowsOf, frameStands, drawnIn, lineWidth, orderSaid, outlineSays, cardOf, restCard, openSaid, usedSaid, CARD, linesOf, outlineHome, codeOf, cardAt, standOn, standWithin, standAfter, intoSight, READABLE, standsFor, linesAt, lineId, endsOf, inLine, askedAs, withinOutline, UNITS, blockAsked, viewData, drawnData, takeView, blockNames, blocksCalled, blockFrom, blockAround, byId, signed, signatureSaid, short, warns, takenSaid, groupsAway, groupsStand, saysUnder, standsAt};";
const size = (role, text) => text.length * ({title: 9, name: 7.2, chip: 6.6, link: 6.6}[role] || 6);
const faults = {};
const say = (law, why) => (faults[law] ||= []).push(why);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
let asked = 0, closed = 0;

for (const {name, data, views, groupings = []} of JSON.parse(fs.readFileSync(askedJson, "utf8"))) {
  const M = limited(new Function("D", "window", model)(data, {}), name);
  const {V, REST} = M, start = view => M.takeView({...view, outline: true});
  const state = () => ["parts", "units"].map(k => [...V.open[k]].sort()), frames = O => [...O.frames.keys()].sort();
  // a class and a function are blocks a person puts in focus too, though the engine opens none
  const definitions = ["class", "function"].flatMap(kind => data.nodes.filter(n => n.kind === kind && M.CUT.known.has(n.id)).slice(0, 4)).map(n => ({focus: [M.askedAs(n.id)]}));
  // and the blocks of a place, alone and with what stands in one of them, as one place and beside one another
  const besides = views.flatMap(view => {
    start(view);
    const ids = M.outlinePlace().blocks.slice(0, 5), inner = ids.flatMap(id => [...M.withinOutline(id)].filter(k => k !== id && !M.CUT.bare.has(k))).at(-1);
    return [ids, [...ids.slice(0, 2), inner]].map(ids => [...new Set(ids.filter(Boolean).map(M.blockFrom))]).filter(ids => ids.length > 1).map(ids => ({focus: ids.map(id => (data.nodes.some(n => n.id === id && n.kind === "class") ? `cls:${id}` : id))})).flatMap(view => [view, {...view, beside: true}]);
  });
  // a package the picture passes through beside the part that holds it, which has no block of it to leave out
  const levels = new Set([...M.CUT.top, ...Object.values(M.CUT.inside).flat()]), passed = Object.keys(M.CUT.inside).filter(id => !levels.has(id));
  for (const id of passed) for (const part of Object.keys(M.CUT.parts)) if (M.CUT.inside[id].every(k => M.CUT.inside[part].includes(k))) besides.push({focus: [part, id], beside: true});
  // under a grouping, at places of it
  const grouped = groupings.flatMap(({groups, places}) => places.map(view => ({...view, groups})));
  for (const view of [...views, ...definitions, ...besides, ...grouped]) {
    start(view);
    const first = M.outlineOf(), alone = [...first.blocks.values()].filter(b => b.opens);
    // the views a person comes to: each block of the place opened, and then, from the first of them on, one block more
    const ways = [[], ...alone.map(b => [b.id])];
    for (let way = alone.length ? [alone[0].id] : null; way && way.length < 6;) {
      start(view);
      way.forEach(M.openOutline);
      const next = [...M.outlineOf().blocks.values()].filter(b => b.opens).at(-1);
      way = next ? [...way, next.id] : null;
      if (way) ways.push(way);
    }
    for (const way of ways) {
      asked++;
      start(view);
      way.forEach(M.openOutline);
      const O = M.outlineOf(), at = `${name} ${JSON.stringify(view)} open ${way.join(", ") || "none"}`, opened = state();
      turning(M, O, at, () => { start(view); way.forEach(M.openOutline); }, opened, state, frames);
      telling(M, O, at);
      standing(M, O, at);
      folding(M, O, first, at);
      inOrder(M, O, at);
      // one scale: a line between two blocks is as thick in every view of the place that has both
      if (O.most !== first.most) say("width", `${at}: the thickest line is ${O.most} and was ${first.most}`);
    }
  }
  const two = limited(new Function("D", "window", model)({...data, outline: null}, {}), name);
  for (const view of grouped) grouping(M, name, view, two);
  start({});
  if (views.length) saying(M, name, views, data);
  for (const view of besides) if (view.beside) keeping(M, name, view);
  naming(M, name, data);
  signing(M, name, data);
  for (const view of views) named(M, name, () => start(view));
  start({});
  called(M, name, data);
}

// Opening a block and closing it are each other's inverse, and a block closes with what is opened in it and nothing else,
// whatever was opened first
function turning({V, outlineOf, openOutline, closeOutline, lastOpened}, O, at, again, opened, state, frames) {
  for (const b of O.blocks.values()) if (b.opens) {
    openOutline(b.id);
    // the opened parts and the opened blocks are told apart in a view, and a block stands in a part
    if ((!b.id.startsWith("part:") || !V.open.units.size) && lastOpened(outlineOf()) !== b.key) say("last", `${at}: ${b.id} was opened last, and the page stands on ${lastOpened(outlineOf())}`);
    closeOutline(b.id);
    if (!same(state(), opened)) say("back", `${at}: ${b.id} opened and closed leaves ${JSON.stringify(state())} for ${JSON.stringify(opened)}`);
    again();
  }
  for (const F of O.frames.values()) {
    if (!F.key) continue;
    const within = k => { for (let f = O.frames.get(k); f; f = O.frames.get(f.parent)) if (f.key === F.key) return true; return false; };
    const left = [...O.frames.keys()].filter(k => !within(k)).sort();
    // what the view goes on having open: all it had, but for the blocks whose frames stood in the closed one
    const gone = new Set([...O.frames.values()].filter(f => f.key && within(f.key)).map(f => f.id));
    const open = [opened[0].filter(k => !gone.has(`part:${k}`)), opened[1].filter(k => !gone.has(k))];
    for (const order of [x => x, x => x.reverse()]) {
      again();
      for (const k of ["parts", "units"]) V.open[k] = new Set(order([...V.open[k]]));
      closeOutline(F.id);
      closed++;
      if (!same(state(), open)) say("closing", `${at}: with ${F.id} closed the view has ${JSON.stringify(state())} open for ${JSON.stringify(open)}`);
      const now = outlineOf();
      if (!same(frames(now), left)) say("closing", `${at}: with ${F.id} closed the frames are ${frames(now)} for ${left}`);
      if (!now.blocks.has(F.key)) say("closing", `${at}: ${F.id} is closed and is no block`);
    }
  }
  again();
}

// A frame is a function of what it holds: with a block opened or closed anywhere, every other frame has the blocks, the order and
// the lines it had. A line of a frame stands for the finer lines whose uses add up to its own, each of those under one line of the
// picture; and what pointing at a box shows is each line that starts or ends in it
function folding(M, O, first, at) {
  const of = F => F && [F.held, F.layers, F.cycles, F.lines, [...F.names]];
  for (const b of O.blocks.values()) if (b.opens) {
    M.openOutline(b.id);
    const open = M.outlineOf();
    M.closeOutline(b.id);
    if (!open.frames.has(b.key)) say("frames", `${at}: ${b.id} opened is no frame`);
    for (const [k, F] of O.frames) if (!same(of(F), of(open.frames.get(k)))) say("frames", `${at}: with ${b.id} opened \`${k}\` is another frame`);
  }
  if (!same(of(O.frames.get("")), of(first.frames.get("")))) say("frames", `${at}: the frame of the place is not the one it was`);
  // the one line of a cycle that has less in it than every other runs against the order, and no other line does
  for (const F of O.frames.values()) {
    const thinnest = F.cycles.flatMap(c => { const [a, b] = F.lines.filter(l => c.blocks.includes(l.from) && c.blocks.includes(l.to)).sort((x, y) => x.uses - y.uses); return b && b.uses > a.uses ? [M.lineId(a)] : []; });
    const against = F.lines.filter(l => l.against).map(M.lineId);
    if (!same(against.sort(), thinnest.sort())) say("frames", `${at}: in \`${F.key}\` ${against} run against the order, and the thinnest links are ${thinnest}`);
  }
  const under = new Map(O.lines.map(l => [M.lineId(l), 0]));
  for (const F of O.frames.values()) for (const L of F.lines) {
    const parts = M.standsFor(O, L), uses = parts.reduce((n, l) => n + l.uses, 0);
    if (uses !== L.uses) say("unfolds", `${at}: ${M.lineId(L)} has ${L.uses} uses and stands for lines of ${uses}`);
    if (parts.some(l => l.uses > L.uses)) say("unfolds", `${at}: ${M.lineId(L)} stands for a line of more uses`);
    for (const l of parts) under.set(M.lineId(l), under.get(M.lineId(l)) + 1);
    if (under.has(M.lineId(L)) && !same(parts, [O.lines.find(l => M.lineId(l) === M.lineId(L))])) say("unfolds", `${at}: ${M.lineId(L)} runs between two closed blocks and stands for ${parts.map(M.lineId)}`);
  }
  for (const [id, n] of under) if (n !== 1) say("unfolds", `${at}: ${id} stands under ${n} lines of the picture`);
  for (const k of [...O.blocks.keys(), ...O.frames.keys()].filter(k => k && k !== M.REST)) {
    const inside = x => { for (; x; x = (O.blocks.get(x) || O.frames.get(x))?.parent) if (x === k) return true; return false; };
    if (!same(M.linesAt(O, k), O.lines.filter(l => inside(l.from) || inside(l.to)))) say("unfolds", `${at}: pointing at ${k} shows ${M.linesAt(O, k).map(M.lineId)}`);
  }
  for (const [side, end] of [["rest:above", "from"], ["rest:below", "to"]]) if (!same(M.linesAt(O, side), O.lines.filter(l => l[end] === M.REST))) say("unfolds", `${at}: pointing at ${side} shows ${M.linesAt(O, side).map(M.lineId)}`);
}

// The blocks of a frame in one line, a row of columns or a list: each uses only what stands after it, but for the blocks of a cycle,
// which stand next to one another, first the one that uses the others most and is used by them least. It is a function of the blocks
// asked for, in whatever order they are, and of the frame, so it is the same whatever is opened in it. The blocks of a layer have no
// order either: those that use the others of the frame most and are used by them least stand first, a cycle as one
function inOrder({V, REST, inLine, outlineOf}, O, at) {
  for (const F of O.frames.values()) {
    const line = inLine(F), nth = new Map(line.map((k, i) => [k, i]));
    if (!same([...line].sort(), [...F.held].sort())) say("line", `${at}: \`${F.key}\` holds ${F.held} and stands as ${line}`);
    for (const L of F.lines) if (!L.round && L.from !== REST && L.to !== REST && nth.get(L.from) > nth.get(L.to)) say("line", `${at}: ${L.from} uses ${L.to} and stands after it`);
    for (const c of F.cycles) {
      const from = Math.min(...c.blocks.map(k => nth.get(k))), stand = line.slice(from, from + c.blocks.length), net = k => c.links.reduce((n, L) => n + (L.from === k ? L.uses : 0) - (L.to === k ? L.uses : 0), 0);
      if (!same([...stand].sort(), [...c.blocks].sort())) say("line", `${at}: ${c.blocks} use one another, and ${stand} stand next to one another`);
      if (stand.some((k, i) => i && net(k) > net(stand[i - 1]))) say("line", `${at}: of ${stand} one stands after another that uses less of them`);
    }
  }
  for (const F of O.frames.values()) {
    const nth = new Map(inLine(F).map((k, i) => [k, i])), one = k => F.cycles.find(c => c.blocks.includes(k))?.blocks || [k];
    const net = k => one(k).reduce((n, k) => n + F.lines.filter(L => L.from !== REST && L.to !== REST).reduce((n, L) => n + (L.from === k ? L.uses : 0) - (L.to === k ? L.uses : 0), 0), 0);
    for (const [i, layer] of F.layers.entries()) {
      for (const a of layer) for (const b of layer) if (net(a) > net(b) && nth.get(a) > nth.get(b)) say("line", `${at}: of one layer ${b} stands before ${a}, which uses more of the others`);
      for (const a of layer) for (const b of F.layers[i + 1] || []) if (nth.get(a) > nth.get(b)) say("line", `${at}: ${b} stands a layer below ${a}, and before it`);
    }
  }
  const asked = [...V.focus], row = O => inLine(O.frames.get("")), held = row(O);
  V.focus = new Set([...asked].reverse());
  if (!same(row(outlineOf()), held)) say("line", `${at}: asked for in another order the blocks stand as ${row(outlineOf())} for ${held}`);
  V.focus = new Set(asked);
}

// What the picture says in words is what its lines say
function telling(M, O, at) {
  const {REST, CUT, CARD} = M, inner = [...O.blocks.values()].filter(b => !b.rest);
  // what holds of the order in each frame, from its lines alone: whether it has any, which of its blocks use one another round, and
  // whether there is an order among them, which there is not where they are all of one cycle
  const orders = [...O.frames.values()].map(F => {
    const uses = F.lines.filter(l => l.from !== REST && l.to !== REST).map(l => [l.from, l.to]), reach = new Map(F.held.map(k => [k, new Set()]));
    for (let grew = true; grew;) { grew = false; for (const [a, b] of uses) for (const k of [b, ...reach.get(b)]) if (!reach.get(a).has(k)) { reach.get(a).add(k); grew = true; } }
    return {lines: uses.length, round: F.held.filter(k => reach.get(k).has(k)).length, ordered: uses.length > 0 && !F.held.every(k => reach.get(k).size === F.held.length)};
  });
  const {beside} = O.place, [place, ...opened] = orders, rounds = orders.reduce((n, F) => n + F.round, 0), said = M.orderSaid(O), wrong = why => say("order", `${at}: ${why}, and it says "${said}"`);
  // below, in the rows of a frame and in a list; to the right, in a row of columns
  if (/what stands below/.test(said) !== (beside ? opened : orders).some(F => F.ordered)) wrong(`of ${JSON.stringify(orders)}`);
  if (/to its right/.test(said) !== (beside && place.ordered)) wrong(`${beside ? "the columns have" : "there are no columns, or they have"} lines ${place.lines}`);
  if (/use one another/.test(said) !== !!rounds) wrong(`${rounds} blocks use one another round`);
  if (/else /.test(said) !== (!!rounds && /each uses only/.test(said))) wrong(`${rounds} blocks use one another round`);
  if (/follows no use/.test(said) !== (inner.length > 1 && !(beside ? [place] : orders).some(F => F.lines))) wrong(`there are ${orders.map(F => F.lines)} lines`);
  // a block that is shown without what it holds, since that is a block of its own, says so; the own code of a package's module does not
  // where that module is what is opened, since there it stands beside what is written in the module and holds none of it. What stands in
  // what is said by the ids, but where groups change it
  const inside = (k, b) => k !== b && (M.withinOutline(b).has(k) || (!M.V.groups && M.codeOf(b).some(h => M.idStandsIn(k, h)))), top = O.frames.get("").names, without = M.outlineSays(O).filter(t => / is shown without /.test(t));
  const isOpened = b => b.endsWith("$") && M.V.focus.size < 2 && !!CUT.inside[b]?.includes(b) && O.place.blocks.every(k => CUT.inside[b].includes(k));
  // each name it is said to be without, or in how many more there are
  const tells = (said, names) => { const [, shown, more = 0] = said.match(/^(.*?)(?: and (\d+) more)?$/), told = more ? shown.split(", ") : shown.split(/, | and /); return told.length + Number(more) === names.length && told.every(t => names.includes(t)); };
  const taken = without.map(t => t.match(/^(.*?) is shown without (.*), which stands? in (.*)$/)).filter(Boolean);
  for (const b of O.place.blocks) {
    const apart = isOpened(b) ? [] : O.place.blocks.filter(k => inside(k, b)), out = apart.filter(k => !apart.some(a => inside(k, a))), told = without.map(t => t.match(/^(.*?) is shown without (.*), which (stands? beside it|(is a|are) blocks? of (its|their) own)$/)).filter(m => m?.[1] === top.get(b));
    if (told.length !== (out.length ? 1 : 0) || (out.length && !tells(told[0][2], out.map(k => top.get(k))))) say("order", `${at}: ${out} of ${b} stand apart, and it says ${JSON.stringify(without)}`);
  }
  // and what groups took from an opened block, or from the place, one sentence for each group it stands in now
  const took = [...O.frames.values()].flatMap(F => [...new Set(F.without.map(t => t.group))].map(group => ({F, group, names: F.without.filter(t => t.group === group).map(t => t.name)})));
  const says = ({F, group, names}) => taken.some(([, of, said, by]) => by === group && (!F.key || of === O.frames.get(F.parent).names.get(F.id)) && tells(said, names));
  if (taken.length !== took.length || !took.every(says)) say("marks", `${at}: groups took ${JSON.stringify(took.map(({F, group, names}) => [F.id, group, names]))}, and it says ${JSON.stringify(without)}`);
  // the title of an opened block names the blocks on the way in, and says of each group among them that it is one
  for (const F of O.frames.values()) if (F.key) {
    const on = [F.id, ...F.through.slice(1)], parts = M.titleOf(O, F).split(" › ");
    if (parts.length !== on.length || on.some((id, i) => parts[i].endsWith(", a group") !== id.startsWith("group:"))) say("marks", `${at}: ${on} is opened under the title ${parts.join(" › ")}`);
  }
  // how open a card says a block is, is how open the block is; and a block the others use never reads as one they do not
  for (const b of inner) {
    const named = O.frames.get(b.parent).names.get(b.id), few = M.cardOf(b, named, true, size), many = M.cardOf(b, named, false, size), title = few.rows.find(r => r.kind === "title"), {used, of} = b.open;
    // of a function the others run all or nothing, so it says how often it is used
    const uses = O.lines.filter(l => l.to === b.key).reduce((n, l) => n + l.uses, 0), numbers = (title.open?.text || "").match(/\d+/g)?.map(Number) || [], fn = M.byId.get(b.id)?.kind === "function";
    if (fn || (!used && uses) ? !same(numbers, [uses]) : !same(numbers, of ? [used, of] : [])) say("openness", `${at}: ${b.id} has ${used} of ${of} functions run and ${uses} uses, and says "${title.open?.text}"`);
    const bar = title.open?.bar;
    if (fn ? bar !== null : used ? !(bar > 0 && bar <= CARD.bar && (bar === CARD.bar) === (used === of) && bar >= CARD.bar * used / of) : bar && bar !== 0) say("openness", `${at}: the bar of ${b.id} is ${bar} long for ${used} of ${of}`);
    if (!used && uses && bar !== null) say("openness", `${at}: ${b.id} is used ${uses} times and has an empty bar`);
    if (![!fn && used && `${used} of ${of} `, uses && `${uses} time`].filter(Boolean).every(w => few.used.includes(w))) say("openness", `${at}: ${b.id} says in full "${few.used}"`);
    // among many blocks a card is a name, among few it says what the block is for, or that no one wrote it
    if (many.rows.length !== 1 || many.rows[0].kind !== "title" || many.rows[0].open) say("glance", `${at}: among many ${b.id} says ${JSON.stringify(many.rows)}`);
    const docs = few.rows.filter(r => r.kind === "doc"), names = few.rows.filter(r => r.kind === "name");
    if (fn ? !names.length || names[0].text[0] !== "(" : names.length !== (b.interface.length ? 1 : 0)) say("glance", `${at}: among few ${b.id} offers ${b.interface.map(n => n.name)} and says ${JSON.stringify(names)}`);
    if (b.group ? docs.length : !docs.length || docs.some(r => r.gap === !!b.doc)) say("glance", `${at}: among few ${b.id} says ${JSON.stringify(docs)} for "${b.doc}"`);
    // a group says what it holds, each by its name or in how many more there are; and what groups took from a block stands on a line of
    // its own, with where it is
    const [holds, without] = ["holds", "without"].map(kind => few.rows.filter(r => r.kind === kind)), said = holds[0]?.text || "", more = Number(said.match(/, \+ (\d+)$/)?.[1] || 0);
    if (holds.length !== (b.group ? 1 : 0) || (b.group && !(said.startsWith("a group: ") && said.replace(/, \+ \d+$/, "").slice(9).split(", ").length + more === b.called.length && b.called.every(name => holds[0].all[0].includes(name))))) say("marks", `${at}: ${b.id} holds ${b.called} and says ${JSON.stringify(holds)}`);
    if (!!without.length !== !!b.without.length || without.length > 3 || (b.without.length && !b.without.every(t => without[0].all[0].includes(t.name) && without[0].all[0].includes(`now in ${t.group}`)))) say("marks", `${at}: ${b.id} is without ${JSON.stringify(b.without)} and says ${JSON.stringify(without)}`);
    // of two lines the purpose has what groups took leaves it, and its words are cut only where it has them all
    const full = docs.length + Math.min(1, without.length), cut = !!b.doc && docs.at(-1)?.text.endsWith("…") && !b.doc.endsWith("…");
    if (full > 2 || (cut && full < 2)) say("marks", `${at}: ${b.id} says ${JSON.stringify([...docs, ...without].map(r => r.text))} for "${b.doc}"`);
  }
  // the blocks and the rest hold every end of every use of the program, so no use is lost, and no end stands in two
  const all = [...O.blocks.values()], counts = p => O.tests || !p.test, homes = i => all.filter(b => b.holds.includes(CUT.pieces[i].frames.find(f => all.some(b => b.holds.includes(f)))));
  for (const i of new Set(CUT.uses.filter(u => counts(CUT.pieces[u.from]) && counts(CUT.pieces[u.to])).flatMap(u => [u.from, u.to]))) if (homes(i).length !== 1) say("ends", `${at}: ${CUT.pieces[i].frames[0]} is an end of a use and stands in ${homes(i).length} blocks`);
  // the rest is named on each side by those of its packages that have a line there
  const rest = O.blocks.get(REST);
  if (rest) for (const [side, own, other] of [["above", "from", "to"], ["below", "to", "from"]]) {
    const home = i => CUT.pieces[i], stands = (p, ids) => ids.includes(p.frames.find(f => all.some(b => b.holds.includes(f)))), code = inner.flatMap(b => b.holds);
    const named = rest.packages.filter(p => CUT.uses.some(u => stands(home(u[own]), p.holds) && stands(home(u[other]), code) && (O.tests || !(home(u.from).test || home(u.to).test)))).map(p => p.name + (p.holds[0].startsWith("group:") ? " (a group)" : ""));
    const text = M.restCard(rest, side, 1e6, size).rows.find(r => r.kind === "name").text, says = named.length ? text.split(" · ").sort() : [];
    if (!same(says, named.sort())) say("rest", `${at}: ${side} it says "${text}" where ${named.join(", ") || "none"} has a line`);
    if (named.length && !O.lines.some(l => l[own] === REST)) say("rest", `${at}: ${named} on a side without a line`);
  }
  // every line stands in the panel of the two blocks at its ends, the thickest first, and a piece of the code in one box
  for (const k of O.blocks.keys()) {
    const {uses, usedBy} = M.linesOf(O.lines, k);
    if (!same([uses.length, usedBy.length], ["from", "to"].map(end => O.lines.filter(l => l[end] === k).length)) || uses.some(l => l.from !== k) || usedBy.some(l => l.to !== k)) say("panel", `${at}: the lines of ${k}`);
    if ([uses, usedBy].some(ls => ls.some((l, i) => i && l.uses > ls[i - 1].uses))) say("panel", `${at}: a thin line of ${k} stands before a thick one`);
  }
  // a piece of the code is looked for in the block it stands in, and where that is not drawn in the innermost opened one around it; a
  // module as the piece that is its own code
  // the first box on the way from the piece up, by the box's own id, and a part, which is outermost, by what it holds; the own code of a
  // module stands in the opened block of its id
  const drawn = [...[...O.frames.values()].filter(F => F.key), ...inner], boxes = new Map(drawn.map(b => [b.id, b.key]));
  const parts = new Map(drawn.filter(b => CUT.parts[b.id]).flatMap(b => CUT.parts[b.id].map(h => [h, b.key])));
  for (const p of CUT.pieces) {
    const is = [boxes, parts].flatMap(at => p.frames.map(f => at.get(f))).find(Boolean) ?? null, home = M.outlineHome(O, p.id.replace(/\$$/, ""));
    if (home !== is) say("panel", `${at}: ${p.id} is looked for in ${home} and stands in ${is}`);
  }
}
// A view with groups. Its address is read back as it and gives the same picture, and so does the view that names each group by its name
// where no code has that for its id. No line that ends at a group warns. Each group is told once in the row: as one that is in the
// picture, or with where it stands. The flowchart is of the code a group in focus names, in a page of two readings (`two`) too, and keeps
// the view as it is
function grouping(M, name, view, two) {
  const {V, CUT, viewData, takeView, drawnData, outlineOf, warns, groupsStand, focusBlocks, focusNames, addressed, viewSaid, standsAt, byId} = M;
  const at = `${name} ${JSON.stringify(view)}`, of = O => [[...O.blocks.values()], O.lines, [...O.frames.values()].map(F => [F.key, F.held, F.layers, F.cycles, F.lines, [...F.names]])], asked = {outline: true, ...view};
  const names = groups => groups.flatMap(g => [g.name, ...names(g.holds.filter(h => typeof h !== "string"))]);
  takeView(asked);
  const all = names(view.groups).map(n => `group:${n}`), opened = [...CUT.known].filter(id => all.includes(id));
  V.open.units = new Set(opened);
  const O = outlineOf(), written = viewData();
  takeView(addressed(`#p=${name}${viewSaid(written, null)}`, null));
  if (!same(viewData(), written) || !same(of(outlineOf()), of(O))) say("groups", `${at}: its address is read back as ${JSON.stringify(viewData())}`);
  const free = id => !byId.has(id) && !CUT.known.has(id) && ![...CUT.known].some(k => k.startsWith(id + ".") || k === `part:${id}`), bare = id => (id.startsWith("group:") && free(id.slice(6)) ? id.slice(6) : id);
  takeView({...written, focus: (written.focus || []).map(bare), open: {units: opened.map(bare)}});
  if (!same(viewData(), written)) say("groups", `${at}: by the names of its groups it is ${JSON.stringify(viewData())}`);
  takeView({...written, groups: []});
  const none = viewData();
  takeView((({groups, ...rest}) => rest)(written));
  if (none.groups || !same(none, viewData())) say("groups", `${at}: with an empty grouping it is ${JSON.stringify(none)}`);
  takeView(written);
  for (const F of O.frames.values()) for (const L of F.lines) if (warns(L) !== (!!L.against && ![L.from, L.to].some(k => k.startsWith("group:")))) say("marks", `${at}: ${L.from} to ${L.to} ${warns(L) ? "warns" : "does not warn"}`);
  const row = groupsStand(O), drawn = new Set([...O.blocks.values(), ...O.frames.values()].map(b => b.id)), place = [...(O.place.asked || []), ...O.place.through];
  if (!same(row.map(g => g.id).sort(), [...all].sort())) say("groups", `${at}: the row names ${row.map(g => g.id)}`);
  for (const g of row) if (g.why ? drawn.has(g.id) || (g.why === "opened" && !place.includes(g.id)) || (g.why === "there" && standsAt(g.id)[1] !== (g.at || undefined)) : !drawn.has(g.id)) say("groups", `${at}: the row says of ${g.id} that it is ${g.why || "drawn"}, in ${g.at}`);
  const code = id => { const g = (function find(gs) { for (const g of gs) { if (typeof g === "string") continue; if (`group:${g.name}` === id) return g; const inner = find(g.holds); if (inner) return inner; } })(view.groups); return g ? g.holds.flatMap(h => (typeof h === "string" ? [h] : code(`group:${h.name}`))) : [id]; };
  V.outline = false;
  const focus = (written.focus || []).flatMap(code).map(id => (byId.get(id)?.kind === "class" ? `cls:${id}` : id));
  const flowchart = [...focusBlocks()].sort();
  V.focus = new Set(focus);
  if (!same(flowchart, [...focusBlocks()].sort())) say("groups", `${at}: its flowchart is of ${flowchart}, and that of ${focus} of ${[...focusBlocks()]}`);
  V.focus = new Set(written.focus);
  two.takeView(written);
  if (!same([...two.focusBlocks()].sort(), flowchart) || !same(two.viewData(), written)) say("groups", `${at}: of two readings its flowchart is of ${[...two.focusBlocks()]} for ${flowchart}, in the view ${JSON.stringify(two.viewData())}`);
  if (!same(drawnData().groups, view.groups)) say("groups", `${at}: the flowchart has the groups ${JSON.stringify(drawnData().groups)}`);
  // there a block set beside the focus is let go of again, and of the code a group in focus stands for each name by itself
  const blocks = () => [...focusBlocks()].sort(), stands = (a, b) => M.idStandsIn(a, b) || M.idStandsIn(b, a), other = [...Object.keys(M.UNITS.kids), ...Object.values(M.UNITS.kids).flat()].find(u => !u.endsWith("$") && flowchart.length && !flowchart.some(b => /^(cls|fam):/.test(b) || stands(u, b)));
  if (other) {
    M.putInFocus(other);
    const more = blocks();
    M.letGo(other);
    if (!same(more, [...flowchart, other].sort()) || !same(blocks(), flowchart)) say("groups", `${at}: with ${other} its flowchart is of ${more}, and without it again of ${blocks()} for ${flowchart}`);
  }
  V.focus = new Set(written.focus);
  // and a package around some of that code takes its place, as it does where the code is in focus by its own names
  const up = CUT.pieces.length < 400 && Object.keys(M.UNITS.kids).find(u => flowchart.some(b => M.idStandsIn(b.replace(/^(cls|fam):/, ""), u)) && !flowchart.includes(u));
  const put = names => { V.focus = new Set(names); M.plan(); M.putInFocus(up); return blocks(); };
  if (up && !same(put(written.focus), put(focus))) say("groups", `${at}: with ${up} around some of ${flowchart} its flowchart is of ${put(written.focus)}, and that of ${focus} of ${put(focus)}`);
  V.focus = new Set(written.focus);
  const [first, ...others] = focusNames();
  if (others.length) { M.letGo(first); if (!same(focusNames().sort(), others.sort())) say("groups", `${at}: let go of ${first} its flowchart is of ${focusNames()}`); }
  V.focus = new Set(written.focus);
  V.outline = true;
  if (!same(viewData(), written)) say("groups", `${at}: back from the flowchart it is ${JSON.stringify(viewData())}`);
  // a group goes by its name where a name is typed; the blocks in one are those blocks where they are asked for beside one another; and on
  // the way to the flowchart of a block what is open in it stays open, and what is open in another does not
  for (const id of opened) if (!same(M.blocksCalled(id.slice(6)).map(b => b.id), [id])) say("groups", `${at}: ${id.slice(6)} typed is ${JSON.stringify(M.blocksCalled(id.slice(6)))}`);
  const known = [...CUT.known];
  for (const id of O.place.blocks.filter(b => !O.place.through.includes(b))) {
    V.open.units = new Set(known);
    M.keepOpenIn(id);
    const kept = V.open.units, within = b => [b, ...M.withinOutline(b)].filter(k => !k.startsWith("part:"));
    if (!within(id).every(k => kept.has(k)) || O.place.blocks.some(b => b !== id && !O.place.through.includes(b) && within(b).some(k => kept.has(k)))) say("groups", `${at}: open in ${id} stays ${[...kept]}`);
  }
  for (const id of opened) {
    const held = (CUT.inside[id] || []).filter(k => !CUT.bare.has(k) && !CUT.tests.has(k) && !k.startsWith("part:")).slice(0, 4);
    if (held.length < 2) continue;
    takeView({outline: true, focus: held.map(M.askedAs), beside: true, groups: view.groups});
    if (!same([...M.outlinePlace().blocks].sort(), [...held].sort())) say("groups", `${at}: ${held} of ${id} beside one another are ${M.outlinePlace().blocks}`);
  }
  // of many names that say nothing it says the first and how many more, and nothing it says of the groups is left out for them
  takeView({...written, groups: [...view.groups, {name: "Far", holds: Array.from({length: 8}, (_, i) => `no.such.${i}`)}, {name: "None", holds: []}]});
  const Q = outlineOf(), all8 = M.groupsSaid(Q), told = M.saysUnder(Q, 900, t => t.length * 6).join(" "), more = Number(told.match(/ and (\d+) more names that say nothing/)?.[1] || 0);
  const unknown = all8.filter(t => /which the group .* names| is to stand outside /.test(t));
  if (unknown.filter(t => told.includes(t)).length + more !== unknown.length || !all8.filter(t => !unknown.includes(t)).every(t => told.includes(t))) say("groups", `${at}: of ${JSON.stringify(all8)} it says ${told}`);
}
// The rows the blocks of a frame stand in say of each that it uses only what stands below it, however narrow the window
function standing(M, O, at) {
  for (const F of O.frames.values()) {
    const round = new Map(F.cycles.flatMap((c, i) => c.blocks.map(k => [k, i]))), widest = Math.max(1, ...F.layers.map(l => l.length)), as = rows => rows.map(r => [...r].sort());
    if (!same(as(M.rowsOf(F, Infinity)), as(F.layers)) || !same(as(M.rowsOf(F, widest)), as(F.layers))) say("rows", `${at}: with room for all, \`${F.key}\` stands in ${JSON.stringify(M.rowsOf(F, Infinity))} for ${JSON.stringify(F.layers)}`);
    const held = (rows, blocks, most, where) => {
      const nth = new Map(rows.flatMap((r, i) => r.map(k => [k, i])));
      if (!same(rows.flat().sort(), [...blocks].sort())) say("rows", `${at}: ${where} has ${rows.flat()} for ${blocks}`);
      for (const [a, b] of F.lines.map(l => [l.from, l.to])) if (nth.has(a) && nth.has(b) && (round.has(a) && round.get(a) === round.get(b) ? nth.get(a) !== nth.get(b) : nth.get(a) >= nth.get(b))) say("rows", `${at}: ${where} has ${a} no higher than ${b}, which it uses`);
      for (const r of rows) if (r.length > most && !(new Set(r.map(k => round.get(k))).size === 1 && round.has(r[0]))) say("rows", `${at}: ${where} has ${r.length} beside one another for ${most}`);
    };
    for (let most = 1; most <= widest; most++) held(M.rowsOf(F, most), F.held, most, `at most ${most} wide \`${F.key}\``);
    // in windows of any shape: what has a line stands in the rows, what has none in the grid, and neither beyond the window's shape
    const tied = new Set(F.lines.flatMap(l => [l.from, l.to])), beside = F.lines.some(l => l.to === M.REST);
    for (const room of [{w: 1380, h: 620}, {w: 580, h: 540}, {w: 400, h: 1200}, {w: 2400, h: 300}]) {
      const cell = {w: 392, h: 154}, {rows, grid} = M.frameStands(F, cell, room), where = `in ${room.w} by ${room.h} \`${F.key}\``;
      held(rows, F.held.filter(k => tied.has(k)), Infinity, where);
      if (!same((grid?.rows || []).flat(), F.held.filter(k => !tied.has(k)))) say("rows", `${at}: ${where} has a grid of ${JSON.stringify(grid)}`);
      if (grid && beside && !grid.beside && rows.length) say("rows", `${at}: ${where} has its grid in the way of what leaves it`);
      if (!grid || rows.length) continue;
      // no other grid of as many blocks is drawn larger
      const n = grid.rows.flat().length, drawn = c => M.drawnIn(room, c * cell.w, Math.ceil(n / c) * cell.h);
      for (let c = 1; c <= n; c++) if (drawn(c) > drawn(grid.rows[0].length) + 1e-6) say("rows", `${at}: ${where} has ${grid.rows[0].length} beside one another, and ${c} would be drawn larger`);
    }
  }
}

// What is drawn, and what an address says, are functions of the view, and each has its inverse
function saying(M, name, views, data) {
  const {V, addressed, viewSaid, drawnAs} = M, of = new Function("D", "window", model)({...data, outline: null}, {});
  for (const outline of [true, false]) {
    V.outline = of.V.outline = outline;
    if (drawnAs() !== (outline ? "outline" : "plaat")) say("drawn", `${name}: asked for ${outline ? "the outline" : "the flowchart"}, the page draws ${drawnAs()}`);
    if (of.drawnAs() !== "plaat" || of.V.outline !== outline) say("drawn", `${name}: of two readings the page draws ${of.drawnAs()} and asks for ${of.V.outline}`);
  }
  const outlines = views.map(v => ({outline: true, ...v})), starts = [null, {}, ...outlines, ...views], plain = o => JSON.stringify(o || {});
  for (const at of starts) {
    for (const view of [{}, ...views, ...outlines]) {
      const hash = `#p=${name}${viewSaid(view, at)}`;
      if (plain(addressed(hash, at)) !== plain(view)) say("address", `${name}: a page that starts in ${plain(at)} writes ${plain(view)} as ${hash} and opens it on ${plain(addressed(hash, at))}`);
    }
    if (plain(addressed("", at)) !== plain(at)) say("address", `${name}: no address opens on ${plain(addressed("", at))} for ${plain(at)}`);
    for (const hash of [`#p=${name}`, "#at=shop.orders", `#p=${name}&file=shop.py`]) {
      const {outline, ...place} = addressed(hash, at) || {}, {outline: _, ...own} = at || {};
      if (outline || !same(place, own)) say("address", `${name}: ${hash} opens on ${plain({outline, ...place})}`);
    }
  }
}

// Blocks beside one another are said by the view: an address that says so is read back as it, the flowchart of the place keeps it for
// the outline, and it is gone where fewer than two names are left in focus, and not where the code of one is gone for a while. The same
// names without it are the same blocks with the same lines, which only stand otherwise, where both read the test code a name brings
function keeping({V, CUT, blockAsked, viewData, drawnData, takeView, viewSaid, addressed, outlineOf, outlinePlace, letGo}, name, view) {
  const at = `${name} ${JSON.stringify(view)}`, asked = {outline: true, ...view}, plain = o => JSON.stringify(Object.entries(o).sort());
  takeView(asked);
  if (plain(viewData()) !== plain(asked) || plain(drawnData()) !== plain(asked)) say("beside", `${at}: the page writes ${plain(viewData())} and tells of ${plain(drawnData())}`);
  if (plain(addressed(`#p=${name}${viewSaid(viewData(), {})}`, {})) !== plain(asked)) say("beside", `${at}: its address is read back as ${plain(addressed(`#p=${name}${viewSaid(viewData(), {})}`, {}))}`);
  if (!outlinePlace().beside) say("beside", `${at}: the blocks do not stand beside one another`);
  const of = O => [[...O.blocks.values()], O.lines, [...O.frames.values()].map(F => [F.held, F.layers, F.cycles, F.lines])], row = outlineOf(), {beside, ...rest} = asked, one = {...rest, ...(row.tests ? {tests: true} : {})};
  if (view.focus.some(n => CUT.tests.has(blockAsked(n))) && !row.tests) say("beside", `${at}: a block of test code is asked for, and the outline is without it`);
  takeView(one);
  if (outlinePlace().beside || plain(viewData()) !== plain(one)) say("beside", `${at}: without it the page writes ${plain(viewData())}`);
  if (!same(of(outlineOf()), of(row))) say("beside", `${at}: without it the outline has other blocks or lines`);
  takeView(asked);
  V.outline = false;
  if (drawnData().beside || !viewData().beside) say("beside", `${at}: the flowchart is told of ${plain(drawnData())} and keeps ${plain(viewData())}`);
  V.outline = true;
  if (plain(viewData()) !== plain(asked)) say("beside", `${at}: back from the flowchart it is ${plain(viewData())}`);
  takeView({...asked, focus: [view.focus[0], "code.that.is.gone"]});
  if (!viewData().beside || outlinePlace().beside) say("beside", `${at}: with the code of one name gone it writes ${plain(viewData())}`);
  takeView(asked);
  for (const n of view.focus.slice(1)) letGo(n);
  if (viewData().beside || outlinePlace().beside) say("beside", `${at}: of one block left it writes ${plain(viewData())}`);
}

// A name asked for is one block: a part, a package, a module, a class, and a package the picture passes through, which is what stands in
// it. So a view of as many names has at most as many columns, and as many where no two hold the same code
function naming({V, CUT, UNITS, blockAsked, blockFrom, blockNames, askedAs, outlinePlace, codeOf, takeView}, name, data) {
  const modules = new Set(data.nodes.filter(n => n.kind === "module").map(n => n.id));
  const tops = UNITS.tops.flatMap(([, units]) => units), around = tops.flatMap(id => { const steps = id.replace(/\$$/, "").split("."); return steps.map((_, i) => steps.slice(0, i + 1).join(".")); });
  const names = [...new Set([...around, ...(Object.keys(CUT.parts).length ? UNITS.tops.map(([part]) => part) : []), ...Object.keys(CUT.parts), ...blockNames().map(b => askedAs(b.id))])].sort();
  // a module's own code is a block by its name where it is one, and is the module where it is none
  for (const m of new Set(Object.values(CUT.inside).flat().filter(id => modules.has(id)))) for (const n of [m, `${m}$`]) if (blockAsked(n) !== (CUT.known.has(n) ? n : m)) say("names", `${name}: ${n} is asked for, and it is ${blockAsked(n)}`);
  const none = names.filter(n => !blockAsked(n) || !CUT.known.has(blockAsked(n)));
  if (none.length) say("names", `${name}: ${none} name no block`);
  const sets = [names.slice(0, 12), ...names.flatMap((n, i) => [[n, names[(i + 1) % names.length]], [n, names[(i * 7 + 3) % names.length], names[(i * 5 + 1) % names.length]]])];
  for (const set of sets.map(ns => [...new Set(ns)].filter(n => !none.includes(n)))) {
    if (set.length < 2) continue;
    takeView({outline: true, focus: set, beside: true});
    const {blocks, asked, beside} = outlinePlace(), codes = new Set(set.map(n => codeOf(blockFrom(blockAsked(n))).join()));
    if (blocks.length > set.length && beside) say("names", `${name}: ${set} are ${set.length} names and ${blocks.length} columns`);
    if (asked.length !== codes.size || (codes.size > 1 && !beside)) say("names", `${name}: ${set} are asked for beside one another, and the outline is of ${asked}`);
  }
}

// The flowchart says what is in focus by names it has a box for, of the blocks it draws and no other; letting go of each of them
// leaves nothing in focus. Asked of a block in focus, and of all the blocks of an outline, as a folder puts them there
function named({V, outlinePlace, focusBlocks, focusNames, blocksNamed, letGo, idStandsIn}, name, again) {
  const said = () => {
    if ([...V.focus].some(n => !blocksNamed(n).length)) return;
    const at = `${name} ${JSON.stringify([...V.focus])}`, names = focusNames(), of = names.flatMap(blocksNamed);
    if (names.some(n => !blocksNamed(n).length) || !same([...of].sort(), [...focusBlocks()].sort())) say("names", `${at}: it says ${names} for ${[...focusBlocks()]}`);
    if (of.some((u, i) => of.some((k, j) => i !== j && (u === k || idStandsIn(u, k))))) say("names", `${at}: it says ${names}, and one of them holds another`);
    names.forEach(letGo);
    if (V.focus.size) say("names", `${at}: ${names} let go of leaves ${[...V.focus]}`);
  };
  again();
  const {blocks} = outlinePlace();
  said();
  V.focus = new Set(blocks.filter(id => !id.startsWith("part:")));
  said();
}

// What a card says of a function's signature stands in two lines however wide the card is, and says the arrow: what comes out, whole, where
// there is a line for it, and each parameter in its order or how many more there are; and all of them where there is room
function signing({signed, signatureSaid}, name, data) {
  const by = text => text.length * 7.2, whole = t => t.replace(/\s+/g, " ");
  for (const n of data.nodes) if (n.kind === "function" && !n.library) for (const width of [90, 200, 332, 1e6]) {
    const lines = signed(n, width, by), text = lines.join(" "), at = `${name} ${n.id}, ${width} wide: ${JSON.stringify(lines)}`, params = n.params || [], gives = n.returns ? whole(n.returns.written) : "";
    if (!lines.length || lines.length > 2 || lines.some(l => by(l) > width)) say("signature", `${at} is ${lines.map(by)} wide`);
    if (width === 1e6 && text !== signatureSaid(n)) say("signature", `${at} for ${signatureSaid(n)}`);
    if (lines.some(l => l.endsWith("…"))) continue;
    const more = Number(text.match(/\+ (\d+)\)/)?.[1] || 0), named = params.filter((p, i) => i < params.length - more && text.includes((p.rest ? "…" : "") + p.name));
    if (named.length + more !== params.length) say("signature", `${at} says ${named.length} parameters and ${more} more of ${params.length}`);
    if (!text.endsWith(gives)) say("signature", `${at} does not say that it gives ${gives}`);
  }
}

// A name typed is a package, a module, a class or a function, or a method, whose block is the one it is written in: the block it stands for
// holds what goes by that name, and is a block one can ask for. A whole name stands for one; a last name that several go by stands for none
function called({CUT, blockNames, blocksCalled, blockFrom, blockAround, askedAs, outlinePlace, V, short, idStandsIn, codeOf}, name, data) {
  const asks = (text, id) => {
    const could = blocksCalled(text), b = could[0]?.id;
    if (could.length !== 1) return say("called", `${name}: ${text} is typed and could be ${could.map(b => b.id)}`);
    if (!b || !CUT.known.has(b) || blockFrom(b) !== b) return say("called", `${name}: ${text} is typed and stands for ${b}`);
    V.focus = new Set([askedAs(b)]);
    // the one block of a package is the package
    const {asked} = outlinePlace();
    if (asked?.length !== 1 || !(asked[0] === b || idStandsIn(b, asked[0]))) say("called", `${name}: ${b} is asked for and the outline is of ${asked}`);
    if (id && !codeOf(b).some(h => idStandsIn(id, h) || idStandsIn(id, h.replace(/\$$/, "")))) say("called", `${name}: ${text} is typed and ${id} does not stand in ${b}`);
  };
  for (const {id} of blockNames()) asks(id, id.startsWith("part:") ? null : id);
  // by a last name: every block of the program that goes by it, or none where they are several, and where no other does the functions
  // and what the methods of that name are written in
  const last = id => id.replace(/^part:/, "").split(".").pop(), ids = blockNames().map(b => b.id), whole = new Set([...data.nodes.map(n => short(n.id)), ...blockNames().map(b => b.name)]);
  const fn = new Set(data.nodes.filter(n => n.kind === "function").map(n => n.id)), methods = data.nodes.filter(n => !n.library && (n.kind === "method" || n.kind === "composition"));
  for (const text of new Set(ids.map(last))) if (!whole.has(text)) {
    const blocks = ids.filter(id => last(id) === text), others = blocks.filter(id => !fn.has(id)), all = others.length ? others : [...blocks, ...methods.filter(n => n.name === text || n.id.endsWith(`.${text}`)).map(n => blockFrom(blockAround(n.id)))];
    const own = all.filter(id => !CUT.tests.has(id)), could = [...new Set((own.length ? own : all).map(blockFrom))];
    if (!same(blocksCalled(text).map(b => b.id).sort(), could.sort())) say("called", `${name}: ${text} is typed, ${could} go by it, and it could be ${blocksCalled(text).map(b => b.id)}`);
  }
  // by its whole name, which is its own, and where no block is called so
  const own = data.nodes.filter(n => !n.library && (n.kind === "function" || n.kind === "method") && CUT.known.has(n.module) && !CUT.bare.has(n.module)), twice = new Set(data.nodes.map(n => short(n.id)).filter((id, i, all) => all.indexOf(id) !== i));
  for (const n of [...own.filter(n => n.kind === "function").slice(0, 20), ...own.filter(n => n.kind === "method").slice(0, 20)]) for (const text of [n.id, short(n.id)]) if (!twice.has(short(n.id)) && !blockNames().some(b => b.id !== n.id && (b.name === text || b.id === text))) {
    // a method of another module's class stands in the module it is written in
    asks(text, idStandsIn(n.id, n.module) ? n.id : n.module);
    // a function is a block itself
    if (CUT.known.has(n.id) && blocksCalled(text)[0]?.id !== n.id) say("called", `${name}: ${text} is typed and stands for ${blocksCalled(text)[0]?.id}`);
  }
  if (blocksCalled("a name no program has").length) say("called", `${name}: a name it does not have stands for ${blocksCalled("a name no program has").map(b => b.id)}`);
}

// Of numbers alone: what is drawn thicker, where a card stands, and where the page does
{
  const M = new Function("D", "window", model)(JSON.parse(fs.readFileSync(askedJson, "utf8"))[0].data, {});
  let seed = 7;
  const any = (from, to) => { seed = (seed * 48271) % 2147483647; return from + seed / 2147483647 * (to - from); };
  // a link of a cycle runs from the one block down and up to the other, straight or in right angles, and never back the way it came,
  // wherever the two blocks stand beside the point it turns at, whose two ends stand some way apart
  for (let i = 0; i < 2000; i++) {
    const turn = any(0, 1000), apart = any(-40, 40), leg = t => { const y = any(0, 100), a = any(-400, 1400), lane = any(200, 300); return i % 3 && any(0, 3) < 1 ? [{x: t, y}, {x: t, y: 400}] : [{x: a, y}, {x: a, y: lane}, {x: t, y: lane}, {x: t, y: 400}]; };
    const out = leg(turn), into = leg(turn + apart);
    if (out.length === 2 && into.length === 2) continue;
    for (const high of [true, false]) {
      const pts = M.turned(out, into, high), step = n => [pts[n + 1].x - pts[n].x, pts[n + 1].y - pts[n].y], turns = pts.slice(2).map((_, n) => [step(n), step(n + 1)]);
      if (!same([pts[0], pts.at(-1)], [out[0], into[0]]) || pts.slice(1).some((_, n) => Math.min(...step(n).map(Math.abs)) > .5) || turns.some(([[ax, ay], [bx, by]]) => (Math.abs(ay) + Math.abs(by) < 1 && ax * bx < 0) || (Math.abs(ax) + Math.abs(bx) < 1 && ay * by < 0))) say("curve", `from ${JSON.stringify(out)} and ${JSON.stringify(into)} the line runs ${JSON.stringify(pts)}`);
    }
  }
  // what groups took from a block, in the room of a card: the names and the groups are each there or counted, and the first group stands in
  // full, on one line or on the two that a longer name of several words takes
  for (let i = 0; i < 4000; i++) {
    const word = (min, max) => "abcdef hij".repeat(9).slice(0, Math.floor(any(min, max))).trim(), inner = any(M.CARD.w, M.CARD.max) - 2 * M.CARD.pad, size = t => t.length * 6;
    const groups = Array.from({length: Math.ceil(any(0, 4))}, (_, n) => word(2, i % 3 ? 20 : 80) + n), took = Array.from({length: Math.ceil(any(0, 14))}, (_, n) => ({name: word(2, i % 5 ? 14 : 70) + n, group: groups[Math.floor(any(0, groups.length))]}));
    const lines = M.takenOn(took, inner, size), text = lines.join(" "), by = [...new Set(took.map(t => t.group))], [, names, where] = text.match(/^without (.*), now in (.*)$/) || [];
    const counted = said => { const [, shown, more = 0] = (said || "").match(/^(.*?)(?:, \+ (\d+))?$/); return shown.split(", ").length + Number(more); };
    if (lines.length > 3 || lines.some(t => size(t) > inner) || (text !== M.takenSaid(took) && (counted(names) !== took.length || counted(where) !== by.length || (size(`now in ${by[0]}, + 99`) <= 1.7 * inner && !where.startsWith(by[0]))))) say("marks", `in ${inner} of ${JSON.stringify(took)} it says ${JSON.stringify(lines)}`);
  }
  for (const most of [1, 8, 40, 100, 2000]) {
    const widths = Array.from({length: most}, (_, i) => M.lineWidth(i + 1, most));
    if (widths.some((w, i) => i && w <= widths[i - 1]) || widths.at(-1) > 5 || widths[0] < 1) say("width", `of ${most} uses at most the lines are ${widths[0]} to ${widths.at(-1)} thick, and not each thicker than the one of fewer uses`);
  }
  const inside = (a, b) => a.x >= b.x - .01 && a.y >= b.y - .01 && a.x + a.w <= b.x + b.w + .01 && a.y + a.h <= b.y + b.h + .01;
  const over = (a, b) => Math.max(0, Math.min(a.left + a.w, b.right) - Math.max(a.left, b.left)) * Math.max(0, Math.min(a.top + a.h, b.bottom) - Math.max(a.top, b.top));
  const rect = (x, y, w, h) => ({left: x, top: y, right: x + w, bottom: y + h});
  for (let i = 0; i < 4000; i++) {
    // between the path above the picture and the bar of what is chosen, a card has all the room there is, and covers neither
    const win = {w: any(600, 1600), top: any(0, 160), bottom: any(500, 1000)}, card = {w: any(120, 380), h: any(60, Math.min(400, win.bottom - win.top - 16))}, picture = rect(any(20, 300), any(60, 200), any(200, 1200), any(200, 900));
    const box = (w, h) => rect(any(picture.left, picture.right - w), any(picture.top, picture.bottom - h), w, h), lit = Array.from({length: 5}, () => box(any(20, 160), any(20, 60))), at = box(any(10, 200), any(10, 80));
    const stands = {...card, ...M.cardAt(card, win, at, lit, picture)};
    if (stands.left < 0 || stands.top < win.top || stands.left + card.w > win.w || stands.top + card.h > win.bottom) say("card", `a card of ${card.w} by ${card.h} stands at ${stands.left}, ${stands.top} in a window of ${JSON.stringify(win)}`);
    const free = win.w - picture.right >= card.w + 22 || picture.left >= card.w + 22;
    if (free && [picture].some(r => over(stands, r) > 0)) say("card", "a card stands on the picture where there is room beside it");
    const corner = Math.min(...[[8, win.top + 8], [win.w - card.w - 8, win.top + 8], [8, win.bottom - card.h - 8], [win.w - card.w - 8, win.bottom - card.h - 8]].map(([left, top]) => [at, ...lit].reduce((s, r) => s + over({...card, left, top}, r), 0)));
    if ([at, ...lit].reduce((s, r) => s + over(stands, r), 0) > corner + .01) say("card", "a card covers more of what is lit than it would in a corner");

    const room = {x: any(0, 60), y: any(0, 200), w: any(300, 1500), h: any(300, 900)}, whole = {x: any(-50, 50), y: any(-50, 50), w: any(200, 4000), h: any(200, 4000)}, w = any(20, whole.w), h = any(20, whole.h);
    const block = {x: any(whole.x, whole.x + whole.w - w), y: any(whole.y, whole.y + whole.h - h), w, h}, on = (b, t) => ({x: b.x * t.k + t.x, y: b.y * t.k + t.y, w: b.w * t.k, h: b.h * t.k});
    const all = M.standOn(room, whole, null), read = M.standOn(room, whole, block), seen = on(block, read), drawn = on(whole, read);
    if (!inside(on(whole, all), room)) say("stand", "a picture in which nothing is open does not stand whole in the window");
    if (all.k >= M.READABLE ? !same(all, read) : read.k !== M.READABLE) say("stand", `a picture that fits at ${all.k} is drawn at ${read.k} with a block open`);
    for (const [x, w] of [["x", "w"], ["y", "h"]]) {
      if (seen[w] <= room[w] ? seen[x] < room[x] - .01 || seen[x] + seen[w] > room[x] + room[w] + .01 : Math.abs(seen[x] - room[x]) > .01) say("stand", `the opened block stands at ${seen[x]} to ${seen[x] + seen[w]} in a window of ${room[x]} to ${room[x] + room[w]}`);
      if (drawn[w] >= room[w] ? drawn[x] > room[x] + .01 || drawn[x] + drawn[w] < room[x] + room[w] - .01 : !(drawn[x] >= room[x] - .01 && drawn[x] + drawn[w] <= room[x] + room[w] + .01)) say("stand", "the window looks past the picture");
    }
    // a picture that stays where the reader has it, as after a step, moves no more than it takes for the window not to look past it, at one size
    const has = {k: any(.2, 1.4), x: any(-3000, 1500), y: any(-3000, 900)}, stays = M.standWithin(room, whole, has), was = on(whole, has), is = on(whole, stays);
    if (stays.k !== has.k) say("stand", `a picture at ${has.k} is drawn at ${stays.k} after a step`);
    for (const [x, w] of [["x", "w"], ["y", "h"]]) {
      const ends = [room[x], room[x] + room[w] - was[w]], past = Math.max(0, Math.min(...ends) - was[x], was[x] - Math.max(...ends));
      if (Math.abs(Math.abs(is[x] - was[x]) - past) > .01 || is[x] < Math.min(...ends) - .01 || is[x] > Math.max(...ends) + .01) say("stand", `a picture at ${was[x]}, ${was[w]} wide, stands at ${is[x]} in a window of ${room[x]} to ${room[x] + room[w]}`);
    }
    // After a step a reader who asked for the whole picture has the whole of it, wherever the page stood, and stays on it. Any other has the zoom
    // they had and is on no fit: the block the step was about is in the window, whole where it is no larger, and the window does not look past
    // the picture
    const wide = {x: 0, y: room.y - 14, w: room.w + 2 * room.x, h: room.h + 28}, asked = M.standAfter(room, wide, whole, {onFit: "whole", has, at: block});
    if (!same(asked, {onFit: "whole", ...all})) say("after", `a reader on the whole picture, which stands at ${JSON.stringify(all)}, is at ${JSON.stringify(asked)} after a step`);
    for (const onFit of ["read", null]) for (const at of [block, null]) {
      const to = M.standAfter(room, wide, whole, {onFit, has, at}), drawn = on(whole, to), seen = at && on(at, to);
      if (to.onFit !== null || to.k !== has.k) say("after", `a reader on ${onFit} at ${has.k} is on ${to.onFit} at ${to.k} after a step`);
      for (const [x, w] of [["x", "w"], ["y", "h"]]) {
        const end = wide[x] + wide[w];
        if (seen && (seen[w] <= wide[w] ? seen[x] < wide[x] - .01 || seen[x] + seen[w] > end + .01 : seen[x] >= end || seen[x] + seen[w] <= wide[x])) say("after", `the block stands at ${seen[x]} to ${seen[x] + seen[w]} in a window of ${wide[x]} to ${end} after a step`);
        if (drawn[w] >= room[w] ? drawn[x] > room[x] + .01 || drawn[x] + drawn[w] < room[x] + room[w] - .01 : drawn[x] < room[x] - .01 || drawn[x] + drawn[w] > room[x] + room[w] + .01) say("after", "the window looks past the picture after a step");
      }
    }
    // a block that is pointed at stands in the window after the move, whole or from its start; one that stood whole in it is not moved, and
    // no other moves further than it takes and the space it is given at the side it came in, where there is some
    const there = {x: any(-900, 1900), y: any(-900, 1900), w: any(20, 1.2 * room.w), h: any(20, 1.2 * room.h)}, by = M.intoSight(room, there);
    for (const [x, w] of [["x", "w"], ["y", "h"]]) {
      const from = there[x] - room[x], to = room[x] + room[w] - there[x] - there[w], now = [from + by[x], to - by[x]], short = Math.max(0, -Math.min(from, to));
      if (from >= 0 && to >= 0 ? by[x] !== 0 : there[w] > room[w] ? Math.abs(now[0]) > .01 : Math.min(...now) < Math.min(1, (room[w] - there[w]) / 2) - .01 || Math.abs(by[x]) > short + 14.01) say("sight", `a block at ${there[x]}, ${there[w]} wide, is moved ${by[x]} into a window of ${room[x]} to ${room[x] + room[w]}`);
    }
  }
}
process.stdout.write(JSON.stringify({asked, closed, faults}));
