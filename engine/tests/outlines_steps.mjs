// The steps a reader takes on the groups of a view, one after another: `node outlines_steps.mjs PLAN_JS ASKED_JSON` reads a list of
// programs, each the page's data and the views it starts from, takes steps drawn from ATLAS_SAMPLE_SEED on them (ATLAS_SAMPLE_N times as
// many), and prints what of the laws of a step it found broken, how many steps of each kind it took, and the groupings they gave, for the
// engine to read. What a step does is asked of every piece of the code by the groups it stands in, written here by hand from what the step
// says (docs/reference/mathematics.md, "An outline as a picture", steps). `engine/tests/outlines.rs` holds what is broken to be nothing.
import fs from "node:fs";
import {limited} from "./outlines_end.mjs";

const [planJs, askedJson] = process.argv.slice(2), {ATLAS_SAMPLE_SEED: seed = 1, ATLAS_SAMPLE_N: times = 1} = process.env;
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, CUT, takeView, viewData, saysBeside, askedAs, outlinePlace, outlineOf, openOutline, wayUp, codeWay, codeNamed, blockAsked, idsOf, placed, isGroup, holdersIn, groupsByIds, asOneGroup, intoGroup, outOfGroups, takenApart, calledNow, droppedOn, droppedOutside, backIn, placeIn, placesFor, groupOffers, dropSaid, groupsStand, followStep, STEPS, keepStep, turnStep, takeTurn, boxOwn, boxShowing, stepBoxes, stepSaid, rowOf, withoutEmpty, wayOf};";
const faults = {}, taken = {}, given = [], CODE_NAMES = new Map();
const say = (law, why) => (faults[law] ||= []).push(why);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

