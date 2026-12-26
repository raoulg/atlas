// The steps a reader takes on the groups of a view, one after another: `node outlines_steps.mjs PLAN_JS ASKED_JSON` reads a list of
// programs, each the page's data and the views it starts from, takes steps drawn from ATLAS_SAMPLE_SEED on them (ATLAS_SAMPLE_N times as
// many), and prints what of the laws of a step it found broken, how many steps of each kind it took, and the groupings they gave, for the
// engine to read. What a step does is asked of every piece of the code by the groups it stands in, written here by hand from what the step
// says (docs/reference/mathematics.md, "An outline as a picture", steps). `engine/tests/outlines.rs` holds what is broken to be nothing.
import fs from "node:fs";
import {limited} from "./outlines_end.mjs";

const [planJs, askedJson] = process.argv.slice(2), {ATLAS_SAMPLE_SEED: seed = 1, ATLAS_SAMPLE_N: times = 1} = process.env;
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, CUT, takeView, viewData, saysBeside, outlineOf, openOutline, wayUp, codeWay, codeNamed, blockAsked, idsOf, placed, isGroup, holdersIn, groupsByIds, asOneGroup, intoGroup, outOfGroups, takenApart, calledNow, droppedOn, groupOffers, followStep, STEPS, keepStep, turnStep, viewWith, boxOwn, boxShowing, stepSaid};";
const faults = {}, taken = {}, given = [];
const say = (law, why) => (faults[law] ||= []).push(why);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

