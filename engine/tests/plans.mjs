// The finest plan Atlas builds of a route, as facts in the language of a `.plan` file, and what its pictures do with
// it: `node plans.mjs PLAN_JS DATA_JSON ROUTE...` prints one JSON object per route. `engine/tests/plans.rs` hands it the
// page's data of a program and compares the facts with the plan written down beside the program.
//
// - `step PATH`, `choice PATH`: an occurrence (a call, by the names on its path from the route) and a choice; a call
//   that may run one of several functions says how many (`step PATH one of N`);
// - `line A > B CHANNEL`: a line of the plan, its channel `value`, `own`, `reached`, `call` or `back`;
// - `home VALUE FRAME`: the frame a value stands in when every step is open (`outside` when none holds it);
// - `side PLACE left|right|between|both`: where a place of the world stands, decided on the closed picture.
//
// Beside the facts it gives the faults of the pictures: for every set of open steps, the oracle's (each box that can
// still be opened refines the picture), the quotient's (each line of the picture is the image of the fine lines
// that cross a block's border, by channel and count) and the merge's (each line of the picture the page draws, its
// siblings merged, has both its ends among its boxes: `ends`).
import fs from "node:fs";
import path from "node:path";

const [planJs, dataJson, ...routes] = process.argv.slice(2);
// the page inlines the model into its own script, so a name both declare is an error before the page draws anything:
// parse the page's script with the model in it, as the browser would
const page = fs.readFileSync(path.join(path.dirname(planJs), "index.html"), "utf8");
const script = page.split("<script>").find(s => s.includes("/*__PLAN__*/")).split("</script>")[0];
new Function(script.replace("/*__PLAN__*/", () => fs.readFileSync(planJs, "utf8")));
const D = JSON.parse(fs.readFileSync(dataJson, "utf8"));
// `ATLAS_FINE_BUDGET=n` cuts the plan as a large program's is cut (`plan.js`, `FINE_BUDGET`)
const window = process.env.ATLAS_FINE_BUDGET ? {ATLAS_FINE_BUDGET: Number(process.env.ATLAS_FINE_BUDGET)} : {};
const M = new Function("D", "window", fs.readFileSync(planJs, "utf8") + `
return {V, plan, compactOf, programStep, rankOf, carriable, LINE_MAPS, imageOf, coarsen, checkOpenings, libOpen, kindGroups, worldKindOf, refines, overviewOpen, OUT, classBlocks, inUnit, partOf, MAKEFILES, treeInfo, stepLabel, oneOf, typeLabel, sideOfRoles, familyOf, kindOf, byId, ordersOn, stepOf, opens, frameOf, valueBox, foldDirs, filePath, valuesOf, blocksNamed, closedFamily, typesIn, lightOf, cutBy, familyFrames, here, kindsOf, receiverReads, ranksIn, shapesOpen, shapesFold, isData, worldPlaceOf, placeOfType, focusOpen: typeof focusOpen === "function" ? focusOpen : null, overviewEntries, planBase, VIEWS, viewOf, dirsOf, worldUse, storageGroups, moduleSays, unitOfNode, standsIn, sumVariants, putInFocus, focusedAs, united, testCode,
  restOfFocus: () => FOCUS.rest,
  usesOfReading: s => { SIDE = s; try { return usesOf(); } finally { SIDE = null; } }};`)(D, window);
const {V} = M;

