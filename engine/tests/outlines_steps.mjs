// The steps a reader takes on the groups of a view, one after another: `node outlines_steps.mjs PLAN_JS ASKED_JSON` reads a list of
// programs, each the page's data and the views it starts from, takes steps drawn from ATLAS_SAMPLE_SEED on them (ATLAS_SAMPLE_N times as
// many), and prints what of the laws of a step it found broken, how many steps of each kind it took, and the groupings they gave, for the
// engine to read. What a step does is asked of every piece of the code by the groups it stands in, written here by hand from what the step
// says (docs/reference/mathematics.md, "An outline as a picture", steps). `engine/tests/outlines.rs` holds what is broken to be nothing.
import fs from "node:fs";
import {limited} from "./outlines_end.mjs";

const [planJs, askedJson] = process.argv.slice(2), {ATLAS_SAMPLE_SEED: seed = 1, ATLAS_SAMPLE_N: times = 1} = process.env;
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, CUT, takeView, viewData, saysBeside, outlinePlace, outlineOf, openOutline, wayUp, codeWay, codeNamed, blockAsked, idsOf, placed, isGroup, holdersIn, groupsByIds, asOneGroup, intoGroup, outOfGroups, takenApart, calledNow, droppedOn, droppedOutside, backIn, placeIn, placesFor, groupOffers, followStep, STEPS, keepStep, turnStep, viewWith, boxOwn, boxShowing, stepSaid};";
const faults = {}, taken = {}, given = [];
const say = (law, why) => (faults[law] ||= []).push(why);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