for (const {name, data, views} of JSON.parse(fs.readFileSync(askedJson, "utf8"))) {
  const M = limited(new Function("D", "window", model)(data, {}), name), {V, CUT, isGroup, wayUp} = M, groupings = [];
  // splitmix32, by the program and the seed
  let state = [...name].reduce((s, c) => Math.imul(s ^ c.charCodeAt(0), 0x01000193) >>> 0, Number(seed) >>> 0);
  const below = n => { state = (state + 0x9e3779b9) >>> 0; let z = state; z = Math.imul(z ^ (z >>> 16), 0x21f0aaad); z = Math.imul(z ^ (z >>> 15), 0x735a2d97); return ((z ^ (z >>> 15)) >>> 0) % n; };
  const one = list => list[below(list.length)], some = (list, most) => [...new Set(Array.from({length: 1 + below(most)}, () => one(list)))];
  // the groups each piece of the code stands in, the innermost first
  const groupsAt = id => wayUp(id).filter(isGroup), stands = () => new Map(CUT.pieces.map(p => [p.id, groupsAt(p.id)]));
  const view = () => { V.beside = M.saysBeside(); return M.viewData(); };

  for (const start of views) for (let run = 0; run < 2 * times; run++) {
    M.takeView({...start, outline: true});
    Object.assign(M.STEPS, {taken: [], undone: []});
    const seen = [view()];
    for (let n = 0; n < 6; n++) {
      const O = M.outlineOf(), blocks = [...O.blocks.values(), ...O.frames.values()].filter(b => b.id).map(b => b.id);
      if (!blocks.length) break;
      const groups = [...M.holdersIn(M.groupsByIds(V.groups)).keys()].filter(isGroup), ids = some(blocks, 3), on = one(blocks), text = one(["Runs", "group 1", " two  words", "the rest", one(groups)?.slice(6) || "x"]);
      const kind = one(["one", "one", "into", "out", "apart", "called", "dropped", "dropped"]), to = one(groups), others = ids.filter(id => id !== on);
      if (!to && ["into", "out", "apart", "called"].includes(kind)) continue;
      const at = `${name} ${JSON.stringify(view())}: ${kind} of ${ids}${["into", "apart", "called"].includes(kind) ? ` with ${to}` : kind === "dropped" ? ` on ${on}` : ""}`;
      const step = {one: () => M.asOneGroup(ids), into: () => M.intoGroup(ids, to), out: () => M.outOfGroups(ids), apart: () => M.takenApart(to), called: () => M.calledNow(to, text), dropped: () => M.droppedOn(ids, on)}[kind]();
      offered(M, ids, at);
      if (step.why) { refused(M, {kind, ids: kind === "dropped" ? others : ids, to, on, text, step}, at); continue; }
      const was = {at: stands(), ways: new Map(CUT.pieces.map(p => [p.id, wayUp(p.id)])), way: new Map([...blocks, ...groups].map(id => [id, wayUp(id)])), by: M.holdersIn(M.groupsByIds(V.groups)), code: new Map(groups.map(id => [id, M.codeNamed(id)])), asked: [...V.focus].map(M.blockAsked)};
      if (kind === "dropped") gesture(M, others, on, step, at);
      M.keepStep(() => M.followStep(step), step);
      taken[kind] = (taken[kind] || 0) + 1;
      seen.push(view());
      // what is read again is a grouping, whose names of the code are each the id of one block
      const held = [...M.holdersIn(V.groups || []).keys()].filter(id => !isGroup(id)), why = V.groups && M.placed(V.groups).refused;
      const known = held.filter(id => { try { return M.idsOf(id).length === 1; } catch { return true; } });
      if (why && known.length) say("grouping", `${at}: what it gives is refused: ${why}`);
      for (const id of known) if (!same(M.idsOf(id), [id])) say("grouping", `${at}: it names \`${id}\`, which is of ${M.idsOf(id)}`);
      if (V.groups && !why) groupings.push(V.groups);
      moves(M, {kind, ids: kind === "dropped" ? others : ids, to, on, step, was}, stands(), at);
      const names = new Set(M.holdersIn(V.groups || []).keys()), dead = [...V.focus, ...V.open.units].filter(id => isGroup(id) && !names.has(id));
      if (dead.length) say("seen", `${at}: the view has ${dead}, which is no group of it`);
      if (step.to && was.asked.length > 1 && was.asked.some(id => step.moved.includes(id)) && !V.focus.has(step.to)) say("seen", `${at}: ${was.asked} were in focus, and now ${[...V.focus]}`);
      const now = M.outlineOf(), said = M.stepSaid(now, step), away = ids => ids.filter(id => !M.boxOwn(now, id)), last = id => id.replace(/^(group|part):/, "").replace(/\$$/, "").split(/[.]|::/).pop();
      // what the picture shows neither by itself nor by the group it went into, the words name, or count
      const told = away(step.now).length ? away(step.moved) : [];
      if (!!told.length !== !!said || (told.length === 1 && !said.includes(isGroup(told[0]) ? told[0].slice(6) : last(told[0])))) say("seen", `${at}: ${told} is not in the picture, and it says "${said}"`);
      // a block is opened by the reader now and then, which is no step
      const closed = [...now.blocks.values()].filter(b => b.opens);
      if (below(3) === 0 && closed.length) { M.openOutline(one(closed).id); since(M, step, at); seen[seen.length - 1] = view(); M.STEPS.taken.at(-1).gave = view(); }
    }
    // taken back one by one the views are those there were, and taken again they are those that came
    for (const [from, to, order] of [["taken", "undone", [...seen].reverse()], ["undone", "taken", seen]]) {
      for (const [i, there] of order.entries()) {
        if (i) { const step = M.turnStep(from, to); if (!step) { say("back", `${name}: no step is left of ${order.length - 1}`); break; } M.takeView(M.viewWith(M.viewData(), step)); }
        if (!same(view(), there)) say("back", `${name}: step ${i} ${to} gives ${JSON.stringify(view())} for ${JSON.stringify(there)}`);
      }
      if (M.turnStep(from, to)) say("back", `${name}: there are more steps than were taken`);
    }
  }
  given.push(groupings);

  // What was opened since a step stays open when that is taken back, and nothing else is other than before it
  function since(M, step, at) {
    const now = view(), {from, gave} = M.STEPS.taken.at(-1), before = new Set(gave.open?.units), opened = (now.open?.units || []).filter(id => !before.has(id));
    V.tests = !V.tests;
    const turn = (from, to) => { const step = M.turnStep(from, to); M.takeView(M.viewWith(M.viewData(), step)); };
    turn("taken", "undone");
    const units = [...(from.open?.units || []), ...opened.filter(id => !(from.open?.units || []).includes(id)).map(id => (id === step.called?.[1] ? step.called[0] : id))].sort(), is = view();
    if (!same([...(is.open?.units || [])].sort(), units) || !same(is.groups, from.groups) || !!is.tests === !!from.tests) say("back", `${at}: with ${opened} opened since it is taken back to ${JSON.stringify(is)}`);
    turn("undone", "taken");
    V.tests = !V.tests;
    if (!same({...view(), open: null}, {...now, open: null})) say("back", `${at}: taken again it is ${JSON.stringify(view())} for ${JSON.stringify(now)}`);
    M.takeView(now);
  }
}

process.stdout.write(JSON.stringify({faults, taken, given}));