const SIDES = {in: "left", out: "right", mid: "between", both: "both"};
// every subset of the steps that open, up to this many steps; beyond it, each step alone and each pair
const ALL_SUBSETS = 6;
// `ATLAS_SAMPLE_OPENINGS=k` (with `ATLAS_SAMPLE_SEED`) asks k sets of open steps of each route, drawn from the seed and the
// route, instead of the sets above: `engine/tests/sample.rs` samples a large program's pictures this way, and
// `ATLAS_SAMPLE_DEADLINE` (milliseconds since the epoch) stops before a route that would start after it
const SAMPLED = Number(process.env.ATLAS_SAMPLE_OPENINGS || 0);
const SEED = Number(process.env.ATLAS_SAMPLE_SEED || 0) >>> 0;
const DEADLINE = Number(process.env.ATLAS_SAMPLE_DEADLINE || Infinity);
// mulberry32: a small generator whose stream a seed decides
function random(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const hash = text => [...text].reduce((h, c) => Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0, 2166136261);

function read(route) {
  V.route = route;
  for (const k of Object.keys(V.open)) V.open[k] = new Set();
  const C = M.plan(), F = window.atlasPlan.fine;
  const {nodes, name, occ, valueName, values, placeName} = namesOf(F);
  const facts = [];
  // a step that is a call into a family says how many functions it may run, as its label does
  for (const n of nodes.values()) {
    if (n.parent === null || n.parent === undefined) continue;
    const one = n.synthetic ? 0 : M.oneOf(n.key);
    facts.push(`${n.synthetic ? "choice" : "step"} ${name.get(n.id)}${M.treeInfo.get(n.key)?.recursive ? " recursive" : ""}${one ? ` one of ${one}` : ""}`);
  }
  const channel = (k, r) => k.startsWith("e:") ? "call" : k.startsWith("w:") ? (r ? "reached" : "own") : r ? "value reached" : "value";
  for (const P of F.pills.values()) {
    for (const [k, r] of P.D) facts.push(`line ${valueName(k)} > ${occ(P.id)} ${channel(k, r)}`);
    for (const [k, r] of P.C) facts.push(`line ${occ(P.id)} > ${valueName(k)} ${channel(k, r)}`);
    if (P.backTo) facts.push(`line ${occ(P.id)} > ${occ(P.backTo)} back`);
  }
  // where a value stands with every step open, each type as itself
  const open = new Set([...F.frames.values()].filter(f => f.step && !f.synthetic).map(f => f.step)), homes = homesOf(F, values);
  for (const [k, h] of homes) facts.push(`home ${values.get(k)} ${h ? occ(h) : "outside"}`);
  // where a place of the world stands, decided on the closed picture
  for (const k of new Set([...F.pills.values()].flatMap(P => [...P.D.keys(), ...P.C.keys()]))) {
    if (k.startsWith("e:")) { facts.push(`side entry left`); continue; }
    if (!k.startsWith("w:")) continue;
    const w = C.fine.ways.get(k), s = M.sideOfRoles([C.roles.get(k)].filter(Boolean), () => (w?.size === 1 ? [...w][0] : "mid"));
    facts.push(`side ${placeName(k)} ${SIDES[s]}`);
  }
  const faults = [...alternatives(F, occ), ...pictures(F, open, occ, homes, valueName), ...familyOpenings(), ...pickings(), ...folderOpenings([...C.fine.ways.keys()].map(M.filePath).filter(Boolean))];
  V.open.steps = new Set();
  faults.push(...orderings(() => [M.plan(), M.coarsen(window.atlasPlan.fine)]));
  if (window.ATLAS_FINE_BUDGET) faults.push(...cutOpenings(F, occ));
  return {facts: [...new Set(facts)].sort(), faults};
}

// The names the facts of a route's plan use: an occurrence by the labels on its path from the route, a value by its type, its
// name and the occurrence that made it, a place of the world by its term. Every value a line of the plan touches is named, in
// the order of the lines, so that two values the names do not tell apart are told apart by their count alike in every use
function namesOf(F) {
  // the names of the occurrences: the labels on the path from the route, a choice by its number in its step,
  // a second call of one name in one body by its count
  const order = new Map([...M.treeInfo.keys()].map((k, i) => [k, i]));
  const nodes = new Map();
  for (const [id, f] of F.frames) nodes.set(id, {id, parent: f.parent, key: f.step, synthetic: !!f.synthetic});
  for (const [id, P] of F.pills) if (!P.own) nodes.set(id, {id, parent: P.parent, key: P.steps[0], synthetic: false});
  const rank = n => n.synthetic ? Math.min(...[...nodes.values()].filter(m => m.parent === n.id).map(rank)) : order.get(n.key) ?? 1e9;
  const kids = new Map();
  for (const n of nodes.values()) { if (!kids.has(n.parent)) kids.set(n.parent, []); kids.get(n.parent).push(n); }
  const name = new Map();
  const visit = (parent, path) => {
    const ns = (kids.get(parent) || []).sort((a, b) => rank(a) - rank(b)), seen = new Map();
    let choices = 0;
    for (const n of ns) {
      // a label is one line of a plan: a line break the source kept in it is a space
      const seg = n.synthetic ? `?${++choices}` : M.stepLabel(n.key).replace(/\s+/g, " "), k = (seen.get(seg) || 0) + 1;
      seen.set(seg, k);
      const p = path === null ? seg : `${path}/${seg}${k > 1 ? "#" + k : ""}`;
      name.set(n.id, p);
      visit(n.id, p);
    }
  };
  visit(null, null);
  // the choice of a step that is itself a choice (a call into a family) is below it: `Store()/Store.get/?`
  // a value its body binds in a way the plan does not follow is of that body: `main/download/~to`
  const occ = id => {
    if (id.endsWith("|")) return occ(id.slice(0, -1)) + "/?";
    const bound = id.match(/^(n:.*)\/~([^/]+)$/);
    if (bound && !name.has(id)) return `${occ(bound[1])}/~${bound[2]}`;
    return name.get(id.startsWith("o:") ? "n:" + id.slice(2) : id) ?? id;
  };
  // a file by its term, the place's identity; the page's label says the term's patterns in words
  const placeName = k => (k.startsWith("w:File:") ? `File(${k.slice(7).replace(/~[a-z]+$/, "")})` : F.places.get(k)?.label ?? k.replace(/^w:/, "")).replace(/\s+/g, " ");
  const values = new Map(), taken = new Map();
  const valueName = k => {
    if (values.has(k)) return values.get(k);
    const p = F.places.get(k) || {};
    let v;
    if (k.startsWith("e:")) v = "entry";
    else if (k.startsWith("w:")) v = placeName(k);
    else if (k.startsWith("v:back:")) v = `${placeName(p.stands)} in ${occ(p.at.replace(/\/~back$/, ""))}`;
    else {
      const nm = p.name && !p.name.startsWith("#") ? p.name : p.held || "";
      v = (p.type ? M.typeLabel(p.type) : "_") + (nm ? "·" + nm : "") + (p.at ? "@" + occ(p.at) : "");
    }
    // two values the names do not tell apart are told apart by their count
    const n = (taken.get(v) || 0) + 1;
    taken.set(v, n);
    if (n > 1) v += "#" + n;
    values.set(k, v);
    return v;
  };
  for (const P of F.pills.values()) for (const k of [...P.D.keys(), ...P.C.keys()]) valueName(k);
  return {nodes, name, occ, valueName, values, placeName};
}
// where each value of the plan stands with every step open, each type as itself
function homesOf(F, values) {
  const was = V.open.families;
  V.open.families = new Set([...F.places.values()].filter(p => p.type).flatMap(p => [M.familyOf(p.type), M.kindOf(p.type)]));
  const all = M.imageOf(F, () => true, false), homes = new Map();
  for (const [k] of values) if (/^[tv]:/.test(k)) homes.set(k, all.homeOf([all.q(k)], false));
  V.open.families = was;
  return homes;
}

// A choice in a body is a coproduct of its arms (mathematics.md, "Coproducts"): its frame holds alternatives, and one run takes
// one of them (#357). Of the boxes a choice's frame holds, two in different branches stand in different arms of a choice, as the
// calls say (`Site::arms`), so no run runs both; and every box it holds stands in the arms the frame stands in, so a choice
// inside an arm lies in that arm's frame, and a run through both arms is one run. Asked of the finest plan of every route
function alternatives(F, occ) {
  const out = [], apart = (x, y) => [...x].some(([c, a]) => y.has(c) && y.get(c) !== a);
  const boxes = [...F.frames.values(), ...[...F.pills.values()].filter(P => !P.own)];
  for (const C of F.frames.values()) if (C.synthetic) {
    const kids = boxes.filter(X => X.parent === C.id), raw = C.raw || new Map();
    for (const X of kids) if ([...raw].some(([c, a]) => X.raw?.get(c) !== a)) out.push(`${occ(X.id)} stands in ${occ(C.id)} outside the arms it stands in`);
    kids.forEach((X, i) => kids.slice(i + 1).forEach(Y => {
      if (X.branch !== Y.branch && !apart(X.raw || new Map(), Y.raw || new Map())) out.push(`${occ(X.id)} and ${occ(Y.id)} are two branches of ${occ(C.id)} that run in one run`);
    }));
  }
  return out;
}

// The walk's rule, held where the picture is drawn from: a closed family opens, for each value it stood for, into a frame with
// the id its closed box had, as the page draws the frame of an open family (`valueBox`, #182)
function familyOpenings() {
  const out = [];
  V.open.steps = new Set();
  V.open.families = new Set();
  const closed = new Map();
  for (const p of M.plan().places.values()) if (p.type && p.type !== V.route && /^t:/.test(p.id) && M.opens(p.type)) {
    if (!closed.has(p.type)) closed.set(p.type, []);
    closed.get(p.type).push(p.id);
  }
  for (const [t, boxes] of closed) {
    V.open.families = new Set([t]);
    const frames = new Set([...M.plan().places.values()].filter(p => p.type && M.frameOf(p.type)).map(p => M.valueBox(M.frameOf(p.type), p)));
    for (const b of boxes) if (!frames.has(b)) out.push(`the family ${M.typeLabel(t)}: its box ${b} opens into no frame`);
  }
  V.open.families = new Set();
  M.plan();
  return out;
}

// A picked type is lit where its values flow (#296), and the pick decides what exists before the families group it
// (mathematics.md, "Saturation"): opening the families a pick cuts in two, until none does, leaves no closed box cut in two.
// Opening a family carries its light (refinement keeps what it does not refine): a closed box lit whole opens into a lit
// frame whose kinds are all lit, a dark one into nothing lit; the parts it holds are judged by their own type. And a box is
// lit whole by the pick of what it is: its type's values are all the values it stands for, a family's kinds among them,
// whether a base or a rank makes them its kinds (#306). Asked of every type of the route's fiber the Type lattice draws, a
// class, a family the engine groups or one of its kinds, as the pick of its values
function pickings() {
  const out = [];
  // the boxes of a picture that hold a type, an open family drawn as the page draws it: its frame, the value, and in it a box
  // for each kind the value can be and each part it holds
  const held = () => {
    const places = new Map(M.plan().places);
    for (const F of M.familyFrames(places).values()) {
      places.set(F.id, {id: F.id, type: F.fam, frame: true, fam: F.fam});
      for (const k of F.kids) places.set(k.id, {...k, inFrame: F.id, fam: F.fam});
    }
    return [...places.values()].filter(p => p.type);
  };
  V.open.steps = new Set();
  V.open.families = new Set();
  const closed = held(), families = [...new Set(closed.filter(M.closedFamily).map(p => p.type))];
  for (const p of closed) if (M.lightOf(M.valuesOf(p.type), p) !== "lit") out.push(`the values of ${M.typeLabel(p.type)}: its box ${p.id} is ${M.lightOf(M.valuesOf(p.type), p) || "dark"}`);
  const T = D.flow?.types || {};
  const picks = [...new Set([...D.nodes.filter(n => n.kind === "class" && !n.library).map(n => n.id), ...Object.keys(T.members || {}), ...Object.keys(T.kind || {})])];
  for (const t of picks.filter(t => M.here(t) || M.kindsOf(t).length)) {
    const S = M.valuesOf(t), name = `the values of ${M.typeLabel(t)}`;
    V.open.families = new Set();
    for (let cut = M.cutBy(S, M.plan().places.values()); cut.length; cut = M.cutBy(S, M.plan().places.values())) for (const f of cut) V.open.families.add(f);
    for (const p of M.plan().places.values()) if (M.cutBy(S, [p]).length) out.push(`${name}: the box ${p.id} is cut in two once the families they cut are open`);
    for (const f of families) {
      V.open.families = new Set();
      const was = new Set(held().filter(p => p.type === f && M.closedFamily(p)).map(p => M.lightOf(S, p)));
      if (was.size !== 1 || was.has("litpart")) continue;
      V.open.families = new Set([f]);
      const light = was.has("lit") ? "lit" : null;
      for (const p of held()) if (p.fam === f && !p.part && M.lightOf(S, p) !== light) out.push(`${name}: the family ${M.typeLabel(f)}, ${light ? "lit whole" : "dark"} closed, opens into ${p.id}, which is ${M.lightOf(S, p) || "dark"}`);
    }
  }
  V.open.families = new Set();
  M.plan();
  return out;
}

// The disk is a tree, and the fold of a picture's files into their directories is a quotient of it (mathematics.md,
// "Refinement keeps what it does not refine"): opening a folded directory as the page opens it (a click adds the box's
// directory to the open ones) refines the fold in one step, so that each file the box held stands as itself or in a
// directory below the box, and every other file stands where it stood. Asked of every fold reached by opening one box
// after another (#227), or where a large program's pictures are sampled, of each box of the closed fold; that closing
// it draws the box again is asked of the page, which closes it (`pictures.py topology`)
function folderOpenings(paths) {
  const out = [], seen = new Set();
  const fold = open => { V.open.dirs = new Set(open); return M.foldDirs(paths).to; };
  const walk = open => {
    const key = [...open].sort().join(" ");
    if (seen.has(key) || seen.size > 256) return;
    seen.add(key);
    const A = fold(open);
    for (const d of new Set(A.values())) {
      const B = fold([...open, d]), at = `opening the folder ${d}${open.length ? ` with ${open.join(", ")} open` : ""}`;
      for (const p of paths) {
        const a = A.get(p) || p, b = B.get(p) || p;
        if (a === d ? !(b === p || (b.startsWith(d) && b !== d)) : b !== a) out.push(`${at}: ${p} stands in ${b}, closed in ${a}`);
      }
      if (!SAMPLED) walk([...open, d]);
    }
  };
  walk([]);
  V.open.dirs = new Set();
  return out;
}

// Opening a step beyond the cut plans it anew, unfolded one level more: the picture with it open is drawn from another plan
// than the one it was cut in, so the oracle, which opens a box of one plan, does not hold it. Here each step of the closed
// picture that stands beyond the cut is opened as the page opens it, and the picture it opens to must refine the one it was
// cut in (mathematics.md, "Refinement keeps what it does not refine"): seen through the quotient map, which sends what lies
// inside the opened step and the values made at moments inside it to the step's box, it takes no line away and draws no line
// the cut step did not (#183)
function cutOpenings(Fc, occ) {
  const route = V.route, foldable = ["cli", "script"].includes(M.byId.get(route)?.entry?.kind), out = [];
  const lines = view => new Set([...view.inc.values()].filter(i => !view.folded.has(i.c)).map(i => (i.way === "D" ? [i.c, i.p] : [i.p, i.c])));
  V.open.steps = new Set();
  const A = M.imageOf(Fc, k => k === route, foldable), was = new Set([...lines(A)].map(([a, b]) => `${a}>${b}`));
  const cut = [...Fc.pills.values()].filter(P => P.cut && A.pillBlock.get(P.id) === P.id).map(P => P.steps[0]);
  for (const key of cut) {
    V.open.steps = new Set([key]);
    M.plan();
    const Fo = window.atlasPlan.fine, B = M.imageOf(Fo, k => k === route || k === key, foldable), box = "n:" + key;
    const below = id => [key + "/", key + "|", key + "~c"].some(p => id.startsWith("n:" + p) || id.startsWith("o:" + p));
    const phi = id => {
      if ([box, "o:" + key].includes(id) || below(id)) return box;
      // a value made at a moment inside the step, or read back inside it, is the step's own
      const at = /^[tv]:/.test(id) && B.places.get(id)?.at;
      if (at && below(at)) return box;
      return A.folded.get(id) || id;
    };
    const now = new Set();
    for (const [a, b] of lines(B)) { const x = phi(a), y = phi(b); if (x !== y) now.add(`${x}>${y}`); }
    const at = `opening cut step ${occ(box)}`;
    for (const l of was) if (!now.has(l)) out.push(`${at}: lost ${l}`);
    for (const l of now) if (!was.has(l)) out.push(`${at}: more ${l}`);
  }
  V.open.steps = new Set();
  M.plan();
  return out;
}

// the faults of the pictures of one plan, for every set of open steps
function pictures(F, openable, occ, homes, valueName) {
  const route = V.route, steps = [...openable].filter(s => s !== route);
  const foldable = ["cli", "script"].includes(M.byId.get(route)?.entry?.kind);
  const draw = random(SEED ^ hash(route));
  const sets = SAMPLED
    ? [[], ...[...Array(SAMPLED).keys()].map(() => { const p = draw(); return steps.filter(() => draw() < p); })]
    : steps.length <= ALL_SUBSETS
    ? [...Array(1 << steps.length).keys()].map(m => steps.filter((_, i) => m & (1 << i)))
    : [[], ...steps.map(s => [s]), ...steps.flatMap((a, i) => steps.slice(i + 1).map(b => [a, b]))];
  const faults = [];
  for (const set of sets) {
    V.open.steps = new Set(set);
    const at = set.length ? `with ${set.map(s => occ("n:" + s)).join(", ")} open` : "closed";
    const view = M.imageOf(F, k => k === route || V.open.steps.has(k), foldable);
    for (const f of M.checkOpenings(F, view, foldable)) faults.push(`${at}: ${f}`);
    for (const f of quotient(F, view, set, homes, occ, valueName, foldable)) faults.push(`${at}: ${f}`);
    const C = M.plan();
    for (const f of ends(C, M.coarsen(window.atlasPlan.fine))) faults.push(`${at}: ${f}`);
    faults.push(...compactFaults(at, set.length === 0));
  }
  // sampled, a large program's route is asked of the sets drawn for it; in full, of none, each step alone and all
  faults.push(...closing(SAMPLED ? sets : [[], ...steps.map(s => [s]), ...(steps.length > 1 ? [steps] : [])], occ));
  V.open.steps = new Set();
  return faults;
}

// Compact (mathematics.md, "String diagram: a value on its line", "What every arrow of a frame shares is the frame's"; #484) is
// the same picture drawn otherwise, so it is asked of the picture full draws at the same view state with its errors counted and
// its receivers named (compact draws both so, whatever the view state says), both computed:
// - the steps of full in the same order; the frames of full but a choice that holds one step, which is that step;
// - of every map of a step's lines (`LINE_MAPS`), each entry as full holds it, or taken away for a value on its line or for the
//   value its frame says its steps run on (and that one only where the step does not change it);
// - every value of full that can stand on its line (`carriable`) with one maker and a taker other than its maker is no box but
//   the label of exactly the lines from that maker to each taker, each line holding what the two steps' maps held of it; every
//   other box of full a box of compact, or the value a frame says its steps run on;
// - the errors of every step and frame as full counts them, but those of a step whose frame says them;
// - every fact a frame says holds for every step in it, and every label that leaves the stem of its type to the frames, leaves it
//   to frames that say it.
// With `openings`, compact is also opened as the page opens it: a family opened leaves every value on the line it stood on, and
// a step opened refines the compact picture as the oracle asks of full (`compactOpenings`)
function compactFaults(at, openings = false) {
  const was = {compact: V.compact, errors: V.errors, receivers: V.receivers};
  Object.assign(V, {compact: false, errors: false, receivers: false});
  const W = M.plan();
  V.compact = true;
  const K = M.plan();
  Object.assign(V, was);
  const out = [], fault = x => out.push(`${at ? at + ", " : ""}compact: ${x}`), carried = K.carried || [];
  const eq = (a, b) => a === b || JSON.stringify(a instanceof Set ? [...a] : a) === JSON.stringify(b instanceof Set ? [...b] : b);
  const steps = C => [...C.pills.values()].map(P => `${P.id}=${P.steps.join("+")}`).join(", ");
  if (steps(W) !== steps(K)) fault(`its steps are ${steps(K)}, full's ${steps(W)}`);
  // the frames: full's, but a choice of one step, which is that step and says what decides it
  const kept = f => { while (f && !K.frames.has(f)) f = W.frames.get(f)?.parent; return f || null; };
  for (const id of K.frames.keys()) if (!W.frames.has(id)) fault(`draws the frame ${id}, which full does not`);
  for (const [id, f] of W.frames) {
    if (K.frames.has(id)) { if ((K.frames.get(id).errors || []).join(" + ") !== (f.errors || []).join(" + ")) fault(`the frame ${id} counts ${K.frames.get(id).errors || "none"}, full's ${f.errors || "none"}`); continue; }
    const under = [...W.pills.values()].filter(P => { for (let g = P.parent; g; g = W.frames.get(g)?.parent) if (g === id) return true; return false; });
    const inner = [...W.frames.values()].some(g => { for (let h = g.parent; h; h = W.frames.get(h)?.parent) if (h === id) return !g.synthetic; return false; });
    if (!f.synthetic || under.length !== 1 || under[0].own || inner) fault(`leaves out the frame ${id}, which is no choice of one step`);
    else if (!K.pills.get(under[0].id)?.choice) fault(`leaves out the choice ${id}, and its step ${under[0].id} does not say it`);
  }
  for (const [id, P] of W.pills) { const Q = K.pills.get(id); if (Q && (Q.parent || null) !== kept(P.parent)) fault(`${id} stands in ${Q.parent}, full's frame of it is ${kept(P.parent)}`); }
  const stepFrame = (C, fid) => { let f = fid; while (f && C.frames.get(f)?.synthetic) f = C.frames.get(f).parent; return f || null; };
  const frameOf = P => (P.own ? P.parent : stepFrame(K, P.parent));
  const runsOnFrame = (P, k) => K.frames.get(frameOf(P))?.shares?.receiver?.key === k;
  // the lines: every entry of every map of a step as full holds it, or taken away for a value on its line or the frame's value
  for (const [id, P] of W.pills) {
    const Q = K.pills.get(id);
    if (!Q) continue;
    const on = {D: new Set(carried.filter(L => L.to === id).map(L => L.value)), C: new Set(carried.filter(L => L.from === id).map(L => L.value))};
    for (const way of ["D", "C"]) for (const f of M.LINE_MAPS[way]) {
      const m = P[f], n = Q[f];
      if (!(m instanceof Map)) { if (n instanceof Map && n.size) fault(`${id}: draws ${f}, which full does not`); continue; }
      for (const [k, v] of m) {
        if (n?.has(k)) { if (!eq(n.get(k), v)) fault(`${id}: its ${f} of ${k} is ${JSON.stringify(n.get(k))}, full's ${JSON.stringify(v)}`); continue; }
        const said = way === "D" && runsOnFrame(Q, k) && !P.C.has(k);
        if (!on[way].has(k) && !said) fault(`${id}: its ${f} of ${k} is gone, which is no value on its line and no value its frame says it runs on without changing it`);
      }
      for (const k of n?.keys() || []) if (!m.has(k)) fault(`${id}: its ${f} holds ${k}, which full's does not`);
    }
    // the errors a step counts: full's, but where its frame says them
    const framed = M.programStep(Q) && !!K.frames.get(frameOf(Q))?.shares?.errors;
    if (!framed && (Q.errors || []).join(" + ") !== (P.errors || []).join(" + ")) fault(`${id} counts ${Q.errors || "none"}, full's ${P.errors || "none"}, and its frame does not say them`);
  }
  // the boxes: a value that can stand on its line, one step makes and another takes, stands on its line; every other box stays
  for (const k of K.places.keys()) if (!W.places.has(k)) fault(`draws the box ${k}, which full does not`);
  const values = new Set(carried.map(L => L.value));
  const saidOf = k => P => { const Q = K.pills.get(P.id); return !!Q && !Q.D.has(k) && runsOnFrame(Q, k); };
  const said = new Set([...K.frames.values()].map(F => F.shares?.receiver?.key).filter(Boolean));
  for (const [k, p] of W.places) {
    // a step whose frame says it runs on the value takes it from the frame, not from a line
    const makers = [...W.pills.values()].filter(P => P.C.has(k)).map(P => P.id), takers = [...W.pills.values()].filter(P => P.D.has(k) && !saidOf(k)(P)).map(P => P.id).sort();
    const wire = M.carriable(k, p) && makers.length === 1 && takers.length > 0 && !takers.includes(makers[0]);
    if (wire && !values.has(k)) fault(`${k} is a value one step makes and another takes, and compact keeps it a box`);
    if (!wire && values.has(k)) fault(`${k} stands on its line, and is no value one step makes and another takes`);
    if (!values.has(k)) { if (!K.places.has(k) && !said.has(k)) fault(`leaves out the box ${k}, which is no value on its line and no frame's value its steps run on`); continue; }
    const from = [...new Set(carried.filter(L => L.value === k).map(L => L.from))], to = carried.filter(L => L.value === k).map(L => L.to).sort();
    if (from.join() !== makers.join()) fault(`${k} stands on lines from ${from}, full's box is made by ${makers}`);
    if (to.join() !== takers.join()) fault(`${k} stands on lines to ${to}, full's box is taken by ${takers}`);
    if (K.places.has(k)) fault(`${k} stands on its line and is a box too`);
  }
  // each line holds what the two steps' maps held of the value
  for (const L of carried) {
    const A = W.pills.get(L.from), B = W.pills.get(L.to);
    if (!A || !B) { fault(`the line of ${L.value} runs from ${L.from} to ${L.to}, no steps of full`); continue; }
    if (!eq(L.made, A.C.get(L.value))) fault(`the line of ${L.value} says ${L.from} made it ${JSON.stringify(L.made)}, full's ${JSON.stringify(A.C.get(L.value))}`);
    if (!eq(L.taken, B.D.get(L.value))) fault(`the line of ${L.value} says ${L.to} took it ${JSON.stringify(L.taken)}, full's ${JSON.stringify(B.D.get(L.value))}`);
    if (L.n !== (B.Dn?.get(L.value) ?? 1)) fault(`the line of ${L.value} to ${L.to} counts ${L.n}, full's ${B.Dn?.get(L.value) ?? 1}`);
  }
  for (const k of said) if (K.places.has(k) && ![...K.pills.values()].some(P => P.D.has(k) || P.C.has(k))) fault(`keeps the box ${k} without a line`);
  // what a frame says holds for every step in it
  for (const [id, F] of K.frames) {
    const S = F.shares;
    if (!S) continue;
    const dom = [...K.pills.values()].filter(P => M.programStep(P) && frameOf(P) === id), own = K.pills.get("o:" + F.step);
    if (!dom.length) fault(`the frame ${id} says what its steps share, and holds none`);
    for (const Q of dom) {
      const P = W.pills.get(Q.id), guards = new Set(P.steps.flatMap(s => M.byId.get(M.stepOf(s))?.guards || []));
      if (S.guards && (!guards.size || S.guards.some(g => !guards.has(g)))) fault(`the frame ${id} says its steps are guarded by ${S.guards}, ${Q.id} is guarded by ${[...guards]}`);
      if (S.errors && (P.errors || []).join(" + ") !== S.errors.join(" + ")) fault(`the frame ${id} says its steps hand on ${S.errors}, ${Q.id} hands on ${P.errors || "none"}`);
      if (S.errors && Q.errors) fault(`${Q.id} says the errors its frame says`);
      if (S.receiver && (!M.treeInfo.get(P.steps[0])?.site?.on_receiver || !P.D.has(S.receiver.key))) fault(`the frame ${id} says its steps run on ${S.receiver.key}, ${Q.id} does not`);
    }
    if (S.family) {
      const ks = [...new Set([...dom.map(Q => W.pills.get(Q.id)), ...(own ? [W.pills.get(own.id)] : [])].filter(Boolean).flatMap(P => [...P.D.keys(), ...P.C.keys()]))].filter(k => /^[tv]:/.test(k) && k !== S.receiver?.key);
      for (const k of ks) if (M.rankOf(W.places.get(k)?.type)?.stem !== S.family) fault(`the frame ${id} says its lines are ${S.family}, ${k} is not`);
    }
  }
  // a label that leaves the stem of its type to the frames leaves it to frames that say it
  const users = k => [...K.pills.values()].filter(P => P.D.has(k) || P.C.has(k) || carried.some(L => L.value === k && (L.from === P.id || L.to === P.id)));
  const leaves = (k, label) => {
    const stem = M.rankOf(W.places.get(k)?.type)?.stem, full = W.places.get(k).label, bare = full.replace(/ \(\d+\)/, "");
    if (label === full || label === bare) return;
    if (!stem || ![full, bare].includes(`${stem} · ${label}`)) { fault(`${k} reads ${label}, full's box ${full}, which is no label less the stem of its type`); return; }
    for (const P of users(k)) if (K.frames.get(frameOf(P))?.shares?.family !== stem) fault(`${k} leaves ${stem} to the frame of ${P.id}, which does not say it`);
  };
  for (const [k, p] of K.places) if (W.places.has(k)) leaves(k, p.label);
  for (const L of carried) leaves(L.value, L.label.split(" · ").length > 1 && W.places.get(L.value)?.name === L.label.split(" · ")[0] ? `${L.label.slice(L.label.indexOf(" · ") + 3)} · ${W.places.get(L.value).name}` : L.label);
  if (openings) for (const f of compactOpenings(W, K)) fault(f);
  return out;
}

// Compact opened as the page opens it (mathematics.md, "Refinement keeps what it does not refine"), with the view state as it is
// and compact on. The picture's connections are, for every value on a line or in a box, each step that makes it to each step that
// takes it, a step whose frame says it runs on a value taking that value from the frame. A family opened refines the values of
// the family and nothing else: every value on a line stays on it, and a value comes onto a line only where the closed picture
// drew it in the family's box, the quotient joining it with others of the family into a box no one step made, or one its maker
// took again. A step opened refines the picture: the connections of the
// opened one, each step inside the opened step sent to it, are those of the closed one, none lost and none more
function compactOpenings(W, K) {
  const out = [], fine = window.atlasPlan?.fine, route = V.route;
  // a value is named by its key less its type, which opening a family refines (`t:Source@s` is `t:FileSource@s` opened)
  const named = k => (k.startsWith("t:") ? k.replace(/^t:[^~@]*/, "t:") : k);
  const wires = C => new Set((C.carried || []).map(L => `${named(L.value)} | ${L.from} | ${L.to}`));
  const connections = (C, phi) => {
    const set = new Set();
    const frameOf = P => { let f = P.parent; if (!P.own) while (f && C.frames.get(f)?.synthetic) f = C.frames.get(f).parent; return f || null; };
    const says = P => !P.own && M.programStep(P) ? C.frames.get(frameOf(P))?.shares?.receiver?.key : undefined;
    const carried = C.carried || [];
    for (const k of new Set([...C.places.keys(), ...carried.map(L => L.value)])) {
      const on = carried.filter(L => L.value === k);
      const ms = new Set([...C.pills.values()].filter(P => P.C.has(k)).map(P => P.id).concat(on.map(L => L.from)));
      const ts = new Set([...C.pills.values()].filter(P => P.D.has(k) || says(P) === k).map(P => P.id).concat(on.map(L => L.to)));
      for (const m of ms) for (const t of ts) set.add(`${phi(m)} > ${phi(t)}`);
    }
    for (const x of [...set]) { const [a, b] = x.split(" > "); if (a === b) set.delete(x); }
    return set;
  };
  const compact = () => { const was = V.compact; V.compact = true; try { return M.plan(); } finally { V.compact = was; } };
  const families = new Set([...W.places.values()].filter(p => p.type && M.opens(p.type) && !V.open.families.has(p.type)).map(p => M.familyOf(p.type)));
  for (const f of families) {
    V.open.families.add(f);
    try {
      const O = compact(), a = wires(K), b = wires(O);
      for (const x of a) if (!b.has(x)) out.push(`opening the family ${f} takes the value off the line ${x}`);
      // a line the opened picture adds stood in a box of the closed one, made and taken by its two steps, that opening refined
      const boxed = x => {
        const [, from, to] = x.split(" | ");
        return [...K.places.keys()].some(k => K.pills.get(from)?.C.has(k) && K.pills.get(to)?.D.has(k) && !(O.pills.get(from)?.C.has(k) && O.pills.get(to)?.D.has(k)));
      };
      for (const x of b) if (!a.has(x) && !boxed(x)) out.push(`opening the family ${f} puts a value on the line ${x}, which stood in no box the opening refined`);
    } finally { V.open.families.delete(f); }
  }
  const under = (s, x) => s === x || s.startsWith(x + "/") || s.startsWith(x + "~") || s.startsWith(x + "|");
  const closed = new Set(connections(K, id => id));
  for (const X of [...K.pills.values()].filter(X => !X.own && X.steps.length === 1 && X.steps[0] !== route && fine?.frames.has("n:" + X.steps[0]) && !V.open.steps.has(X.steps[0]))) {
    const x = X.steps[0];
    V.open.steps.add(x);
    try {
      const O = compact();
      if (O.pills.has(X.id)) continue;
      const phi = id => (K.pills.has(id) ? id : O.pills.get(id)?.steps.every(s => under(s, x)) ? X.id : id);
      const opened = connections(O, phi);
      for (const c of closed) if (!opened.has(c)) out.push(`opening ${x} loses the connection ${c}`);
      for (const c of opened) if (!closed.has(c)) out.push(`opening ${x} draws the connection ${c}, which the closed step did not`);
    } finally { V.open.steps.delete(x); }
  }
  return out;
}

// The picture the page draws is the coarse plan with its siblings that draw alike merged into one box (`siblings`), a quotient
// of its steps, and a quotient keeps the image of every line (#412). So every line of the picture has both its ends among its
// boxes: a line of data goes between a step and a place the picture draws, a call and a line back between two steps it draws.
// And siblings are one box only where they draw the same lines: on the picture before the merge (`unmerged`), the members of
// a box draw the same lines of data, call the same steps and are called by the same ones
function ends(C, unmerged) {
  const out = [];
  for (const P of C.pills.values()) {
    for (const k of P.D.keys()) if (!C.places.has(k)) out.push(`the line ${k} > ${P.id} starts at no box the picture draws`);
    for (const k of P.C.keys()) if (!C.places.has(k)) out.push(`the line ${P.id} > ${k} ends at no box the picture draws`);
    for (const b of P.calls || []) if (!C.pills.has(b)) out.push(`the call ${P.id} > ${b} ends at no box the picture draws`);
    if (P.backTo && !C.pills.has(P.backTo)) out.push(`the line back ${P.id} > ${P.backTo} ends at no box the picture draws`);
  }
  const callers = new Map();
  for (const P of unmerged.pills.values()) for (const b of P.calls || []) { if (!callers.has(b)) callers.set(b, []); callers.get(b).push(P.id); }
  const lines = P => `${P.fine ?? [...P.D.keys()].sort() + " > " + [...P.C.keys()].sort()}; calls ${[...(P.calls || [])].sort()}; called by ${(callers.get(P.id) || []).sort()}`;
  for (const Q of C.pills.values()) {
    if (Q.steps.length < 2) continue;
    const members = [...unmerged.pills.values()].filter(P => P.parent === Q.parent && P.steps.every(s => Q.steps.includes(s)));
    const drawn = new Set(members.map(lines));
    if (drawn.size > 1) out.push(`the box ${Q.id} joins siblings that draw other lines: ${members.map(P => `${P.id} draws ${lines(P)}`).join(", ")}`);
  }
  return out;
}

// The places on the disk are ordered by their terms (`D.flow.lies_in`, from the top), and the order is a quotient of them whose
// blocks are the folders and patterns the program touches (mathematics.md, "Paths as terms"; #381). So a place the picture draws
// stands in the outermost place of its order that the picture draws and has not opened: closed, that place's box stands for
// it, and no box of its own is drawn; opened, the place stands in its frame again, as refinement keeps what it does not refine.
// The places by the type that holds them are a quotient of the places too (`storageGroups`, mathematics.md "Places by the type
// that holds them"), and two quotients draw one picture only where each block of the one lies in one block of the other: a
// group holds a place that lies in another the picture draws only where it holds the outermost of them as well, else the place
// would stand in the group's box and in the frame of its folder at once. Asked with the folders and patterns closed, each opened
// alone, and all opened; `picture` draws the picture and the one before the order is taken
const LIES_IN = Object.entries(D.flow?.lies_in || {});
function orderings(picture) {
  if (!LIES_IN.length) return [];
  const out = [], holders = [...new Set(LIES_IN.flatMap(([, qs]) => qs))].map(q => q.slice(7)), was = new Set(V.open.dirs);
  for (const set of [[], ...holders.map(h => [h]), ...(holders.length > 1 ? [holders] : [])]) {
    V.open.dirs = new Set(set);
    const [C, before] = picture(), at = set.length ? `with ${set.join(", ")} open` : "with every folder closed";
    const drawn = new Set([...before.places.keys()].filter(k => k.startsWith("w:File:")));
    const box = k => (C.meets?.frames.has(k) ? k : C.places.has(k) ? k : null);
    const groups = [...M.storageGroups(C, M.worldUse(C)).values()].filter(G => G.kids.size >= 2);
    for (const p of drawn) {
      const hs = (D.flow.lies_in[p] || []).filter(q => q !== p && drawn.has(q)), c = hs.find(q => !V.open.dirs.has(q.slice(7)));
      for (const G of groups) if (hs.length && G.kids.has(p) && !G.kids.has(hs[0])) out.push(`${at}: ${p} lies in ${hs[0]}, and the group ${G.id} holds it without ${hs[0]}`);
      if (c) {
        if (C.places.has(p)) out.push(`${at}: ${p} lies in ${c}, which is closed, and is drawn as a box of its own`);
        if (!C.places.get(c)?.members?.includes(p)) out.push(`${at}: ${p} lies in ${c}, which is closed, and its box does not stand for it`);
      } else if (hs.length) {
        const q = hs[hs.length - 1], b = box(p);
        if (!b || !C.meets?.frames.get(q)?.kids.has(b)) out.push(`${at}: ${p} lies in ${q}, which is open, and stands outside its frame`);
      }
    }
  }
  V.open.dirs = was;
  return out;
}

// A picture as what it draws: its boxes, the frames they stand in, the lines of each step with their counts, and the side
// of each place of the world
function drawn(C) {
  const sorted = m => [...m].map(([k, v]) => [k, v]).sort();
  const pills = [...C.pills.values()].map(P => [P.id, sorted(P.Dn || []), sorted(P.Cn || []), P.folded || 0, P.backTo || ""]).sort();
  const frames = [...C.frames].map(([id, f]) => [id, f.parent || ""]).sort();
  return JSON.stringify({places: [...C.places.keys()].sort(), pills, frames, sides: sides(C)});
}

// where each place of the world stands, decided on the coarsest picture (`coarsen`)
function sides(C) {
  return [...C.roles.keys()].sort().map(k => {
    const w = C.fine.ways.get(k);
    return [k, M.sideOfRoles([C.roles.get(k)], () => (w?.size === 1 ? [...w][0] : "mid"))];
  });
}

// Closing (mathematics.md, "Refinement keeps what it does not refine"): the picture is a function of the set of open steps,
// not of the order they were opened in. Each set (none, each step alone, all of them; sampled, the sets drawn) is drawn as
// the page draws it (`plan`), once in order and once more after every other set was drawn, in the reverse order: both draw
// the same picture, so closing a step draws the picture it was. Side: a place stands where the coarsest picture puts it,
// so it stands there whatever is open.
function closing(sets, occ) {
  const out = [], first = new Map(), name = set => (set.length ? `with ${set.map(s => occ("n:" + s)).join(", ")} open` : "closed");
  for (const set of sets) {
    V.open.steps = new Set(set);
    first.set(set, drawn(M.plan()));
  }
  const closed = JSON.stringify(JSON.parse(first.get(sets[0])).sides);
  for (const set of [...sets].reverse()) {
    V.open.steps = new Set(set);
    const again = drawn(M.plan()), was = first.get(set);
    if (again !== was) out.push(`${name(set)}: drawn again after the other sets, the picture differs`);
    const s = JSON.stringify(JSON.parse(was).sides);
    if (set.length && s !== closed) out.push(`${name(set)}: a place stands on another side than with every step closed: ${s} against ${closed}`);
  }
  return out;
}

// The image of the fine lines under the quotient, as `mathematics.md` defines it: a fine occurrence goes to its outermost
// closed step (or stays itself); a value made below a closed step and taken in it is internal to it, and so is a read of
// a place the step wrote itself; the other lines between two blocks are one line per channel that counts them. A line
// comes from the block itself when its own arrow supplies it (what the step's call is handed, what its own arrow takes
// and gives) and reaches through it otherwise. A step beyond the cut is the image of its body: each of its lines stands
// for the fine lines its body draws there (`mult`), of which some it reaches. The picture must draw exactly these counts,
// and a value it draws stands where it stands with every step open.
function quotient(F, view, set, homes, occ, valueName, folded = false) {
  const out = [], route = V.route, open = new Set([route, ...set]);
  // a box of the picture by the name of what it stands for in the plan
  const fineOf = new Map();
  for (const P of F.pills.values()) for (const k of [...P.D.keys(), ...P.C.keys()]) if (!fineOf.has(view.q(k))) fineOf.set(view.q(k), valueName(k));
  const box = c => fineOf.get(c) || occ(c);
  const closedTop = id => {
    let top = null;
    for (let f = F.pills.get(id)?.parent; f; f = F.frames.get(f)?.parent) {
      const fr = F.frames.get(f);
      if (!fr.synthetic && !open.has(fr.step)) top = f;
    }
    return top;
  };
  const below = (at, S) => !!at && (at.startsWith(S + "/") || at.startsWith(S + "|") || at.startsWith(S + "~c"));
  // a line by its block, its way and what it crosses to; a block's name may hold `|` (a dispatch's alternative)
  const want = new Map(), add = (b, way, c, n, r) => {
    const k = JSON.stringify([b, way, c]), e = want.get(k) || {n: 0, r: 0};
    e.n += n; e.r += r;
    want.set(k, e);
  };
  for (const P of F.pills.values()) {
    if (view.hidden.has(P.id)) continue;
    const S = closedTop(P.id), b = S || P.id;
    if (view.pillBlock.get(P.id) !== b) out.push(`${occ(P.id)} lies in ${occ(view.pillBlock.get(P.id) || "")}, the quotient puts it in ${occ(b)}`);
    const step = S && F.frames.get(S).step, mine = !S || P.id === "o:" + step;
    const back = new Set(S ? M.ordersOn(M.stepOf(step), M.treeInfo.get(step)?.on).reads_back || [] : []);
    const hands = S ? M.treeInfo.get(step)?.site?.hands || [] : [];
    const handed = pl => !!pl && hands.some(h => (h.name && !h.name.startsWith("#") ? h.name === pl.name : !!h.type && h.type === pl.type));
    for (const [way, m] of [["D", P.D], ["C", P.C]]) for (const [k, r] of m) {
      const pl = F.places.get(k), value = /^[tv]:/.test(k);
      if (S && value && below(pl?.at, S) && !view.hidden.has(pl.at)) continue;
      if (S && way === "D" && !value && back.has(k)) continue;
      // a line of a step beyond the cut counts the fine lines its body draws there, and of them the ones it reaches; the
      // block reaches all of them where it reaches through the step, and the ones the step reaches where it is the step.
      // Under the fold of the command line, what the parse inside its body made is the entry's: the lines from the entry
      // are the fine lines of what the parse made (`fold`)
      const fold = folded && P.fold && way === "D" && k === "e:" + route;
      const far = mine ? r : !(way === "D" && value && handed(pl)), [n, nr] = (fold ? P.fold : P.mult?.[way]?.get(k)) || [1, r ? 1 : 0];
      add(b, way, view.q(k), n, mine ? nr : far ? n : 0);
    }
  }
  const drawn = new Map();
  for (const B of view.pills.values()) for (const [way, n, r] of [["D", B.Dn, B.Dr], ["C", B.Cn, B.Cr]]) for (const [c, k] of n || []) drawn.set(JSON.stringify([B.id, way, c]), {n: k, r: r?.get(c) || 0});
  for (const [k, e] of want) {
    const [b, way, c] = JSON.parse(k), d = drawn.get(k);
    if (view.folded.has(c)) continue;
    const line = way === "D" ? `${box(c)} > ${occ(b)}` : `${occ(b)} > ${box(c)}`;
    if (!d) out.push(`no line ${line}, where ${e.n} fine lines cross`);
    else if (d.n !== e.n || d.r !== e.r) out.push(`${line} counts ${d.n} (${d.r} reached), the fine lines ${e.n} (${e.r} reached)`);
  }
  for (const [k] of drawn) if (!want.has(k)) { const [b, way, c] = JSON.parse(k); out.push(`the line ${way === "D" ? `${box(c)} > ${occ(b)}` : `${occ(b)} > ${box(c)}`} stands for no fine line`); }
  // a value drawn stands where it stood with every step open
  const images = new Map();
  for (const [k, h] of homes) { const c = view.q(k); if (!images.has(c)) images.set(c, new Set()); images.get(c).add(h); }
  for (const [c, hs] of images) if (/^[tv]:/.test(c) && view.places.has(c) && hs.size === 1) {
    const h = view.homeOf([c], false), was = [...hs][0];
    if ((h || null) !== was) out.push(`${box(c)} stands in ${h ? occ(h) : "the picture"}, with every step open in ${was ? occ(was) : "the picture"}`);
  }
  return out;
}

// The overview is the image of one fine plan `F₀` of generators (mathematics.md, "One fine plan, every picture its image"):
// the functions of the code, each with its own arrow, a type as one place, the places of the world, and the calls between
// functions, a channel of their own. For every set of open packages and parts (each subset while there are few, else each
// alone, each pair and all), the picture is asked of the quotient as the definition takes it: a function goes to its
// outermost closed package, a type is internal to a closed package that holds every function that makes or takes it, and
// each other line counts the fine lines it stands for, none of them reached; a call goes between the blocks of its two ends,
// and is internal to one that holds both. Opening one more box refines the picture (the oracle, `checkOpenings`), and the
// picture is a function of the set of open boxes, not of the order they were opened in. All of it is asked twice: of the
// overview with the test code, and of the overview without it, whose fine plan is the fiber of the first (`testFaults`)
function overviewFaults(tests) {
  V.route = null; V.kind = null; V.part = null; V.focus = new Set(); V.tests = tests;
  for (const k of Object.keys(V.open)) V.open[k] = new Set();
  M.plan();
  const F = window.atlasPlan.fine, out = arrowFaults(window.atlasPlan.fine, tests), sets = openings(F), pre = tests ? "" : "without the test code, ";
  const first = new Map();
  for (const set of sets) {
    openAs(set);
    const at = pre + (set.length ? `the overview with ${set.join(", ")} open` : "the overview closed");
    const view = M.imageOf(F, M.overviewOpen, false);
    for (const f of M.checkOpenings(F, view, false, M.overviewOpen)) out.push(`${at}: ${f}`);
    // the block of a fine occurrence: its outermost closed frame, else itself
    const block = id => {
      let top = null;
      for (let f = F.pills.get(id).parent; f; f = F.frames.get(f)?.parent) if (!M.overviewOpen(F.frames.get(f).step)) top = f;
      return top || id;
    };
    const inside = (home, S) => { for (let f = home; f; f = F.frames.get(f)?.parent) if (f === S) return true; return false; };
    const want = new Map();
    for (const P of F.pills.values()) for (const [way, m] of [["D", P.D], ["C", P.C]]) for (const k of m.keys()) {
      const b = block(P.id), pl = F.places.get(k);
      if (b !== P.id && inside(pl?.home, b)) continue;
      const key = JSON.stringify([b, way, view.q(k)]);
      want.set(key, (want.get(key) || 0) + 1);
    }
    const drawn = new Map();
    for (const B of view.pills.values()) for (const [way, n, r] of [["D", B.Dn, B.Dr], ["C", B.Cn, B.Cr]]) for (const [c, k] of n || []) {
      drawn.set(JSON.stringify([B.id, way, c]), k);
      if (r?.get(c)) out.push(`${at}: ${B.id} reaches ${c}, a line of its own code`);
    }
    for (const [k, n] of want) if (drawn.get(k) !== n) out.push(`${at}: the line ${k} counts ${drawn.get(k) ?? "nothing"}, the fine lines ${n}`);
    for (const k of drawn.keys()) if (!want.has(k)) out.push(`${at}: the line ${k} stands for no fine line`);
    const calls = new Set(F.calls.map(([a, b]) => [block("n:" + a), block("n:" + b)]).filter(([x, y]) => x !== y).map(([x, y]) => `${x}>${y}`));
    const drawnCalls = new Set([...view.pills.values()].flatMap(P => [...(P.calls || [])].map(b => `${P.id}>${b}`)));
    for (const c of calls) if (!drawnCalls.has(c)) out.push(`${at}: no call ${c}`);
    for (const c of drawnCalls) if (!calls.has(c)) out.push(`${at}: the call ${c} stands for no call of the code`);
    const C = M.plan();
    for (const f of ends(C, M.coarsen(window.atlasPlan.fine, M.overviewOpen, () => false))) out.push(`${at}: ${f}`);
    first.set(set, drawnOf(C));
    for (const f of orderings(() => [M.plan(), M.coarsen(window.atlasPlan.fine, M.overviewOpen, () => false)])) out.push(`${at}: ${f}`);
  }
  for (const set of [...sets].reverse()) {
    openAs(set);
    if (drawnOf(M.plan()) !== first.get(set)) out.push(`${pre}the overview with ${set.join(", ")} open: drawn again after the other sets, the picture differs`);
  }
  for (const k of Object.keys(V.open)) V.open[k] = new Set();
  return out;
}
function drawnOf(C) {
  return JSON.stringify([drawn(C), [...C.pills.values()].map(P => [P.id, [...(P.calls || [])].sort()]).sort()]);
}
// A function's own arrow in `F₀` is its morphism (sentence 2): its occurrence takes every type of data the function takes
// and gives every one it makes (gives back, builds, changes), whether or not another function of the code makes or takes
// that type. Asked of the program's own functions in a package the overview holds, with the test code and without it
function arrowFaults(F, tests) {
  const out = [], pre = tests ? "" : "without the test code, ";
  const leaf = new Set([...F.frames.keys()]);
  for (const e of D.edges) {
    const way = e.kind === "takes" ? "D" : ["returns", "instantiates", "mutates"].includes(e.kind) ? "C" : null, n = M.byId.get(e.src);
    if (!way || !n || n.library || !["function", "method"].includes(n.kind) || n.declared || (!tests && testCode(n)) || !M.isData(e.dst)) continue;
    const P = F.pills.get("n:" + e.src);
    if (P && !leaf.has(P.parent)) continue;
    if (!P?.[way].has("t:" + e.dst)) out.push(`${pre}${M.stepLabel(e.src)} ${way === "D" ? "takes" : "makes"} ${M.typeLabel(e.dst)}, and its occurrence in the overview's fine plan does not`);
  }
  // a write of data whose path a caller makes whole (`Touch::fixed_by`) is the callee's own touch, at the place the caller's
  // path names: it stands on the callee's occurrence, never on the caller's and never nowhere. A touch that only gives the
  // place its shape (a directory made) serves the data written there, and is drawn through it
  for (const n of M.byId.values()) {
    if (n.library || !["function", "method"].includes(n.kind) || (!tests && testCode(n))) continue;
    for (const t of n.touches || []) {
      if (t.kind !== "disk_write" || t.shape || t.test || !t.artifact || !(t.fixed_by || []).length || (!tests && t.fixed_by.every(f => testCode(M.byId.get(f))))) continue;
      const k = M.worldPlaceOf(t, true).id, P = F.pills.get("n:" + n.id);
      if (!P?.C.has(k)) out.push(`${pre}${M.stepLabel(n.id)} writes ${k}, whose path ${t.fixed_by.join(", ")} hands it, and its occurrence in the overview's fine plan does not`);
    }
  }
  return out;
}
// the sets of open boxes an overview's plan is asked at: each subset while there are few, else each alone, each pair and all
function openings(F) {
  const boxes = [...F.frames.values()].map(f => f.step);
  return boxes.length <= ALL_SUBSETS
    ? [...Array(1 << boxes.length).keys()].map(m => boxes.filter((_, i) => m & (1 << i)))
    : [[], ...boxes.map(b => [b]), ...boxes.flatMap((a, i) => boxes.slice(i + 1).map(b => [a, b])), boxes];
}
function openAs(set) {
  V.open.units = new Set(set.filter(s => s.startsWith("unit:")).map(s => s.slice(5)));
  V.open.parts = new Set(set.filter(s => s.startsWith("part:")).map(s => s.slice(5)));
  V.open.classes = new Set(set.filter(s => s.startsWith("cls:")).map(s => s.slice(4)));
  V.open.bases = new Set(set.filter(s => s.startsWith("fam:")).map(s => s.slice(4)));
}

// Test code, as mathematics.md names the predicate ("A filter: the program without its test code"), restated here from the
// graph: a test, code a reader marks as test code, or code in a test module
const testCode = n => !!n && (!!n.test || n.entry?.kind === "test" || !!M.byId.get(n.kind === "module" ? n.id : n.module)?.test);
// The fiber of the overview's fine plan `F₀` where the code is no test code, taken on the plan: the occurrences of functions
// that are no test code, of their lines those whose formula (`whole`: who makes the touch's path whole) holds with the test
// code false, the calls between two of them, the packages and parts that hold a module of the program, and of the places
// those that a line kept touches, a type's home the smallest block that holds every occurrence kept that makes or takes
// a type of its family, as `F₀` defines it
function fiberOf(F) {
  const lineKept = (P, k) => { const w = P.whole?.get(k); return w == null || w.some(c => c.every(g => !testCode(M.byId.get(g)))); };
  const kept = [...F.pills].filter(([, P]) => !testCode(M.byId.get(P.steps[0])));
  const pills = new Map();
  for (const [id, P] of kept) {
    const only = m => new Map([...m].filter(([k]) => lineKept(P, k)));
    const D = only(P.D), C = only(P.C);
    pills.set(id, {...P, D, C, goes: new Map([...P.goes].filter(([k]) => D.has(k) || C.has(k)))});
  }
  const program = [...M.byId.values()].filter(n => n.kind === "module" && !n.library && !testCode(n));
  const holds = step =>
    step.startsWith("part:") ? program.some(m => M.partOf(m) === step.slice(5)) : M.MAKEFILES.has(step.slice(5)) || program.some(m => M.inUnit(m.id, step.slice(5)));
  const frames = new Map([...F.frames].filter(([, f]) => !/^(cls|fam):/.test(f.step) && holds(f.step)));
  const calls = F.calls.filter(([a, b]) => pills.has("n:" + a) && pills.has("n:" + b));
  // an occurrence stands where it draws a line or a call
  const called = new Set(calls.flat().map(f => "n:" + f));
  for (const [id, P] of pills) if (!P.D.size && !P.C.size && !called.has(id)) pills.delete(id);
  // The hierarchy below a package is taken of the fiber (`classBlocks`, the one function every overview takes it with): each
  // function kept in its package, then in the class or base that holds it among the functions kept
  const packageOf = fid => { let f = fid; while (f && /^(cls|fam):/.test(F.frames.get(f).step)) f = F.frames.get(f).parent; return f; };
  const stand = new Map([...pills.values()].map(P => [P.steps[0], packageOf(P.parent)]));
  M.classBlocks(frames, stand, new Map([...frames.values()].filter(f => f.step.startsWith("unit:")).map(f => [f.id, f.step.slice(5)])), n => !testCode(n));
  for (const [id, P] of pills) pills.set(id, {...P, parent: stand.get(P.steps[0])});
  const chainOf = fid => { const c = []; for (let f = fid; f; f = frames.get(f)?.parent) c.unshift(f); return c; };
  const places = new Map();
  // a type's home holds every occurrence kept that makes or takes a type of its block: its library where the kept places hold
  // two types of it or more, else its family
  const placed = new Map([...F.places].filter(([k]) => [...pills.values()].some(P => P.D.has(k) || P.C.has(k))));
  const folds = librariesOf({places: placed});
  const blockOf = t => (folds.has(libraryOf(t)) ? "lib:" + libraryOf(t) : M.familyOf(t));
  const kin = k => { const f = F.places.get(k)?.type && blockOf(F.places.get(k).type); return f ? [...placed.keys()].filter(j => F.places.get(j)?.type && "home" in F.places.get(j) && blockOf(F.places.get(j).type) === f) : [k]; };
  for (const [k, pl] of F.places) {
    const by = [...pills.values()].filter(P => P.D.has(k) || P.C.has(k));
    if (!by.length) continue;
    if (!("home" in pl)) { places.set(k, pl); continue; }
    const family = kin(k), all = [...pills.values()].filter(P => family.some(j => P.D.has(j) || P.C.has(j)));
    let common = null;
    for (const c of all.map(P => chainOf(P.parent))) {
      if (!common) { common = c; continue; }
      let i = 0;
      while (i < common.length && i < c.length && common[i] === c[i]) i++;
      common = common.slice(0, i);
    }
    places.set(k, {...pl, home: common?.length ? common[common.length - 1] : undefined});
  }
  return {...F, places, pills, frames, calls};
}
// a fine plan of the overview as data that does not depend on the order it was built in
function planOf(F) {
  const keys = m => [...m.keys()].sort();
  return JSON.stringify({
    pills: [...F.pills.values()].map(P => [P.id, P.parent || "", keys(P.D), keys(P.C)]).sort(),
    places: [...F.places.values()].map(p => [p.id, p.home || ""]).sort(),
    frames: [...F.frames.values()].map(f => [f.id, f.parent || ""]).sort(),
    calls: F.calls.map(c => c.join(">")).sort(),
    found: [...F.found].filter(k => F.places.has(k)).sort(),
    updated: [...F.updated].filter(k => F.places.has(k)).sort(),
  });
}
// A filter is a fiber (sentence 5): the overview without the test code is the image of the fiber of `F₀` where the code is no
// test code, the fiber taken first and the quotient taken of what is left. Its fine plan is the fiber of the plan with the test
// code, and for every set of open boxes its picture is the image of that fiber. A package that holds test code and ordinary
// code side by side is a class the predicate cuts in two: a box both pictures draw, whose lines differ, is a counterexample to
// taking the quotient first, which keeps or drops a box whole (the fact `cut BOX`)
function testFaults() {
  const out = [], facts = new Set();
  V.route = null; V.kind = null; V.part = null; V.focus = new Set();
  for (const k of Object.keys(V.open)) V.open[k] = new Set();
  V.tests = true; M.plan();
  const fiber = fiberOf(window.atlasPlan.fine), sets = openings(window.atlasPlan.fine);
  V.tests = false; M.plan();
  const kept = window.atlasPlan.fine;
  if (planOf(kept) !== planOf(fiber)) out.push(`without the test code, the fine plan is not the fiber of the one with it: ${planOf(kept)} against ${planOf(fiber)}`);
  const lines = B => JSON.stringify([[...(B.Dn || [])].sort(), [...(B.Cn || [])].sort(), [...(B.calls || [])].sort()]);
  for (const set of sets) {
    openAs(set);
    const at = set.length ? `the overview with ${set.join(", ")} open` : "the overview closed";
    V.tests = true;
    const withTests = M.plan();
    V.tests = false;
    const without = M.plan();
    if (drawnOf(M.coarsen(fiber, M.overviewOpen, () => false)) !== drawnOf(M.coarsen(window.atlasPlan.fine, M.overviewOpen, () => false)))
      out.push(`without the test code, ${at}: the picture is not the image of the fiber`);
    for (const [id, B] of without.pills) if (withTests.pills.has(id) && /^n:(unit|part):/.test(id) && lines(B) !== lines(withTests.pills.get(id))) facts.add(`cut ${id.slice(2)}`);
  }
  // the blocks below a package the plan with the test code holds, each with the functions it holds: `block STEP N`
  V.tests = true; M.plan();
  const whole = window.atlasPlan.fine;
  for (const f of whole.frames.values()) {
    if (!/^(cls|fam):/.test(f.step)) continue;
    const n = [...whole.pills.values()].filter(P => { for (let g = P.parent; g; g = whole.frames.get(g)?.parent) if (g === f.id) return true; return false; }).length;
    facts.add(`block ${f.step} ${n}`);
  }
  for (const k of Object.keys(V.open)) V.open[k] = new Set();
  return {facts: [...facts].sort(), faults: out};
}

// A focus is the fiber of `F₀` over the packages in it, with the rest of the code around it (mathematics.md, "One fine plan,
// every picture its image", the focus). Restated here from `F₀` and the packages in focus `U`: the functions of the packages in
// focus with every place they make, take or touch, a type with every type of its kind (the box it has while its family is
// closed; a library is a quotient of the fiber, taken after it); every other function with its lines to those places and its
// calls into the focus, in its block of the rest, and where it draws neither it stands nowhere; the frames of the focus as in
// `F₀`, those in focus that lie in no block in focus at the top, and the rest's: each package that holds no code in focus and,
// beside a class or a base class in focus, each block of its package that holds none, the outermost of them in the rest's
// frame; a type's home `F₀`'s where it is a block of the focus, else outside every package; the calls with an end in the
// focus. What is in focus is a block of `F₀`: a package by its name, a class or a base class by its step, a function by its id. A
// class that `F₀` has no block of names its functions, each a box of `F₀`; one that has a block names that block alone, and a method
// that stands outside it is of the rest, written in another module or only declared
const REST_FRAME = "n:unit:~rest";
const focusKey = step => (step.startsWith("unit:") ? step.slice(5) : step);
const namedAlone = (F0, P, U) => {
  const cls = M.byId.get(P.steps[0])?.cls, named = `cls:${cls}`;
  return U.includes(P.steps[0]) || (!!cls && U.includes(named) && ![...F0.frames.values()].some(f => f.step === named));
};
function starOf(F0, U) {
  const unitAt = fid => (F0.frames.get(fid)?.step.startsWith("unit:") ? F0.frames.get(fid).step.slice(5) : null);
  const inFocus = fid => { for (let f = fid; f; f = F0.frames.get(f).parent) if (U.includes(focusKey(F0.frames.get(f).step))) return true; return false; };
  const mine = [...F0.pills.values()].filter(P => inFocus(P.parent) || namedAlone(F0, P, U)), mineIds = new Set(mine.map(P => P.id));
  const upward = fid => { const out = []; for (let f = fid; f; f = F0.frames.get(f).parent) out.push(f); return out; };
  const holding = new Set([...[...F0.frames.keys()].filter(inFocus), ...mine.map(P => P.parent)].flatMap(upward)), holds = fid => holding.has(fid);
  const kind = k => { const t = F0.places.get(k)?.type; return t ? M.kindOf(t) : k; };
  const apart = fid => !!fid && !holds(fid) && (!!unitAt(fid) || holds(F0.frames.get(fid).parent));
  const inPackage = fid => { let f = fid; while (f && !apart(f)) f = F0.frames.get(f).parent; return f; };
  const kinds = new Set(mine.flatMap(P => [...P.D.keys(), ...P.C.keys()]).map(kind));
  const star = k => kinds.has(kind(k));
  const calls = F0.calls.filter(c => c.some(f => mineIds.has("n:" + f)));
  const called = new Set(calls.flat().map(f => "n:" + f));
  const pills = new Map();
  for (const P of F0.pills.values()) {
    if (mineIds.has(P.id)) { pills.set(P.id, {...P, parent: inFocus(P.parent) ? P.parent : null}); continue; }
    const D = new Map([...P.D].filter(([k]) => star(k))), C = new Map([...P.C].filter(([k]) => star(k)));
    if (D.size || C.size || called.has(P.id)) pills.set(P.id, {...P, parent: inPackage(P.parent), D, C});
  }
  const frames = new Map();
  for (const [fid, f] of F0.frames) {
    if (inFocus(fid)) frames.set(fid, {...f, parent: inFocus(f.parent) ? f.parent : null});
    else if (apart(fid)) frames.set(fid, {...f, parent: apart(f.parent) ? f.parent : REST_FRAME});
  }
  if ([...frames.values()].some(f => f.parent === REST_FRAME)) frames.set(REST_FRAME, {id: REST_FRAME, parent: null});
  const places = new Map([...F0.places].filter(([k]) => star(k)).map(([k, pl]) => [k, "home" in pl ? {...pl, home: inFocus(pl.home) ? pl.home : undefined} : pl]));
  return {...F0, places, pills, frames, calls};
}
// The sets of blocks put in focus: of the packages each subset while there are few, else each alone and each pair; each
// class and each base class alone; the first function of all and the last, and the first class that has no block
function focusSets(F0) {
  const units = [...F0.frames.values()].filter(f => f.step.startsWith("unit:")).map(f => f.step.slice(5));
  const blocks = [...F0.frames.values()].filter(f => /^(cls|fam):/.test(f.step)).map(f => [f.step]);
  return (units.length <= 4
    ? [...Array(1 << units.length).keys()].slice(1).map(m => units.filter((_, i) => m & (1 << i)))
    : [...units.map(u => [u]), ...units.flatMap((a, i) => units.slice(i + 1).map(b => [a, b]))]).concat(blocks, functionsAlone(F0));
}
function functionsAlone(F0) {
  const nodes = [...F0.pills.values()].map(P => M.byId.get(P.steps[0])), functions = nodes.filter(n => n?.kind === "function").map(n => n.id);
  const one = nodes.find(n => n?.cls && !F0.frames.has(`n:cls:${n.cls}`));
  return [...new Set([functions[0], functions.at(-1), one && `cls:${one.cls}`].filter(Boolean))].map(id => [id]);
}
// a focus as what it draws; a picture that cannot be read so says why
function focusDrawn(C) {
  try {
    return drawnOf(C);
  } catch (e) {
    return `a picture without what a plan's image carries: ${e.message}`;
  }
}
// The boxes at the border of a package drawn closed, by the way the lines cross it: a type box it is joined to, by its type
// (the focus draws a type it gives on the right, the overview draws it once), each read as the box `boxAs` says it is
function borderOf(C, id, boxAs = k => k) {
  const P = C.pills.get(id), ways = {D: new Set(), C: new Set()};
  if (!P) return null;
  for (const way of ["D", "C"]) for (const k of P[way].keys()) if (k.startsWith("t:")) ways[way].add(boxAs(k.split("@" + M.OUT)[0]));
  return JSON.stringify([[...ways.D].sort(), [...ways.C].sort()]);
}
// The box of the overview, each fold closed, that a type box lies in: its library's or its home's, where that is a box of `F₀`
function foldOf(F0) {
  const libs = librariesOf(F0), homes = new Map();
  for (const [h, ts] of homeFolds(F0)) for (const t of ts.keys()) for (const x of [t, M.kindOf(t)]) homes.set(x, h);
  return k => {
    if (!k.startsWith("t:") || k.startsWith("t:lib:")) return k;
    const t = k.slice(2), L = libraryOf(t);
    return L ? (libs.has(L) ? "t:lib:" + L : k) : homes.has(t) ? "t:lib:~" + homes.get(t) : k;
  };
}
// A name that is a block of `F₀` names itself, and one the hierarchy passes through names the blocks of its code
// (mathematics.md, "One fine plan, every picture its image", the focus). For every name of a module or of a package around one,
// and for each part's own package, the blocks are restated on the modules, without the page's reading of the name: the package
// of `F₀` of that name, else the outermost ones whose every module that holds code goes by the name (its own, `pkg$`, or below
// it); a part, `part:shop`, names the packages that stand in it alone. The focus on the name draws the picture of the focus on those blocks. A package and the one block of it that holds code
// are two names with one code: a focus on either holds the same functions, with the same lines to the same places. A focus is
// the set, so a shift-click does the same however the set was named: on a block inside the focus it narrows to that block, on
// the block that is all of it it lets go, and on one of the rest it adds, where a package around some of the focus stands for
// those inside it
function namingFaults() {
  const out = [], state = focus => ({...blank(), tests: true, focus: new Set(focus)});
  setState(state([])); M.plan();
  const F0 = window.atlasPlan.fine, frames = [...F0.frames.values()].filter(f => f.step.startsWith("unit:") && !M.MAKEFILES.has(f.step.slice(5)));
  const mods = [...M.byId.values()].filter(n => n.kind === "module" && !n.library).map(n => n.id);
  const holds = new Set([...M.byId.values()].filter(n => n.kind !== "external" && !n.library && (n.kind !== "module" || n.touches?.length)).map(n => (n.kind === "module" ? n.id : n.module)));
  const by = (name, m) => (name.endsWith("$") ? m === name.slice(0, -1) : m === name || m.startsWith(name + "."));
  const parts = new Map([...F0.frames.values()].filter(f => f.step.startsWith("part:")).map(f => [f.step, f.id]));
  const names = new Set([...mods.flatMap(m => m.split(".").map((_, i, parts) => parts.slice(0, i + 1).join("."))), ...frames.map(f => f.step.slice(5)), ...parts.keys()]);
  const blocksOf = name => {
    if (parts.has(name)) return frames.filter(f => f.parent === parts.get(name)).map(f => f.step.slice(5));
    if (frames.some(f => f.step === "unit:" + name)) return [name];
    const whole = f => {
      const inside = mods.filter(m => by(f.step.slice(5), m)), coded = inside.filter(m => holds.has(m)), ask = coded.length ? coded : inside;
      return ask.length > 0 && ask.every(m => by(name, m));
    };
    const taken = frames.filter(whole);
    return taken.filter(f => !taken.some(g => g !== f && g.id === f.parent)).map(f => f.step.slice(5));
  };
  const frameOf = new Map(frames.map(f => [f.step.slice(5), f])), stepOf = new Map(frames.map(f => [f.id, f.step.slice(5)]));
  const lies = (u, b) => { for (let f = frameOf.get(u); f; f = frameOf.get(stepOf.get(f.parent))) if (f.step.slice(5) === b) return true; return false; };
  // the code a focus draws: its functions and those around it, each with the places its lines go to and come from, and the calls
  const codeOf = focus => {
    setState(state([focus])); M.plan();
    const F = window.atlasPlan.fine;
    return JSON.stringify([[...F.pills.values()].map(P => [P.id, [...P.D.keys()].sort(), [...P.C.keys()].sort()]).sort(), [...F.places.keys()].sort(), F.calls.map(String).sort()]);
  };
  for (const [u, f] of frameOf) {
    const coded = [...frameOf.values()].filter(g => g.parent === f.id && [...holds].some(m => by(g.step.slice(5), m)));
    if (coded.length === 1 && codeOf(u) !== codeOf(coded[0].step.slice(5))) out.push(`the focus on ${u} and on ${coded[0].step.slice(5)}, which holds all its code, draw other code`);
  }
  for (const name of names) {
    const blocks = blocksOf(name);
    if (!blocks.length) continue;
    for (const open of [[], [...blocks, "~rest"]]) {
      const drawn = focus => { setState(withBoxes(state(focus), "open.units", open)); return pictureOf(M.plan()); };
      if (drawn([name]) !== drawn(blocks)) out.push(`the focus on ${name}${open.length ? ", opened," : ""} is not the picture of its blocks ${blocks.join(", ")}`);
    }
    const all = [...frameOf.keys()], one = f => all.filter(f).slice(0, 1);
    const clicked = [
      ...blocks, ...one(u => !blocks.includes(u) && blocks.some(b => lies(u, b))),
      ...one(u => !blocks.some(b => lies(u, b) || lies(b, u))), ...all.filter(u => !blocks.includes(u) && blocks.some(b => lies(b, u))),
    ];
    for (const named of [[name], blocks]) for (const key of clicked) {
      setState(state(named)); M.plan();
      M.putInFocus(key);
      const left = [...new Set([...V.focus].flatMap(blocksOf))].sort().join(", ");
      const inside = blocks.some(b => lies(key, b)), others = blocks.filter(b => !lies(b, key));
      const want = (blocks.length === 1 && blocks[0] === key ? [] : inside ? [key] : [...new Set([...others, ...blocksOf(key)])]).sort().join(", ");
      if (left !== want) out.push(`a shift-click on ${key} in the focus on ${blocks.join(", ")}, named ${named.join(", ")}, leaves ${left || "nothing"} in focus, not ${want || "nothing"}`);
    }
  }
  // A function is a box of `F₀` as a package is, by its id, and so is a class without a block, by its functions; a method in the block
  // of its class is no box to put in focus. A shift-click on the box that is in focus lets go of it, on one inside the focus narrows
  // to it, on one beside it adds it, and a package around it takes its place
  const pills = [...F0.pills.values()], classed = new Set([...F0.frames.values()].map(f => f.step)), asClass = P => `cls:${M.byId.get(P.steps[0])?.cls}`;
  const isFn = P => M.byId.get(P.steps[0])?.kind === "function", ofNone = P => !isFn(P) && !!M.byId.get(P.steps[0])?.cls && !classed.has(asClass(P)), nameOf = P => (isFn(P) ? P.steps[0] : ofNone(P) ? asClass(P) : null);
  const asked = [pills.find(isFn), pills.findLast(isFn), pills.find(ofNone)].filter(Boolean);
  const clicked = (focus, step) => { setState(state(focus)); M.plan(); M.putInFocus(M.focusedAs(step)); return [...V.focus].sort().join(", "); };
  const click = (focus, step, want) => { const left = clicked(focus, step); if (left !== [...want].sort().join(", ")) out.push(`a shift-click on ${step} in the focus on ${focus.join(", ")} leaves ${left || "nothing"} in focus, not ${want.join(", ") || "nothing"}`); };
  setState(state([])); M.plan();
  for (const P of pills) if (M.focusedAs(P.steps[0]) !== nameOf(P)) out.push(`the box ${P.steps[0]} is put in focus as ${M.focusedAs(P.steps[0])}, and it is ${nameOf(P)}`);
  for (const P of asked) {
    // the packages around it, which hold all it is
    const name = nameOf(P), step = P.steps[0], ups = P => { const out = []; for (let f = F0.frames.get(P.parent); f; f = F0.frames.get(f.parent)) out.push(f.step); return out; };
    const around = pills.filter(Q => nameOf(Q) === name).map(ups).reduce((a, b) => a.filter(u => b.includes(u))).filter(u => u.startsWith("unit:"));
    click([name], step, []);
    for (const u of around) { click([name], u, [u.slice(5)]); click([u.slice(5)], step, [name]); }
    const other = pills.find(Q => nameOf(Q) && nameOf(Q) !== name);
    if (other) click([name], other.steps[0], [name, nameOf(other)]);
  }
  setState(blank());
  return out;
}
// For every set of packages in focus `U` and every set of open boxes (its packages and the rest): the focus's fine plan is the
// fiber of `F₀` restated above (`starOf`); its picture is the image of that plan under `q_U` as the overview's is of `F₀`
// (each line counts the fine lines it stands for and none is reached, a type internal to a closed package draws none, each call
// goes between the blocks of its ends, opening one more box refines the picture, the picture is a function of the set of open
// boxes, and the picture the page draws has both ends of every line among its boxes); a package of the focus drawn closed has
// at its border the type boxes the overview draws at its border, the overview opened as the focus is and at the packages above
// it, its libraries and the homes of the program's own types closed in both and opened in both: the fold commutes with the
// fiber, so a type the focus draws alone, one of its library or its home that the focus holds, is the overview's closed box
// there (`foldOf`); and a type box stands in the frame the overview puts it in, where that frame is drawn, else outside every
// package: a type's home is a fact of `F₀`, the same in every view. All of it with the test code and without it
function focusFaults(tests) {
  const out = [], pre = tests ? "" : "without the test code, ";
  const clear = () => { for (const k of Object.keys(V.open)) V.open[k] = new Set(); };
  V.route = null; V.kind = null; V.part = null; V.focus = new Set(); V.tests = tests;
  clear();
  M.plan();
  const F0 = window.atlasPlan.fine, foldIn = foldOf(F0), folds = [...librariesOf(F0).keys(), ...[...homeFolds(F0).keys()].map(h => "~" + h)];
  for (const U of focusSets(F0)) {
    const name = `${pre}the focus on ${U.join(", ")}`, star = starOf(F0, U);
    const above = new Set();
    const around = [...[...F0.frames.values()].filter(f => U.includes(focusKey(f.step))).map(f => f.parent), ...[...F0.pills.values()].filter(P => namedAlone(F0, P, U)).map(P => P.parent)];
    for (const at of around) for (let g = at; g; g = F0.frames.get(g).parent) above.add(F0.frames.get(g).step);
    const boxes = [...star.frames.values()].map(f => f.step || "unit:~rest");
    const sets = boxes.length <= ALL_SUBSETS
      ? [...Array(1 << boxes.length).keys()].map(m => boxes.filter((_, i) => m & (1 << i)))
      : [[], ...boxes.map(b => [b]), ...boxes.flatMap((a, i) => boxes.slice(i + 1).map(b => [a, b])), boxes];
    const first = new Map();
    for (const set of sets) {
      const at = `${name}${set.length ? `, with ${set.join(", ")} open` : ""}`;
      V.focus = new Set(U); clear(); openAs(set);
      window.atlasPlan = null;
      const closed = M.plan(), F = window.atlasPlan?.fine;
      first.set(set, focusDrawn(closed));
      // the overview, opened as the focus is and at every package above one in focus, both with every fold closed and with
      // every fold opened
      for (const open of folds.length ? [[], folds] : [[]]) {
        const how = open.length ? `${at}, its folds open` : at;
        V.focus = new Set(U); clear(); openAs(set); V.open.libraries = new Set(open);
        const C = open.length ? M.plan() : closed;
        V.focus = new Set(); clear(); openAs([...set.filter(s => s !== "unit:~rest"), ...above]); V.open.libraries = new Set(open);
        const O = M.plan(), box = open.length ? k => k : foldIn;
        for (const [fid, f] of (F || star).frames) {
          if (!f.step || f.step === "unit:~rest" || f.parent === REST_FRAME || !C.pills.has(fid) || !O.pills.has(fid)) continue;
          const a = borderOf(C, fid, box), b = borderOf(O, fid);
          if (a !== b) out.push(`${how}: ${fid} has at its border ${a}, in the overview ${b}`);
        }
        for (const c of [...C.places.keys()].filter(k => k.startsWith("t:"))) {
          if (!C.home) { out.push(`${how}: the focus places no box where F₀ puts it`); break; }
          const h = O.home?.([box(c.split("@" + M.OUT)[0])], false), want = h && C.frames.has(h) ? h : null, got = C.home([c], false) || null;
          if (want !== got) out.push(`${how}: ${c} stands in ${got || "the picture"}, and F₀ puts it in ${want || "the picture"}`);
        }
      }
      V.focus = new Set(U); clear(); openAs(set);
      if (!F || F === F0) { out.push(`${at}: the focus is drawn by a construction of its own, not from F₀`); continue; }
      if (!set.length && planOf(F) !== planOf(star)) out.push(`${name}: the fine plan is not the fiber of F₀ over the focus: ${planOf(F)} against ${planOf(star)}`);
      const view = M.imageOf(F, M.focusOpen, false);
      for (const f of M.checkOpenings(F, view, false, M.focusOpen)) out.push(`${at}: ${f}`);
      const block = id => { let top = null; for (let f = F.pills.get(id).parent; f; f = F.frames.get(f)?.parent) if (!M.focusOpen(F.frames.get(f).step)) top = f; return top || id; };
      const inside = (home, S) => { for (let f = home; f; f = F.frames.get(f)?.parent) if (f === S) return true; return false; };
      const want = new Map();
      for (const P of F.pills.values()) for (const [way, m] of [["D", P.D], ["C", P.C]]) for (const k of m.keys()) {
        const b = block(P.id);
        if (b !== P.id && inside(F.places.get(k)?.home, b)) continue;
        const key = JSON.stringify([b, way, view.q(k)]);
        want.set(key, (want.get(key) || 0) + 1);
      }
      const drawn = new Map();
      for (const B of view.pills.values()) for (const [way, n, r] of [["D", B.Dn, B.Dr], ["C", B.Cn, B.Cr]]) for (const [c, k] of n || []) {
        drawn.set(JSON.stringify([B.id, way, c]), k);
        if (r?.get(c)) out.push(`${at}: ${B.id} reaches ${c}, a line of its own code`);
      }
      for (const [k, n] of want) if (drawn.get(k) !== n) out.push(`${at}: the line ${k} counts ${drawn.get(k) ?? "nothing"}, the fine lines ${n}`);
      for (const k of drawn.keys()) if (!want.has(k)) out.push(`${at}: the line ${k} stands for no fine line`);
      const calls = new Set(F.calls.map(([a, b]) => [block("n:" + a), block("n:" + b)]).filter(([x, y]) => x !== y).map(([x, y]) => `${x}>${y}`));
      const drawnCalls = new Set([...view.pills.values()].flatMap(P => [...(P.calls || [])].map(b => `${P.id}>${b}`)));
      for (const c of calls) if (!drawnCalls.has(c)) out.push(`${at}: no call ${c}`);
      for (const c of drawnCalls) if (!calls.has(c)) out.push(`${at}: the call ${c} stands for no call of the code`);
      for (const f of ends(closed, M.coarsen(F, M.focusOpen, () => false))) out.push(`${at}: ${f}`);
    }
    for (const set of [...sets].reverse()) {
      V.focus = new Set(U); clear(); openAs(set);
      if (focusDrawn(M.plan()) !== first.get(set)) out.push(`${name}${set.length ? `, with ${set.join(", ")} open` : ""}: drawn again after the other sets, the picture differs`);
    }
  }
  V.focus = new Set(); clear();
  return out;
}

// The routes of a kind are a fiber of the program (mathematics.md, "One fine plan, every picture its image", the routes of a
// kind): with a kind picked, the overview's fine plan `F_K` is `F₀` over the code the kind's routes reach, and nothing of its
// own. Held two ways. `F_K` is a part of `F₀` (drawn with the test code for the kind of the tests): each function, frame and
// type of it is `F₀`'s, in the frame it has there or, where `F_K` passes that one through, the nearest above it, and a function takes and gives no type it does not in `F₀`. And the code is the
// routes': every function that a route of the kind runs as a step of its own finest plan, as the route's page plans it, and
// that `F₀` draws, `F_K` draws; and a function of `F_K` is one a route of the kind can reach along the graph's own edges, read here without
// any plan.
function kindFaults() {
  const out = [], kinds = [...new Set([...M.byId.values()].filter(n => n.entry).map(n => n.entry.kind))];
  const clear = () => { V.route = null; V.kind = null; V.part = null; V.focus = new Set(); V.tests = false; for (const k of Object.keys(V.open)) V.open[k] = new Set(); };
  const types = m => [...m.keys()].filter(k => k.startsWith("t:"));
  const next = new Map(), link = (a, b) => { if (!next.has(a)) next.set(a, new Set()); next.get(a).add(b); };
  const kin = new Map();
  for (const e of D.edges) {
    if (["calls", "instantiates"].includes(e.kind) || (e.kind === "contains" && M.byId.get(e.src)?.kind !== "module")) link(e.src, e.dst);
    if (e.kind === "inherits") { link(e.src, e.dst); for (const [a, b] of [[e.src, e.dst], [e.dst, e.src]]) { if (!kin.has(a)) kin.set(a, new Set()); kin.get(a).add(b); } }
  }
  const classOf = id => id.slice(0, id.lastIndexOf(".")), nameOf = id => id.slice(id.lastIndexOf(".") + 1);
  for (const n of M.byId.values()) {
    if (!kin.has(classOf(n.id))) continue;
    const seen = new Set([classOf(n.id)]), todo = [classOf(n.id)];
    while (todo.length) for (const c of kin.get(todo.pop()) || []) if (!seen.has(c)) { seen.add(c); todo.push(c); }
    for (const c of seen) if (M.byId.has(`${c}.${nameOf(n.id)}`)) link(n.id, `${c}.${nameOf(n.id)}`);
  }
  for (const kind of kinds) {
    clear(); V.tests = kind === "test";
    M.plan();
    const F0 = window.atlasPlan.fine;
    clear(); V.kind = kind;
    M.plan();
    const K = window.atlasPlan.fine, rs = M.overviewEntries().map(e => e.id), at = `all ${kind} routes`;
    if (M.viewOf() !== "overview") out.push(`${at}: drawn by the view ${M.viewOf()}, not as the overview over the kind's code`);
    // a block that holds one box is passed through, in `F₀` and in `F_K` alike: a box stands in the nearest frame of
    // `F₀` above it that `F_K` draws
    const above = fid => { let f = fid; while (f && !K.frames.has(f)) f = F0.frames.get(f)?.parent; return f || null; };
    for (const [id, f] of K.frames) {
      if (!F0.frames.has(id)) out.push(`${at}: the frame ${id} is no frame of F₀`);
      else if (above(F0.frames.get(id).parent) !== (f.parent || null)) out.push(`${at}: the frame ${id} stands in ${f.parent}, in F₀ in ${F0.frames.get(id).parent}`);
    }
    for (const [k, pl] of K.places) if (pl.type && !F0.places.has(k)) out.push(`${at}: the type ${k} is no place of F₀`);
    for (const [id, P] of K.pills) {
      const Q = F0.pills.get(id);
      if (!Q) { out.push(`${at}: ${id} is no function of F₀`); continue; }
      if (above(Q.parent) !== (P.parent || null)) out.push(`${at}: ${id} stands in ${P.parent}, in F₀ in ${Q.parent}`);
      for (const way of ["D", "C"]) for (const k of types(P[way])) if (!Q[way].has(k)) out.push(`${at}: ${id} has a line to ${k} that F₀ lacks`);
    }
    const ran = new Set();
    for (const r of rs) {
      clear(); V.route = r;
      M.plan();
      ran.add("n:" + r);
      for (const P of window.atlasPlan.fine.pills.values()) for (const step of P.steps || []) ran.add("n:" + M.stepOf(step));
      for (const f of window.atlasPlan.fine.frames.values()) if (f.step) ran.add("n:" + M.stepOf(f.step));
    }
    for (const id of ran) if (F0.pills.has(id) && !K.pills.has(id)) out.push(`${at}: a route of the kind runs ${id}, which F₀ draws and the kind's plan lacks`);
    // what a route of the kind can reach at all, read off the graph's edges and no plan: a call, building a class, what a
    // class or a function holds, and a method of the same name on a class that inherits from the one called on or is inherited
    const reached = new Set(rs), todo = [...rs];
    while (todo.length) {
      const id = todo.pop();
      for (const to of next.get(id) || []) if (!reached.has(to)) { reached.add(to); todo.push(to); }
    }
    for (const id of K.pills.keys()) if (!reached.has(id.slice(2))) out.push(`${at}: ${id} is drawn, and no route of the kind reaches it`);
  }
  clear();
  return out;
}

// ---- every view state draws the image of its fine plan ----
// The view state `V` is one value, the one the page's address holds. Its coordinates are what the reader looks at (a route,
// the routes of a kind, one part, the packages in focus, the test code or not), which decide the fine plan, and what the reader
// has open, which decides the map `q`. The law walks that space: for every program, every view (the overview and each part
// alone, each focus, each kind, each route), with the test code and without, at the closed picture, at each box of each
// coordinate opened alone, and at sets of boxes of all coordinates together drawn from a seed. Each picture is held to its
// plan: every line ends at a box it draws (`ends`), each line counts the fine lines it stands for and a box stands where the
// plan puts it (`quotient`, or for a plan of generators `generated`), opening one more box refines it (`checkOpenings`), the
// picture is a function of the view state (drawn again after every other, it is the same) and of the coordinates its view
// reads alone (a coordinate it does not read leaves it as it is). A picture opens at its coarsest, in a focus as in the overview,
// so everything the reader has open is a set of boxes in `V.open`, and what no set names is closed
const COORDINATES = {route: null, kind: null, part: null, focus: "set", tests: "flag", errors: "flag", receivers: "flag", compact: "flag", open: {parts: "set", units: "set", steps: "set", functions: "set", families: "set", places: "set", dirs: "set", classes: "set", bases: "set", flat: "set", libraries: "set"}};
// the coordinates that are sets of boxes: what the reader opens
const BOXES = ["open"];
// the coordinates of another question of the same place: what its blocks use of one another, which is no image of a fine plan of
// what flows, whether they stand beside one another there, and the groups they stand in. Those pictures are held to the engine's outline
// (`outlines.rs`), and here all three are off
const OTHER = ["outline", "beside", "groups"];
// the coordinates each view reads; the others leave its picture as it is
const READS = {
  route: ["route", "errors", "receivers", "compact", "open.steps", "open.functions", "open.families", "open.places", "open.dirs"],
  focus: ["focus", "kind", "part", "tests", "errors", "open.units", "open.classes", "open.bases", "open.flat", "open.families", "open.places", "open.dirs", "open.libraries"],
  overview: ["kind", "part", "tests", "errors", "open.parts", "open.units", "open.classes", "open.bases", "open.flat", "open.families", "open.places", "open.dirs", "open.libraries"],
};
const VIEW_SEED = Number(process.env.ATLAS_VIEWS_SEED || 437) >>> 0;
// how many sets of boxes of all coordinates together each view is asked at, and how many boxes it opens alone at most
const VIEW_SETS = Number(process.env.ATLAS_VIEWS_SETS || 4), VIEW_SINGLES = Number(process.env.ATLAS_VIEWS_SINGLES || 12);
// A coordinate of `V` that the law does not draw is a view it cannot see: the keys are read from the page's own view state
function coordinateFaults() {
  const out = [], drawn = Object.keys(COORDINATES).filter(k => !BOXES.includes(k));
  const sets = BOXES.flatMap(g => Object.keys(COORDINATES[g]).map(k => `${g}.${k}`)), has = c => { const [g, k] = c.split("."); return !!V[g] && k in V[g]; };
  for (const k of Object.keys(V)) if (!BOXES.includes(k) && !OTHER.includes(k) && !drawn.includes(k)) out.push(`the view state has a coordinate ${k} that the law does not draw`);
  for (const g of BOXES) for (const k of Object.keys(V[g] || {})) if (!sets.includes(`${g}.${k}`)) out.push(`the view state has a coordinate ${g}.${k} that the law does not draw`);
  for (const k of [...drawn, ...OTHER]) if (!(k in V)) out.push(`the law draws a coordinate ${k} that the view state does not have`);
  for (const c of sets) if (!has(c)) out.push(`the law draws a coordinate ${c} that the view state does not have`);
  for (const r of Object.values(READS)) for (const c of r) if (!(c.includes(".") ? sets.includes(c) : drawn.includes(c))) out.push(`a view reads ${c}, no coordinate of the law`);
  return out;
}
const blank = () => ({route: null, kind: null, part: null, focus: new Set(), tests: false, errors: false, receivers: false, compact: false, ...Object.fromEntries(BOXES.map(g => [g, Object.fromEntries(Object.keys(COORDINATES[g]).map(k => [k, new Set()]))]))});
const setState = S => {
  V.outline = V.beside = false; V.groups = null;
  V.route = S.route; V.kind = S.kind; V.part = S.part; V.focus = new Set(S.focus); V.tests = S.tests; V.errors = !!S.errors; V.receivers = !!S.receivers; V.compact = !!S.compact;
  for (const g of BOXES) for (const k of Object.keys(V[g] || {})) V[g][k] = new Set(S[g]?.[k] || []);
};
const nameState = S => {
  const o = {};
  for (const k of ["route", "kind", "part"]) if (S[k]) o[k] = S[k];
  if (S.focus.size) o.focus = [...S.focus].sort();
  if (S.tests) o.tests = true;
  if (S.errors) o.errors = true;
  if (S.receivers) o.receivers = true;
  if (S.compact) o.compact = true;
  for (const g of BOXES) for (const [k, v] of Object.entries(S[g] || {})) if (v.size) (o[g] ||= {})[k] = [...v].sort();
  return JSON.stringify(o);
};
// a state with the boxes of one coordinate (`open.units`) set to `boxes`
const withBoxes = (S, c, boxes) => { const [g, k] = c.split("."); return {...S, [g]: {...S[g], [k]: new Set(boxes)}}; };
// a picture as what the page is handed of it: its boxes and frames, the lines of each with their counts, the side of each
// place, the calls, the rest of a focus, the order of the disk
function pictureOf(C) {
  try {
    const libraries = [...(C.libraries?.values() || [])].map(L => [L.id, [...L.kids].sort()]).sort();
    return focusDrawn(C) + JSON.stringify([[...(C.meets?.frames.keys() || [])].sort(), [...(C.fiber || [])].sort(), libraries, C.carried || null]);
  } catch (e) {
    return `a picture without what a plan's image carries: ${e.message}`;
  }
}
// The library each type of a plan is of (`flow.types.library`): its kind's, the box it stands in while its family is closed (a
// shape's rank family), or its own. A library is a box of its own where a plan holds two types of it or more: a library of one
// type is that type, which a frame would only name again
const LIBRARY = D.flow?.types?.library || {};
const libraryOf = t => LIBRARY[M.kindOf(t)] || LIBRARY[t] || null;
function librariesOf(F) {
  const by = new Map();
  for (const p of F.places.values()) if (p.type && libraryOf(p.type)) { const L = libraryOf(p.type); if (!by.has(L)) by.set(L, new Set()); by.get(L).add(p.type); }
  return new Map([...by].filter(([, ts]) => ts.size > 1));
}
// a library, or a home by `~` and its frame, is closed until the reader opens it, in every view that draws it
const isShut = L => !V.open.libraries.has(L);
// The homes of the program's own types that fold (mathematics.md, "The types of one home"), read off the overview's plan `F0`:
// each home at which two families of the types `held` holds stand or more, with those types and the family of each
function homeFolds(F0, held = () => true) {
  const by = new Map();
  for (const p of F0.places.values()) {
    if (!p.type || !("home" in p) || libraryOf(p.type) || !held(p)) continue;
    const h = p.home || "";
    if (!by.has(h)) by.set(h, new Map());
    by.get(h).set(p.type, M.familyOf(p.type));
  }
  return new Map([...by].filter(([, ts]) => new Set(ts.values()).size > 1));
}
// the homes that fold in the picture of a state `S` whose plan is `F`: a home is the overview's, and a focus holds of it the
// types it makes or takes
function homesOfState(S, F) {
  if (!S.focus.size) return homeFolds(F);
  setState({...S, focus: new Set()}); M.plan();
  const F0 = window.atlasPlan.fine;
  setState(S);
  return homeFolds(F0, p => F.places.has(p.id));
}
// The boxes each coordinate of `V.open` can hold in a view, read off its plan: the boxes of the code's hierarchy
// (parts, packages, classes, the classes of a base, and the packages that hold packages, which open by base class too)
// and the steps of a route that its plan frames, the functions those run, the families of the types it holds, the groups of its
// places, the entry of a route that parses its command line, the directories of its files
// and the places on the disk that hold others; and the libraries and the homes of the program's own types it holds
function boxesOf(F, view, S) {
  const frames = [...F.frames.values()].filter(f => f.step && !f.synthetic && !f.anchor), steps = frames.map(f => f.step);
  const types = [...F.places.values()].filter(p => p.type).flatMap(p => [M.familyOf(p.type), M.kindOf(p.type)]);
  const files = [...F.places.keys()].map(M.filePath).filter(Boolean);
  const entry = view === "route" && ["cli", "script"].includes(M.byId.get(V.route)?.entry?.kind) ? ["e:" + V.route] : [...(F.entries?.keys() || [])];
  return {
    parts: steps.filter(s => s.startsWith("part:")).map(s => s.slice(5)),
    units: steps.filter(s => s.startsWith("unit:")).map(s => s.slice(5)),
    classes: steps.filter(s => s.startsWith("cls:")).map(s => s.slice(4)),
    bases: steps.filter(s => s.startsWith("fam:")).map(s => s.slice(4)),
    flat: view === "route" ? [] : steps.filter(s => s.startsWith("unit:") && (D.flow?.units?.kids?.[s.slice(5)] || []).length > 1).map(s => s.slice(5)),
    steps: view === "route" ? steps : [],
    functions: view === "route" ? [...new Set(steps.map(M.stepOf))].filter(s => M.byId.has(s)) : [],
    families: [...new Set(types)].filter(t => M.opens(t)).sort(),
    places: [...new Set([...entry, ...[...F.places.values()].map(p => p.group).filter(Boolean)])].sort(),
    dirs: [...new Set([...files.flatMap(M.dirsOf), ...Object.values(D.flow?.lies_in || {}).flat().map(q => q.slice(7))])].sort(),
    libraries: view === "route" ? [] : [...librariesOf(F).keys(), ...[...homesOfState(S, F).keys()].map(h => "~" + h)].sort(),
  };
}
// the coordinate of the view state each kind of box is set in
const COORDINATE_OF = {classes: "open.classes", bases: "open.bases", flat: "open.flat", parts: "open.parts", units: "open.units", steps: "open.steps", functions: "open.functions", families: "open.families", places: "open.places", dirs: "open.dirs", libraries: "open.libraries"};
// A library's types stand in their library (mathematics.md, "Shapes and their rank", the library; #431). In a view that reads
// its libraries (`open.libraries`: the overview and a focus), a library the plan holds two types of or more is a frame while it is open: each
// box of a type of it stands in the frame, the frame holds no other, and the frame stands where the plan puts the library's
// types, which share one home. Closed, as it is until it is opened, the library is one box, `L · N types`, N the types of the plan it stands for, and no
// other box of its types is drawn. Closing an open frame draws the image of the open picture under the quotient that sends
// each of its types to the library's box (`refines`): no line is lost, none is drawn that the open picture does not have,
// and each box of the open picture lies in one box of the closed. Refinement keeps what it does not refine: every box that is
// not the library's stands in the same frame, open or closed. A view that does not read the coordinate (a route) draws
// no library
function libraryFaults(F, C, opened, reads) {
  const out = [], libs = librariesOf(F), box = L => "t:lib:" + L, frames = C.libraries || new Map();
  if (!reads) {
    for (const k of C.places.keys()) if (k.startsWith("t:lib:")) out.push(`${k} is drawn in a view that draws no library`);
    if (frames.size) out.push(`a view that draws no library frames ${[...frames.keys()].join(", ")}`);
    return out;
  }
  const typed = [...C.places.values()].filter(p => p.type && !p.type.startsWith("lib:"));
  for (const [L, ts] of libs) {
    const mine = typed.filter(p => libraryOf(p.type) === L), f = frames.get(box(L)) || frames.get(box(L) + "@" + M.OUT);
    if (isShut(L)) {
      if (mine.length) out.push(`the library ${L} is closed, and ${mine.map(p => p.id).join(", ")} stand beside its box`);
      const b = C.places.get(box(L));
      if (b && b.label !== `${L} · ${ts.size} types`) out.push(`the closed library ${L} is labelled ${b.label}, and stands for ${ts.size} types`);
      if (f) out.push(`the library ${L} is closed, and drawn as a frame`);
      continue;
    }
    if (C.places.has(box(L))) out.push(`the library ${L} is open, and drawn as a closed box`);
    const hs = new Set([...F.places.values()].filter(p => p.type && libraryOf(p.type) === L && "home" in p).map(p => p.home || null));
    if (mine.length && hs.size > 1) out.push(`the types of ${L} have the homes ${[...hs].join(", ")}, and its frame stands in one`);
    // a focus draws a type where it takes it and where it gives it: the library is a frame on each side that holds a type of it
    for (const side of ["", "@" + M.OUT]) {
      const here = mine.filter(p => p.id.endsWith("@" + M.OUT) === !!side), id = box(L) + side, g = frames.get(id);
      if (!here.length) { if (g) out.push(`the frame ${id} holds no type of ${L}`); continue; }
      if (!g) { out.push(`the library ${L} is open and holds ${here.map(p => p.id).join(", ")}, and no frame of it is drawn`); continue; }
      for (const p of here) if (!g.kids.has(p.id)) out.push(`${p.id} is ${L}'s, and stands outside its frame`);
      for (const k of g.kids) if (libraryOf(C.places.get(k)?.type || "") !== L) out.push(`the frame of ${L} holds ${k}, which is not ${L}'s`);
      const h = [...hs][0], want = h && C.frames.has(h) ? h : null, got = C.home?.([id], false) || null;
      if (hs.size === 1 && want !== got) out.push(`the frame ${id} stands in ${got || "the picture"}, and its plan puts its types in ${want || "the picture"}`);
    }
  }
  // closing each open frame draws the quotient of the open picture, and keeps what it does not refine
  for (const L of libs.keys()) {
    if (isShut(L)) continue;
    const B = M.imageOf(F, opened, false);
    M.libOpen(L, false);
    try {
      const A = M.imageOf(F, opened, false);
      for (const f of M.refines(A, B)) out.push(`closing the library ${L}: ${f}`);
      for (const [k, p] of B.places) {
        if ((p.type && libraryOf(p.type) === L) || !A.places.has(k)) continue;
        const a = A.homeOf([k], false) || null, b = B.homeOf([k], false) || null;
        if (a !== b) out.push(`closing the library ${L} moves ${k} from ${b || "the picture"} to ${a || "the picture"}`);
      }
    } finally { M.libOpen(L, true); }
  }
  return out;
}
// The image of a plan of generators (the overview and a focus, of the program or of the routes of a kind), as the definition takes it: an occurrence
// goes to its outermost closed frame, a type whose home lies in a closed block is internal to it, each other line counts the
// fine lines it stands for and of them those it reaches, and a call goes between the blocks of its ends, internal to one that
// holds both; a type box stands in the frame its home is, where that frame is drawn
function generated(F, view, opened) {
  const out = [];
  const block = id => { let top = null; for (let f = F.pills.get(id).parent; f; f = F.frames.get(f)?.parent) if (!opened(F.frames.get(f).step)) top = f; return top || id; };
  const inside = (home, S) => { for (let f = home; f; f = F.frames.get(f)?.parent) if (f === S) return true; return false; };
  const want = new Map();
  for (const P of F.pills.values()) for (const [way, m] of [["D", P.D], ["C", P.C]]) for (const [k, r] of m) {
    const b = block(P.id);
    if (b !== P.id && inside(F.places.get(k)?.home, b)) continue;
    const key = JSON.stringify([b, way, view.q(k)]), [n, nr] = P.mult?.[way]?.get(k) || [1, r ? 1 : 0], e = want.get(key) || [0, 0];
    want.set(key, [e[0] + n, e[1] + nr]);
  }
  const drawn = new Map();
  for (const B of view.pills.values()) for (const [way, n, r] of [["D", B.Dn, B.Dr], ["C", B.Cn, B.Cr]]) for (const [c, k] of n || []) drawn.set(JSON.stringify([B.id, way, c]), [k, r?.get(c) || 0]);
  for (const [k, [n, nr]] of want) if (JSON.stringify(drawn.get(k)) !== JSON.stringify([n, nr])) out.push(`the line ${k} counts ${JSON.stringify(drawn.get(k) ?? null)}, the fine lines ${JSON.stringify([n, nr])}`);
  for (const k of drawn.keys()) if (!want.has(k)) out.push(`the line ${k} stands for no fine line`);
  const calls = new Set((F.calls || []).map(([a, b]) => [block("n:" + a), block("n:" + b)]).filter(([x, y]) => x !== y).map(([x, y]) => `${x}>${y}`));
  const drawnCalls = new Set([...view.pills.values()].flatMap(P => [...(P.calls || [])].map(b => `${P.id}>${b}`)));
  for (const c of calls) if (!drawnCalls.has(c)) out.push(`no call ${c}`);
  for (const c of drawnCalls) if (!calls.has(c)) out.push(`the call ${c} stands for no call of the code`);
  // a type of an open family stands in the family's frame, which stands where the family's home is
  const homes = new Map(), boxOf = k => { const c = view.q(k), p = view.places.get(c), f = p?.type && M.frameOf(p.type); return f ? M.valueBox(f, p) : c; };
  for (const [k, pl] of F.places) if ("home" in pl && view.places.has(view.q(k))) { const c = boxOf(k); if (!homes.has(c)) homes.set(c, new Set()); homes.get(c).add(pl.home || null); }
  for (const [c, hs] of homes) if (hs.size === 1) {
    const h = [...hs][0], want = h && view.frames.has(h) ? h : null, got = view.homeOf([c], false) || null;
    if (h && !view.frames.has(h) && F.frames.has(h)) out.push(`${c} is drawn, and its home ${h} is a closed box that holds every step that makes or takes it`);
    else if (want !== got) out.push(`${c} stands in ${got || "the picture"}, and its plan puts it in ${want || "the picture"}`);
  }
  return out;
}
// What the code of a route gives, read from the graph and not from any plan: the route's codomain (sentence 2), what it gives
// back, changes, writes, sends, runs or raises, of the route's function or, for a class, of its doors (the initializer it runs,
// the class itself where it is built from its fields, its public methods), and of everything they run. A read is in the domain.
// Empty, the route is the arrow into the terminal object, which tells its caller nothing (mathematics.md, "The terminal
// object"): the code is dead, or does what Atlas does not see, the calls `unseen` names
const BYID = new Map(D.nodes.map(n => [n.id, n])), ARROW = D.flow?.arrows || {}, BODY = D.flow?.bodies || {};
const OUT = new Map(), BELOW = new Map();
for (const e of D.edges) {
  if (["calls", "instantiates", "requests"].includes(e.kind)) { if (!OUT.has(e.src)) OUT.set(e.src, []); OUT.get(e.src).push(e); }
  if (e.kind === "inherits") { if (!BELOW.has(e.dst)) BELOW.set(e.dst, []); BELOW.get(e.dst).push(e.src); }
}
const writes = t => t.dir === "write" || ["disk_write", "screen", "figure", "process"].includes(t.kind);
function codeGives(r) {
  const n = BYID.get(r), doors = n?.kind === "class" ? (BODY[r]?.items || []).flatMap(i => i.members || [i]).map(i => i.to).filter(Boolean) : [r];
  const what = [], unseen = [], seen = new Set(doors), todo = [...doors];
  for (const d of doors) {
    const a = ARROW[d] || {};
    if (a.returns_value || a.gives?.length || a.builds || a.changes?.length || a.changed?.length) what.push(`${d} gives a value back or changes one`);
  }
  while (todo.length) {
    const id = todo.pop(), f = BYID.get(id);
    if (!f) continue;
    if ((f.touches || []).some(writes)) what.push(`${id} writes, sends or runs`);
    // a sketch's body is not built: what it raises (`todo!()`) marks it as unbuilt, as Python's `...` does, and is no error
    if (((f.raises || f.fails != null) && !(f.prophecy || BYID.get(f.cls)?.prophecy)) || f.returns?.fails) what.push(`${id} raises`);
    if ((f.params || []).some(p => p.changes)) what.push(`${id} changes what it is handed`);
    // a request goes the way its method says: one that leaves something at the route that serves it
    if ((OUT.get(id) || []).some(e => e.kind === "requests" && (BYID.get(e.dst)?.entry?.request?.methods || []).some(m => m !== "GET"))) what.push(`${id} leaves something with a request`);
    unseen.push(...(f.unseen || []).map(([, c]) => c));
    const next = (OUT.get(id) || []).filter(e => e.kind !== "requests").map(e => e.kind === "instantiates" ? ARROW[e.dst]?.runs || e.dst : e.dst);
    // a method may run what overrides it
    if (f.cls) for (const below of BELOW.get(f.cls) || []) next.push(`${below}.${f.name}`);
    for (const t of next) if (!seen.has(t)) { seen.add(t); todo.push(t); }
  }
  for (const e of D.edges) if (e.kind === "mutates" && seen.has(e.src)) what.push(`${e.src} changes a value`);
  return {what, unseen: [...new Set(unseen)]};
}
// A route ends at a place (sentence 3): a box that stands for a route closed gives something, a value, a place it changes or a
// call it makes, wherever its code gives something. A route whose code gives nothing ends at the terminal object, no place: a
// finding of the program, said as one
function endsFaults(name, F, C, findings) {
  const out = [], routes = new Set(M.overviewEntries().map(e => e.id));
  const gives = B => !!B && (B.C.size > 0 || (B.calls?.size || 0) > 0 || !!B.backTo);
  const judge = r => {
    const code = codeGives(r);
    if (code.what.length) out.push(`${name}: the route ${r} ends at no place, though ${code.what[0]}`);
    else findings.add(`the route ${r} ends at 1: its code names nothing it gives back, changes, writes or raises` + (code.unseen.length ? `, or does what Atlas does not see: ${code.unseen.join(", ")}` : ""));
  };
  if (V.route) {
    const folded = ["cli", "script"].includes(M.byId.get(V.route)?.entry?.kind);
    const A = M.imageOf(F, () => false, folded), B = A.pills.get("n:" + V.route) || A.pills.get("o:" + V.route);
    if (!gives(B)) judge(V.route);
  }
  return out;
}
// what a route closed gives its caller, each by the label of its box: the image of its finest plan with no box open
function givesOf(r) {
  setState({...blank(), route: r});
  M.plan();
  const F = window.atlasPlan.fine, A = M.imageOf(F, () => false, ["cli", "script"].includes(M.byId.get(r)?.entry?.kind));
  const B = A.pills.get("n:" + r) || A.pills.get("o:" + r);
  setState(blank());
  return [...(B?.C.keys() || [])].map(k => (A.places?.get(k) || F.places.get(k))?.label ?? k).sort();
}
// every route of the program closed ends at a place, or its code gives nothing
function routeEnds() {
  const out = [], findings = new Set();
  for (const n of [...M.byId.values()].filter(n => n.entry)) {
    setState({...blank(), route: n.id});
    const C = M.plan();
    out.push(...endsFaults(`route ${n.id}`, window.atlasPlan.fine, C, findings));
  }
  setState(blank());
  return {faults: out, findings: [...findings].sort()};
}
// The places of the world by their kind (mathematics.md, "Places by their kind"): the quotient of a picture's places by the
// constructor each is made with, which keeps the side. A place the code reads and writes is drawn on both sides, and is of its
// kind on each. A class is drawn as one box where it holds two places or more, and then it holds every place of its kind used
// on its side; no place stands in two classes of one side; and it is the coarsest of the world's quotients, so the places of a
// group of the storage quotient that are used on one side lie in one kind or in none. A kind one place of the plan already
// stands for (a database, split by its tables) is that group and no second box
function worldKindFaults(C) {
  const out = [], use = M.worldUse(C), groups = M.kindGroups(C, use), of = {in: new Map(), out: new Map()};
  const ways = k => use.uses.get(k) || new Set();
  for (const G of groups.values()) {
    if (G.kids.size < 2) out.push(`the kind ${G.id} holds one place, which is that place`);
    if (!of[G.side]) { out.push(`the kind ${G.id} stands on no side`); continue; }
    for (const k of G.kids) {
      if (of[G.side].has(k)) out.push(`${k} stands in the kinds ${of[G.side].get(k)} and ${G.id}`);
      of[G.side].set(k, G.id);
      if (M.worldKindOf(k) !== G.kind) out.push(`${k} stands in the kind ${G.id}, and is a place of ${M.worldKindOf(k)}`);
      if (!ways(k).has(G.side)) out.push(`${k} is not used ${G.side}, and stands in the kind ${G.id}`);
    }
  }
  const stored = new Set([...C.places.values()].map(p => p.group).filter(Boolean));
  const world = [...C.places.values()].filter(p => p.kind === "world" && use.used.has(p.id) && M.worldKindOf(p.id));
  for (const s of ["in", "out"]) {
    for (const p of world) for (const q of world) {
      const kind = M.worldKindOf(p.id);
      if (p.id >= q.id || kind !== M.worldKindOf(q.id) || !ways(p.id).has(s) || !ways(q.id).has(s) || (kind !== "Disk" && stored.has("w:" + kind))) continue;
      if (!of[s].has(p.id) || of[s].get(p.id) !== of[s].get(q.id)) out.push(`${p.id} and ${q.id} are of one kind and both used ${s}, and stand in ${of[s].get(p.id) || "no kind"} and ${of[s].get(q.id) || "no kind"}`);
    }
    for (const S of M.storageGroups(C, use).values()) {
      const ks = new Set([...S.kids].filter(k => ways(k).has(s)).map(k => of[s].get(k) || null));
      if (ks.size > 1) out.push(`the places of the group ${S.id} used ${s} lie in the kinds ${[...ks].join(", ")}`);
    }
  }
  return out;
}
// The program's own types by their home (mathematics.md, "The types of one home"): the families of the plan that stand at one
// frame of the overview's are one box where they are two or more, `t:lib:~` and the frame, which says how many types it stands
// for; while it is closed no type of that home is a box of its own, and opened it is no box. One family at a home is that
// family. A home is the overview's in a focus too, whose box holds those of its types the focus makes or takes, and stands on
// each side the focus takes or gives one of them (`OUT`)
function homeFaults(C, homes) {
  const out = [], boxes = [...C.places.keys()].filter(k => k.startsWith("t:lib:~")), home = k => k.split("@" + M.OUT)[0].slice(7);
  for (const k of boxes) if (!homes.has(home(k))) out.push(`${k} is drawn, and fewer than two families stand at that home`);
  for (const [h, ts] of homes) {
    const families = new Set(ts.values()), mine = boxes.filter(k => home(k) === h);
    const alone = [...C.places.values()].filter(p => p.type && !p.type.startsWith("lib:") && !libraryOf(p.type) && families.has(M.familyOf(p.type))).map(p => p.id);
    if (!isShut("~" + h)) { if (mine.length) out.push(`the types at ${h || "the picture"} are opened, and drawn as one box`); continue; }
    if (alone.length) out.push(`the types at ${h || "the picture"} are closed, and ${alone.join(", ")} stand beside their box`);
    for (const box of mine.map(k => C.places.get(k))) if (!box.label.endsWith(` · ${ts.size} types`)) out.push(`the box of the types at ${h || "the picture"} is labelled ${box.label}, and stands for ${ts.size} types`);
  }
  return out;
}
// the faults of one picture, held to its plan
function stateFaults(name, S) {
  setState(S);
  window.atlasPlan = null;
  const C = M.plan(), {fine: F, opened} = window.atlasPlan || {}, out = [], at = f => out.push(`${name}: ${f}`);
  if (!F || !opened) { at("the picture is not the image of a plan"); return {out, C}; }
  const view = M.viewOf(), {coarsest} = M.VIEWS[view];
  const folded = view === "route" && ["cli", "script"].includes(M.byId.get(V.route)?.entry?.kind) && !V.open.places.has("e:" + V.route);
  const image = M.imageOf(F, opened, folded);
  for (const f of ends(C, M.coarsen(F, opened, coarsest))) at(f);
  setState(S);
  for (const f of M.checkOpenings(F, image, folded, opened)) at(f);
  setState(S);
  if (view === "route") {
    const {occ, valueName, values} = namesOf(F), homes = homesOf(F, values), set = [...V.open.steps, ...[...F.frames.values()].filter(f => f.step && !f.synthetic && V.open.functions.has(M.stepOf(f.step))).map(f => f.step)];
    for (const f of quotient(F, image, set, homes, occ, valueName, folded)) at(f);
  } else for (const f of generated(F, image, opened)) at(f);
  setState(S);
  for (const f of libraryFaults(F, M.plan(), opened, READS[view].some(c => c.endsWith(".libraries")))) at(f);
  setState(S);
  if (view === "overview" || view === "focus") for (const f of worldKindFaults(M.plan())) at(f);
  setState(S);
  if (view === "overview" || view === "focus") { const homes = homesOfState(S, F); for (const f of homeFaults(M.plan(), homes)) at(f); }
  setState(S);
  // compact draws the errors counted and the receivers named whatever those two say (`compactOf`), so it is held to the full
  // picture at the same state instead
  if (READS[view].includes("errors") && !S.compact) for (const f of errorFaults(S)) at(f);
  setState(S);
  if (READS[view].includes("receivers") && !S.compact) for (const f of receiverFaults(S)) at(f);
  setState(S);
  if (S.compact) for (const f of compactFaults("", true)) at(f);
  setState(S);
  return {out, C: M.plan()};
}
// Errors counted on the arrow (`mathematics.md`, #462): the picture of a view state is drawn twice, with its errors as
// boxes (`errors`) and with them counted, and the two are compared. The counted picture is the drawn one less errors:
// the same steps and frames, every box that is no error, and of each step's lines those that end at a box it keeps. An
// error a step takes is kept. A step's count names the errors that left its codomain, a frame's those its border handed
// on, and the picture's count is all of theirs.
function errorFaults(S) {
  setState({...S, errors: true});
  const W = M.plan();
  setState({...S, errors: false});
  const C = M.plan(), out = [], isErr = k => !!W.places.get(k)?.err, labels = ks => [...new Set(ks.map(k => W.places.get(k).label))].sort().join(" + ");
  for (const [k, p] of W.places) if (!p.err && !C.places.has(k)) out.push(`counting the errors takes ${k} away, which is no error`);
  for (const k of C.places.keys()) if (!W.places.has(k)) out.push(`counting the errors draws ${k}, which the picture with its errors lacks`);
  for (const id of new Set([...W.pills.keys(), ...C.pills.keys()])) if (W.pills.has(id) !== C.pills.has(id)) out.push(`the step ${id} is in one of the two pictures alone`);
  for (const id of new Set([...W.frames.keys(), ...C.frames.keys()])) if (W.frames.has(id) !== C.frames.has(id)) out.push(`the frame ${id} is in one of the two pictures alone`);
  for (const [id, P] of W.pills) {
    const Q = C.pills.get(id);
    if (!Q) continue;
    for (const side of ["D", "C"]) {
      for (const k of Q[side].keys()) if (!P[side].has(k)) out.push(`${id}: counting the errors gives it a line to ${k}`);
      for (const k of P[side].keys()) if (C.places.has(k) !== Q[side].has(k)) out.push(`${id}: its line to ${k} and the box ${k} do not go together`);
    }
    if (!P.own) for (const k of P.D.keys()) if (isErr(k) && !C.places.has(k)) out.push(`${id} takes the error ${k}, which is counted away`);
    const left = labels([...P.C.keys()].filter(k => !C.places.has(k))), counted = ((P.own ? C.frames.get(P.parent)?.errors : Q.errors) || []).join(" + ");
    if (left !== counted) out.push(`${id} hands on ${left || "no error"} and counts ${counted || "none"}`);
  }
  const all = [...new Set([...C.pills.values(), ...C.frames.values()].flatMap(B => B.errors || []))].sort().join(" + ");
  if ((C.errors || []).join(" + ") !== all) out.push(`the picture counts ${(C.errors || []).join(" + ") || "none"}, its steps and frames ${all || "none"}`);
  return out;
}
// The receiver is a channel of its own (`mathematics.md`, #461): the picture of a view state is drawn twice, with the lines
// to what its steps run on (`receivers`) and with those said by name, and the two are compared. The named picture is the
// drawn one less lines: the same steps, frames and boxes, and every line but those from a value a constructor made and the
// code names, to a step that does nothing with it but run on it. The step says that value's name (an opened step on its
// frame, which also says it for the lines of the boxes inside it), no step says a name without the line, and the value keeps
// a line: the one of the step that made it.
function receiverFaults(S) {
  setState({...S, receivers: true});
  const W = M.plan();
  setState({...S, receivers: false});
  const C = M.plan(), out = [];
  for (const [what, a, b] of [["box", W.places, C.places], ["step", W.pills, C.pills], ["frame", W.frames, C.frames]]) for (const id of new Set([...a.keys(), ...b.keys()])) if (a.has(id) !== b.has(id)) out.push(`the ${what} ${id} is in one of the two pictures alone`);
  const kept = new Map(), taken = new Set();
  for (const Q of C.pills.values()) for (const k of [...Q.D.keys(), ...Q.C.keys()]) kept.set(k, (kept.get(k) || 0) + 1);
  for (const [id, P] of W.pills) {
    const Q = C.pills.get(id);
    if (!Q) continue;
    for (const k of Q.C.keys()) if (!P.C.has(k)) out.push(`${id}: naming what it runs on gives it a line to ${k}`);
    for (const k of P.C.keys()) if (!Q.C.has(k)) out.push(`${id}: naming what it runs on takes its line to ${k}, which it makes`);
    for (const k of Q.D.keys()) if (!P.D.has(k)) out.push(`${id}: naming what it runs on gives it a line from ${k}`);
    // a line inside an opened step that runs on the value is said on that step's frame, whatever box inside it draws it
    const around = []; for (let f = P.parent; f; f = C.frames.get(f)?.parent) around.push(...(C.frames.get(f)?.runsOn || []));
    const gone = [...P.D.keys()].filter(k => !Q.D.has(k)), says = [...(P.own ? [] : Q.runsOn || []), ...around];
    for (const k of gone) {
      const pl = W.places.get(k);
      if (!pl?.built || !pl.name) out.push(`${id}: its line from ${k} is taken, which is no value a constructor made and the code names`);
      if (!P.on?.get(k) || P.on.get(k) !== P.Dn?.get(k)) out.push(`${id}: its line from ${k} is taken, and it stands for more than running on it`);
      if (!kept.get(k)) out.push(`${id}: its line from ${k} is taken, and the box ${k} keeps no line`);
      if (pl?.name && !says.some(n => n === pl.name || n.startsWith(pl.name + "."))) out.push(`${id}: its line from ${k} is taken, and it does not say ${pl.name}`);
    }
    if (!P.own && Q.runsOn?.length && !gone.length) out.push(`${id} says it runs on ${Q.runsOn.join(" + ")}, and no line of it is taken`);
    if (gone.length) for (let f = P.parent; f; f = C.frames.get(f)?.parent) taken.add(f);
  }
  for (const [id, f] of C.frames) if (f.runsOn?.length && !taken.has(id)) out.push(`the frame ${id} says it runs on ${f.runsOn.join(" + ")}, and no line inside it is taken`);
  for (const f of namedOpenings(S, C)) out.push(f);
  return out;
}
// Naming what a step runs on commutes with opening it (`mathematics.md`, "Refinement keeps what it does not refine", rule 1;
// #482): each closed step of the named picture is opened, and the value a constructor made and the code names draws a line
// to the closed step if and only if it draws one to a box inside the step opened. A line the opened step draws and the
// closed one did not is one the closed picture should have drawn; one it takes away is one the closed picture drew too many.
function namedOpenings(S, C) {
  if (!S.route) return [];
  const out = [], F = window.atlasPlan?.fine;
  const under = (s, x) => s === x || s.startsWith(x + "/") || s.startsWith(x + "~") || s.startsWith(x + "|");
  const closed = [...C.pills.values()].filter(X => !X.own && X.steps.length === 1 && F?.frames.has("n:" + X.steps[0]) && !S.open.steps.has(X.steps[0]));
  for (const X of closed) {
    const x = X.steps[0];
    setState(withBoxes({...S, receivers: false}, "open.steps", [...S.open.steps, x]));
    const O = M.plan(), inside = [...O.pills.values()].filter(Q => Q.steps.every(st => under(st, x)));
    if (!inside.length || O.pills.has(X.id)) continue;
    const named = new Set([...O.places].filter(([, p]) => p.built && p.name && !(p.at && under(p.at.replace(/^[no]:/, ""), x))).map(([k]) => k));
    for (const k of named) {
      const open = inside.some(Q => Q.D.has(k)), shut = X.D.has(k);
      if (open && !shut) out.push(`opening ${x} draws a line from ${k} into it, which the closed step, named, does not draw`);
      if (shut && !open) out.push(`opening ${x} takes the line from ${k} away, which the closed step, named, draws`);
    }
  }
  setState({...S, receivers: false});
  return out;
}
// a set of each coordinate's boxes, drawn: each box with a chance the set draws first
const drawSet = (draw, xs) => { const p = draw(); return xs.filter(() => draw() < p); };
function viewFaults() {
  const out = coordinateFaults(), draw = random(VIEW_SEED);
  const kinds = [...new Set([...M.byId.values()].filter(n => n.entry).map(n => n.entry.kind))].sort();
  const parts = (D.parts || []).length > 1 ? D.parts.map(p => p.id) : [];
  // the views: what the reader looks at, each a state with nothing open
  const bases = [];
  for (const tests of [false, true]) {
    for (const part of [null, ...parts]) bases.push({...blank(), part, tests});
    for (const kind of kinds) for (const part of [null, ...parts]) bases.push({...blank(), kind, part, tests});
  }
  setState(blank()); M.plan();
  const unitsDrawn = () => [...window.atlasPlan.fine.frames.values()].filter(f => f.step.startsWith("unit:")).map(f => f.step.slice(5));
  const units = unitsDrawn();
  for (const tests of [false, true]) for (const U of units.length <= 3 ? [...Array(1 << units.length).keys()].slice(1).map(m => units.filter((_, i) => m & (1 << i))) : [...units.map(u => [u]), ...[...Array(VIEW_SETS).keys()].map(() => drawSet(draw, units)).filter(u => u.length)]) bases.push({...blank(), focus: new Set(U), tests});
  if (units.length) for (const kind of kinds) bases.push({...blank(), kind, focus: new Set([units[0]])});
  for (const n of [...M.byId.values()].filter(n => n.entry)) bases.push({...blank(), route: n.id}, {...blank(), route: n.id, compact: true});
  // a folder inside one part of several: a focus in the fiber over that part
  for (const part of parts) { setState({...blank(), part}); M.plan(); for (const u of unitsDrawn().slice(0, 1)) bases.push({...blank(), part, focus: new Set([u])}); }
  const seen = new Map();
  for (const base of bases) {
    setState(base); M.plan();
    const view = M.viewOf(), F = window.atlasPlan.fine, boxes = boxesOf(F, view, base), reads = new Set(READS[view]);
    const coords = Object.keys(boxes).filter(k => reads.has(COORDINATE_OF[k]) && boxes[k].length);
    const states = [base];
    const singles = coords.flatMap(k => boxes[k].map(b => [k, b]));
    for (const [k, b] of singles.length <= VIEW_SINGLES ? singles : [...Array(VIEW_SINGLES).keys()].map(() => singles[Math.floor(draw() * singles.length)])) states.push(withBoxes(base, COORDINATE_OF[k], [b]));
    for (let i = 0; i < VIEW_SETS && coords.length; i++) states.push(coords.reduce((S, k) => withBoxes(S, COORDINATE_OF[k], drawSet(draw, boxes[k])), base));
    for (const S of states) {
      const name = `${view} ${nameState(S)}`;
      if (seen.has(name)) continue;
      const {out: faults, C} = stateFaults(name, S);
      out.push(...faults);
      const picture = pictureOf(C);
      seen.set(name, [S, picture]);
      // a coordinate the view does not read leaves the picture as it is: one below it in what decides the view (a route before
      // a kind and a focus), the part and the test code where it does not read them, and an open box of another view
      let other = {...S};
      if (view === "route" && kinds.length) other.kind = kinds[0];
      if (view === "route" && units.length) other.focus = new Set([units[0]]);
      if (!reads.has("part") && parts.length) other.part = parts[0];
      if (!reads.has("tests")) other.tests = !S.tests;
      if (!reads.has("errors") || S.compact) other.errors = !S.errors;
      if (!reads.has("receivers") || S.compact) other.receivers = !S.receivers;
      if (!reads.has("compact")) other.compact = !S.compact;
      for (const g of BOXES) for (const k of Object.keys(COORDINATES[g])) if (!reads.has(`${g}.${k}`)) other = withBoxes(other, `${g}.${k}`, ["unread"]);
      setState(other);
      const again = pictureOf(M.plan());
      if (again !== picture) out.push(`${name}: drawn with ${nameState(other)}, coordinates the view does not read, the picture differs`);
    }
  }
  // the picture is a function of the view state: drawn again after all the others, each is the picture it was
  for (const [name, [S, picture]] of [...seen].reverse()) {
    setState(S);
    if (pictureOf(M.plan()) !== picture) out.push(`${name}: drawn again after the other states, the picture differs`);
  }
  setState(blank());
  return out.map(f => `seed ${VIEW_SEED}: ${f}`);
}

// The own arrow of each function in the overview's fine plan `F₀`, with the test code: `own FUNCTION takes PLACE` and
// `own FUNCTION gives PLACE`, each place by its key in the plan (`t:` a type, `w:` a place of the world)
function ownArrows() {
  V.route = null; V.kind = null; V.part = null; V.focus = new Set(); V.tests = true;
  for (const k of Object.keys(V.open)) V.open[k] = new Set();
  M.plan();
  const facts = [];
  for (const P of window.atlasPlan.fine.pills.values()) {
    for (const k of P.D.keys()) facts.push(`own ${P.steps[0]} takes ${k}`);
    for (const k of P.C.keys()) facts.push(`own ${P.steps[0]} gives ${k}`);
  }
  return facts.sort();
}

// What the page says of the modules and packages of the program: `module A` for each module a reader can select, with what
// its panel says it defines (`defines A id`), and what it says of two modules (`uses A > B N`, N uses, once from either side:
// a side that says otherwise is a fault, and so is a module or a definition the page does not hold); and for each sum
// written in place the packages and modules that hold it (`in U id`), the top one whose hue its boxes take (`hue U id`), the
// part it stands in (`part P id`) and what its box says it stands in (`on U id`)
function modulesSaid() {
  const facts = [], faults = [], units = new Set([...D.flow.units.tops.flatMap(([, us]) => us), ...Object.values(D.flow.units.kids).flat()]);
  const held = (id, kind, by) => { if (M.byId.get(id)?.kind !== kind) faults.push(`${by} names ${id}, no ${kind} of the page`); };
  const says = {to: new Map(), by: new Map()};
  for (const m of D.nodes.filter(n => n.kind === "module")) {
    const {defines, to, by} = M.moduleSays(m.id);
    facts.push(`module ${m.id}`, ...defines.map(d => `defines ${m.id} ${d}`));
    for (const d of defines) if (!M.byId.has(d)) faults.push(`${m.id} defines ${d}, no node of the page`);
    for (const [side, list] of [["to", to], ["by", by]]) for (const t of list) {
      held(t.src, "module", m.id); held(t.dst, "module", m.id);
      for (const u of t.items) for (const id of [u.src, u.dst]) if (!M.byId.has(id)) faults.push(`${m.id} names ${id}, no node of the page`);
      const n = Object.values(t.counts).reduce((s, k) => s + k, 0);
      if (n !== t.items.length) faults.push(`${t.src} > ${t.dst} counts ${n} of ${t.items.length} uses`);
      says[side].set(`${t.src} > ${t.dst}`, n);
    }
  }
  for (const k of new Set([...says.to.keys(), ...says.by.keys()])) if (says.to.get(k) !== says.by.get(k)) faults.push(`${k}: ${says.to.get(k)} uses from one side, ${says.by.get(k)} from the other`);
  for (const [k, n] of says.to) facts.push(`uses ${k} ${n}`);
  for (const n of D.nodes.filter(n => M.sumVariants(n.id))) {
    for (const u of units) if (M.inUnit(n.id, u)) facts.push(`in ${u} ${n.id}`);
    const hue = M.unitOfNode(n), on = M.standsIn(n);
    if (hue) facts.push(`hue ${hue} ${n.id}`);
    if (M.partOf(n) !== null) facts.push(`part ${M.partOf(n)} ${n.id}`);
    if (on !== null) facts.push(`on ${on} ${n.id}`);
  }
  return {facts, faults};
}

// Two readings drawn as one picture are drawn through one map (mathematics.md, "Yoneda: what changed"; #497). `D` is the union
// of two readings of a program. In the overview and in a focus on each package, with the packages, classes and bases closed
// and opened, and the libraries, the homes and the families closed and opened, the picture's marks are those of the direct
// arrows, read here off the union's edges: every type and every function stands in one box, whichever reading holds it; a box
// of types is in the readings where a function that is drawn makes or takes one of its types; a line from or to it is in the
// readings where a function of its other box does, and counts how many do in each; and a type's box stands in the smallest
// frame drawn that holds every function of either reading that makes or takes a type of its library's box or its family. Beside
// a focus, each function of either reading that shares a kind of type with it lies in one package of the rest
const READINGS = ["a", "b"];
function comparisonFaults() {
  const out = [], uses = Object.fromEntries(READINGS.map(s => [s, M.usesOfReading(s)])), test = f => M.testCode(M.byId.get(f));
  // the arrows of each reading between the code's functions and its types of data, the tests' left out
  const arrows = Object.fromEntries(READINGS.map(s => [s, Object.fromEntries([["D", uses[s].takes], ["C", uses[s].makes]].map(([way, by]) => [way, [...by].filter(([t]) => M.isData(t)).flatMap(([t, fs]) => [...fs].filter(f => M.byId.has(f) && !test(f)).map(f => [f, t]))]))]));
  // a class stands under the first base of the code's it names; the block of a base in a package holds the functions of the
  // classes there that stand under it, its own block (`~own`) those of itself and of the classes under it that no other
  // stands under, and the block of what names no base every function of no class and of a class that stands under none and
  // that none stands under
  const code = new Set([...M.byId.values()].filter(n => !n.library && ["function", "method"].includes(n.kind)).map(n => n.id)), clsOf = f => M.byId.get(f).cls, base = new Map();
  for (const e of D.edges) if (e.kind === "inherits" && !base.has(e.src) && M.byId.get(e.dst)?.kind === "class" && !M.byId.get(e.dst).library) base.set(e.src, e.dst);
  const under = c => (base.has(c) ? [base.get(c), ...under(base.get(c))] : []);
  const inBlock = step => {
    if (step.startsWith("cls:")) return f => code.has(f) && clsOf(f) === step.slice(4);
    const [b, at] = step.slice(4).split("@"), own = at.endsWith("~own"), u = own ? at.slice(0, -4) : at;
    const named = new Set([...code].filter(f => M.inUnit(f, u)).flatMap(f => under(clsOf(f)))), mine = b === "~none" ? c => !base.has(c) && !named.has(c) : own ? c => c === b || (base.get(c) === b && !named.has(c)) : c => c === b || under(c).includes(b);
    return f => code.has(f) && M.inUnit(f, u) && mine(clsOf(f));
  };
  const holds = step => step.startsWith("unit:") ? f => M.inUnit(f, step.slice(5)) : step.startsWith("part:") ? f => M.partOf(M.byId.get(f)) === step.slice(5) : /^(cls|fam):/.test(step) ? inBlock(step) : f => f === step;
  const all = [...new Set(READINGS.flatMap(s => ["D", "C"].flatMap(w => arrows[s][w].map(([, t]) => t))))];
  const plain = id => id.split("@" + M.OUT)[0], said = xs => [...xs].sort().join(" and ") || "none";
  const ask = (name, S) => {
    setState(S);
    const C = M.united(), units = [...S.focus], inFocus = f => !units.length || units.some(u => M.inUnit(f, u));
    // a focus draws the types of the kinds its own functions make or take
    const kinds = Object.fromEntries(READINGS.map(s => [s, new Set(["D", "C"].flatMap(w => arrows[s][w]).filter(([f]) => inFocus(f)).map(([, t]) => M.kindOf(t)))]));
    const beyond = units.length ? READINGS.flatMap(s => ["D", "C"].flatMap(w => arrows[s][w]).filter(([f, t]) => !inFocus(f) && kinds[s].has(M.kindOf(t))).map(([f]) => f)) : [];
    for (const f of new Set(beyond)) { const n = M.restOfFocus().filter(u => M.inUnit(f, u)).length; if (n !== 1) out.push(`${name}: ${f} lies in ${n} packages of the rest`); }
    const boxes = [...C.places.values()].filter(p => p.type && p.id.startsWith("t:")).map(p => [p, new Set(M.typesIn(p))]);
    const standsIn = new Map();
    for (const [p, ts] of boxes) for (const t of ts) { if (!standsIn.has(t)) standsIn.set(t, new Set()); standsIn.get(t).add(plain(p.id)); }
    for (const [t, ids] of standsIn) if (ids.size > 1) out.push(`${name}: the type ${t} stands in ${said(ids)}`);
    const pills = [...C.pills.values()], own = pills.filter(P => !P.steps[0].startsWith("unit:~"));
    for (const Q of own.filter(P => P.steps[0].includes(":"))) for (const P of own) if (P !== Q && !P.steps[0].includes(":") && holds(Q.steps[0])(P.steps[0])) out.push(`${name}: ${P.steps[0]} stands by itself and in ${Q.id}`);
    for (const [p, ts] of boxes) {
      const right = p.id !== plain(p.id), way = right ? "C" : "D";
      // in a focus a box on the left is what its functions take, on the right what they give
      const drawn = s => (units.length ? [way] : ["D", "C"]).some(w => arrows[s][w].some(([f, t]) => ts.has(t) && inFocus(f)));
      const want = said(READINGS.filter(drawn)), got = said(p.sides);
      if (want !== got) out.push(`${name}: ${p.id} is in ${got}, its types have arrows in ${want}`);
      for (const P of pills) {
        const rest = P.steps[0].startsWith("unit:~"), within = rest ? f => !inFocus(f) : holds(P.steps[0]);
        for (const w of !units.length ? ["D", "C"] : !rest ? [way] : P.steps[0] === (right ? "unit:~out" : "unit:~in") ? [right ? "D" : "C"] : []) {
          const lines = READINGS.map(s => (drawn(s) ? arrows[s][w].filter(([f, t]) => ts.has(t) && within(f) && (!units.length || kinds[s].has(M.kindOf(t)))).length : 0));
          const sides = P[w + "s"].get(p.id), have = READINGS.map(s => (sides?.has(s) ? P[(s === "a" && P.sides.has("b") ? "a" : "") + w + "n"]?.get(p.id) || 0 : 0));
          if (`${lines}` !== `${have}`) out.push(`${name}: the line ${w === "D" ? `${p.id} > ${P.id}` : `${P.id} > ${p.id}`} counts ${have.join(" and ")}, the arrows are ${lines.join(" and ")}`);
        }
      }
    }
    // where a box stands: the frames of the code that are drawn, by the functions they hold
    const frames = [...C.frames.values()].filter(f => /^(part|unit|cls|fam):/.test(f.step || "") && !f.step.startsWith("unit:~")), above = f => { let n = 0; for (let g = f; g; g = C.frames.get(g.parent)) n++; return n; };
    const makers = types => new Set(READINGS.flatMap(s => ["D", "C"].flatMap(w => arrows[s][w])).filter(([, t]) => types.has(t)).map(([f]) => f));
    // the types a box shares its home with: its library's, where that holds two or more, and those of its families
    const together = ts => {
      const mine = all.filter(t => ts.includes(t)), families = new Set(mine.map(M.familyOf)), L = libraryOf(mine[0]), mates = L ? all.filter(t => libraryOf(t) === L) : [];
      return new Set([...mine, ...(mates.length > 1 ? mates : []), ...all.filter(t => families.has(M.familyOf(t)))]);
    };
    for (const [p, ts] of boxes) {
      // a type of an opened family stands in the family's frame, and the frame at the home of its types
      const family = M.frameOf(p.type), id = family ? "t:" + family : p.id, fs = [...makers(together(family ? [family, ...M.kindsOf(family)] : [...ts]))];
      const at = frames.filter(F => fs.every(holds(F.step))).sort((x, y) => above(y) - above(x))[0]?.id || null, got = C.home([id], false) || null;
      if (at !== got) out.push(`${name}: ${id} stands in ${got || "the picture"}, the functions that make or take it in ${at || "the picture"}`);
    }
  };
  const modules = [...M.byId.values()].filter(n => n.kind === "module" && !n.library && !test(n.id)).map(n => n.id);
  const packages = [...new Set(modules.flatMap(m => m.split(".").map((_, i, w) => w.slice(0, i + 1).join("."))))].sort(), blocks = [...packages, ...packages.map(p => p + "$")];
  const classes = [...M.byId.values()].filter(n => n.kind === "class" && !n.library).map(n => n.id), bases = [...classes, "~none"].flatMap(b => blocks.flatMap(u => [`${b}@${u}`, `${b}@${u}~own`]));
  const libraries = [...new Set([...Object.values(LIBRARY), "~", ...blocks.map(u => "~n:unit:" + u), ...classes.map(c => "~n:cls:" + c), ...bases.map(b => "~n:fam:" + b)])], families = [...new Set([...M.byId.keys()].flatMap(t => [M.familyOf(t), M.kindOf(t)]))];
  const opened = [["closed", {}], ["packages open", {units: blocks}], ["classes open", {units: blocks, classes, bases}], ["by base class", {units: blocks, bases, flat: blocks}]];
  const types = [["", {}], [", libraries open", {libraries}], [", libraries and families open", {libraries, families}]];
  for (const u of [null, ...packages]) for (const [a, x] of opened) for (const [b, y] of types) {
    const S = blank();
    if (u) S.focus.add(u);
    for (const [k, v] of Object.entries({...x, ...y})) S.open[k] = new Set(v);
    ask(`${u ? `focus on ${u}` : "the overview"}, ${a}${b}`, S);
  }
  setState(blank());
  return out;
}

// with no route named, every route of the program but its tests; `--modules` what the page says of its modules
// (`modulesSaid`); `--variants ID...` the variants of each sum written in place; `--own` the own arrows of the overview's fine plan;
// `--overview` asks the overview, with the test code and without;
// `--focus` every focus, with the test code and without; `--kinds` the routes of each kind; `--views` every view state; `--ends`
// whether every route ends at a place, and which end at 1; `--gives ROUTE...` what each route closed gives its caller;
// `--blocks NAME...` the blocks a name in focus names; `--drawn ROUTE...` what the page draws of each route beside its plan (`drawnBeside`); `--compared` the union of two readings
// (`comparisonFaults`)
// the answer is written whole before the process ends: a pipe takes some 64 KB at a time
const said = answer => process.stdout.write(JSON.stringify(answer), () => process.exit(0));
// what the page draws of a route beside its plan, closed and with its shapes open: the titles of its choices, the labels
// of its boxes, the configuration its receiver reads and whether the shapes button shows
function drawnBeside(route) {
  setState({...blank(), route});
  const look = () => {
    const C = M.plan();
    const fam = M.familyFrames(C.places);
    return {
      titles: [...C.frames.values()].filter(f => f.synthetic).map(f => f.title),
      labels: [...[...C.places.values()].map(p => p.label), ...[...fam.values()].flatMap(F => (F.kids || []).map(k => k.label))],
      ranks: M.ranksIn(C.places),
    };
  };
  const closed = look();
  M.shapesOpen(closed.ranks, true);
  const open = look();
  M.shapesOpen(closed.ranks, false);
  // compact: what each frame says its steps share, and each step of the program with its guards and what it leaves to its frame
  setState({...blank(), route, compact: true});
  const K = M.plan(), guardsOf = P => [...new Set(P.steps.flatMap(s => M.byId.get(M.stepOf(s))?.guards || []))].sort();
  const compact = {
    frames: [...K.frames.values()].filter(f => f.shares).map(f => ({id: f.id, step: f.step, shares: f.shares})),
    steps: [...K.pills.values()].filter(M.programStep).map(P => ({id: P.id, steps: P.steps, functions: P.steps.map(M.stepOf), parent: P.parent || null, guards: guardsOf(P), framed: P.framed || null, choice: P.choice?.text || null})),
    lines: (K.carried || []).map(L => L.label),
  };
  setState({...blank(), route});
  return {closed, open, compact, button: M.shapesFold(closed.ranks), config: M.receiverReads(route)};
}
// the picture of a view, as what is in it: each box by its id with the box it stands in, a box of types by its name too, and
// each line and call by its two ends, with how many fine lines it stands for
function inPicture(view) {
  setState({...blank(), ...view, focus: new Set(view.focus || []), open: {...blank().open, ...view.open}});
  const C = M.plan(), out = [];
  for (const f of C.frames.values()) out.push(`frame ${f.id} in ${f.parent || "the picture"}`);
  for (const [k, p] of C.places) out.push(`place ${k}${k.startsWith("t:lib:") ? ": " + p.label : ""}`);
  for (const P of C.pills.values()) {
    out.push(`box ${P.id} in ${P.parent || "the picture"}`);
    for (const k of P.D.keys()) out.push(`line ${k} > ${P.id} × ${P.mult?.D.get(k) || 1}`);
    for (const k of P.C.keys()) out.push(`line ${P.id} > ${k} × ${P.mult?.C.get(k) || 1}`);
    for (const c of P.calls || []) out.push(`call ${P.id} > ${c}`);
  }
  return out;
}
if (routes[0] === "--drawn") said(Object.fromEntries(routes.slice(1).map(r => [r, drawnBeside(r)])));
else if (routes[0] === "--modules") said({"@modules": modulesSaid()});
else if (routes[0] === "--variants") said(Object.fromEntries(routes.slice(1).map(id => [id, {facts: M.sumVariants(id), faults: []}])));
else if (routes[0] === "--own") said({"@own": {facts: ownArrows(), faults: []}});
else if (routes[0] === "--views") said({"@views": {facts: [], faults: viewFaults()}});
else if (routes[0] === "--picture") said(Object.fromEntries(routes.slice(1).map(v => [v, {facts: inPicture(JSON.parse(v)), faults: []}])));
else if (routes[0] === "--ends") { const {faults, findings} = routeEnds(); said({"@ends": {facts: findings, faults}}); }
else if (routes[0] === "--gives") said(Object.fromEntries(routes.slice(1).map(r => [r, {facts: givesOf(r), faults: []}])));
else if (routes[0] === "--kinds") said({"@kinds": {facts: [], faults: kindFaults()}});
else if (routes[0] === "--focus") said({"@focus": {facts: [], faults: [...focusFaults(true), ...focusFaults(false)]}});
else if (routes[0] === "--compared") said({"@compared": {facts: [], faults: comparisonFaults()}});
else if (routes[0] === "--names") said({"@names": {facts: [], faults: namingFaults()}});
else if (routes[0] === "--blocks") said(Object.fromEntries(routes.slice(1).map(name => [name, {facts: M.blocksNamed(name), faults: []}])));
else if (routes[0] === "--overview") {
  const fiber = testFaults();
  said({"@overview": {facts: fiber.facts, faults: [...overviewFaults(true), ...overviewFaults(false), ...fiber.faults]}});
} else {
  const named = routes.length ? routes : [...M.byId.values()].filter(n => n.entry && n.entry.kind !== "test").map(n => n.id);
  const result = {};
  for (const r of named) {
    if (Date.now() > DEADLINE) break;
    result[r] = read(r);
  }
  process.stdout.write(JSON.stringify(result));
}