for (const {name, data, views} of JSON.parse(fs.readFileSync(askedJson, "utf8"))) {
  const M = limited(new Function("D", "window", model)(data, {}), name), {V, CUT, isGroup, wayUp, placeIn} = M, groupings = [];
  // splitmix32, by the program and the seed
  let state = [...name].reduce((s, c) => Math.imul(s ^ c.charCodeAt(0), 0x01000193) >>> 0, Number(seed) >>> 0);
  const below = n => { state = (state + 0x9e3779b9) >>> 0; let z = state; z = Math.imul(z ^ (z >>> 16), 0x21f0aaad); z = Math.imul(z ^ (z >>> 15), 0x735a2d97); return ((z ^ (z >>> 15)) >>> 0) % n; };
  const one = list => list[below(list.length)], some = (list, most) => [...new Set(Array.from({length: 1 + below(most)}, () => one(list)))];
  // what the packages, the modules, the classes and the functions of the program are called
  CODE_NAMES.set(M, new Set(CUT.pieces.flatMap(p => M.codeWay(p.id)).filter(id => !/^(group|part):/.test(id)).map(last)));
  // the groups each piece of the code stands in, the innermost first
  const groupsAt = id => wayUp(id).filter(isGroup), stands = () => new Map(CUT.pieces.map(p => [p.id, groupsAt(p.id)]));
  const view = () => { V.beside = M.saysBeside(); return M.viewData(); };

  for (const start of views) for (let run = 0; run < 2 * times; run++) {
    M.takeView({...start, outline: true});
    Object.assign(M.STEPS, {taken: [], undone: []});
    // of each step what it is about: the blocks as they were before it, and what they are after it, the first one first
    const seen = [view()], about = [];
    for (let n = 0; n < 6; n++) {
      const O = M.outlineOf(), blocks = [...O.blocks.values(), ...O.frames.values()].filter(b => b.id).map(b => b.id);
      if (!blocks.length) break;
      const groups = [...M.holdersIn(M.groupsByIds(V.groups)).keys()].filter(isGroup), ids = some(blocks, 3), on = one(blocks), text = one(["Runs", "group 1", " two  words", "the rest", one(groups)?.slice(6) || "x"]);
      const kind = one(["one", "one", "into", "out", "out", "back", "apart", "called", "dropped", "dropped", "ground"]), to = one(groups), others = ids.filter(id => id !== on);
      if (!to && !["one", "dropped"].includes(kind)) continue;
      // a group is taken out of a block it stands in, and back, more often than it is chosen among blocks
      if (["back", "ground"].includes(kind) || (kind === "out" && below(2))) ids.splice(0, ids.length, to);
      // what is dragged is in the picture, and what is of its place stands in that
      if (kind === "ground" && !blocks.includes(to)) continue;
      // a picture of several blocks, and one of a block that does not open, has no ground
      if (kind === "ground" && (O.place.blocks.includes(O.place.asked?.[0]) || O.place.asked?.length > 1)) {
        if (!M.droppedOutside(ids, O).why) say("further", `${name} ${JSON.stringify(view())}: the ground of ${O.place.asked} takes ${to}`);
        continue;
      }
      const at = `${name} ${JSON.stringify(view())}: ${kind} of ${ids}${["into", "apart", "called"].includes(kind) ? ` with ${to}` : kind === "dropped" ? ` on ${on}` : ""}`;
      const ground = O.place.through.at(-1) ?? O.place.asked?.[0] ?? null;
      if (kind === "ground" && ground === to) continue;
      const step = {one: () => M.asOneGroup(ids), into: () => M.intoGroup(ids, to), out: () => M.outOfGroups(ids), apart: () => M.takenApart(to), called: () => M.calledNow(to, text), dropped: () => M.droppedOn(ids, on), back: () => M.backIn(to), ground: () => M.droppedOutside(ids, O)}[kind]();
      if (ids.every(id => CUT.known.has(id))) offered(M, ids, at, below(3) === 0);
      const code = one(blocks.filter(id => !isGroup(id)));
      if (code && !M.droppedOutside([code], O).why) say("further", `${at}: the ground takes ${code}, which is no group`);
      // what stands on the ground is on it already
      if (kind === "ground" && !step.why && !frameOf(M, O, to)) say("further", `${at}: it stood in ${ground}, which the ground is, and is put in ${step.at}`);
      if (step.why) { refused(M, {kind, ids: kind === "dropped" ? others : ids, to, on, text, step, frame: kind === "ground" && frameOf(M, O, to)}, at); continue; }
      const was = {at: stands(), place: new Map(groups.map(id => [id, placeIn(M.wayUp(id))])), ways: new Map(CUT.pieces.map(p => [p.id, wayUp(p.id)])), way: new Map([...blocks, ...groups, ground].filter(Boolean).map(id => [id, wayUp(id)])), by: M.holdersIn(M.groupsByIds(V.groups)), code: new Map(groups.map(id => [id, M.codeNamed(id)])), asked: [...V.focus].map(M.blockAsked)};
      if (kind === "dropped") gesture(M, others, on, step, at);
      const words = kind === "dropped" || kind === "ground" ? M.dropSaid(kind === "ground" ? null : on, step) : null, had = holding(M, V.groups);
      const boxes = M.stepBoxes(O, step), before = {called: [to], apart: [to], back: [to]}[kind] ?? (kind === "dropped" && step.to && !isGroup(on) ? [on] : ids.filter(id => step.moved.includes(id))), stood = showing(M, O, before);
      const kept = M.keepStep(() => M.followStep(step), step);
      kept.stood = [n, n + 1];
      // what is where it is asked to be is asked nothing more
      const those = list => list.filter(id => CUT.known.has(id)), again = {into: () => M.intoGroup(those(ids), to), ground: () => M.droppedOutside(ids, M.outlineOf()), dropped: () => (step.to && step.to !== on ? {why: "a group of its own"} : M.droppedOn(those(others), on))}[kind]?.();
      if (again && !again.why) say("moves", `${at}: asked again it is a step still, to ${JSON.stringify(again.groups)}`);
      if (words !== null) dropped(M, {ids: kind === "dropped" ? others : ids, on: kind === "ground" ? null : on, step, was}, words, at);
      if (["one", "into"].includes(kind)) for (const id of ids.filter(id => id !== step.to && (!isGroup(id) || holding(M, V.groups).includes(id)) && M.wayUp(id)[1] !== step.to)) say("moves", `${at}: \`${id}\` does not stand in ${step.to} itself: ${M.wayUp(id)}`);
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
      // code that comes out is named by a group no more where it stands in that one without
      if (!why && ["out", "apart"].includes(kind)) for (const id of step.moved.filter(id => held.includes(id))) {
        const without = (function left(held) { return held.flatMap(h => (typeof h === "string" ? (M.idsOf(h).includes(id) ? [] : [h]) : [{...h, holds: left(h.holds)}])); })(M.groupsByIds(V.groups)), up = wayUp(id).slice(1).find(isGroup), full = M.withoutEmpty(without);
        if (up && M.wayOf(id, M.placed(full.length ? full : null).moved).slice(1).find(isGroup) === up) say("moves", `${at}: ${id} is named in ${up}, where it stands without: ${JSON.stringify(V.groups)}`);
      }
      if (M.placed(V.groups).unknown.some(u => u.apart)) say("grouping", `${at}: a group is to stand outside a block it has nothing in`);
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
      // the box that is lit shows what the step is about after it, and takes the place it had itself, or else that of what the step was about
      const after = {called: step.called?.slice(1), apart: step.moved, out: step.moved, back: [to]}[kind] ?? (step.to ? [step.to] : kind === "dropped" ? [on] : ground ? [ground] : ids), shown = M.outlineOf(), box = boxes(shown);
      about.push([before, after]);
      if (box.to !== (showing(M, shown, after) ?? showing(M, shown, step.moved))) say("lit", `${at}: ${box.to} is lit, and it is about ${after}`);
      if (box.from !== ([...O.blocks.keys(), ...O.frames.keys()].includes(box.to) ? box.to : M.boxOwn(O, after[0]) ?? stood)) say("lit", `${at}: ${box.to} stands where ${box.from} was, and it was about ${before}`);
      row(M, below, at);
      const now = M.outlineOf(), said = M.stepSaid(now, kept), away = ids => ids.filter(id => !M.boxOwn(now, id));
      // what the picture shows neither by itself nor by the group it went into, the words name, or count, and say what each stands in; and each
      // group that is gone by the step
      const takes = step.to ? [step.to] : kind === "dropped" ? [on] : step.moved, told = away(takes).length ? away(step.moved) : [], up = id => { const [, at, over] = wayUp(id); return isGroup(at) && over && placeSaid(M, over) !== "at the top" ? placeSaid(M, over) : ""; }, parted = had.filter(id => !groupsIn(V.groups).includes(id) && id !== step.called?.[0]);
      if (!!(told.length + parted.length) !== !!said || (told.length === 1 && !said.includes(named(M, told[0]))) || told.some(id => !said.includes(placeSaid(M, wayUp(id)[1])) || !said.includes(up(id))) || (told.length && !/ now stands? /.test(said))) say("seen", `${at}: ${told} is not in the picture, and it says "${said}"`);
      if (said.includes(" gone, and undo ") !== !!parted.length || (parted.length === 1 && !said.includes(`${last(parted[0])} is gone`))) say("seen", `${at}: ${parted} is gone by it, and it says "${said}"`);
      // a block is opened by the reader now and then, which is no step
      const closed = [...now.blocks.values()].filter(b => b.opens);
      if (below(3) === 0 && closed.length) { M.openOutline(one(closed).id); since(M, step, at); seen[seen.length - 1] = view(); M.STEPS.taken.at(-1).gave = view(); }
    }
    // taken back one by one the views are those there were, and taken again they are those that came
    for (const [from, to, order] of [["taken", "undone", [...seen].reverse()], ["undone", "taken", seen]]) {
      for (const [i, there] of order.entries()) {
        if (i) {
          const O = M.outlineOf(), step = M.turnStep(from, to), [k] = step?.stood || [], boxes = step && M.stepBoxes(O, step), [after, before] = to === "undone" ? about.at(-i) : [...about[i - 1]].reverse(); if (!step) { say("back", `${name}: no step is left of ${order.length - 1}`); break; } M.takeTurn(step);
          const shown = M.outlineOf(), box = boxes(shown);
          if (box.to !== (showing(M, shown, after.filter(id => !isGroup(id) || CUT.known.has(id))) ?? showing(M, shown, step.moved))) say("lit", `${name} ${JSON.stringify(view())}: ${to}, ${box.to} is lit, and it is about ${after}`);
          row(M, below, `${name} ${JSON.stringify(view())}: ${to}`);
          if (!same(step.stood, to === "undone" ? [step.stood[1] + 1, step.stood[1]] : [k, k + 1])) say("back", `${name}: ${to}, the page stood ${step.stood}`); if (to === "undone" && M.stepSaid(M.outlineOf(), step).includes(" gone, and undo ")) say("seen", `${name}: a group is told to be gone by a step that is taken back`); if (!M.placed(V.groups).refused && step.now.some(id => isGroup(id) && !M.holdersIn(V.groups || []).has(id))) say("seen", `${name}: ${to}, a step is about ${step.now}, which is not all there`); }
        if (!same(view(), there)) say("back", `${name}: step ${i} ${to} gives ${JSON.stringify(view())} for ${JSON.stringify(there)}`);
      }
      if (M.turnStep(from, to)) say("back", `${name}: there are more steps than were taken`);
    }
    // the reader looks elsewhere between a step and what takes it back or again: what they look at then stays in the picture
    for (let n = 0; n < 2 * (seen.length - 1); n++) {
      const [from, to] = M.STEPS.taken.length && (below(2) || !M.STEPS.undone.length) ? ["taken", "undone"] : ["undone", "taken"], shown = [...CUT.known].filter(id => CUT.pieces.some(p => !p.idle && wayUp(p.id).includes(id)));
      if (!M.STEPS[from].length || !shown.length) break;
      Object.assign(V, {part: null, beside: below(2) === 0, focus: new Set(some(shown, 2).map(M.askedAs))});
      if (below(4) === 0) Object.assign(V, {focus: new Set(), part: one(Object.keys(CUT.parts).map(part => part.slice(5)))});
      const looked = JSON.stringify(view()), asked = [...V.focus].map(M.blockAsked).concat(V.part ? `part:${V.part}` : []), before = CUT.pieces.filter(p => !p.idle && wayUp(p.id).some(up => asked.includes(up))).map(p => [p.id, wayUp(p.id)]);
      // who looks at what the step left them looking at is led back to what they looked at before it
      const stayed = M.STEPS[from].at(-1).gave.focus, led = stayed?.length && same([...V.focus], stayed);
      const step = M.turnStep(from, to);
      M.takeTurn(step);
      if (M.placed(V.groups).refused) continue;
      const names = M.holdersIn(M.groupsByIds(V.groups)), dead = [...V.focus, ...V.open.units].filter(id => isGroup(id) && !names.has(id)), now = [...V.focus].map(M.blockAsked).concat(V.part ? `part:${V.part}` : []);
      if (dead.length) say("seen", `${name} ${looked}: ${to}, the view has ${dead}, which is no group of ${JSON.stringify(V.groups)}`);
      if (![...M.outlineOf().blocks.values()].some(b => !b.rest) && before.length) say("seen", `${name} ${looked}: ${to}, nothing is in the picture of ${now} with ${JSON.stringify(V.groups)}`);
      // of what is looked at a block is gone where it was a group and is none, or where no code and no block of constants alone stands in it
      const gone = asked.filter(id => (isGroup(id) ? !names.has(id) : !CUT.pieces.some(p => p.idle !== "always" && wayUp(p.id).includes(id)) && !CUT.inside[id]?.some(k => k !== id && !CUT.bare.has(k)))), out = before.filter(([, way]) => way.some(up => gone.includes(up))).map(([id]) => id).find(id => !wayUp(id).some(up => now.includes(up)));
      if (out && !led) say("seen", `${name} ${looked}: ${to}, \`${out}\` was in the picture, which is now of ${now} with ${JSON.stringify(V.groups)}`);
    }
    // a new step after one that was taken back leaves none to take again
    if (seen.length > 1 && M.STEPS.taken.length) {
      M.takeTurn(M.turnStep("taken", "undone"));
      Object.assign(V, {focus: new Set(), part: null, beside: false});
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
  const took = M.stepSaid(M.outlineOf(), M.STEPS.taken.at(-1));
  if (!took.startsWith("Mine is gone, and undo ")) say("seen", `${name}: a look takes Mine away, and it says "${took}"`);
  const looked = M.turnStep("taken", "undone"), backTo = (since, part) => { M.takeView({...looks[1], ...since}); M.takeTurn(looked); if (!same([V.part, M.viewData().groups], [part, looks[0].groups])) say("back", `${name}: a look taken back gives ${JSON.stringify(M.viewData())}`); };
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
  // All that stands in what is looked at goes into a group elsewhere: that group is looked at then, and what is looked at has blocks; and taken
  // back it is as it was
  M.takeView({outline: true, groups: null});
  for (const [block, held] of Object.entries(CUT.inside).filter(([, held]) => held.every(id => CUT.known.has(id) && !isGroup(id))).slice(0, 6)) {
    const other = CUT.top.concat(Object.values(CUT.parts).flat()).find(id => !wayUp(id).includes(block) && !wayUp(block).includes(id)), before = CUT.parts[block] ? {outline: true, part: block.slice(5)} : {outline: true, focus: [M.askedAs(block)]};
    if (!other || held.includes(block)) continue;
    M.takeView({...before, groups: null});
    const start = view(), s = M.asOneGroup([...held, other]), at = `${name} ${JSON.stringify(start)}: ${[...held, other]} as one group`;
    if (s.why) { say("seen", `${at} is none, since ${s.why}`); continue; }
    M.keepStep(() => M.followStep(s), s);
    taken.emptied = (taken.emptied || 0) + 1;
    const left = CUT.pieces.some(p => !p.idle && wayUp(p.id).includes(block)), shown = [...M.outlineOf().blocks.values()].filter(b => !b.rest);
    if (!left && (!same([...V.focus], [s.to]) || V.part)) say("seen", `${at}: what is looked at is ${[...V.focus]} ${V.part}`);
    if (!shown.length && CUT.pieces.some(p => !p.idle && wayUp(p.id).includes(s.to))) say("seen", `${at}: no block is in the picture of ${[...V.focus]} ${V.part}`);
    M.takeTurn(M.turnStep("taken", "undone"));
    if (!same(view(), start)) say("back", `${at}, taken back, gives ${JSON.stringify(view())}`);
    M.takeView({outline: true, groups: null});
  }
  // And where all of a group that stands outside a part goes into a group that stands in it, that one is looked at, not all of the part
  for (const [part, blocks] of Object.entries(CUT.parts)) {
    const block = blocks.find(id => CUT.inside[id]?.length && !CUT.inside[id].includes(id) && CUT.inside[id].every(k => CUT.known.has(k)) && CUT.pieces.some(p => !p.idle && wayUp(p.id).includes(id))), beside = blocks.find(id => id !== block);
    if (!block || !beside) continue;
    const held = CUT.inside[block];
    M.takeView({outline: true, focus: ["group:Mine"], groups: [{name: "Mine", holds: [block], outside: part}, {name: "Other", holds: [beside]}]});
    const s = M.intoGroup(held, "group:Other");
    if (s.why || !wayUp("group:Other").includes(part)) continue;
    M.keepStep(() => M.followStep(s), s);
    taken.outside = (taken.outside || 0) + 1;
    if (!CUT.pieces.some(p => !p.idle && wayUp(p.id).includes(block)) && !same([...V.focus], ["group:Other"])) say("seen", `${name}: ${held} go out of Mine, which stands outside ${part}, into Other, and what is looked at is ${[...V.focus]}`);
  }
  M.takeView({outline: true, groups: null});
  // Of blocks beside one another no one is the ground, so what stands in an opened one is not taken out there
  if (other) {
    M.takeView({outline: true, focus: ["group:Wide", M.askedAs(other)], beside: true, groups: [{name: "Wide", holds: [a, {name: "In", holds: [b]}]}], open: {units: ["group:Wide"]}});
    const O = M.outlineOf();
    if (O.place.asked?.length > 1 && M.boxOwn(O, "group:In") && !M.droppedOutside(["group:In"], O).why) say("further", `${name}: the ground beside ${O.place.asked} takes a group out of one of them`);
    M.takeView({outline: true, groups: null});
  }
  // Of groups that are refused each is named, and can be taken apart alone; no new one can be made, and the bar says why
  if (b) {
    const refused = [{name: "Mine", holds: [a]}, {name: "Other", holds: [b, {name: "In", holds: [a]}]}];
    M.takeView({outline: true, groups: refused});
    const why = M.placed(V.groups).refused, stand = M.groupsStand(M.outlineOf()), apart = M.takenApart("group:Mine"), inner = M.takenApart("group:In"), offers = M.groupOffers([b]);
    if (!why || !same(stand.map(g => [g.id, g.why]), [["group:In", "refused"], ["group:Mine", "refused"], ["group:Other", "refused"]])) say("offered", `${name}: refused since ${why}, the groups are ${JSON.stringify(stand)}`);
    if (!same([apart.groups, inner.groups], [[refused[1]], [refused[0], {name: "Other", holds: [b]}]])) say("offered", `${name}: of refused groups Mine is taken apart to ${JSON.stringify(apart)}, and In to ${JSON.stringify(inner)}`);
    if (!same(offers.map(o => [o.say, o.step.why]), [["as one group", why]]) || !offers[0].title.includes(why)) say("offered", `${name}: while the groups are refused the bar has ${JSON.stringify(offers)}`);
    // nor does a block come out of what is not drawn, where the group around the two that name it would have it alone then
    M.takeView({outline: true, groups: [{name: "Outer", holds: [{name: "Mine", holds: [a]}, {name: "Other", holds: [a]}]}]});
    const outer = M.groupOffers([a]).map(o => o.say);
    if (!same(outer, ["as one group"])) say("offered", `${name}: while the groups are refused the bar has ${outer} for ${a}`);
    // an address may have what is no grouping: the row has no group of it
    M.takeView({outline: true, groups: [{name: "Mine", holds: 3}]});
    if (!M.placed(V.groups).refused || M.rowOf(M.outlineOf(), []).some(p => p.group)) say("row", `${name}: of what is no grouping the row has ${JSON.stringify(M.rowOf(M.outlineOf(), []))}`);
    M.takeView({outline: true, groups: null});
  }
  // A group of nothing the program has can be said to stand outside what no group can: a block that is put in it, or dropped on it, is refused
  // for that, in the words the grouping is refused with where it is written so by hand
  const none = (outside, ...held) => [{name: "Mine", holds: [b]}, {name: "None", holds: ["ext:none", ...held], outside}], full = outside => none(outside, a);
  const never = b && data.nodes.map(n => n.id).find(id => !M.placed(none(id)).refused && M.placed(full(id)).refused?.includes("cannot stand outside"));
  if (never) {
    M.takeView({outline: true, groups: none(never)});
    const {refused: why} = M.placed(full(never)), steps = [M.intoGroup([a], "group:None"), M.droppedOn([a], "group:None")];
    taken.never = (taken.never || 0) + 1;
    if (steps.some(step => step.why !== why)) say("refused", `${name}: ${a} into a group outside ${never} is none, since ${steps.map(step => step.why)}, and not since ${why}`);
    M.takeView({outline: true, groups: null});
  }
  // The ground is what the blocks of the picture stand in, whatever that is of, also a package the program passes through that is asked for by
  // its name: a group of one of its blocks that stands there is on it already
  M.takeView({outline: true, groups: null});
  for (const block of [...new Set(CUT.pieces.flatMap(p => M.codeWay(p.id).slice(1)))].filter(id => !id.startsWith("part:")).slice(0, 12)) {
    const place = {outline: true, focus: [M.askedAs(block)]};
    M.takeView({...place, groups: null});
    const [held] = M.outlinePlace().blocks.filter(id => id !== block);
    if (!held) continue;
    M.takeView({...place, groups: [{name: "Runs", holds: [held]}]});
    const O = M.outlineOf();
    if (M.placed(V.groups).refused || frameOf(M, O, "group:Runs") !== "" || O.place.asked?.length > 1 || O.place.blocks.includes(O.place.asked?.[0])) continue;
    taken.there = (taken.there || 0) + 1;
    const step = M.droppedOutside(["group:Runs"], O);
    if (!step.why) say("further", `${name} ${JSON.stringify(view())}: Runs stands on the ground, and dropped there it is put in ${step.at}`);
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
    // however far out it is said to stand, also where the picture tells two places as one, the bar has the way back in where there is one
    const row = M.codeWay(two[0]).slice(1);
    for (const outside of row.slice(row.indexOf(block))) {
      M.takeView({...on, groups: [{name: "Runs", holds: two, outside}]});
      if (goesBack(M, id) !== !!bar("back in ")) say("further", `${at}: outside ${outside} the bar has ${M.groupOffers([id]).map(o => o.say)}`);
    }
  }
  given.push(groupings);

  // What was opened since a step stays open when that is taken back, and nothing else is other than before it
  function since(M, step, at) {
    const now = view(), {from, gave} = M.STEPS.taken.at(-1), before = new Set(gave.open?.units), had = holding(M, from.groups), opened = (now.open?.units || []).filter(id => !before.has(id) && (!isGroup(id) || had.includes(id === step.called?.[1] ? step.called[0] : id)));
    V.tests = !V.tests;
    const turn = (from, to) => M.takeTurn(M.turnStep(from, to));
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
  // out and back in, and back in and out, leave the group where it stood, as long as there is something else in what it is out of
  const [turn, back] = kind === "back" ? [() => M.outOfGroups([id]), "out"] : [() => M.backIn(id), "back in"];
  if (kind !== "ground" && !isGroup(stood) && !isGroup(place) && (!stood || M.CUT.pieces.some(p => !p.idle && wayUp(p.id).includes(stood)))) {
    const s = turn();
    if (!s.why) takeView({...now, groups: s.groups});
    if (s.why || placeIn(wayUp(id)) !== stood) say("further", `${at}: ${back} again it stands in ${placeIn(wayUp(id))}, and stood in ${stood}: ${s.why || ""}`);
    takeView(now);
  }
}
// the last of the names of an id, by which the words of a step call it, that of a group or a part told from the code that goes by it; and what
// they call what a thing stands in
function last(id) { return /^(group|part):/.test(id) ? id.replace(/^(group|part):/, "") : id.replace(/\$$/, "").split(/[.]|::/).pop(); }
function named(M, id) { return (/^(group|part):/.test(id) && CODE_NAMES.get(M).has(last(id)) ? `the ${id.split(":")[0]} ` : "") + last(id); }
function placeSaid(M, at) { return !at ? "beside the parts" : at.startsWith("part:") && Object.keys(M.CUT.parts).length < 2 ? "at the top" : `in ${named(M, at)}${/^(?!group:).*\$$/.test(at) ? " itself" : ""}`; }
// The box of the picture `O` that shows the first of `ids` that it shows: its own, or that of the innermost block around it that has one
function showing(M, O, ids) { return ids.map(id => M.boxShowing(O, [id])).find(Boolean) ?? null; }
// The row over the picture: the ways back and again stand first in it, whatever the folds and the groups are, and tell how many steps are left;
// and each group says where it stands, but at the top and where all of the program stands
function row(M, below, at) {
  const {STEPS, CUT, wayUp} = M, folds = ["tests", "a", "b", "c"].slice(0, below(5)), O = M.outlineOf(), row = M.rowOf(O, folds), groups = row.flatMap(p => (p.group ? [p.group] : [])), left = [STEPS.taken.length, STEPS.undone.length];
  if (!same(row.map(p => Object.keys(p)[0]), [...(groups.length || left.some(Boolean) ? ["turns"] : []), ...folds.map(() => "fold"), ...groups.map(() => "group")]) || !same(row.flatMap(p => (p.fold ? [p.fold] : [])), folds)) say("row", `${at}: with ${folds} the row is ${JSON.stringify(row)}`);
  if (row[0]?.turns && !same(row[0].turns.map(t => [t.text, t.left, t.again]), [["undo", left[0], false], ["redo", left[1], true]])) say("row", `${at}: ${left} steps are left, and the row has ${JSON.stringify(row[0].turns)}`);
  if (!same(groups.map(g => g.id), M.groupsStand(O).map(g => g.id))) say("row", `${at}: the row has ${groups.map(g => g.id)}`);
  for (const g of groups.filter(g => !["empty", "refused"].includes(g.why))) {
    const up = wayUp(g.id)[1], where = placeSaid(M, up), all = !up || where === "at the top" || CUT.top.every(id => wayUp(id).slice(1).includes(up));
    if (g.where !== where || g.tells === all) say("row", `${at}: ${g.id} stands ${where}, and its name ${g.tells ? "tells" : "does not tell"} "${g.where}"`);
  }
}
// the groups a grouping names, those in others too; and those of them that hold something
function holding(M, given) { const {holds} = M.placed(given); return groupsIn(given).filter(id => holds.has(id)); }
function groupsIn(given) { return (given || []).flatMap(h => (typeof h === "string" ? [] : [`group:${h.name}`, ...groupsIn(h.holds)])); }
// What a step does with each of `ids`, asked of where they stood and where they stand: which moved, but for one that went along with another
// it stands in, what those stood in and stand in no longer, and what they stand in now
function done(M, ids, way) {
  const upTo = (way, up) => (way.includes(up) ? way.slice(0, way.indexOf(up)) : null), along = id => ids.some(up => upTo(way.get(id), up) && same(upTo(way.get(id), up), upTo(M.wayUp(id).slice(1), up))), moved = ids.filter(id => (!M.isGroup(id) || M.CUT.known.has(id)) && !along(id) && M.placeIn([id, ...way.get(id)]) !== M.placeIn(M.wayUp(id))), once = list => [...new Set(list)].filter(Boolean);
  return {moved, now: id => M.wayUp(id).slice(1), left: once(moved.map(id => M.placeIn([id, ...way.get(id)])).filter((up, i) => !M.wayUp(moved[i]).includes(up)))};
}
// Whether the group `id` would stand further in, in the place it has, without the word that it stands outside a block, as far as the picture
// tells it
function goesBack(M, id) {
  const now = M.viewData(), bare = held => held.map(h => (typeof h === "string" ? h : {name: h.name, holds: bare(h.holds), ...(h.outside && `group:${h.name}` !== id ? {outside: h.outside} : {})})), at = M.placeIn(M.wayUp(id));
  M.takeView({...now, groups: bare(now.groups || [])});
  const goes = M.placeIn(M.wayUp(id)) !== at && (!at || M.wayUp(id).slice(1).includes(at));
  M.takeView(now);
  return goes;
}
// The words by which a block is let go of say what the step then did: how many blocks moved, and out of what, into what, back in what, or with
// what they are one group
function dropped(M, {ids, on, step, was}, words, at) {
  const way = new Map(ids.map(id => [id, was.way.get(id).slice(1)])), {moved, now, left} = done(M, ids, way), [, n, verb, names] = words.match(/^(?:(\d+) blocks )?(out of|into|back in|one group with) (.+?)(?: itself)?$/) || [], told = why => say("words", `${at}: "${words}": ${why}`);
  if (!verb) return told("it says nothing that is known");
  if (Number(n || 1) !== Math.max(1, moved.length)) told(`${moved} moved`);
  const right = {
    "out of": () => left.length && moved.every(id => left.includes(M.placeIn([id, ...way.get(id)]))) && left.every(up => names.includes(named(M, up).replace(/ itself$/, ""))),
    into: () => on && names === named(M, on) && moved.every(id => now(id)[0] === on),
    "back in": () => (on ? names.endsWith(last(on)) && moved.every(id => now(id).includes(on)) : !left.length),
    "one group with": () => on && names.endsWith(last(on)) && [on, ...moved].every(id => now(id)[0] === step.to) && !was.by.has(step.to),
  }[verb]();
  if (!right) told(`${moved.map(id => `${id} stood in ${way.get(id)} and stands in ${now(id)}`).join("; ")}`);
  // a new group has the name of the block that was there, or the first after it that no other has
  if (verb === "one group with") { let k = 1, name = last(on); while (was.by.has(`group:${name}`)) name = `${last(on)} ${++k}`; if (step.to !== `group:${name}`) told(`it is called ${step.to}, and not ${name}`); }
}
// What the bar offers of the blocks chosen is each step that can be taken with them and none that would change nothing; and the words of each
// say what it does, which `take` asks of where the blocks stand after it
function offered(M, ids, at, take) {
  const {isGroup, placeIn, wayUp} = M, offers = M.groupOffers(ids), says = offers.map(o => o.say), alone = ids.length === 1 && isGroup(ids[0]), outs = says.filter(s => s.startsWith("out of ") || (!alone && s.startsWith("back in ")));
  if (offers.some(o => o.step.why) || new Set(says).size !== says.length) say("offered", `${at}: the bar has ${JSON.stringify(offers.map(o => [o.say, o.step.why]))}`);
  const by = M.holdersIn(M.groupsByIds(M.V.groups)), way = new Map(ids.map(id => [id, wayUp(id).slice(1)])), from = [...new Set(ids.map(id => (isGroup(id) ? placeIn(wayUp(id)) : by.get(id))).filter(Boolean))];
  if (outs.length !== Math.min(1, from.length)) say("offered", `${at}: of blocks in ${from} the bar has ${says}`);
  // a group among them takes the others, unless they stand in it, or it in one of them
  const into = ids.length > 1 ? ids.filter(isGroup).filter(to => { const others = ids.filter(id => id !== to); return !others.some(id => wayUp(to).includes(id)) && others.some(id => way.get(id)[0] !== to); }) : [];
  if (!says.includes("as one group") || !same(says.filter(s => s.startsWith("into ")).map(s => last(s.replace(/^into (the group )?/, "group:"))).sort(), into.map(last).sort())) say("offered", `${at}: a group can be made of ${ids}, and ${into} can take the others: the bar has ${says}`);
  if (!take) return;
  const start = M.viewData();
  for (const {say: words, title, step, names} of offers) {
    M.takeView({...start, groups: step.groups});
    // a group whose blocks were chosen beside it holds nothing then
    const all = ids.filter(id => !isGroup(id) || M.CUT.known.has(id)), {moved, now, left} = done(M, ids, way), to = into.find(to => [`into ${last(to)}`, `into the group ${last(to)}`].includes(words)), wrong = why => say("offered", `${at}: the bar says "${words}": ${why}: ${ids.map(id => `${id} stood in ${way.get(id)} and stands in ${now(id)}`).join("; ")}`);
    if (words === "as one group" ? !names || by.has(step.to) || !all.every(id => now(id)[0] === step.to) : names) wrong("a new group has them all, and asks for its name");
    if (words.startsWith("into ") && title !== `what else is chosen stands in ${words.slice(5)}`) wrong(`its title is "${title}"`);
    if (words.startsWith("into ") && !all.every(id => id === to || now(id)[0] === to)) wrong("the others stand in it");
    if (words.startsWith("out of ") && !(left.length && left.every(up => words.includes(last(up))))) wrong(`they are out of ${left}`);
    if (words.startsWith("back in ") && (left.length || !moved.length || !moved.every(id => words.includes(last(placeIn([id, ...now(id)])))))) wrong("they stand in it");
    if (!/^(as one group$|into |out of |back in )/.test(words)) wrong("it says nothing that is known");
  }
  M.takeView(start);
}
// A step is none for a reason: what is to take a block stands in it, a name is another's or that of the rest, or all is as it asks
function refused(M, {kind, ids, to, on, text, step, frame}, at) {
  const {wayUp, isGroup, placeIn} = M, by = M.holdersIn(M.groupsByIds(M.V.groups)), goal = kind === "into" ? to : on, name = text.trim().split(/\s+/).join(" ");
  // a group of nothing the program has stands in no block, and goes with those it is written in
  const around = ids.some(id => wayUp(goal).includes(id)) || (!!by.get(goal) && wayUp(goal).length === 1), up = wayUp(goal).slice(1).find(isGroup);
  const there = id => by.get(id) === goal || (!isGroup(goal) && (by.get(id) ?? up) === up && wayUp(id).slice(1).includes(goal));
  // a group stays where it is where no word that it stands outside a block has it in another place
  const stays = id => isGroup(id) && placeIn(wayUp(id)) !== by.get(id) && !M.placesFor(M.groupsByIds(M.V.groups), id).next;
  const reason = {back: kind === "back" && !goesBack(M, to), ground: kind === "ground" && !frame, one: false, into: around || ids.every(there), out: !ids.some(id => (isGroup(id) ? placeIn(wayUp(id)) : by.get(id)) && !stays(id)), apart: false, called: name === "the rest" || (by.has(`group:${name}`) && (name === to.slice(6) || step.why.includes("is taken"))), dropped: around || ids.every(there)}[kind];
  // or the group would come to hold something, and cannot stand outside what it is said to
  if (!reason && !(isGroup(goal || "") && step.why.includes("cannot stand outside"))) say("refused", `${at}: it is none, since ${step.why}`);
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