for (const {name, data, views} of JSON.parse(fs.readFileSync(askedJson, "utf8"))) {
  const M = limited(new Function("D", "window", model)(data, {}), name), {V, CUT, isGroup, wayUp, placeIn} = M, groupings = [];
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
      const kind = one(["one", "one", "into", "out", "out", "back", "apart", "called", "dropped", "dropped", "ground"]), to = one(groups), others = ids.filter(id => id !== on);
      if (!to && !["one", "dropped"].includes(kind)) continue;
      // a group is taken out of a block it stands in, and back, more often than it is chosen among blocks
      if (["back", "ground"].includes(kind) || (kind === "out" && below(2))) ids.splice(0, ids.length, to);
      // what is dragged is in the picture, and what is of its place stands in that
      if (kind === "ground" && (!blocks.includes(to) || O.place.blocks.includes(O.place.asked?.[0]) || O.place.asked?.length > 1)) continue;
      const at = `${name} ${JSON.stringify(view())}: ${kind} of ${ids}${["into", "apart", "called"].includes(kind) ? ` with ${to}` : kind === "dropped" ? ` on ${on}` : ""}`;
      const ground = O.place.through.at(-1) ?? O.place.asked?.[0] ?? null;
      if (kind === "ground" && ground === to) continue;
      const step = {one: () => M.asOneGroup(ids), into: () => M.intoGroup(ids, to), out: () => M.outOfGroups(ids), apart: () => M.takenApart(to), called: () => M.calledNow(to, text), dropped: () => M.droppedOn(ids, on), back: () => M.backIn(to), ground: () => M.droppedOutside(ids, O)}[kind]();
      offered(M, ids, at);
      const code = one(blocks.filter(id => !isGroup(id)));
      if (code && !M.droppedOutside([code], O).why) say("further", `${at}: the ground takes ${code}, which is no group`);
      if (step.why) { refused(M, {kind, ids: kind === "dropped" ? others : ids, to, on, text, step, frame: kind === "ground" && frameOf(M, O, to)}, at); continue; }
      const was = {at: stands(), place: new Map(groups.map(id => [id, placeIn(M.wayUp(id))])), ways: new Map(CUT.pieces.map(p => [p.id, wayUp(p.id)])), way: new Map([...blocks, ...groups, ground].filter(Boolean).map(id => [id, wayUp(id)])), by: M.holdersIn(M.groupsByIds(V.groups)), code: new Map(groups.map(id => [id, M.codeNamed(id)])), asked: [...V.focus].map(M.blockAsked)};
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
      const none = (function empty(held) { return held.flatMap(h => (typeof h === "string" ? [] : h.holds.length ? empty(h.holds) : [h.name])); })(V.groups || []);
      if (none.length) say("grouping", `${at}: ${none} holds nothing`);
      if (kind === "ground" && step.to && step.to !== ground) say("further", `${at}: dropped on the ground it is in ${step.to}`);
      moves(M, {kind: kind === "ground" ? "dropped" : kind, ground: kind === "ground", ids: kind === "dropped" ? others : ids, to, on: kind === "ground" ? ground : on, step, was}, stands(), at);
      if (ids.length === 1 && isGroup(ids[0]) && ["out", "back", "ground"].includes(kind)) further(M, {kind, id: ids[0], was}, at);
      const names = new Set(M.holdersIn(V.groups || []).keys()), dead = [...V.focus, ...V.open.units].filter(id => isGroup(id) && !names.has(id));
      if (dead.length) say("seen", `${at}: the view has ${dead}, which is no group of it`);
      if (step.to && was.asked.length > 1 && was.asked.some(id => step.moved.includes(id)) && !V.focus.has(step.to)) say("seen", `${at}: ${was.asked} were in focus, and now ${[...V.focus]}`);
      // what was in the picture of a group that is gone is in the picture still
      const gone = was.asked.filter(id => isGroup(id) && !names.has(id) && id !== step.called?.[0]), asked = [...V.focus].map(M.blockAsked);
      const idle = new Set(CUT.pieces.filter(p => p.idle).map(p => p.id)), lost = [...was.at].find(([piece, before]) => !idle.has(piece) && before.some(id => gone.includes(id)) && !wayUp(piece).some(up => asked.includes(up)));
      if (lost) say("seen", `${at}: \`${lost[0]}\` was in the picture of ${gone}, which is now one of ${asked}`);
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
        if (i) { const step = M.turnStep(from, to); if (!step) { say("back", `${name}: no step is left of ${order.length - 1}`); break; } M.takeView(M.viewWith(M.viewData(), step)); if (!M.placed(V.groups).refused && step.now.some(id => isGroup(id) && !M.holdersIn(V.groups || []).has(id))) say("seen", `${name}: ${to}, a step is about ${step.now}, which is not all there`); }
        if (!same(view(), there)) say("back", `${name}: step ${i} ${to} gives ${JSON.stringify(view())} for ${JSON.stringify(there)}`);
      }
      if (M.turnStep(from, to)) say("back", `${name}: there are more steps than were taken`);
    }
    // a new step after one that was taken back leaves none to take again
    if (seen.length > 1) {
      M.takeView(M.viewWith(M.viewData(), M.turnStep("taken", "undone")));
      const step = M.asOneGroup([M.outlinePlace().blocks[0]]);
      if (!step.why) { M.keepStep(() => M.followStep(step), step); if (M.turnStep("undone", "taken")) say("back", `${name}: after a new step there is one to take again`); }
    }
  }
  // A look of an agent is a step where it changes the groups: taken back, the page is where it was, or stays where the reader went since
  M.takeView({outline: true, groups: null});
  Object.assign(M.STEPS, {taken: [], undone: []});
  const [first] = M.outlinePlace().blocks, looks = [{outline: true, part: "one", groups: [{name: "Mine", holds: [first]}]}, {outline: true, part: "another", tests: true}];
  M.takeView(looks[0]);
  M.keepStep(() => M.takeView({...looks[0], tests: true}));
  if (M.STEPS.taken.length) say("back", `${name}: a look with the same groups is a step`);
  M.takeView(looks[0]);
  M.keepStep(() => M.takeView(looks[1]));
  const looked = M.turnStep("taken", "undone"), backTo = (since, part) => { M.takeView({...looks[1], ...since}); M.takeView(M.viewWith(M.viewData(), looked)); if (!same([V.part, M.viewData().groups], [part, looks[0].groups])) say("back", `${name}: a look taken back gives ${JSON.stringify(M.viewData())}`); };
  backTo({}, "one");
  backTo({part: "a third"}, "a third");
  // A group that is looked at and goes whole into another is looked at by that one, whether it is dropped on it or all it holds is put in
  M.takeView({outline: true, groups: null});
  const [a, b, other] = M.outlinePlace().blocks;
  if (other) for (const step of [() => M.intoGroup([a, b], "group:Other"), () => M.droppedOn([a, b], "group:Other")]) {
    M.takeView({outline: true, focus: ["group:Mine"], groups: [{name: "Mine", holds: [a, b]}, {name: "Other", holds: [other]}]});
    if (M.placed(V.groups).refused) break;
    const s = step();
    if (!s.why) M.followStep(s);
    if (s.why || !same([...V.focus], ["group:Other"])) say("seen", `${name}: all of the group that is looked at goes into Other, and what is looked at is ${[...V.focus]}: ${s.why || ""}`);
  }
  // A group of the first two blocks in a block that is opened: taken out by its button, dropped on the ground around that block, or written so
  // by hand, it stands beside the block; and by the button back, or dropped on the block, it stands in it as it did
  M.takeView({outline: true});
  for (const [block, held] of Object.entries(CUT.inside).filter(([id, held]) => id !== `part:${data.root}` && held.filter(k => k !== id).length > 1).slice(0, 6)) {
    const two = held.filter(k => k !== block).slice(0, 2), id = "group:Runs", start = {outline: true, groups: [{name: "Runs", holds: two}]};
    M.takeView(start);
    const around = placeIn(wayUp(block));
    if (!CUT.known.has(id) || placeIn(wayUp(id)) !== block) continue;
    if (around) V.focus = new Set([around]); else if (CUT.parts[block]) V.part = null;
    M.openOutline(block);
    const O = M.outlineOf(), on = {...M.viewData()}, at = `${name} ${JSON.stringify(on)}`, bar = say => M.groupOffers([id]).find(o => o.say.startsWith(say))?.step, out = bar("out of ");
    // a block the picture passes through is what it is of, and has no ground around it
    if (!M.boxOwn(O, id) || !M.boxOwn(O, block)) continue;
    taken.beside = (taken.beside || 0) + 1;
    const ground = M.droppedOutside([id], O), hand = [{name: "Runs", holds: two, outside: block}];
    if (!same(out?.groups, hand) || !same(ground.groups, hand)) { say("further", `${at}: out of ${block} it is ${JSON.stringify(out?.groups)}, and on the ground ${JSON.stringify(ground.groups)}: ${ground.why}`); continue; }
    M.takeView({...on, groups: hand});
    if (placeIn(wayUp(id)) !== around) say("further", `${at}: out of ${block} it stands in ${placeIn(wayUp(id))}`);
    const back = bar("back in "), home = M.droppedOn([id], block);
    if (!same(back?.groups, start.groups) || !same(home.groups, start.groups)) say("further", `${at}: back in ${block} it is ${JSON.stringify(back?.groups)}, and dropped on it ${JSON.stringify(home.groups)}: ${home.why}`);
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
// puts both, by the name of that block, once what is dropped from elsewhere is in the group that block stands in
function gesture(M, ids, on, step, at) {
  const {isGroup, wayUp} = M, from = M.viewData(), up = wayUp(on).slice(1).find(isGroup), blocks = [on, ...ids];
  if (!isGroup(on) && !step.to) return;
  const pieces = M.CUT.pieces.map(p => p.id).filter(id => wayUp(id).some(k => blocks.includes(k))), stood = groups => { M.takeView({...from, groups}); return pieces.map(id => wayUp(id).filter(isGroup)); };
  const by = stood(step.groups);
  M.takeView(from);
  let last = null;
  const press = make => { const s = make(ids => ids.filter(id => M.CUT.known.has(id))); if (!s.why) { M.takeView({...from, groups: s.groups}); last = s; } };
  if (isGroup(on)) press(has => M.intoGroup(has(ids), on));
  else {
    if (up) press(has => M.intoGroup(has(ids.filter(id => !wayUp(id).includes(up))), up));
    press(has => M.asOneGroup(has(blocks)));
    press(() => M.calledNow(last.now[0], step.now[0].slice(6)));
  }
  if (!same(stood(M.V.groups), by)) say("gesture", `${at}: by its button it is ${JSON.stringify(last.groups)}, by the gesture ${JSON.stringify(step.groups)}`);
  M.takeView(from);
}
// The frame of the picture `O` that the group `id` stands in: that of what the picture is of (""), or an opened block
function frameOf(M, O, id) {
  const key = M.boxOwn(O, id), box = O.blocks.get(key) || O.frames.get(key);
  return box ? box.parent : null;
}
// A group that is taken out of a block stands in it no longer, and one that is dropped on the ground stands beside what the picture is of
function further(M, {kind, id, was}, at) {
  const {placeIn, wayUp, viewData, takeView, isGroup} = M, now = viewData(), place = placeIn(wayUp(id)), stood = was.place.get(id);
  if (kind === "out" && !isGroup(stood) && wayUp(id).includes(stood)) say("further", `${at}: it stood in ${was.way.get(id)}, and stands in ${wayUp(id)}`);
  const frame = kind === "ground" && frameOf(M, M.outlineOf(), id);
  if (frame) say("further", `${at}: it stands in ${place}, in the frame of ${frame}`);
  // out and back in, and back in and out, leave the group where it stood
  const [turn, back] = kind === "back" ? [() => M.outOfGroups([id]), "out"] : [() => M.backIn(id), "back in"];
  if (kind !== "ground" && !isGroup(stood) && !isGroup(place)) {
    const s = turn();
    if (!s.why) takeView({...now, groups: s.groups});
    if (s.why || placeIn(wayUp(id)) !== stood) say("further", `${at}: ${back} again it stands in ${placeIn(wayUp(id))}, and stood in ${stood}: ${s.why || ""}`);
    takeView(now);
  }
}
// What the bar offers of the blocks chosen is what can be done with them, and nothing that would change nothing
function offered(M, ids, at) {
  const {isGroup, placeIn, wayUp} = M, offers = M.groupOffers(ids), says = offers.map(o => o.say), outs = says.filter(s => s.startsWith("out of "));
  if (offers.some(o => o.step.why) || new Set(says).size !== says.length) say("offered", `${at}: the bar has ${JSON.stringify(offers.map(o => [o.say, o.step.why]))}`);
  const by = M.holdersIn(M.groupsByIds(M.V.groups)), from = [...new Set(ids.map(id => (isGroup(id) ? placeIn(wayUp(id)) : by.get(id))).filter(Boolean))], last = id => id.replace(/^(group|part):/, "").replace(/\$$/, "").split(isGroup(id) || id.startsWith("part:") ? "\n" : ".").pop();
  if (outs.length !== Math.min(1, from.length) || !from.every(id => outs[0].includes(last(id)))) say("offered", `${at}: of blocks in ${from} the bar has ${says}`);
}
// A step is none for a reason: what is to take a block stands in it, a name is another's or that of the rest, or all is as it asks
function refused(M, {kind, ids, to, on, text, step, frame}, at) {
  const {wayUp, isGroup, placeIn} = M, by = M.holdersIn(M.groupsByIds(M.V.groups)), goal = kind === "into" ? to : on, name = text.trim().split(/\s+/).join(" ");
  // a group of nothing the program has stands in no block, and goes with those it is written in
  const around = ids.some(id => wayUp(goal).includes(id)) || (!!by.get(goal) && wayUp(goal).length === 1), up = wayUp(goal).slice(1).find(isGroup);
  const there = id => by.get(id) === goal || (!isGroup(goal) && (by.get(id) ?? up) === up && wayUp(id).slice(1).includes(goal));
  // without the word that it stands further out it stands where it does
  const alone = () => { const now = M.viewData(), bare = held => held.map(h => (typeof h === "string" ? h : {name: h.name, holds: bare(h.holds), ...(h.outside && h.name !== to.slice(6) ? {outside: h.outside} : {})})); M.takeView({...now, groups: bare(now.groups)}); const at = placeIn(wayUp(to)); M.takeView(now); return at === placeIn(wayUp(to)); };
  // a group stays where it is where no word that it stands outside a block has it in another place
  const stays = id => isGroup(id) && placeIn(wayUp(id)) !== by.get(id) && !M.placesFor(M.groupsByIds(M.V.groups), id).next;
  const reason = {back: kind === "back" && (alone() || !M.placesFor(M.groupsByIds(M.V.groups), to).back), ground: kind === "ground" && !frame, one: false, into: around || ids.every(there), out: !ids.some(id => (isGroup(id) ? placeIn(wayUp(id)) : by.get(id)) && !stays(id)), apart: false, called: name === "the rest" || by.has(`group:${name}`), dropped: around || ids.every(there)}[kind];
  // or the group would come to hold something, and cannot stand outside what it is said to
  if (!reason && !(kind === "into" && step.why.includes("cannot stand outside"))) say("refused", `${at}: it is none, since ${step.why}`);
}
// What each step does to the groups a piece of the code stands in: a piece in a block that moves is in those of it that move with the block,
// and then in those the block comes to stand in; and any other stands where it stood
function moves(M, {kind, ground, ids, to, on, step, was}, now, at) {
  const {isGroup, wayUp, codeWay} = M, groups = way => way.filter(isGroup), made = step.now[0];
  // the groups around a block as it stood: of a group those it is written in, which one that holds nothing is too
  const above = id => (!id ? [] : isGroup(id) ? (function up(g) { const by = was.by.get(g); return by ? [by, ...up(by)] : []; })(id) : groups(was.way.get(id).slice(1)));
  const around = above(ids[0]).filter(up => ids.every(id => above(id).includes(up))), home = id => { const up = codeWay(id)[1]; return up ? groups(wayUp(up)) : []; };
  // dropped on a block of the code they stand in it, where they do so by the code, as far as no group has what they are written in; and else
  // in one group with it. Where a group stands that is dropped on the ground, `further` says
  const at_home = kind === "dropped" && !isGroup(on) && !step.to, astray = at_home && !ground && ids.find(id => !wayUp(id).slice(1).includes(on));
  if (astray) return say("moves", `${at}: \`${astray}\` stands in ${wayUp(astray)}`);
  const by_itself = id => { const way = codeWay(id), i = way.indexOf(on); return !isGroup(id) && i > 0 && !way.slice(1, i).some(k => was.by.has(k) && !ids.includes(k)); };
  if (kind === "dropped" && !isGroup(on) && step.to && ids.every(by_itself)) return say("moves", `${at}: ${ids} would stand in it by the code, and ${step.to} is made`);
  // no longer in the group that holds it: where the code has it, as far as that stands in the group `up`; and a group in a block that moves
  // goes with that
  const out = (moved, upOf) => id => {
    const up = upOf(id), way = was.way.get(id)?.slice(1) || [], block = isGroup(id) && way.slice(0, way.findIndex(isGroup) >>> 0).find(k => moved.includes(k));
    if (block) return groups(wayUp(block).slice(1));
    return !isGroup(id) && (!up || home(id).includes(up)) ? home(id) : up ? groups(wayUp(up)) : [];
  };
  // a group is taken out of the block of the code it stands in first, in the group it is written in
  const held = ids.filter(id => was.by.get(id) && (!isGroup(id) || was.place.get(id) === was.by.get(id))), all = [...was.by].filter(([, by]) => by === to).map(([id]) => id), beyond = id => was.by.get(was.by.get(id));
  const [moved, there] = {
    one: [ids, () => [made, ...around]],
    into: [ids, () => [to, ...above(to || made)]],
    out: [held, out(held, beyond)],
    apart: [all, out(all, beyond)],
    called: [[], null],
    back: [[], null],
    dropped: at_home ? [ids, out(ids, () => above(on)[0])] : isGroup(on) ? [ids, () => [on, ...above(on)]] : [[on, ...ids], () => [made, ...above(on)]],
  }[kind];
  for (const [piece, before] of was.at) {
    const way = was.ways.get(piece), first = way.findIndex(up => moved.includes(up));
    const is = first < 0 ? before.map(id => (kind === "called" && id === to ? made : id)) : [...groups(way.slice(0, first + 1)), ...there(way[first])];
    if (!same(now.get(piece), is)) return say("moves", `${at}: \`${piece}\` stood in ${JSON.stringify(before)}, is to stand in ${JSON.stringify(is)}, and stands in ${JSON.stringify(now.get(piece))}, by ${JSON.stringify(M.V.groups)}`);
  }
}