// What is dropped on a group stands where its button puts it; and on a block of the code that has not got it, where the button for one group
// puts both, once what is dropped is in the group that block stands in, by the name of that block
function gesture(M, ids, on, step, at) {
  const {isGroup, wayUp, codeWay, codeNamed} = M, from = M.viewData(), up = wayUp(on).slice(1).find(isGroup), blocks = [on, ...ids];
  if (!isGroup(on) && ids.every(id => codeNamed(id).every(code => codeWay(code).slice(1).includes(on)))) return;
  const pieces = M.CUT.pieces.map(p => p.id).filter(id => wayUp(id).some(k => blocks.includes(k))), stood = groups => { M.takeView({...from, groups}); return pieces.map(id => wayUp(id).filter(isGroup)); };
  const by = stood(step.groups);
  M.takeView(from);
  let last = null;
  const press = make => { const s = make(ids => ids.filter(id => M.CUT.known.has(id))); if (!s.why) { M.takeView({...from, groups: s.groups}); last = s; } };
  if (isGroup(on)) press(has => M.intoGroup(has(ids), on));
  else {
    if (up) press(has => M.intoGroup(has(ids), up));
    press(has => M.asOneGroup(has(blocks)));
    press(() => M.calledNow(last.now[0], step.now[0].slice(6)));
  }
  if (!same(stood(M.V.groups), by)) say("gesture", `${at}: by its button it is ${JSON.stringify(last.groups)}, by the gesture ${JSON.stringify(step.groups)}`);
  M.takeView(from);
}
// What the bar offers of the blocks chosen is what can be done with them, and nothing that would change nothing
function offered(M, ids, at) {
  const offers = M.groupOffers(ids), says = offers.map(o => o.say);
  if (offers.some(o => o.step.why) || new Set(says).size !== says.length) say("offered", `${at}: the bar has ${JSON.stringify(offers.map(o => [o.say, o.step.why]))}`);
  const by = M.holdersIn(M.groupsByIds(M.V.groups)), from = [...new Set(ids.map(id => by.get(id)).filter(Boolean))];
  if (says.some(s => s.startsWith("out of ")) !== from.length > 0 || !from.every(id => says.at(-1).includes(id.slice(6)))) say("offered", `${at}: of blocks of ${from} the bar has ${says}`);
}
// A step is none for a reason: what is to take a block stands in it, a name is another's or that of the rest, or all is as it asks
function refused(M, {kind, ids, to, on, text, step}, at) {
  const {wayUp, isGroup, codeWay, codeNamed} = M, by = M.holdersIn(M.groupsByIds(M.V.groups)), goal = kind === "into" ? to : on, name = text.trim().split(/\s+/).join(" ");
  // a group of nothing the program has stands in no block, and goes with those it is written in
  const around = ids.some(id => wayUp(goal).includes(id)) || (!!by.get(goal) && wayUp(goal).length === 1), up = wayUp(goal).slice(1).find(isGroup);
  const there = id => by.get(id) === goal || (!isGroup(goal) && (by.get(id) ?? up) === up && codeNamed(id).every(code => codeWay(code).includes(goal)));
  const reason = {one: false, into: around || ids.every(there), out: !ids.some(id => by.get(id)), apart: false, called: name === "the rest" || by.has(`group:${name}`), dropped: around || ids.every(there)}[kind];
  if (!reason) say("refused", `${at}: it is none, since ${step.why}`);
}
// What each step does to the groups a piece of the code stands in: a piece in a block that moves is in those of it that move with the block,
// and then in those the block comes to stand in; and any other stands where it stood
function moves(M, {kind, ids, to, on, step, was}, now, at) {
  const {isGroup, wayUp, codeWay} = M, groups = way => way.filter(isGroup), made = step.now[0];
  // the groups around a block as it stood: of a group those it is written in, which one that holds nothing is too
  const above = id => (isGroup(id) ? (function up(g) { const by = was.by.get(g); return by ? [by, ...up(by)] : []; })(id) : groups(was.way.get(id).slice(1)));
  const around = above(ids[0]).filter(up => ids.every(id => above(id).includes(up))), home = id => { const up = codeWay(id)[1]; return up ? groups(wayUp(up)) : []; };
  const at_home = kind === "dropped" && !isGroup(on) && ids.every(id => (was.code.get(id) || [id]).every(code => codeWay(code).slice(1).includes(on)));
  // no longer in the group that holds it: where the code has it, as far as that stands in the group `up`; and a group in a block that moves
  // goes with that
  const out = (moved, upOf) => id => {
    const up = upOf(id), way = was.way.get(id)?.slice(1) || [], block = isGroup(id) && way.slice(0, way.findIndex(isGroup) >>> 0).find(k => moved.includes(k));
    if (block) return groups(wayUp(block).slice(1));
    return !isGroup(id) && (!up || home(id).includes(up)) ? home(id) : up ? groups(wayUp(up)) : [];
  };
  const held = ids.filter(id => was.by.get(id)), all = [...was.by].filter(([, by]) => by === to).map(([id]) => id), beyond = id => was.by.get(was.by.get(id));
  const [moved, there] = {
    one: [ids, () => [made, ...around]],
    into: [ids, () => [to, ...above(to || made)]],
    out: [held, out(held, beyond)],
    apart: [all, out(all, beyond)],
    called: [[], null],
    dropped: at_home ? [ids, out(ids, () => above(on)[0])] : isGroup(on) ? [ids, () => [on, ...above(on)]] : [[on, ...ids], () => [made, ...above(on)]],
  }[kind];
  for (const [piece, before] of was.at) {
    const way = was.ways.get(piece), first = way.findIndex(up => moved.includes(up));
    const is = first < 0 ? before.map(id => (kind === "called" && id === to ? made : id)) : [...groups(way.slice(0, first + 1)), ...there(way[first])];
    if (!same(now.get(piece), is)) return say("moves", `${at}: \`${piece}\` stood in ${JSON.stringify(before)}, is to stand in ${JSON.stringify(is)}, and stands in ${JSON.stringify(now.get(piece))}, by ${JSON.stringify(M.V.groups)}`);
  }
}
