// The model of a page: the graph it is handed, read as routes, and the finest plan of a route, every picture of it
// its image under the quotient the reader has chosen (docs/reference/mathematics.md, "One fine plan, every picture its
// image"). It is the body of a function of `D`, the page's data, and `window` (`ATLAS_FINE_BUDGET`, `ATLAS_ORACLE`,
// `atlasPlan`): the page inlines it into its own script, where its names are the page's, and `engine/tests/plans.rs`
// runs it in node on small programs whose plans are written down. It draws nothing and touches no document.

// two readings drawn as one, when the page is their union (`--since`, `atlas-code history`): what B
// added, removed and changed, stamped on the nodes, steps, touches and edges of the union
const DIFF = D.diff || null;
if (DIFF) {
  for (const n of D.nodes) {
    n.ds = DIFF.nodes[n.id] || null;
    (n.sites || []).forEach((s, i) => { s.ds = DIFF.sites[n.id]?.[i] || null; });
    [...(n.touches || []), ...(n.instead || [])].forEach((t, i) => { t.ds = DIFF.touches[n.id]?.[i] || null; });
  }
  D.edges.forEach((e, i) => { e.ds = DIFF.edges[i] || null; });
}
// the reading a picture is drawn from: A ("a") holds what B removed, B ("b") what it added, and
// both hold the rest; null is the page's graph as it is
let SIDE = null;
const inReading = (x, s) => !x || !x.ds || x.ds === "changed" || x.ds === (s === "a" ? "removed" : "added");
const has = x => !SIDE || inReading(x, SIDE);
const edgesBy = new Map();
for (const e of D.edges) { const k = `${e.src}>${e.dst}>${e.kind}`; if (!edgesBy.has(k)) edgesBy.set(k, []); edgesBy.get(k).push(e); }
const edgeOn = (src, dst, kind) => { const es = edgesBy.get(`${src}>${dst}>${kind}`); return !es || es.some(has); };
// a type's id as its module and its own name; a shaped array's shape is part of its name (`ext:jaxtyping.Float[Tensor, ... d]`)
const idName = id => { const s = id.replace(/^ext:/, ""), cut = s.includes("[") ? s.indexOf("[") : s.length, head = s.slice(0, cut).split("."); return {module: head.slice(0, -1).join("."), name: head.pop() + s.slice(cut)}; };
// a node by the name it has in the reading drawn: one B renamed has in A the name A's reader gave it (`Diff::names`)
const nameOf = n => SIDE === "a" && DIFF?.names[n.id] || n.name;
// the ids of the variants of a sum written in place, in the order its id holds them, as the engine reads them
// (`model::sum::variants`): a bar inside a pair of brackets is part of a variant's own id; null for any other id
const sumVariants = id => {
  if (!id.startsWith("(") || !id.endsWith(")")) return null;
  // where the bars stand, and for each bracket open the one that closes it and the bars before it: a pair takes back its own
  const ids = id.slice(1, -1), closes = {"(": ")", "[": "]", "{": "}"}, bars = [], open = [], before = [];
  for (let i = 0; i < ids.length; i++) {
    const c = ids[i], k = open.lastIndexOf(c);
    if (closes[c]) { open.push(closes[c]); before.push(bars.length); }
    else if (k >= 0) { bars.length = before[k]; open.length = before.length = k; }
    else if (ids.startsWith(" | ", i)) bars.push(i);
  }
  return [...bars, ids.length].map((to, k) => ids.slice(k ? bars[k - 1] + 3 : 0, to));
};
// a step of a body as the reading drawn has it: in A, a step both readings hold is handed what A hands it
const siteRead = (n, i) => { const s = n?.sites?.[i], h = SIDE === "a" && DIFF?.hands[n.id]?.[i]; return h ? {...s, hands: h} : s; };
// the sums of the code by their variants: a value of `A | B` is one value, whatever the reader lists of it
const SUMS = new Map();
{
  const vs = new Map();
  for (const e of D.edges) if (e.kind === "variant") { if (!vs.has(e.src)) vs.set(e.src, new Set()); vs.get(e.src).add(e.dst); }
  for (const [sum, v] of vs) SUMS.set([...v].sort().join("|"), sum);
}
// the sum a variant is injected into, where it is the variant of one
const SUM_OF = new Map(), VARIANTS = new Map();
for (const e of D.edges) if (e.kind === "variant") { SUM_OF.set(e.dst, SUM_OF.has(e.dst) && SUM_OF.get(e.dst) !== e.src ? null : e.src); if (!VARIANTS.has(e.src)) VARIANTS.set(e.src, []); VARIANTS.get(e.src).push(e.dst); }
// A figure rests in the fields that hold it (#168): a method keeps the figure it makes in the fields of the value it runs on
// that the binding which makes the figure sets (`self.fig, self.ax = plt.subplots()`), by the class the method is written in.
// Each such binding is a slot of the class, one figure a value of it holds (#178): `self.res_fig, self.res_ax = plt.subplots()`
// beside it is a second, named by the first field it sets
const FIGURE_FIELDS = new Map(), KEEPS_FIGURE = new Set(), BASES = new Map(), FIGURE_SLOTS = new Map(), SLOTS_AT = new Map();
for (const e of D.edges) if (e.kind === "inherits") { if (!BASES.has(e.src)) BASES.set(e.src, []); BASES.get(e.src).push(e.dst); }
for (const n of D.nodes) {
  const touches = (n.touches || []).filter(t => t.kind === "figure"), lines = touches.flatMap(t => [t.line, ...(t.also_at || [])]), self = (n.params || []).find(p => p.receiver)?.name;
  for (const s of n.sets || []) if (n.cls && s.field && s.lines && (!s.on.name || s.on.name === self) && lines.some(l => s.lines[0] <= l && l <= s.lines[1])) {
    if (!FIGURE_FIELDS.has(n.cls)) FIGURE_FIELDS.set(n.cls, new Set());
    FIGURE_FIELDS.get(n.cls).add(s.field);
    KEEPS_FIGURE.add(n.id);
    if (!FIGURE_SLOTS.has(n.cls)) FIGURE_SLOTS.set(n.cls, []);
    const slots = FIGURE_SLOTS.get(n.cls), at = slots.find(x => x.node === n.id && x.lines[0] === s.lines[0] && x.lines[1] === s.lines[1]);
    if (at) at.fields.push(s.field);
    else if (!slots.some(x => x.fields.includes(s.field))) slots.push({node: n.id, lines: s.lines, fields: [s.field]});
    if (!SLOTS_AT.has(n.id)) SLOTS_AT.set(n.id, []);
    if (!SLOTS_AT.get(n.id).some(x => x.lines[0] === s.lines[0] && x.lines[1] === s.lines[1])) SLOTS_AT.get(n.id).push({lines: s.lines, field: s.field});
  }
}
// the field a value a call hands fills one of its parameters through, where the call writes the argument as a projection of
// it (`Held::through`, #172): `title` for the `fig` of `other.take(self.title, ..)`, `left` for the value `self.left.line(..)`
// runs on; none where it fills the parameter whole
const throughOf = (h, slot) => (h.through || []).find(([s]) => JSON.stringify(s) === JSON.stringify(slot))?.[1] || "";
const fieldPath = (...fs) => fs.filter(Boolean).join(".");
// the parameters a step changes (`changed`) that its call fills through a field of a value it hands, each with that hand and
// the types the change makes anew: `lender.lend(self.left)` fills `other`, which `lend` changes, with the board through
// `left`. A change made through a projection changes its owner, a lens's put (#172, #181), and the call gives the owner anew
const changedThrough = (step, site) => {
  const a = arrowOf(step) || {}, formal = (byId.get(step)?.params || []).filter(p => !p.receiver), changed = new Set(a.changed || []);
  const param = s => { if (s?.name != null) return formal.find(p => p.name === s.name && !p.rest); if (s?.at != null) for (let i = 0; i < formal.length; i++) if (formal[i].rest || i === s.at) return formal[i]; return null; };
  const out = [];
  for (const h of site?.hands || []) if (h.type) for (const [s, f] of h.through || []) {
    const p = f && s !== "receiver" && param(s);
    if (p && changed.has(p.name)) out.push({h, name: p.name, types: (a.changes || []).filter(x => writesType(p, x))});
  }
  return out;
};
// the types a step changes only through parts of the values its call hands: every parameter of the type it changes is filled
// through a field, and the value it runs on, which it does not change, is none of them. They are no values of their own
const changedOnlyThrough = (step, site) => {
  const a = arrowOf(step) || {}, params = byId.get(step)?.params || [], cls = byId.get(step)?.cls, through = changedThrough(step, site);
  const changesRecv = (a.changed || []).some(nm => { const p = params.find(q => q.name === nm); return p ? p.receiver : ["self", "this"].includes(nm); });
  const names = new Set(through.map(c => c.name));
  const whole = x => (changesRecv && x === cls) || params.some(p => !p.receiver && (a.changed || []).includes(p.name) && !names.has(p.name) && writesType(p, x));
  return new Set(through.flatMap(c => c.types).filter(x => !whole(x)));
};
// whether a value of a class keeps its figure in a field: one its class or a base of it keeps the figure in
const keepsFigure = (cls, field) => {
  const seen = new Set(), todo = [cls];
  while (todo.length) { const c = todo.pop(); if (!c || seen.has(c)) continue; seen.add(c); if (FIGURE_FIELDS.get(c)?.has(field)) return true; todo.push(...(BASES.get(c) || [])); }
  return false;
};
// the class a field of a value of a class holds, its own or a base's (`Node::holds`): a Board's `left` holds a Chart
const heldIn = (cls, field) => {
  const seen = new Set(), todo = [cls];
  while (todo.length) { const c = todo.pop(); if (!c || seen.has(c)) continue; seen.add(c); const t = byId.get(c)?.holds?.[field]; if (t) return t; todo.push(...(BASES.get(c) || [])); }
  return null;
};
// the slots of a class, its own and its bases': each a figure a value of it holds, in the fields one binding sets
const slotsOf = cls => {
  const seen = new Set(), todo = [cls], out = [];
  while (todo.length) { const c = todo.pop(); if (!c || seen.has(c)) continue; seen.add(c); out.push(...(FIGURE_SLOTS.get(c) || [])); todo.push(...(BASES.get(c) || [])); }
  return out;
};
// the name of the slot of a class a field holds a figure in: none where the class keeps one figure, which is the value's, else
// the first field its binding sets (`res_fig` for `res_ax`)
const slotName = (cls, field) => { const ss = slotsOf(cls); return ss.length > 1 ? ss.find(s => s.fields.includes(field))?.fields[0] || "" : ""; };
// the slot the figure a step makes on a line rests in: the binding of the step's body that spans the line; null where none
// does, and the figure is the call's own
const slotAtLine = (n, line) => { const s = (SLOTS_AT.get(n?.id) || []).find(x => x.lines[0] <= line && line <= x.lines[1]); return s && n.cls ? slotName(n.cls, s.field) : null; };
// the part of a value of a class that keeps its figure in the field a path names, through the classes its fields hold (#173):
// "" for `fig` of a Chart, `left` for `left.fig` of a Board whose `left` holds a Chart, and below it the slot where the class
// keeps more than one figure (`res_fig` for `res_ax` of a Fit, #178); null where no part keeps a figure there
const figurePart = (cls, path) => {
  const fs = path ? path.split(".") : [];
  for (let i = 0, c = cls; i < fs.length && c; c = heldIn(c, fs[i]), i++) if (keepsFigure(c, fs.slice(i).join("."))) return fieldPath(fs.slice(0, i).join("."), slotName(c, fs.slice(i).join(".")));
  return null;
};
// the class a path of fields of a value of a class reaches: a Board's `left` holds a Chart
const classAt = (cls, path) => { let c = cls; for (const f of path ? path.split(".") : []) { c = c && heldIn(c, f); } return c || null; };
// whether a value of a class holds a figure: in a slot of its own, or in a part whose class does
const holdsFigures = (cls, seen = new Set()) => {
  if (!cls || seen.has(cls)) return false;
  seen.add(cls);
  if (slotsOf(cls).length) return true;
  const todo = [cls], parts = new Set(), saw = new Set();
  while (todo.length) { const c = todo.pop(); if (!c || saw.has(c)) continue; saw.add(c); for (const t of Object.values(byId.get(c)?.holds || {})) parts.add(t); todo.push(...(BASES.get(c) || [])); }
  return [...parts].some(t => holdsFigures(t, seen));
};
// whether a parameter holds a value of a type: one its type holds as its language reads it (`Param::holds`, by name: a map
// holds its values by its keys), or a sum written in place, by the names of its variants (`r: Fit | Failed`)
const writesType = (p, x) => { const w = new Set(p.holds || []), b = id => idName(id).name; return w.has(b(x)) || (VARIANTS.has(x) && VARIANTS.get(x).every(v => w.has(b(v)))); };
// the values a call is handed and gives, one value per name: the variants of a sum a name holds are the sum, a value
// of no type a constructor gives is of the class it builds, one a change gives is the value it was handed, and one
// handed by a name of no type is the value
// an earlier call of the body gave that name
const sitesCache = new Map();
const sitesOf = n => {
  const k = `${SIDE}|${n.id}`;
  if (sitesCache.has(k)) return sitesCache.get(k);
  const sum = hs => {
    const by = new Map();
    for (const h of hs || []) if (h.name && h.type) { if (!by.has(h.name)) by.set(h.name, new Set()); by.get(h.name).add(h.type); }
    const out = [], done = new Set();
    for (const h of hs || []) {
      const ts = h.name && by.get(h.name), s = ts && ts.size > 1 && SUMS.get([...ts].sort().join("|"));
      if (!s) out.push(h);
      else if (!done.has(h.name)) { done.add(h.name); out.push({...h, type: s}); }
    }
    return out;
  };
  const named = new Map();
  const sites = (n.sites || []).map((_, i) => {
    const s = siteRead(n, i);
    if (!s) return s;
    const one = byId.get(s.to)?.kind === "class" ? s.to : (s.to && arrowOf(s.to)?.builds) || "";
    const hands = sum(s.hands).map(h => (!h.type && h.name && named.has(h.name) ? {...h, type: named.get(h.name)} : h));
    // a call that changes a value it is handed gives it anew under its name: of the type it was handed as
    const was = new Map(hands.filter(h => h.name && h.type).map(h => [h.name, h.type]));
    const gives = sum(s.gives).map(h => (!h.type && h.name && (was.get(h.name) || one) ? {...h, type: was.get(h.name) || one} : h));
    for (const g of gives) if (g.name && g.type) named.set(g.name, g.type);
    return s.hands || s.gives ? {...s, hands, gives} : s;
  });
  sitesCache.set(k, sites);
  return sites;
};
const siteIn = (n, i) => (n?.sites?.[i] ? sitesOf(n)[i] : undefined);
// the errors a body hands on (#138): what its sites raise, the errors each of its calls fails with, and the one its own code
// hands on outside its steps (`Node::fails`, `Ok(fs::read_to_string(p)?.lines()..)`), "" for one of no type of the code's
const errorsOf = id => {
  const n = byId.get(id), out = new Set();
  (n?.sites || []).forEach((_, i) => { const r = siteIn(n, i); if (r?.raises) for (const g of r.gives || []) out.add(g.type || ""); for (const e of r?.fails || []) out.add(e); });
  if (n?.fails != null) out.add(n.fails);
  return out;
};

const byId = new Map(D.nodes.map(n => [n.id, n]));
// a prophecy is sketch code not built yet, and the members of one stand with it
const prophecyOf = n => n?.prophecy || (n?.cls && byId.get(n.cls)?.prophecy) || null;
// what a prophecy replaces, and the prophecy that replaces a node
const replacedBy = new Map(D.nodes.filter(n => n.prophecy?.replaces).map(n => [n.prophecy.replaces, n.id]));
// the units that are Makefiles, each one of its part
const MAKEFILES = new Set((D.make || []).map(t => t.module));
for (const t of (D.make || [])) byId.set(t.id, {id: t.id, kind: "make", name: t.label, module: t.module, part: t.part, doc: t.doc, recipe: t.recipe, entry: {kind: "make", label: t.label}, make: t});
const ROOT = D.root + ".";
// a repository of several parts (a crate, a package, an app), each read in its own language
const PARTS = D.parts || [], multi = PARTS.length > 1;
// the part a node belongs to: what names none belongs to the first, but for a sum written in place, which stands in the part
// all its variants stand in and in none where there is no such part
const partOf = n => n.part || (n.id && sumVariants(n.id) ? null : (PARTS[0] || {}).id || D.root);
const langOf = n => (PARTS.find(p => p.id === partOf(n)) || {}).language || D.language;
const partRank = n => Math.max(0, PARTS.findIndex(p => p.id === partOf(n)));
// what the picture shows, as data: a view. Its fibers keep the part of the code the reader looks at
// (one route, the routes of one kind, one part, the packages in focus, with the rest of the code
// quotiented to either side; in the overview, the program without its test code unless `tests` keeps it); its opened sets are order ideals of the code's hierarchies, each the
// refinement of a quotient: parts into packages, packages into subpackages, steps into their bodies
// (one call by its path through the route, or every call of a function), families into their
// members, coarse places into their parts, directories into their files, a library or a home of the program's own types into
// its types. What is not named is closed. `compact` draws a route with each fact its steps share once (`compactOf`), and `beside`
// sets the blocks in focus beside one another in the outline
const V = {route: null, kind: null, part: null, focus: new Set(), tests: false, errors: false, receivers: false, compact: false, outline: false, beside: false, groups: null, open: {parts: new Set(), units: new Set(), steps: new Set(), functions: new Set(), families: new Set(), places: new Set(), dirs: new Set(), classes: new Set(), bases: new Set(), flat: new Set(), libraries: new Set()}};
const short = id => id.startsWith(ROOT) ? id.slice(ROOT.length) : id.replace(/^ext:/, "");
const KG = {imports:"imports", calls:"calls", requests:"calls", instantiates:"calls", takes:"types", returns:"types", has:"types", variant:"types", inherits:"inherits", reads:"reads"};

// ---------- indexes ----------
// a library read as code is drawn where a route steps into it, not as code of the project
const OWN = D.nodes.filter(n => !n.library);
const modules = OWN.filter(n => n.kind === "module");
// module id -> [class/function nodes]; a sum written in place is what its variants are, and no module defines it
const symsOf = new Map();
for (const n of OWN) if ((n.kind === "class" || n.kind === "function") && !sumVariants(n.id)) { if (!symsOf.has(n.module)) symsOf.set(n.module, []); symsOf.get(n.module).push(n); }
const out = new Map(), inn = new Map();
for (const e of D.edges) { if (!out.has(e.src)) out.set(e.src, []); out.get(e.src).push(e); if (!inn.has(e.dst)) inn.set(e.dst, []); inn.get(e.dst).push(e); }
const modOf = n => n.kind === "module" ? n.id : n.module;
// what each module uses of another, as the engine says it (`Graph::between_modules`): who uses what, each by its kind. The
// lines of the graph do not say it by themselves: a signature that writes a sum in place uses its variants, and no module
// that names that sum
const USES = (D.uses || []).map(({from, to, by}) => {
  const items = by.flatMap(([kind, us]) => us.map(([a, b]) => ({kind, src: D.nodes[a].id, dst: D.nodes[b].id}))), counts = {calls: 0, types: 0, imports: 0, inherits: 0, reads: 0};
  for (const u of items) counts[KG[u.kind]]++;
  return {src: D.nodes[from].id, dst: D.nodes[to].id, counts, items};
});
// what the panel of a module says of it: the classes and then the functions it defines, by name, and the modules it uses
// something of and those that use something of it, the most uses first
const moduleSays = id => {
  const most = side => USES.filter(u => u[side] === id).sort((x, y) => y.items.length - x.items.length);
  const defines = (symsOf.get(id) || []).slice().sort((a, b) => a.kind === b.kind ? a.name.localeCompare(b.name) : a.kind === "class" ? -1 : 1);
  return {defines: defines.map(n => n.id), to: most("src"), by: most("dst")};
};
// test code, as the readers hold it: a test, code a reader marks as test code (a Rust `#[cfg(test)]` item, a crate's
// `tests/`), or code in a test module (pytest's `test_*.py`, a `*.test.ts`). The same predicate as the principles'
const testCode = n => !!n && (!!n.test || n.entry?.kind === "test" || !!byId.get(modOf(n))?.test);
// a box takes the hue of its package: the first level of the code quotiented by module path, the
// level a part's overview shows; what lies outside the code has no package. The legend names the
// packages the picture shows.
let HUES = null, shownUnits = new Set();
const unitCache = new Map();
function unitOfNode(n) {
  if (!n || n.kind === "external" || n.kind === "make" || !(n.module || sumVariants(n.id))) return null;
  if (!unitCache.has(n.id)) unitCache.set(n.id, topUnits(partOf(n)).find(u => inUnit(n.id, u)) ?? null);
  return unitCache.get(n.id);
}
function hueOf(n) {
  if (!HUES) { HUES = new Map(); for (const p of PARTS.length ? PARTS.map(p => p.id) : [partOf({})]) for (const u of topUnits(p)) if (!MAKEFILES.has(u) && !HUES.has(u)) HUES.set(u, `var(--hue-${(HUES.size % 8) + 1})`); }
  const u = unitOfNode(n);
  if (u) shownUnits.add(u);
  return HUES.get(u) || "var(--external)";
}

// ---------- routes: entry points, their steps, and the world they touch ----------
// where a touch rests, which side of its step it stands on and what it does there: the engine says
const isIn = t => t.side === "in";
// the code does not say which way the data goes
const isOpen = t => t.side === "open";
// which way a step goes at each place it touches, by the place the engine names, and whether what it
// reads there goes on to what it hands on (a read that only checks does not): what makes a place's
// shape goes no way
const go = (goes, t) => {
  if (t.shape) return;
  const k = t.place.id;
  if (!goes.has(k)) goes.set(k, new Set());
  goes.get(k).add(isOpen(t) ? "open" : isIn(t) ? "read" : "write");
  if (isIn(t) && !t.checks) goes.get(k).add("use");
};
const joinGoes = (into, from) => from?.forEach((s, k) => { if (!into.has(k)) into.set(k, new Set()); s.forEach(x => into.get(k).add(x)); });
const verbOf = t => t.verb;
const KIND_LABEL = {make: "Make", cli: "CLI", script: "Script", route: "API", mcp: "MCP", notebook: "Notebook", export: "Library", prophecy: "Prophecy", test: "Test", class: "Class"}, KIND_ORDER = ["make", "cli", "export", "class", "script", "notebook", "route", "mcp", "prophecy", "test"];
const entries = [...byId.values()].filter(n => n.entry).sort((a, b) => (partRank(a) - partRank(b)) || (KIND_ORDER.indexOf(a.entry.kind) - KIND_ORDER.indexOf(b.entry.kind)) || a.entry.label.localeCompare(b.entry.label));
// what running a function means, from the engine's reading: its body on a value of class `on` (the
// calls in the order they run, a method called on a known class that class's), or on any value
const FLOW = (D.flow || {}).bodies || {}, ARROWS = (D.flow || {}).arrows || {};
// where each touch is drawn, as the flow says: the place it rests in, the side of its step, what it does there
for (const n of D.nodes) [...(n.touches || []), ...(n.instead || [])].forEach((t, i) => Object.assign(t, ((D.flow || {}).drawn || {})[n.id]?.[i]));
// the places a coarse place stands for until the picture splits its group: the disk for the files
// only a variable names, a database for its tables
const COARSE = new Map();
for (const n of D.nodes) for (const t of [...(n.touches || []), ...(n.instead || [])]) if (t.place?.coarse) {
  const c = t.place.coarse.id;
  if (!COARSE.has(c)) COARSE.set(c, new Map());
  COARSE.get(c).set(t.place.id, t.place);
}
// a body by its key: the function, and the class it runs on where that is known (`flow::key`); what a call may run
// instead is a body
const keyed = k => { const i = k.indexOf("@"); return i < 0 ? [k, null] : [k.slice(0, i), k.slice(i + 1)]; };
// in one reading of a union, a body runs the steps that reading has
const bodyCache = new Map();
const bodyOf = (id, on) => {
  const k = on ? `${id}@${on}` : id, b = FLOW[k] || {items: []};
  if (!SIDE) return b;
  const ck = `${SIDE}|${k}`;
  if (!bodyCache.has(ck)) {
    const n = byId.get(id), runs = s => has(byId.get(s.to)) && (s.site == null || has(n?.sites?.[s.site]));
    // a choice stays while a choice inside it has steps: the route drops a frame that holds none
    const items = b.items.flatMap(it => (!it.members ? (runs(it) ? [it] : []) : [{...it, members: it.members.filter(runs)}]));
    bodyCache.set(ck, {...b, items, alts: (b.alts || []).filter(a => has(byId.get(keyed(a)[0])))});
  }
  return bodyCache.get(ck);
};
// what a function takes and gives in the reading drawn: the arrows of the union that reading has
const arrowCache = new Map();
const arrowOf = id => {
  const a = ARROWS[id], n = byId.get(id);
  if (a && n?.declared) return callArrow(id, a);
  if (!a || !SIDE || !n || n.kind === "class") return a;
  const ck = `${SIDE}|${id}`;
  if (!arrowCache.has(ck)) arrowCache.set(ck, {...a, takes: (a.takes || []).filter(x => edgeOn(id, x, "takes")), gives: (a.gives || []).filter(x => edgeOn(id, x, "returns")), changes: (a.changes || []).filter(x => edgeOn(id, x, "mutates"))});
  return arrowCache.get(ck);
};
// a method its family only declares runs no body and has no arrow of its own (`Node::declared`); a step of it is a call of
// it, on a value of the family, which runs one of its members (docs/reference/mathematics.md, Coproducts). What the call
// is handed crosses its frame to the member that takes it, so the step takes nothing of its own; it hands on what its
// members give back, the coproduct of their codomains
const callArrow = (id, a) => {
  const ck = `${SIDE}|call|${id}`;
  if (!arrowCache.has(ck)) {
    const members = [...new Set((bodyOf(id, null).alts || []).map(o => keyed(o)[0]))].filter(m => !byId.get(m)?.declared).map(arrowOf).filter(Boolean);
    const union = k => [...new Set(members.flatMap(m => m[k] || []))];
    const any = k => members.some(m => m[k]);
    arrowCache.set(ck, {...a, gives: union("gives"), changes: union("changes"), changed: union("changed"), gives_back: any("gives_back"), returns_value: any("returns_value")});
  }
  return arrowCache.get(ck);
};
const stepsIn = b => b.items.flatMap(it => it.members ? it.members : [it]);
// the names a function's body binds by its own code, no step of it (`Node::binds`): a value the body makes itself, by a
// literal, by any expression that is no name and no projection of one (`mask = samples.abs() > 0`), or in an arm, which
// no caller holds and no module keeps
const ownBound = id => new Set((byId.get(id)?.binds || []).map(b => b.name));
// the names a function declares: its parameters, and what its body binds, by a step (`Site::gives`, not a value the step is
// handed and gives anew) or by its own code. A name it uses that it does not declare is its module's (a constant,
// `DEFAULT_SETTINGS`)
const declaredIn = id => {
  const n = byId.get(id), given = s => (s.gives || []).filter(g => g.name && !(s.hands || []).some(h => h.name === g.name)).map(g => g.name);
  return new Set([...(n?.params || []).map(p => p.name), ...ownBound(id), ...(n?.sites || []).flatMap(given)]);
};
// what a function does at places where it runs on a value of a known class (`on`), else on a value of any class it may be
const ordersOn = (id, on) => (on && arrowOf(id)?.on?.[on]) || arrowOf(id) || {};
// what a call may run in place of the function it reaches, each a body by its key: a method called by name on a value
// whose class is not known, any override its body lists, on the classes that run it; one whose call names the method
// (`Cached.read(self)`, `super().read()`), what its call says
const insteadOf = s => s.named ? (s.instead || []).filter(a => has(byId.get(keyed(a)[0]))) : s.on ? [] : bodyOf(s.to, null).alts || [];
// the functions a step runs: its body's steps, and what the call may run instead (`alts`, else the overrides of a call by name)
const callees = (id, on, alts = null) => { const b = bodyOf(id, on); return [...new Set([...stepsIn(b).map(s => s.to), ...(alts ?? b.alts ?? []).map(a => keyed(a)[0])])].filter(t => byId.has(t)); };
// what each step of an opened route stands for: the function it runs (or a library's operation,
// `op:to_numpy`), the class of the value it runs on, and the call; a step is a call, keyed by its
// path through the route, so two calls of one function are two steps; `fed` names the values of
// its body that come from the route's entry
const treeInfo = new Map();
// whether the opened route parses its command line in a step, which opening its entry shows
let routeParses = false;
const stepOf = key => treeInfo.get(key)?.step ?? key;
// a constructor, whatever the language calls it: the function that builds its class; its
// initializer is what a call to the class runs, the one named after the class
const isCtor = n => !!(n && arrowOf(n.id)?.builds);
const initializer = c => (byId.get(c)?.methods || []).map(m => `${c}.${m}`).find(id => byId.get(id)?.ctor && !byId.get(id).on_class);
// what building a class runs: the initializer along its order, its own or a base's; a class built from its fields (a Rust
// struct expression) runs nothing
const runsOf = c => arrowOf(c)?.runs || null;
const isInit = id => !!byId.get(id)?.ctor && !byId.get(id).on_class;
// everything a step touches, anywhere below it: the touches of every function its body runs, on the
// class each runs on, and of everything each call may run instead; `alts` is what the call into `id` may
// run instead, where it says (`insteadOf`), else the overrides of a call by name
const reachCache = new Map();
function reach(id, on, root = null, chain = null, alts = null, before = null) {
  const k0 = on ? `${id}@${on}` : id, kc = `${SIDE}|${k0}#${root || ""}${chain ? "|" + [...chain].sort() : ""}${alts ? "!" + alts : ""}${before?.size ? "^" + [...before].sort() : ""}`;
  if (reachCache.has(kc)) return reachCache.get(kc);
  // a call that names its method is kept apart from a call by name of the same function: they run different alternatives
  const seen = [], vis = new Set([k0 + (alts ? "!" : "")]), stack = [[id, on, alts]];
  while (stack.length) {
    const [cur, con, calts] = stack.pop(), n = byId.get(cur); if (!n) continue;
    seen.push(n);
    const b = bodyOf(cur, con);
    for (let [t, o, a] of [...stepsIn(b).map(s => [s.to, s.on || null, s.named ? insteadOf(s) : null]), ...(calts ?? b.alts ?? []).map(x => [...keyed(x), null])]) {
      if (byId.get(t)?.kind === "class") { t = runsOf(t); o = null; a = null; }
      const k = (o ? `${t}@${o}` : t) + (a ? "!" : "");
      if (byId.has(t) && !vis.has(k)) { vis.add(k); stack.push([t, o, a]); }
    }
  }
  const nodes = new Set([...vis].map(k => k.replace(/!$/, "").split("@")[0]));
  // under a step of a route, a caller that makes a path whole is one on the calls that lead to the step, or one it reaches itself;
  // one that set up the object a method on them runs on may also have run before them (`before`)
  const path = chain && new Set([...chain, ...nodes]), touches = new Map();
  for (const n of seen) for (const t of touchesIn(n, root, path, before)) { const k = touchKey(t); if (!touches.has(k)) touches.set(k, t); }
  const r = {touches: [...touches.values()], nodes}; reachCache.set(kc, r); return r;
}
// a route shows the places its own calls hand: a touch whose path or statement a caller makes
// whole, when the route reaches that caller, and under a step of it, when the caller is on the
// calls that lead there (`path`); one an entry's users hand, in that entry's route; one that
// several make whole together (`a&b`, an entry's users among them as `users_of:e`), where each
// holds; and a call none of whose touches it runs, as the call was read. A method runs on an
// instance its class's constructor built, before the route or in it, so a value the constructor
// holds (`self.path`) is whole wherever a method of its class runs. A route is its steps in call
// order: under a step, what ran before it is the calls that lead there and, in each of their
// bodies, the steps that ran before the one that leads there, with all they run (`before`,
// `ranBefore`: not one in another arm of a choice, and in a loop any step of it). A caller that
// set up the object a method on the calls runs on (its calls reach a constructor of the method's
// class) has done so by then wherever it ran before; a caller that hands the rest hands it down
// the calls, so only on them
const USERS = "users_of:";
// the functions a touch names as conditions: what `before` keeps of what ran
const CONDITIONS = new Set(D.nodes.flatMap(n => (n.touches || []).flatMap(t => (t.by || []).flatMap(f => f.split("&").filter(g => !g.startsWith(USERS))))));
const methodClasses = seen => new Set([...seen].map(f => byId.get(f)).filter(m => m && !m.ctor && m.cls).map(m => m.cls));
const builtFor = (g, seen) => {
  const c = byId.get(g);
  return !!(c?.ctor && c.cls) && methodClasses(seen).has(c.cls);
};
const setUpBefore = (g, seen, before) => {
  if (!before?.has(g)) return false;
  const classes = methodClasses(seen);
  return [...reach(g, null).nodes].some(f => madeIn(f).some(k => classes.has(k)));
};
// the classes the function `f` builds objects of itself: its own class where it is a constructor, and each class its body
// builds without a constructor of its own (a struct's literal, `Shelf { root }`, is a call of the struct)
const madeIn = f => {
  const c = byId.get(f), out = c?.ctor && c.cls ? [c.cls] : [];
  for (const s of stepsIn(bodyOf(f, null))) if (byId.get(s.to)?.kind === "class" && !runsOf(s.to)) out.push(s.to);
  return out;
};
const inRoute = (t, root, path, before = null) => {
  if (!root || (!(t.by || []).length && !(t.users_of || []).length) || (t.users_of || []).includes(root)) return true;
  const seen = path || reach(root, null).nodes;
  return (t.by || []).some(f => f.split("&").every(g => g.startsWith(USERS) ? g.slice(USERS.length) === root : seen.has(g) || builtFor(g, seen) || setUpBefore(g, seen, before)));
};
function touchesIn(n, root, path, before = null) {
  const own = (n.touches || []).filter(has);
  if (!root) return own;
  const runs = own.filter(t => inRoute(t, root, path, before));
  return runs.concat((n.instead || []).filter(has).filter(t => !runs.some(o => o.line === t.line && o.op === t.op && o.kind === t.kind)));
}
const touchKey = t => [t.kind, t.what, t.artifact || "", t.dir || "", t.op || ""].join("|");
// the routes an overview shows: all of them, or those of one kind (all Library routes, all CLI routes)
const overviewEntries = () => entries.filter(e => has(e) && (V.kind ? e.entry.kind === V.kind : e.entry.kind !== "test") && (!V.part || partOf(e) === V.part));
// in a union, a route as the diff marks it: added or removed with its entry, changed where a step
// it runs, a step's steps or a place they touch is
const routeMark = e => {
  if (!DIFF) return "";
  if (e.ds === "added" || e.ds === "removed") return e.ds === "added" ? "+ " : "− ";
  return [...reach(e.id, null).nodes].some(id => byId.get(id)?.ds || DIFF.sites[id] || DIFF.touches[id]) ? "~ " : "";
};

// ---------- plaat: a route as places and steps ----------
// The fiber of a route (an entry and the steps opened in it): every step a pill between what it takes and what it hands on, then
// quotient types into their families. Zooming in is nesting: an opened step is a frame around its
// own steps, an opened family a frame around its subclasses or parts, and a call into a family is a
// choice between its members. A closed step stands for everything below it, and what it touches
// down there is dashed: a step's own morphism and what it reaches are different quantities. The
// world stands still at the edges: what the route only reads on the left, what it only writes on
// the right.
// a family is rooted in a base the program uses as a type: some signature takes or returns it, a
// field holds it, a sum names it. A base that only shares code (a config mixin, pydantic's
// BaseModel, torch's Module, a derived trait) is how a class is built, not what flows
// the engine groups the types: a subclass stands in its base's place (Python and Rust are kinds of
// Language), a part in its one owner's, and a type holds what other types hold too as a reference
const TYPES = (D.flow || {}).types || {};
const familyOf = id => (TYPES.family || {})[id] || id;
const kindOf = id => (TYPES.kind || {})[id] || id;
// a call hands the value it runs on for that alone: the same value filling a parameter too is an input of the step
const onlyRuns = site => !(site?.hands || []).some(h => (h.fills || []).includes("receiver") && h.fills.some(f => f !== "receiver"));
const members = new Map(Object.entries(TYPES.members || {}));
const sharedOf = f => ((TYPES.shared || {})[f] || []).map(s => ({via: s.via, dst: s.to}));
// a route draws its types on its own fiber, the types its finest plan holds: the kinds of a type are those of them the fiber
// holds (fiber first, then the quotient), so a route draws the same whatever other routes do. Outside a route the fiber is
// the whole program
let FIBER = null;
const here = t => !FIBER || FIBER.has(t);
const kindsOf = t => (members.get(t) || []).filter(m => kindOf(m) === t && here(m));
const partsOf = t => (members.get(t) || []).filter(m => kindOf(m) !== t);
// a kind is a box of its own where the fiber holds two of its types; a rank family (`Float Tensor · 3D`) wherever the fiber
// holds one of its shapes, since the rank is the coarser reading of every shape, but a shape already named as its family
// (a run alone, `Float Tensor · any rank`) is no finer level to open into
const RANKS = new Set(TYPES.ranks || []);
const folds = k => RANKS.has(k) ? kindsOf(k).some(m => typeLabel(m) !== typeLabel(k)) : kindsOf(k).length + (here(k) ? 1 : 0) > 1;
// a type opens when it has kinds or parts of its own, or holds what it shares; (n) counts the types it opens into
const opens = t => folds(t) || partsOf(t).length > 0 || sharedOf(t).length > 0;
const opensInto = t => kindsOf(t).length + partsOf(t).length + sharedOf(t).length + (here(t) ? 1 : 0);
// A library's types stand in their library: the lattice library › array type › dtype › rank family › shape, of which the
// overview stands at the box a type has while its family is closed (a shape in its rank family), in its library's frame.
// The library a type is of is the engine's (`flow.types.library`): what a type past the code or a library's class comes
// from, a shaped array's array type's; a type is of its kind's library, the box it stands in while its family is closed
const LIBRARY = new Map(Object.entries(TYPES.library || {}));
// The program's own types fold as a library's do, by where they stand (mathematics.md, "The types of one home"): the families
// of the overview whose home is one frame are one box, named by that frame (`HOMED`: a type to the box of its home, `~` and the
// frame's id; `HOME_TITLE`: its name)
let HOMED = new Map(), HOME_TITLE = new Map();
const libraryOf = t => LIBRARY.get(kindOf(t)) || LIBRARY.get(t) || HOMED.get(t) || null;
const librariesOf = types => { const of = new Map(); for (const t of types) { const L = libraryOf(t); if (!L) continue; if (!of.has(L)) of.set(L, new Set()); of.get(L).add(t); } return of; };
const libTitle = L => HOME_TITLE.get(L) || L;
// the types of each library a plan of generators holds (`overviewBase`): a library is a box of its own where it holds two of
// them or more, since a frame around one type would only name it again. A route draws no library
let LIBRARIES = null;
const libFolds = L => (LIBRARIES?.get(L)?.size || 0) > 1;
// a library is one box until the reader opens it (`V.open.libraries`), as a picture opens at its coarsest
const libShut = L => !V.open.libraries.has(L);
const libOpen = (L, open) => { if (open) V.open.libraries.add(L); else V.open.libraries.delete(L); };
// the library whose closed box a type stands in: its library, where that is a box of its own and is closed
const libClosed = t => { const L = LIBRARIES && t !== V.route && libraryOf(t); return L && libFolds(L) && libShut(L) ? L : null; };
// a library's box has the id of a type, `lib:` and the library's name: closed, it is the box; open, the frame around its types
const libBox = L => "lib:" + L;
const libOfBox = t => (t?.startsWith("lib:") ? t.slice(4) : null);
// the frame of the library a type is of, where its library is a box of its own, open or closed
const libFrameOf = t => { const L = LIBRARIES && t && libraryOf(t); return L && libFolds(L) ? "t:" + libBox(L) : null; };
const bare = id => byId.has(id) ? nameOf(byId.get(id)) : idName(id).name;
// the types that go by each name two or more of them share, each by the modules its id says it stands in, a sum written in
// place by none (`model::Shared`)
const NAMED = new Map();
for (const n of D.nodes) if (n.kind === "class" || n.kind === "external") { const b = bare(n.id); if (!NAMED.has(b)) NAMED.set(b, []); NAMED.get(b).push(sumVariants(n.id) ? null : idName(n.id).module.split(".").filter(Boolean)); }
// a type as Atlas says it (`model::type_label`): its own name; where another type goes by it too, with the fewest of the last
// modules it stands in that no other type of the name stands in last (`orders.model.Frame` beside `billing.model.Frame`), all
// of them where every tail is another's; a sum written in place, which stands in none, as its variants
const typeLabel = id => {
  const b = bare(id), named = NAMED.get(b);
  if (!named || named.length < 2) return b;
  const vs = sumVariants(id);
  if (vs) return vs.map(typeLabel).join(" | ");
  const parts = idName(id).module.split(".").filter(Boolean), others = named.filter(Boolean);
  const self = others.findIndex(o => o.length === parts.length && o.every((m, i) => m === parts[i]));
  if (self >= 0) others.splice(self, 1);
  const ends = (o, k) => o.length >= k && o.slice(o.length - k).every((m, i) => m === parts[parts.length - k + i]);
  let k = parts.length;
  for (let j = 1; j <= parts.length; j++) if (!others.some(o => ends(o, j))) { k = j; break; }
  return [...parts.slice(parts.length - k), b].join(".");
};
const entryTitle = id => { const n = byId.get(id); return n.entry ? `${KIND_LABEL[n.entry.kind]} ${n.entry.label}` : short(id); };
// what a step changes in place is in its codomain too: `T -> T`

// ---------- layers: the code quotiented by module path, one level at a time ----------
// a unit is a module path: a package with everything under it, or a package's own module by itself
// (`app.serve$`). A part's top level is the children of its own package, and each tree beside it
// (scripts, notebooks) as one; a level with a single child is passed through. A sum written in place stands in a unit exactly
// where all its variants do
const inUnit = (id, u) => { const vs = sumVariants(id); if (vs) return vs.every(v => inUnit(v, u)); const m = byId.get(id)?.module ?? ""; return u.endsWith("$") ? m === u.slice(0, -1) : m === u || m.startsWith(u + "."); };
// what a type's box says it stands in: its module; for a sum written in place the smallest package or module of the code that
// holds all its variants, and null where none does: they stand in two parts, or one is a library's
const standsIn = n => {
  const vs = sumVariants(n.id);
  if (!vs) return n.module;
  const own = vs.map(v => byId.get(v)).filter(v => v && v.kind !== "external" && !v.library), paths = own.map(v => v.module.split("."));
  if (own.length < vs.length) return null;
  let k = 0;
  while (k < paths[0].length && paths.every(p => p[k] === paths[0][k])) k++;
  return paths[0].slice(0, k).join(".") || null;
};
// the units of each level, as the engine reads them
const UNITS = (D.flow || {}).units || {tops: [], kids: {}};
const unitsBelow = u => UNITS.kids[u] || [];
const topUnits = part => (UNITS.tops.find(([p]) => p === part) || [null, []])[1];
// the blocks of `F₀` that a name in focus names: the coarsest ones that hold its code and no other. A block names itself; a
// package the hierarchy passes through names the blocks it is made of: a part's own package its children and its own code
// (`pkg$`), the only child of a package the package around it. A name the code does not have names nothing
const blocksOfCode = (name, tops = UNITS.tops.flatMap(([, us]) => us), below = unitsBelow) => {
  const lies = u => u === name || u === name + "$" || u.startsWith(name + "."), around = u => name.startsWith(u + ".") || name === u + "$";
  const blocks = u => {
    if (lies(u) || !around(u)) return lies(u) ? [u] : [];
    const kids = below(u), found = kids.flatMap(blocks);
    return kids.length && kids.every((k, i) => found[i] === k) ? [u] : found;
  };
  return [...new Set(tops.flatMap(blocks))];
};
// the part a name in focus names: `part:shop`, or `shop` where no code goes by the name its manifest gives the part
const partNamed = name => { const part = name.replace(/^part:/, ""); return UNITS.tops.some(([p]) => p === part) && (part !== name || !blocksOfCode(name).length) ? part : null; };
// the name the flowchart reads a name in focus by. It has no box for the own module of a package without code (`pkg$`), which is
// a block of the outline: there a focus on it is one on the package around it, and the view keeps the name it was given
const boxNamed = name => (name.endsWith("$") && !blocksOfCode(name).length ? name.slice(0, -1) : name);
const blocksNamed = name => {
  if (/^(cls|fam):/.test(name)) return [name];
  const part = partNamed(name), of = part === null ? blocksOfCode(boxNamed(name)) : topUnits(part);
  return of.length || byId.get(name)?.kind !== "function" ? of : [name];
};
// the code in focus: a group is the code it names, since the flowchart's blocks are the code's own
const codeInFocus = () => [...V.focus].flatMap(name => (isGroup(name) ? codeNamed(name).map(id => (kindIs(id, "class") ? "cls:" + id : id)) : [name]));
// what the flowchart has in focus: the names as it reads them, those in a package that stands there for its own module left to it
const focusNames = () => {
  const names = codeInFocus(), around = names.filter(n => boxNamed(n) !== n).map(boxNamed);
  return [...new Set(names.map(boxNamed))].filter(n => !around.some(p => n !== p && idStandsIn(n, p)));
};
const focusBlocks = () => new Set(focusNames().flatMap(blocksNamed));
// a name in focus is let go of: by itself, and in the flowchart, where a package may stand for its own module and the names in it are left to
// it (`focusNames`), with the names it stands for
const letGo = name => {
  if (!V.focus.has(name)) V.focus = new Set(codeInFocus());
  const names = [...V.focus], stands = !names.includes(name) || (drawnAs() !== "outline" && names.some(n => n !== name && boxNamed(n) === name));
  for (const n of stands ? names.filter(n => idStandsIn(n, name)) : [name]) V.focus.delete(n);
};
const unitLabel = u => { if (u === "~in" || u === "~out" || u === REST) { const n = FOCUS.rest.length; return `the rest · ${n} ${n === 1 ? "package" : "packages"}`; } if (u.startsWith("~")) return unitLabel(u.slice(4)); if (bareId(u) !== u) return bareId(u); if (/^(cls|fam):/.test(u)) return BLOCK_TITLE.get(u) || u.slice(4).split("@")[0].split(".").pop(); const base = u.replace(/\$$/, ""), last = base === "_root" ? "scripts at the root" : base.split(".").pop(); return u.endsWith("$") ? `${last} itself` : last; };
const partOfUnit = u => { const m = [...byId.values()].find(n => n.kind === "module" && inUnit(n.id, u)); return m ? partOf(m) : partOf({}); };
// the rest of the code around a focus is one block (`~rest`), drawn on both sides of the focus: as `~in` it hands data to
// the focus, as `~out` it takes data from it; opened, each side holds the packages of the rest (`~in:app.serve`)
// (`focusBase`, `restSides`)
const REST = "~rest";
// what the reader puts in focus: a package by its name, a class or a base class by its block (`cls:`, `fam:`), a function by its id
const focusKey = step => (step.startsWith("unit:") ? step.slice(5) : step);
const isRest = u => u.startsWith("~");
// The name the box of a step of the overview has in focus: a block's own; a function's id; of a method the class it is of, where the
// overview has no block of that class. None for a part, for the rest, and for a method of a class that has a block
const focusedAs = step => {
  if (/^(unit|cls|fam):/.test(step)) return isRest(focusKey(step)) ? null : focusKey(step);
  const n = byId.get(step);
  return n?.kind === "function" ? step : n?.cls && !MAP.frames.has(`n:cls:${n.cls}`) ? `cls:${n.cls}` : null;
};
// the focus last planned: the packages of its rest, those of them that share a type with it (the most first), and the
// packages in it (`focusBase`)
let FOCUS = {rest: [], around: [], steps: new Set(), above: new Map()};
// what a shift-click on a block does to the focus, the set of its blocks whatever names it was given by. The block that is
// all of it is let go; on a block inside it the focus narrows to that block; one of the rest is added, and a package around
// some of the focus stands for those inside it
const putInFocus = key => {
  const within = (a, b) => a === b || !!FOCUS.above.get(a)?.includes(b);
  const blocks = [...focusBlocks()];
  if (blocks.length === 1 && blocks[0] === key) { V.focus.clear(); return; }
  if (blocks.some(b => within(key, b))) { V.focus = new Set([key]); return; }
  V.focus = new Set(codeInFocus());
  // a package around one block of a name is around all of them: the blocks of a name are the coarsest that go by it
  for (const name of [...V.focus]) if (blocksNamed(name).some(b => within(b, key))) V.focus.delete(name);
  V.focus.add(key);
};
const neighbours = () => FOCUS.around;
// a unit's routes: its entries, then its doors, what other units call in it
function unitRoutes(u) {
  const es = overviewEntries().filter(e => inUnit(e.id, u)).map(e => e.id), seen = new Set(es);
  const called = n => (inn.get(n.id) || []).some(e => (e.kind === "calls" || e.kind === "instantiates") && !inUnit(e.src, u));
  const doors = [...byId.values()].filter(n => has(n) && ["function", "method", "class"].includes(n.kind) && inUnit(n.id, u) && !seen.has(n.id) && called(n)).map(n => n.id).sort();
  return [...es, ...doors];
}
// a class whose own operations reach a database, the web, a model or a program (a sink, a
// repository, a client) is a door to that place, not a place where data rests: between units the
// place is drawn, not the door; the engine marks it (`door`), and a family is a door when one of
// its members is. So is a library's type whose calls reach a place (`sqlite3.Connection`); what
// crosses between units is data
const doors = new Set(TYPES.doors || []);
const isDoor = t => doors.has(t);
const isData = t => { const n = byId.get(t); return (n?.kind === "class" || n?.kind === "external") && !isDoor(t); };
// who makes each type (gives it back, builds it, changes it) and who takes it: a type crosses between
// two units when one makes it and the other takes it. In one reading of a union, by the edges that
// reading holds, as the engine reads them for the union
const typeUse = { makes: new Map((TYPES.makes || []).map(([t, by]) => [t, new Set(by)])), takes: new Map((TYPES.takes || []).map(([t, by]) => [t, new Set(by)])) };
const MAKES = new Set(["returns", "instantiates", "mutates"]), usesIn = new Map();
const usesOf = () => {
  if (!SIDE) return typeUse;
  if (!usesIn.has(SIDE)) {
    const u = {makes: new Map(), takes: new Map()};
    for (const e of D.edges) {
      const m = e.kind === "takes" ? u.takes : MAKES.has(e.kind) ? u.makes : null;
      if (!m || byId.get(e.src)?.library || byId.get(e.src)?.declared || !inReading(e, SIDE)) continue;
      if (!m.has(e.dst)) m.set(e.dst, new Set());
      m.get(e.dst).add(e.src);
    }
    usesIn.set(SIDE, u);
  }
  return usesIn.get(SIDE);
};
// where a route comes from: the command typed, the request made, the tool called
const ENTRY_PLACE = {cli: l => `$ ${l}`, make: l => `$ make ${l}`, script: l => `$ python ${l}`, notebook: l => `notebook ${l}`, route: l => l, mcp: l => `MCP ${l}`, export: (l, n) => `${n ? partOf(n) : D.root}.${l}`, prophecy: l => `prophecy ${l}`, test: l => `test ${l}`, class: (l, n) => `${n ? partOf(n) : D.root}.${l}`};
// an entry's domain is what the human hands it on the command line: it reads as its usage line,
// `$ sunspots --raw --figure --months`
// in A, an entry whose usage line B changed reads as A had it
const entryLabel = n => { const e = SIDE === "a" && DIFF?.entries[n.id] || n.entry; return ENTRY_PLACE[e.kind](e.label, n) + (e.options || []).map(o => " " + o).join(""); };
const entryPlace = id => ({id: "e:" + id, label: entryLabel(byId.get(id)), kind: "world"});
// the steps of a body that belong to its entry: the parses of the command line (`Cli::parse()`,
// `parseArgs(..)`) and the steps whose values only those parses take (the parser argparse is
// handed); and the names of what the parses give, which come from the entry
function commandLine(n) {
  const sites = (n?.sites || []).map((_, i) => siteIn(n, i)), parses = sites.map((s, i) => s.command_line && has(s) ? i : -1).filter(i => i >= 0);
  const hidden = new Set(parses), fed = new Set(parses.flatMap(i => (sites[i].gives || []).map(g => g.name)));
  const takers = name => sites.flatMap((s, i) => has(s) && (s.hands || []).some(h => h.name === name) ? [i] : []);
  sites.forEach((s, i) => { if (has(s) && !hidden.has(i) && (s.gives || []).length && s.gives.every(g => g.name && takers(g.name).length && takers(g.name).every(t => parses.includes(t)))) hidden.add(i); });
  return {hidden, fed};
}

// ---------- the disk is a tree: files fold into their directories ----------
// the files of a picture, each standing in the directory it is folded into, and how many stand in each
let dirFold = {to: new Map(), n: new Map()};
const filePath = id => id.startsWith("w:File:") ? id.slice(7) : null;
// the directories a path is in, from the top: `a/b/c.csv` -> `a/`, `a/b/`
const dirsOf = p => { const segs = p.replace(/\/$/, "").split("/"), out = []; for (let i = 1; i < segs.length; i++) out.push(segs.slice(0, i).join("/") + "/"); return out.filter(d => d !== "/"); };
// a picture with more files than a column holds folds them: each file stands in the highest
// directory that holds more than one of them and is not opened. Directories nested in one another
// that hold the same files are one class, drawn as the deepest (`artefacts/*/` when everything in
// `artefacts/` is under `*`): the class is open when any of its directories is, so opening its box
// shows what lies below it in one step, and closing it draws the box again
function foldDirs(paths) {
  const to = new Map(), n = new Map();
  if (paths.length <= 6) return {to, n};
  const counts = new Map(), holds = d => { if (!counts.has(d)) counts.set(d, paths.filter(p => p.startsWith(d)).length); return counts.get(d); };
  for (const p of paths) {
    const ds = dirsOf(p);
    let at = p;
    for (let i = 0; i < ds.length;) {
      const k = holds(ds[i]);
      let j = i; while (j + 1 < ds.length && holds(ds[j + 1]) === k) j++;
      if (ds.slice(i, j + 1).some(d => V.open.dirs.has(d))) { i = j + 1; continue; }
      if (k > 1) at = ds[j];
      break;
    }
    if (at !== p) { to.set(p, at); n.set(at, holds(at)); }
  }
  return {to, n};
}
// The members of each opened group of places (the storage quotient, `groups`: a group's id to the places it holds) once the
// disk folds files into directories (`to`: a place to the box it is drawn as, `files`: every file the fold takes, `drawn`:
// whether the picture draws a box). An opened group splits into its places, and they fold further into their directories
// (mathematics.md, "Places by the type that holds them"): a directory stands in the group where every file it folds is one
// of the group's, and beside it where it folds files of another group or of none, so that every member is a box the
// picture draws and no box stands in two groups
function foldGroups(groups, files, to, drawn) {
  const owner = new Map();
  for (const [g, ks] of groups) for (const k of ks) owner.set(k, g);
  const owners = new Map();
  for (const f of files) {
    const c = to(f);
    if (c === f) continue;
    if (!owners.has(c)) owners.set(c, new Set());
    owners.get(c).add(owner.get(f) ?? null);
  }
  const alone = (c, g) => owners.get(c)?.size === 1 && owners.get(c).has(g);
  return new Map([...groups].map(([g, ks]) => [g, new Set([...ks].map(k => [k, to(k)]).filter(([k, c]) => drawn(c) && (c === k || alone(c, g))).map(([, c]) => c))]));
}
// The places of the program on the disk are ordered by their terms: a place lies in each folder above it and in each pattern
// that holds it (`Flow::lies_in`, from the top; mathematics.md, "Paths as terms"). The order is a quotient of the places, as a
// directory is of its files, whose blocks are the folders and patterns the program touches. A place stands in the outermost
// place of its order that the picture draws and has not opened, whatever the crowd of files: closed, that place is one box
// that stands for itself and what lies in it; opened, it is a frame with the id of its box around its own place
// (`ownPlace`) and what stands in it. For the places a picture draws (`drawn`, their ids): `to`, a place to the closed
// place it stands in; `parent`, a box to the opened place whose frame holds it (an opened place's own place to its frame,
// and its frame to the frame around it); `open`, the opened places that frame what the picture draws
const LIES_IN = new Map(Object.entries((D.flow || {}).lies_in || {}));
const ownPlace = id => id + "~own";
function meetsOf(drawn) {
  const to = new Map(), parent = new Map(), open = new Set();
  const opened = q => V.open.dirs.has(filePath(q));
  // the opened places around a box, from the top, and the closed one it stands in
  const around = p => {
    const hs = (LIES_IN.get(p) || []).filter(q => q !== p && drawn.has(q)), c = hs.find(q => !opened(q));
    return {outer: c ? hs.slice(0, hs.indexOf(c)) : hs, c};
  };
  for (const p of drawn) {
    const {outer, c} = around(p);
    if (c) to.set(p, c);
    else if (outer.length) parent.set(p, outer[outer.length - 1]);
    for (const q of outer) open.add(q);
  }
  for (const q of open) {
    parent.set(ownPlace(q), q);
    const {outer} = around(q);
    if (outer.length) parent.set(q, outer[outer.length - 1]);
    else parent.delete(q);
  }
  return {to, parent, open};
}
// How a picture `C` (a plan: its places, steps, roles and finest plan) uses the places of the world: `used`, the places its
// steps take or give; `uses`, the ways each is used; `side`, where each stands, decided on the finest plan in a route
function worldUse(C) {
  const used = new Set([...C.pills.values()].flatMap(P => [...P.D.keys(), ...P.C.keys()])), uses = new Map();
  for (const P of C.pills.values()) for (const [way, m] of [["in", P.D], ["out", P.C]]) for (const k of m.keys()) {
    if (!uses.has(k)) uses.set(k, new Set());
    uses.get(k).add(way);
  }
  const side = k => sideOfRoles([C.roles.get(k)].filter(Boolean), () => { const w = C.fine ? C.fine.ways.get(k) : uses.get(k); return w?.size === 1 ? [...w][0] : "mid"; });
  return {used, uses, side};
}
// a quotient of the places keeps the side: places that stand on different sides are different classes, each standing
// where its places stand (`from X` on the left, `into X` on the right)
const WAY = {in: "from", out: "into"};
// The groups of the storage quotient of a picture `C` (mathematics.md, "Places by the type that holds them"), with how it
// uses the world (`worldUse`): a group's id to its label, the group of the plan it is of and the places it holds. In a route
// the groups are those of the finest plan, whatever is open: which places a group holds, and which way each is used, do not
// depend on which of them a zoom draws. A place used both ways that no type holds is one place, rather than a member of two
// directional quotients. The disk's order of the places (`meetsOf`) is a quotient of them as well, and the two draw one
// picture only where each block of the order lies in one group or in none: a group holds a place that lies in another place
// of the plan only where it holds the outermost of them too, so that opening a folder refines that folder alone
function storageGroups(C, {uses, side}) {
  const places = C.fine ? [...C.fine.places.values()] : [...C.places.values()], ways = C.fine ? C.fine.ways : uses;
  const files = new Set(places.map(p => p.id).filter(k => filePath(k) && ways.has(k)));
  const top = k => (LIES_IN.get(k) || []).find(q => q !== k && files.has(q)) ?? k;
  const storage = new Map();
  for (const p of places) if (p.coarse && ways.has(p.id)) {
    const disk = p.group === "w:Disk", w = ways.get(p.id);
    if (disk && w.size > 1) continue;
    const way = [...w][0], c = disk ? {...p.coarse, id: "w:Disk:" + way, label: way === "in" ? "from disk" : "into disk"} : p.coarse;
    if (!storage.has(c.id)) storage.set(c.id, {id: c.id, label: c.label, group: p.group, kids: new Set()});
    storage.get(c.id).kids.add(p.id);
  }
  for (const F of [...storage.values()]) {
    if (ways.has(F.id)) F.kids.add(F.id);
    for (const k of [...F.kids]) if (!F.kids.has(top(k))) F.kids.delete(k);
    const bySide = new Map();
    for (const k of F.kids) { const s = side(k); if (!bySide.has(s)) bySide.set(s, new Set()); bySide.get(s).add(k); }
    if (bySide.size < 2) continue;
    storage.delete(F.id);
    for (const [s, kids] of bySide) storage.set(`${F.id}~${s}`, {...F, id: `${F.id}~${s}`, kids, ...(WAY[s] ? {way: WAY[s]} : {})});
  }
  return storage;
}
// The kind of the world a place is of, the constructor sentence 1 gives it: a file, a folder and what a type keeps on the disk
// are the disk's, a command a process's, and every other place names its kind first
const WORLD_KIND = {File: "Disk", Type: "Disk", open: "Process"};
const worldKindOf = id => { const m = /^w:([^:~]+)/.exec(id); return m ? WORLD_KIND[m[1]] || m[1] : null; };
// The kinds of a picture `C` of generators, with how it uses the world (`worldUse`): the quotient of its places by their kind,
// the coarsest the world has (mathematics.md, "Places by their kind"). A quotient of the places keeps the side, so a kind
// read and a kind written are two classes, and a place the code reads and writes, which such a picture draws on both sides,
// is of both; a kind of one place is that place; and a kind whose places one place already stands for (a database, split
// by its tables) is that group. A kind's id to its label, its side and the places it holds
function kindGroups(C, {used, uses}) {
  const by = new Map(), grouped = new Set([...C.places.values()].map(p => p.group).filter(Boolean));
  for (const p of C.places.values()) {
    const kind = p.kind === "world" && used.has(p.id) ? worldKindOf(p.id) : null;
    if (!kind || (kind !== "Disk" && grouped.has("w:" + kind))) continue;
    for (const s of uses.get(p.id) || []) {
      const id = `w:~${kind}~${s}`;
      if (!by.has(id)) by.set(id, {id, label: kind, kind, side: s, group: id, kids: new Set()});
      by.get(id).kids.add(p.id);
    }
  }
  const sides = new Map();
  for (const G of by.values()) sides.set(G.kind, (sides.get(G.kind) || 0) + 1);
  return new Map([...by].filter(([, G]) => G.kids.size > 1).map(([id, G]) => [id, {...G, ...(sides.get(G.kind) > 1 && WAY[G.side] ? {way: WAY[G.side]} : {})}]));
}
// a path with a pattern in it said in words, from the file up: `{root}/*/*/OW-bestanden/*.xml` is "every *.xml in
// OW-bestanden/ in each folder two levels into {root}/". A wildcard the code writes is "each" or "every", a hole the
// code gives no name (`{}`) "an unnamed folder"; a path without either, or a bare pattern (a file known by its
// format only, `*.json`), is itself
const DEEP = ["", "", "two", "three", "four"];
function pathWords(path) {
  const dir = path.endsWith("/"), segs = path.replace(/\/$/, "").split("/");
  const wild = s => /[*?[]/.test(s), open = s => wild(s) || s === "{}";
  if (!segs.some(open) || segs.length === 1) return path;
  const chunks = [];
  for (let i = segs.length - 1; i >= 0;) {
    const s = segs[i], last = i === segs.length - 1;
    if (s === "*" || s === "{}") {
      let j = i; while (j > 0 && segs[j - 1] === s) j--;
      const k = i - j + 1, what = s === "{}" ? "an unnamed folder" : "each folder";
      chunks.push(k === 1 ? {words: what, into: false} : {words: `${what} ${DEEP[k] || k} levels into`, into: true});
      i = j - 1;
    } else if (s === "**") { chunks.push({words: "any folder at any depth", into: false}); i--; }
    else if (wild(s)) { chunks.push({words: last && !dir ? `every ${s}` : `each ${s}/`, into: false}); i--; }
    else {
      let j = i; while (j > 0 && !open(segs[j - 1])) j--;
      chunks.push({words: segs.slice(j, i + 1).join("/") + (last && !dir ? "" : "/"), into: false}); i = j - 1;
    }
  }
  const top = chunks[chunks.length - 1];
  if (top.into) top.words = top.words.replace(/ into$/, " down");
  return chunks.reduce((out, c, n) => n === 0 ? c.words : out + (chunks[n - 1].into ? " " : " in ") + c.words, "");
}
const filePlace = path => {
  const d = dirFold.to.get(path) || path, k = dirFold.n.get(d);
  return k ? {id: "w:File:" + d, label: `File(${pathWords(d)}) · ${k}`, short: `${pathWords(d)} · ${k}`, kind: "world", folded: d} : {id: "w:File:" + path, label: `File(${pathWords(path)})`, short: pathWords(path), kind: "world"};
};
// a figure made is seen where a notebook runs the cell that made it: on a notebook's route it is
// on the screen; elsewhere it rests in the figure the library holds, which only `show` puts there
const shownAs = t => t.kind === "figure" && byId.get(V.route)?.entry?.kind === "notebook" ? {...t, kind: "screen", side: "out", place: {id: "w:Screen", label: "Screen", short: "Screen", glyph: "screen"}} : t;
// a part of the world as the picture draws it now: the place the engine names, its coarser place
// until the reader splits that group, a file in the directory it is folded into
const placeGlyph = new Map();
let worldShown = new Map();
function worldPlaceOf(t, fine = false) {
  let p = t.place;
  if (!fine && worldShown.has(p.id)) p = worldShown.get(p.id);
  // a file a type keeps stays in that type's group (`Touch::holder`) until the reader splits it
  const kept = p.coarse && p.group?.startsWith("w:Type:") ? {coarse: p.coarse, group: p.group} : {};
  const q = p.file ? {...filePlace(p.file), ...kept} : {id: p.id, label: p.label, short: p.short, kind: "world", coarse: p.coarse, group: p.group};
  placeGlyph.set(q.id, p.glyph);
  return q;
}
// the route as a tree: an open step holds its own steps; a call into a family holds its members' overrides as branches
// in one reading of a union, a package or a part is there while code of it is
const heldCache = new Map();
const held = (key, test) => { const k = `${SIDE}|${key}`; if (!heldCache.has(k)) heldCache.set(k, [...byId.values()].some(n => n.kind === "module" && test(n) && has(n))); return heldCache.get(k); };
// the finest plan of a route opens every call: what the reader has open is a quotient of it, taken afterwards (`coarsen`)
let FINE = false;
// a route can unfold into more occurrences than a plan can hold (calls shared by many callers): the finest plan opens every call
// down to the depth that keeps it within a budget, and what the reader has open at any depth; a call it does not open is a
// block of its own, with what it reaches
// a test sets a small budget (`window.ATLAS_FINE_BUDGET`) to cut the plan of a small program
const FINE_BUDGET = window.ATLAS_FINE_BUDGET || 5000;
let FINE_DEPTH = Infinity, fineCount = 0, fineCut = false;
// a step beyond the cut, unfolded by itself: its body one level deep, its own calls cut in turn (`cutArrow`)
let unfoldStep = null;
const NONE = new Set();
// what has run once call `s` has: `ran`, and the conditions its callee runs
const ranAfter = (ran, s) => {
  const built = byId.get(s.to)?.kind === "class" ? s.to : null, to = built ? runsOf(built) || built : s.to;
  const more = [...reach(to, s.on || null, null, null, s.named ? insteadOf(s) : null).nodes].filter(f => CONDITIONS.has(f) && !ran.has(f));
  return more.length ? new Set([...ran, ...more]) : ran;
};
// what ran before each step of body `b` of `n`, inside the body (mathematics.md, "Who makes a path whole"): each step that ran
// earlier in the same run of it, with all it runs. A step before it in the body runs before it unless a choice holds the two in
// different arms (its arms are its call's, `Site::arms`); in a loop that holds both, any step of the loop has run before it,
// whichever stands first, since a later round runs after an earlier one. The same as `flow.rs`'s `Ix::prior`
const ranLocal = new WeakMap();
const ranInside = (n, b) => {
  if (ranLocal.has(b)) return ranLocal.get(b);
  const steps = b.items.flatMap((it, i) => (it.members ? it.members.map(m => ({s: m, it, i})) : [{s: it, it: null, i}]));
  const site = x => (x.s.site != null ? siteIn(n, x.s.site) : null);
  // the order of the calls is the body's, as its sites list them; a body that lists none runs its items in order
  const at = x => x.s.site ?? x.i;
  const armsOf = x => site(x)?.arms ?? (x.it ? x.it.arms?.[x.s.branch] || [] : []);
  const apart = (x, y) => armsOf(x).some(([c, a]) => armsOf(y).some(([d, e]) => c === d && a !== e));
  const looped = (x, y) => { const [l, m] = [site(x)?.line, site(y)?.line]; return l != null && m != null && (n?.loop_lines || []).some(([a, z]) => a <= Math.min(l, m) && Math.max(l, m) <= z); };
  const runs = steps.map(x => ranAfter(NONE, x.s)), out = new Map();
  for (const x of steps) {
    const ran = new Set();
    steps.forEach((y, j) => { if (runs[j].size && ((at(y) < at(x) && !apart(y, x)) || looped(y, x))) for (const f of runs[j]) ran.add(f); });
    out.set(x.s, ran);
  }
  ranLocal.set(b, out);
  return out;
};
// the sites of body `n` whose results the name `name` may hold where call `i` reads it, in call order (mathematics.md, "Who
// makes a path whole"): the binding nearest before it and, where that one stands in an arm the call is not in, those before
// it too, up to one that runs whenever the call does, never one in another arm of a choice the call is in; in a loop that
// holds the call, where no binding in the loop runs before it in the same round, every binding after it in the loop, which a
// later round finds. A value no name holds (`#3`) is its maker's. Null where the name may hold what no step of the body makes
// (a parameter, a value the body binds by its own code). The same as `flow.rs`'s `makers`
const makersOf = (n, i, name) => {
  const sites = n?.sites || [], gives = j => (sites[j].gives || []).some(g => g.name === name);
  if (!name || i >= sites.length) return null;
  if (name.startsWith("#")) { const j = sites.findIndex((_, j) => j !== i && gives(j)); return j < 0 ? null : [j]; }
  if ((n.binds || []).some(b => b.name === name)) return null;
  const at = sites[i].arms || [], line = sites[i].line;
  const apart = j => (sites[j].arms || []).some(([c, x]) => at.some(([d, y]) => c === d && x !== y));
  const whenever = j => (sites[j].arms || []).every(([c, x]) => at.some(([d, y]) => c === d && x === y));
  const out = new Set();
  let last = null;
  for (let j = i - 1; j >= 0; j--) if (gives(j) && !apart(j)) { out.add(j); if (whenever(j)) { last = sites[j].line; break; } }
  if (last == null) return null;
  for (const [a, z] of (n.loop_lines || []).filter(([a, z]) => a <= line && line <= z)) if (!(a <= last && last <= z)) for (let j = i + 1; j < sites.length; j++) if (gives(j) && a <= sites[j].line && sites[j].line <= z) out.add(j);
  return [...out].sort((x, y) => x - y);
};
// the sites of body `n` the value call `i` runs on may be made of: those that bind it, and those that make what each of them
// is handed, through every step; null where the body does not say which object it is. The same as `flow.rs`'s `receiver_makers`
const receiverMakers = (n, i) => {
  const site = n?.sites?.[i], h = site && !site.on_receiver && (site.hands || []).find(x => (x.fills || []).includes("receiver"));
  if (!h) return null;
  const out = new Set(), todo = [[i, h.name || ""]];
  while (todo.length) {
    const [at, name] = todo.pop(), ms = makersOf(n, at, name);
    if (!ms) return null;
    for (const j of ms) if (!out.has(j)) { out.add(j); for (const x of n.sites[j].hands || []) todo.push([j, x.name || ""]); }
  }
  return out;
};
// the set-ups that cannot have built the value step `s` of body `b` runs on: of `ran`, those that set up an object of the class
// of the method its call names and that no step the value may be made of runs. A set-up holds for a method only where the value
// it runs on may be one it built; where the body does not say which value that is, none is ruled out. The same as `Ix::off`
const offLocal = new WeakMap(), builds = new Map();
// the classes whose objects a function sets up, with all it runs
const buildsOf = g => {
  const k = `${SIDE}|${g}`;
  if (!builds.has(k)) builds.set(k, new Set([...reach(g, null).nodes].map(f => byId.get(f)).filter(c => c?.ctor).map(c => c.cls)));
  return builds.get(k);
};
const offAt = (n, b, s, ran) => {
  const m = s.site != null && byId.get(n?.sites?.[s.site]?.to), cls = m && !m.ctor && m.cls;
  if (!cls) return NONE;
  const builders = [...ran].filter(g => buildsOf(g).has(cls));
  if (!builders.length) return NONE;
  if (!offLocal.has(b)) offLocal.set(b, new Map());
  const memo = offLocal.get(b);
  if (!memo.has(s)) {
    const made = receiverMakers(n, s.site);
    memo.set(s, made && new Set(stepsIn(b).filter(x => made.has(x.site)).flatMap(x => [...ranAfter(NONE, x)])));
  }
  const by = memo.get(s);
  return by ? new Set(builders.filter(g => !by.has(g))) : NONE;
};
// what ran before step `s` of body `b`: what ran before the body, and what ran before `s` inside it, but for the set-ups that
// cannot have built the value it runs on (`offAt`)
const ranBefore = (n, b, before, s) => {
  const more = [...(ranInside(n, b).get(s) || [])].filter(f => !before.has(f));
  const ran = more.length ? new Set([...before, ...more]) : before, off = offAt(n, b, s, ran);
  return off.size ? new Set([...ran].filter(f => !off.has(f))) : ran;
};
function routeTree() {
  const closedRoutes = ids => ids.map(id => ({id, open: false, kids: [], hue: null}));
  if (V.route && !has(byId.get(V.route))) return [];
  // with no route, the boxes of the code's hierarchy, as the page looks for a symbol in them (`openTo`); the pictures of
  // the overview and the focus are the images of their fine plans (`overview`, `focus`)
  if (!V.route) {
    const unitNodes = (us, part) => us.filter(u => !SIDE || MAKEFILES.has(u) || held("u:" + u, n => inUnit(n.id, u))).map(u => { const open = V.open.units.has(u); return {id: "unit:" + u, open, kids: open ? unitKids(u, part) : [], hue: null, choice: false}; });
    const unitKids = (u, part) => { const below = u.endsWith("$") || MAKEFILES.has(u) ? [] : unitsBelow(u, part); return below.length > 1 ? unitNodes(below, part) : closedRoutes(unitRoutes(u)); };
    // a focus: the packages chosen, each opened as before, and the rest of the code on either side
    if (V.focus.size) {
      const rest = r => ({id: "unit:" + r, open: false, kids: [], hue: null, choice: false});
      return [...[...focusBlocks()].filter(u => !/^(cls|fam):/.test(u)).sort().flatMap(u => unitNodes([u], partOfUnit(u))), rest("~in"), rest("~out")];
    }
    if (multi && !V.part) return PARTS.filter(p => !SIDE || held("p:" + p.id, n => partOf(n) === p.id)).map(p => { const open = V.open.parts.has(p.id); return {id: "part:" + p.id, open, kids: open ? unitNodes(topUnits(p.id), p.id) : [], hue: null, choice: false}; });
    const part = V.part || partOf({});
    return unitNodes(topUnits(part), part);
  }
  if (!V.route) return closedRoutes(overviewEntries().map(e => e.id));
  treeInfo.clear();
  // a route run from the command line starts at what the human typed: the parse of the command
  // line belongs to the entry, and what it gives comes from the entry, until the entry is opened
  const foldable = ["cli", "script"].includes(byId.get(V.route)?.entry?.kind), folds = !FINE && foldable && !V.open.places.has("e:" + V.route);
  routeParses = false;
  // what a step runs is its body, as the engine reads it: what the call that runs it may run instead (`by.alts`, else
  // the overrides of a call by name), then its own steps, each choice's branches in a frame, each branch in its own colour
  const visit = (key, step, on, site, hue, path, fed, by = {}) => {
    const alts = by.alts ?? bodyOf(step, on).alts ?? [], before = by.before || NONE;
    treeInfo.set(key, {step, on, site, fed, path, before, named: !!by.named, alts, from: by.from, siteNo: by.siteNo, dispatch: by.dispatch});
    const n = byId.get(step), forced = V.open.steps.has(key) || V.open.functions.has(step);
    // the class a step builds: the class its call names, or the class a route starts at for its initializer door; an
    // initializer called by another (`super(text)`) builds nothing, it fills in the value its caller builds
    // an initializer that is a route of its own builds its class: its caller, beyond the plan, builds a value of it
    treeInfo.get(key).built = by.built ?? (key !== V.route && by.from === V.route && libraryClass(V.route) && isInit(step) ? V.route : key === V.route && isInit(step) ? byId.get(step).cls : undefined);
    fineCount++;
    // a step that builds a class runs its initializer (`call`); a class built from its fields runs nothing, and its
    // methods are what a route of its own starts at
    if (key !== V.route && n?.kind === "class") return {id: key, open: false, kids: [], hue, choice: false};
    const open = key === V.route || forced || (FINE && path.size < FINE_DEPTH && fineCount <= 4 * FINE_BUDGET), node = {id: key, open, kids: [], hue, choice: false};
    if (!open || !n) {
      if (FINE && n && (callees(step, on, alts).length || stepsIn(bodyOf(step, on)).length)) { node.cut = true; fineCut = true; }
      return node;
    }
    const deeper = new Set([...path, step]), body = bodyOf(step, on);
    node.choice = alts.length > 0;
    let b = 0;
    // what the call may run instead runs on the class of its key; the next method of a call that names its method
    // (`super().read()`) is named by its own class. It runs in place of the function the call reaches, as the same call:
    // that function is not on the calls that lead into it, and one the route is already inside stays closed
    for (const o of alts) {
      const [to, cls] = keyed(o), ak = `${key}|${o}`, h = (b++ % 8) + 1, info = {dispatch: key, named: !!by.named, before};
      if (path.has(to)) { treeInfo.set(ak, {step: to, on: cls, site: null, path, recursive: true, alts: [], ...info}); node.kids.push({id: ak, open: false, kids: [], hue: h, choice: false, recursive: true}); continue; }
      node.kids.push(visit(ak, to, cls, null, h, path, undefined, info));
    }
    const parse = commandLine(n);
    if (parse.hidden.size) routeParses = true;
    const entry = folds ? parse : {hidden: new Set(), fed: new Set()};
    const call = (s, h, before) => {
      if (entry.hidden.has(s.site)) return null;
      // a call to a function the route is already inside is a step of the route that stays closed: the frame it would open is the one it
      // stands in, and the border it crosses is drawn
      // building a class runs its initializer, and building it is no call of the class a route starts at
      const built = byId.get(s.to)?.kind === "class" ? s.to : null, to = built ? runsOf(built) || built : s.to;
      if (deeper.has(to) && to !== built) {
        const rk = `${key}/${s.site ?? s.to}`;
        treeInfo.set(rk, {step: to, on: s.on || null, site: s.site != null ? siteIn(n, s.site) : null, fed: entry.fed, path: deeper, before, recursive: true, named: !!s.named, alts: insteadOf(s), from: key, siteNo: s.site, built});
        return {id: rk, open: false, kids: [], hue: h, choice: false, recursive: true};
      }
      const k = visit(`${key}/${s.site ?? s.to}`, to, s.on || null, s.site != null ? siteIn(n, s.site) : null, h, deeper, entry.fed, {named: s.named, alts: insteadOf(s), from: key, siteNo: s.site, built, before});
      // in the finest plan the steps that only parse the command line are there, marked: a closed entry is their quotient
      if (FINE && foldable && parse.hidden.has(s.site)) k.parse = true;
      return k;
    };
    // what ran before each step: what ran before this one, and what ran before it in its body (`ranBefore`)
    // a choice is a frame of its own, its branches inside, each in its own colour; a choice inside an arm beside other steps
    // of it is a coproduct inside that arm, a frame in the branch it stands in (`within`), among the arm's steps in call order
    const inner = new Map();
    for (const it of body.items) if (it.members && it.within) { if (!inner.has(it.within[0])) inner.set(it.within[0], []); inner.get(it.within[0]).push(it); }
    const at = (x, i) => x.site ?? 1e9 + i;
    const first = it => Math.min(...it.members.map(at), ...(inner.get(it.choice) || []).map(first));
    // the arms each step of a branch runs in, as its call says (`Site::arms`), else as the choice's item says
    const armsIn = (it, m) => (m.site != null ? siteIn(n, m.site)?.arms : null) ?? it.arms?.[m.branch] ?? [];
    const choiceNode = (it, h, branch, arms) => {
      const parts = [...it.members.map((m, i) => [at(m, i), () => {
        const k = call(m, m.branch % 8 + 1, ranBefore(n, body, before, m));
        if (k) Object.assign(k, {branch: m.branch, arms: armsIn(it, m)});
        return k;
      }]), ...(inner.get(it.choice) || []).map(c => [first(c), () => choiceNode(c, c.within[1] % 8 + 1, c.within[1], it.arms?.[c.within[1]] || [])])];
      const kids = parts.sort((a, b) => a[0] - b[0]).map(([, k]) => k()).filter(Boolean);
      if (!kids.length) return null;
      // what decides each branch, in the branch's colour; a choice of one branch runs it only when that holds
      const branches = [...new Set(kids.map(k => k.branch))].sort((a, b) => a - b);
      const when = branches.map(b => [b % 8 + 1, (it.when || [])[b] || ""]);
      // a library decorator on a stage may name the choice it runs under (`Node::names_choice`: `option skip`): a choice of
      // the stage's own class, running the stage on the instance, never another choice that holds a call of it
      const ownStage = m => !!n.cls && byId.get(m.to)?.cls === n.cls && m.site != null && !!siteIn(n, m.site)?.on_receiver;
      const named = it.members.filter(ownStage).map(m => byId.get(m.to)?.names_choice).find(Boolean);
      return {id: `${key}~c${it.choice}`, open: true, synthetic: true, choice: true, kids, hue: h, when, by: it.by || "", paths: it.arms || [], branch, arms, ...(named ? {named} : {})};
    };
    for (const it of body.items) {
      if (!it.members) { const k = call(it, hue, ranBefore(n, body, before, it)); if (k) node.kids.push(Object.assign(k, {arms: []})); continue; }
      if (it.within) continue;
      const k = choiceNode(it, hue, undefined, []);
      if (k) node.kids.push(k);
    }
    return node;
  };
  if (!FINE) return [visit(V.route, V.route, null, null, null, new Set())];
  unfoldStep = key => {
    const i = treeInfo.get(key), kept = [FINE_DEPTH, fineCount, fineCut, routeParses];
    FINE_DEPTH = i.path.size + 1; fineCount = 0;
    try { return visit(key, i.step, i.on, i.site, null, i.path, i.fed, i); } finally { [FINE_DEPTH, fineCount, fineCut, routeParses] = kept; }
  };
  let tree;
  const unfold = depth => { FINE_DEPTH = depth; fineCount = 0; fineCut = false; treeInfo.clear(); routeParses = false; tree = [visit(V.route, V.route, null, null, null, new Set())]; };
  let depth = 1;
  for (unfold(depth); fineCut; unfold(++depth)) if (fineCount > FINE_BUDGET) { unfold(Math.max(1, depth - 1)); break; }
  return tree;
}

// the subject of a route stands as itself; other types stand in their family until it is opened
// a closed family holds its kinds: a type stands in its kind until that family is opened; a part of a type is structure of
// its owner, drawn in its frame when opened, and the values of its type stand on their own. A type of a closed library stands
// in the library's box, whatever of the library is open
const placeOfType = t => libClosed(t) ? libBox(libClosed(t)) : t === V.route || V.open.families.has(familyOf(t)) || V.open.families.has(kindOf(t)) || !folds(kindOf(t)) ? t : kindOf(t);
// the route's subject stands as itself, in no family; a type of a closed library in none
const frameOf = t => t === V.route || libClosed(t) ? undefined : [kindOf(t), t].find(f => V.open.families.has(f) && opens(f) && (f === t || folds(f)));
// the box a value stands in, by the type or family it stands in: the name that holds it where the picture tells two apart by
// it, the door whose parameter it is (the parameters of two doors are two values), the moment its maker made it. A family
// opened is a frame with the id its closed box had, for each value it stood for (#182)
const valueBox = (t, {name, door, at} = {}) => "t:" + t + (name ? "~" + name : "") + (door ? "^" + door : "") + (at ? "@" + at : "");
// open families are frames around their members, one at each moment of the data; a member stands inside the frame of its
// moment, the family itself is the frame. A value keeps its name in its box and its frame: two values of one family at one
// moment are two frames, and so are the parameters of two doors, each door called by itself. The frame has the id its
// closed box had (`valueBox`), and holds the kinds its values can be, each a box of its own (`kids`)
function familyFrames(places) {
  const frames = new Map(), nameAt = p => valueBox("", p).slice(2);
  for (const p of places.values()) {
    if (!p.type) continue;
    const f = frameOf(p.type), at = nameAt(p), id = valueBox(f, p);
    if (!f) continue;
    if (!frames.has(id)) frames.set(id, {id, fam: f, at, name: p.name, when: p.at, label: places.get(id)?.label, types: new Set()});
    frames.get(id).types.add(p.type);
  }
  for (const F of frames.values()) {
    const f = F.fam, at = F.at;
    const inFam = new Set([f, ...(members.get(f) || [])]);
    const viaOf = m => (inn.get(m) || []).find(e => e.kind === "has" && inFam.has(e.src) && e.via)?.via;
    // a kind of the family stands in it by the engine's `kind`: a subclass, or a shape of the family's rank
    const isSub = m => { if (kindOf(m) === f) return true; let cur = m; for (let i = 0; i < 10; i++) { const b = (out.get(cur) || []).find(e => e.kind === "inherits" && inFam.has(e.dst)); if (!b) return false; if (b.dst === f) return true; cur = b.dst; } return false; };
    // a frame holds the kinds its values can be: a value of one kind is that kind and what derives from it, in the fiber
    const below = (m, t) => { let cur = m; for (let i = 0; i < 10 && cur; i++) { if (cur === t) return true; cur = (out.get(cur) || []).find(e => e.kind === "inherits")?.dst; } return false; };
    const can = m => !isSub(m) || (here(m) && [...F.types].some(t => t === f || below(m, t)));
    F.kids = (members.get(f) || []).filter(m => m !== V.route && can(m)).map(m => ({id: isSub(m) ? "t:" + m + at : `t:${f}${at}/${m}`, label: isSub(m) ? (axesOf(m) ? axesOf(m) + (F.name && !F.name.startsWith("#") ? ` · ${F.name}` : "") : typeLabel(m)) : `${viaOf(m) || "·"}: ${typeLabel(m)}`, kind: "type", hue: hueOf(byId.get(m)), type: m, name: F.name, at: F.when, ...(isSub(m) ? {} : {part: true})}));
    F.kids.push(...sharedOf(f).map(e => ({id: `r:${f}:${e.via}${at}`, label: `${e.via}: ${typeLabel(e.dst)}`, kind: "ref", type: e.dst, part: true})));
    F.title = (F.label || typeLabel(f)) + (F.kids.some(k => k.kind === "type" && !k.label.includes(": ")) ? " ⊇" : "");
    F.hue = hueOf(byId.get(f));
  }
  return frames;
}
// a type picked is a set of values: the type and every type below it, a class below its base or a type below the family
// `kind` puts it in (a value of a subclass is a value of the class, a shaped array one of its rank family)
const valuesOf = id => {
  const S = new Set([id]), stack = [id];
  while (stack.length) {
    const t = stack.pop();
    for (const m of [...(inn.get(t) || []).filter(e => e.kind === "inherits").map(e => e.src), ...(members.get(t) || []).filter(m => kindOf(m) === t)]) if (!S.has(m)) { S.add(m); stack.push(m); }
  }
  return S;
};
// what a box is and what it holds: a closed family's box, and an open family's frame (`frame`), is a value of the family's
// type or of one of its kinds in the fiber, and a closed family holds its parts inside; any other box is a value of its type
const closedFamily = p => (p.kind === "type" || p.kind === "ext") && !p.inFrame && !!p.type && p.type !== V.route && opens(p.type) && !V.open.families.has(p.type);
const typesIn = p => libOfBox(p.type) ? [...(LIBRARIES?.get(libOfBox(p.type)) || [])] : p.frame || closedFamily(p) ? [p.type, ...kindsOf(p.type)].filter(here) : [p.type];
const partsIn = p => closedFamily(p) ? partsOf(p.type).filter(here) : [];
// how a picked set of values lights a box: whole where every type it is is in the set, in part where some are or where it
// holds one inside. A closed box the set cuts in two by what it is is a family to open (the filter first); what a box holds
// inside it shows without opening, as a closed step does
const lightOf = (S, p) => {
  const ts = p.type ? typesIn(p) : [];
  return ts.length && ts.every(t => S.has(t)) ? "lit" : [...ts, ...partsIn(p)].some(t => S.has(t)) ? "litpart" : null;
};
const cutBy = (S, places) => [...places].filter(p => closedFamily(p) && typesIn(p).some(t => S.has(t)) && !typesIn(p).every(t => S.has(t))).map(p => p.type);
// a shape inside its opened rank family reads as its axes, in the names its signature gives them: `batch × dim` of
// `Float[Tensor, batch {self.dim}]`, the family's frame saying the array and its rank
const axesOf = t => {
  const k = [kindOf(t), familyOf(t)].find(f => f !== t && RANKS.has(f)), m = t.match(/\[[^,\]]*,\s*(.*)\]$/);
  if (!m || !k || !V.open.families.has(k)) return null;
  const axes = m[1].trim().split(/\s+/).filter(Boolean).map(a => a.replace(/^\{(?:self\.)?(.*)\}$/, "$1"));
  return axes.length ? axes.join(" × ") : null;
};
// the rank families a picture's places stand in, closed or open: one button opens every one of them into its shapes and
// closes them again (`shapesOpen`), a quotient of the same plan in both states
const ranksIn = places => [...new Set([...places.values()].map(p => p.type && [p.type, kindOf(p.type), familyOf(p.type)].find(k => RANKS.has(k) && folds(k))).filter(Boolean))];
// the button shows where opening tells something: two families, or one with more than one shape in it
const shapesFold = ranks => ranks.length > 1 || (ranks.length === 1 && kindsOf(ranks[0]).length > 1);
const shapesOpen = (ranks, open) => { for (const k of ranks) if (open) V.open.families.add(k); else V.open.families.delete(k); };
// The values a route's receiver was built from, listed once under the route (mathematics.md, "The receiver is a channel of
// its own"): a method reads fields of its instance (`self.noise`), the constructor set each from the fields of what it was
// handed (`Set::reads`: `sigma` of `config`), and a field a choice of the route reads (`self.config.skip`) is read where
// the choice runs. Each field stands under the first step of the route that reads it; one that decides a choice a library
// decorator names (`Node::names_choice`) is marked. By the type of the value read, each with its fields:
// `[{type, steps: [{step, fields: [{name, option}]}]}]`; none where the route runs on no instance.
const receiverReads = route => {
  const n = byId.get(route), cls = n?.cls && byId.get(n.cls);
  if (!cls) return [];
  const ctor = (cls.methods || []).map(m => byId.get(`${cls.id}.${m}`)).find(m => m && isCtor(m));
  const sets = new Map((ctor?.sets || []).filter(s => s.field && s.on?.type === cls.id).map(s => [s.field, s]));
  // the values a path of fields of the instance reads: what the constructor set its first field from, and, where it set
  // the field to a value whole, that value's fields along the rest of the path
  const through = path => {
    const [first, ...rest] = path.split("."), s = sets.get(first);
    if (!s) return [];
    if (rest.length && !s.of && (s.from || []).length === 1 && byId.get(s.from[0].type)?.kind === "class") return [{on: s.from[0], field: rest.join(".")}];
    return s.reads || [];
  };
  const own = f => byId.get(f)?.cls === cls.id;
  const readOf = f => {
    const fn = byId.get(f);
    const paths = (fn?.sites || []).flatMap(s => (s.hands || []).flatMap(h => (h.through || []).filter(t => t[0] === "receiver").map(t => t[1])));
    return paths.flatMap(through);
  };
  const sites = (n.sites || []).map((s, i) => ({...s, i})).filter(s => own(s.to));
  const named = new Set();
  for (const t of n.tests || []) {
    if (t.on?.type !== cls.id) continue;
    const inChoice = sites.filter(s => (s.arms || []).some(([c]) => c === t.choice));
    const option = inChoice.some(s => byId.get(s.to)?.names_choice);
    for (const r of through(t.field)) { if (option) named.add(`${r.on.type}|${r.field}`); }
    for (const s of inChoice) s.decides = [...(s.decides || []), ...through(t.field)];
  }
  const rows = new Map();
  const seen = new Set();
  for (const s of sites) {
    for (const r of [...readOf(s.to), ...(s.decides || [])]) {
      const key = `${r.on.type}|${r.field}`;
      if (!r.on.type || byId.get(r.on.type)?.kind !== "class" || seen.has(key)) continue;
      seen.add(key);
      if (!rows.has(r.on.type)) rows.set(r.on.type, new Map());
      const steps = rows.get(r.on.type);
      if (!steps.has(s.to)) steps.set(s.to, []);
      steps.get(s.to).push({name: r.field, option: named.has(key)});
    }
  }
  return [...rows].map(([type, steps]) => ({type, steps: [...steps].map(([step, fields]) => ({step, fields}))}));
};
// a library closed is one box that says how many types it stands for, those `held` that are of it, as a folded directory says its files
const libraryPlace = (L, held) => {
  const k = new Set(held.filter(t => libraryOf(t) === L)).size;
  return {id: "t:" + libBox(L), label: `${libTitle(L)} · ${k} ${k === 1 ? "type" : "types"}`, kind: L.startsWith("~") ? "type" : "ext", hue: null, type: libBox(L), library: L};
};
const typePlace = t => {
  const n = byId.get(t), closedFam = t !== V.route && opens(t) && !V.open.families.has(t);
  // a family no type of the code's is (a rank of shaped arrays, `Float Tensor · 2D`) is of the library its members are
  return {id: "t:" + t, label: (axesOf(t) || typeLabel(t)) + (closedFam ? ` (${opensInto(t)})` : ""), kind: (n ? n.kind === "external" : t.startsWith("ext:")) ? "ext" : "type", hue: hueOf(n), type: t};
};
// a block of the code's hierarchy: a part, a package, a class with its constructor and methods, the classes of one base
const isBlock = step => /^(part|unit|cls|fam):/.test(step);
// the name of a class's block and of a base's, as the plan that holds them says it (`classBlocks`)
const BLOCK_TITLE = new Map();
// a value a constructor binds to a field that runs as a composition (`model::bound_label`): its container and the field as
// the code writes it, `Serial · self.block`
const boundLabel = n => (n.bound.container ? `${typeLabel(n.bound.container)} · ${n.bound.written}` : n.bound.written);
const stepName = id => { if (BLOCK_TITLE.has(id)) return BLOCK_TITLE.get(id); if (id.startsWith("part:")) { const p = PARTS.find(x => x.id === id.slice(5)) || {}; return `${p.id} · ${p.language}`; } if (id.startsWith("unit:")) return unitLabel(id.slice(5)); const n = byId.get(id); if (n.bound) return boundLabel(n); if (!V.route && n.entry) return entryLabel(n); if (n.kind === "class") return typeLabel(n.id) + "()"; if (n.make) return n.name; if (isCtor(n) && !n.on_class) return typeLabel(n.cls) + "()"; return n.cls ? `${typeLabel(n.cls)}.${nameOf(n)}` : nameOf(n); };
// the call names the method it runs, through a class (`Section.show(s, h)`) or through `super()`: the call's own site,
// or for what a call may run instead, the site of that call
const namesItsMethod = key => {
  const i = treeInfo.get(key), s = (i?.dispatch != null ? treeInfo.get(i.dispatch) : i)?.site;
  // a call by a method's name alone (`Site::runs`) names the method only where it runs the one by that name; the method the
  // receiver's class runs for it (its `forward`) is the receiver's
  if (s?.runs) return byId.get(i.step)?.name === s.runs;
  return !!s && (!!s.named || !!s.after);
};
// a step's name (`model::step_label`): an initializer is the call to its own class wherever it runs; any other method run on a
// class it is known to run on is that class's (`D.f`, `mathematics.md`, "Method
// resolution order"), one its call names is its own class's, a library's operation is its own name
const stepLabel = key => {
  const info = treeInfo.get(key);
  if (!info) return stepName(key);
  if (info.step.startsWith("op:")) return info.step.slice(3);
  if (info.built) return typeLabel(info.built) + "()";
  const n = byId.get(info.step);
  return info.on && !namesItsMethod(key) && n && n.cls && !n.bound && !(isCtor(n) && !n.on_class) ? `${typeLabel(info.on)}.${nameOf(n)}` : stepName(info.step);
};
// the loop a member of a composition is built in, said beside its step's name (`Node::loop_heads`, the innermost):
// `Dense × for a, b in pairwise(widths)`; a head longer than 40 characters is cut
const loopOf = key => {
  const i = treeInfo.get(key), p = i?.from != null ? byId.get(stepOf(i.from)) : null, line = i?.site?.line;
  if (!p?.bound || line == null) return "";
  const ls = (p.loop_lines || []).map(([a, z], l) => [a, z, l]).filter(([a, z]) => a <= line && line <= z), h = ls.length ? (p.loop_heads || [])[ls[ls.length - 1][2]] || "" : "";
  return h ? ` × ${h.length > 40 ? h.slice(0, 39) + "…" : h}` : "";
};
// how many functions the call at a step may run, one of them: the one it reaches, unless an interface, a protocol, a
// trait or an abstract class only declares it, and each it may run instead; 0 where it runs one function
const oneOf = key => {
  const alts = treeInfo.get(key)?.alts ?? bodyOf(stepOf(key), null).alts ?? [];
  return alts.length ? alts.length + (byId.get(stepOf(key))?.declared ? 0 : 1) : 0;
};
// what the call at a step of the route may run instead, where its call says so (a call that names its method)
const callAlts = key => (treeInfo.get(key)?.named ? treeInfo.get(key).alts : null);
const openable = key => { const s = stepOf(key), on = treeInfo.get(key)?.on; return key !== V.route && !treeInfo.get(key)?.recursive && !V.open.steps.has(key) && !V.open.functions.has(s) && !s.startsWith("op:") && byId.get(s)?.kind !== "class" && callees(s, on, callAlts(key)).length + stepsIn(bodyOf(s, on)).length > 0; };
// an exported class has no body of its own: its route starts at each public method the caller can call
const libraryClass = id => byId.get(id)?.kind === "class" && !!byId.get(id).entry;
// a door of the class a route starts at: called by the route's caller, with no order between the doors
const isDoorOf = key => !!V.route && treeInfo.get(key)?.from === V.route && libraryClass(V.route);
const momentOf = id => id.includes("@") ? id.slice(id.indexOf("@")) : "";
// what a route finds, updates and touches, read once for every plan of it
const routeContent = new Map();
// the routes drawn, and what each finds where it reads: what was there before it ran, not what it wrote itself. A place's
// shape (a directory made, a table created, a file tested) and a connection opened without a way serve the data the routes
// read or write there: at that place, whether a file or a path only a value names; of a file, in a directory; of a
// database, any table. A test whose answer only decides a choice is that choice's condition: its place is drawn by what the
// route reads or writes there, if anything
const contentOf = (anchors, seen) => {
  if (!routeContent.has(seen)) {
    const found = new Set(), updated = new Set(), content = {places: new Set(), files: new Set(), dbs: new Set()};
    for (const a of anchors) {
      const back = new Set(arrowOf(a)?.reads_back || []);
      // the route of a class is its doors, each called by the entry with no order between them: a place one of them finds
      // and changes, the route finds and changes
      const doors = byId.get(a)?.kind === "class" ? stepsIn(bodyOf(a, null)).map(s => s.to).filter(Boolean) : [];
      for (const f of [a, ...doors]) for (const p of arrowOf(f)?.updates || []) updated.add(p);
      for (const t of reach(a, null, a).touches) {
        if (t.shape || isOpen(t)) continue;
        content.places.add(t.place.id);
        if (t.place.file) content.files.add(t.place.file);
        if (t.kind.startsWith("db_")) content.dbs.add(t.kind);
        if (isIn(t) && !back.has(t.place.id)) found.add(t.place.id);
      }
    }
    const inDir = dir => [...content.files].some(f => f.startsWith(dir));
    const served = t => t.test || (t.shape || isOpen(t)) && (t.kind.startsWith("db_") ? content.dbs.has(t.kind) : content.places.has(t.place.id) || (!!t.place.file && t.place.file.endsWith("/") && inDir(t.place.file)));
    routeContent.set(seen, {found, updated, content, served});
  }
  return routeContent.get(seen);
};
// one reading's finest plan of a route: its places, its pills and frames, each value at its moments
const planBase = (tree = null) => {
// `tree`: the plan of one step beyond the cut by itself (`cutArrow`), which does not know the values of its callers
const alone = !!tree;
const places = new Map();   // id -> {id, label, kind: world | type | ext, hue, fam}
const addPlace = p => { if (!places.has(p.id)) places.set(p.id, p); return p.id; };
const worldPlace = t => worldPlaceOf(t, true);
const anchors = V.route ? [V.route] : overviewEntries().map(e => e.id);
const {found, updated, served} = contentOf(anchors, `${SIDE}|${V.route}|${V.kind}`);
// a type is a place of its own while its moments are counted; then a closed one stands in its kind.
// The kind is the type's (its base class), not the view's: the route's subject is its own
const kindKey = k => k.startsWith("t:") && places.get(k)?.type ? "t:" + (places.get(k).type === V.route ? V.route : kindOf(places.get(k).type)) : k;
// a step's morphism: its own body, or (closed) its interface and everything it touches below
const morphism = (id, own, isAnchor, opts = {}) => {
  const f = byId.get(id), dom = [], cod = [], goes = new Map();  // [placeId, reach]
  if (!f) return {dom: new Map(), cod: new Map(), goes};
  if (isAnchor && f.entry) dom.push([addPlace(entryPlace(id)), false]);
  const merge = r => { r.dom.forEach((v, k) => dom.push([k, v])); r.cod.forEach((v, k) => cod.push([k, v])); joinGoes(goes, r.goes); };
  // what the engine says the function takes and gives; the receiver is the class the call
  // says it runs on, when it says
  const a = arrowOf(f.id) || {};
  const recv = a.receiver ? opts.on || a.receiver : null;
  if (recv && byId.has(recv)) dom.push([addPlace(typePlace(recv)), false]);
  for (const x of a.takes || []) dom.push([addPlace(typePlace(x)), false]);
  for (const x of a.gives || []) cod.push([addPlace(typePlace(x)), false]);
  if (a.builds && !opts.fills) cod.push([addPlace(typePlace(opts.built || a.builds)), false]);
  // a method that changes its own class changes the value it runs on
  for (const x of a.changes || []) if (!(a.builds && x === f.cls)) cod.push([addPlace(typePlace(x === f.cls && recv ? recv : x)), false]);
  // an open step's body makes what it gives back from what its steps make; an error it hands on leaves by its border as
  // the error it is, each value by itself (#138)
  if (own && a.gives_back && !opts.leaf) for (const x of bodyOf(f.id, opts.on).made_from || []) if (!errorsOf(f.id).has(x)) dom.push([addPlace(typePlace(x)), false]);
  // a closed call into a family takes and hands on what any of its branches does, unless the call
  // says which class it runs on
  if (!own) for (const o of opts.alts ?? (opts.on ? [] : bodyOf(f.id, null).alts || [])) { const [to, cls] = keyed(o); merge(morphism(to, false, false, {at: opts.at, on: cls})); }
  // a step of a route runs the touches its own calls lead to: the functions on the calls to it, and itself
  const root = V.route || (f.entry ? f.id : null), at = opts.at && treeInfo.get(opts.at), chain = V.route && at?.path ? new Set([...at.path, f.id]) : null;
  const before = chain && at.before;
  const ownKeys = new Set(touchesIn(f, root, chain, before).map(touchKey));
  // what the step reads back of what it wrote is no input: the place is in its codomain only
  const back = new Set((own ? arrowOf(f.id)?.own_reads_back : ordersOn(f.id, opts.on).reads_back) || []);
  for (const raw of (own ? touchesIn(f, root, chain, before) : reach(f.id, opts.on, root, chain, opts.alts, before).touches)) {
    const tc = shownAs(raw);
    if (served(raw) || (isIn(raw) && !raw.shape && back.has(raw.place.id))) continue;
    go(goes, tc);
    // a figure made is on the screen: the call's that makes it, until the plan knows what holds it (`figureOf`). Each call
    // makes one, so a touch that stands for two calls in one body (`also_at`) makes two figures (#175)
    const ps = raw.kind === "figure" && tc.kind === "screen" && opts.figure ? [raw.line, ...(raw.also_at || [])].map(l => figurePlace(`${opts.figure}~${l}`, opts.label, l)) : [worldPlace(tc)];
    for (const p of ps) (isIn(tc) ? dom : cod).push([addPlace(p), !ownKeys.has(touchKey(raw))]);
  }
  const sig = arr => { const m = new Map(); for (const [p, r] of arr) m.set(p, (m.has(p) ? m.get(p) : true) && r); return m; };
  return {dom: sig(dom), cod: sig(cod), goes};
};
// a result with no place of its own (a str, a dict) goes back to the step that called it
// a value it changes in place is no result: the step's result of no type goes back beside it (`rename(board, ..)`
// returns a count). An error is no result: it leaves by the border beside it, `T + E` (#138)
const handsBack = (id, cod, errs) => {
  if (/^(part|unit|op):/.test(id) || !arrowOf(id)?.returns_value) return false;
  const a = arrowOf(id), gives = new Set([...(a.gives || []), ...(a.builds ? [a.builds] : [])]), changed = t => (a.changes || []).includes(t) && !gives.has(t);
  return ![...cod.keys()].some(p => p.startsWith("t:") && !errs?.has(p) && !changed(places.get(p)?.type));
};
// a result another step of its caller's body takes goes on to that step as a value, not back to the caller
const takenBeside = key => {
  const i = treeInfo.get(key), c = i?.from != null && treeInfo.get(i.from), n = c && byId.get(c.step);
  if (!i?.site || !n) return false;
  const names = new Set((i.site.gives || []).filter(g => g.name && !g.type).map(g => g.name));
  return names.size > 0 && (n.sites || []).some((_, j) => j !== i.siteNo && (siteIn(n, j)?.hands || []).some(h => !h.type && names.has(h.name)));
};
// a result the caller drops (`void remove(..)`, a call standing as a statement, the reader's `dropped`) goes nowhere
// A call on what a function of the code gives where its signature does not say what (`get_store().history(..)`) is a call
// no one can follow: a step of its own, whose result, of no type, goes back as a function's does. On a library's value it
// is that library's operation, whose result goes into the call around it
const unfollowed = key => {
  const i = treeInfo.get(key), s = i?.site, c = i?.from != null && byId.get(treeInfo.get(i.from)?.step);
  if (!s?.not_followed || (s.gives || []).length || !c) return false;
  const names = new Set((s.hands || []).filter(h => !h.type && h.name).map(h => h.name));
  return names.size > 0 && (c.sites || []).some(t => byId.get(t.to) && byId.get(t.to).kind !== "class" && (t.gives || []).some(g => names.has(g.name)));
};
const goesBack = (key, cod, errs) => (unfollowed(key) || handsBack(stepOf(key), cod, errs)) && !takenBeside(key) && !treeInfo.get(key)?.site?.dropped;
// a result with no place of its own that the route gives its caller beyond the plan (the route's own, a door's of the class
// the route starts at) has no step to go back to: it rests in Memory of the type the signature gives, at the route's border.
// A wire is a value contracted between its maker and its taker; at the border the taker is beyond, so it stays a place
const resultPlace = key => {
  const t = byId.get(stepOf(key))?.returns?.value || "";
  return addPlace({id: "v::" + t, label: t || "·", kind: "type", hue: hueOf(null), type: null, result: true});
};
const givesBeyond = (key, cod, errs) => handsBack(stepOf(key), cod, errs) && !treeInfo.get(key)?.site?.dropped;
// a result of no type of the code's that goes back is that one line, labelled by the name that holds it: no value beside it
const backName = (key, cod) => {
  const ns = (treeInfo.get(key)?.site?.gives || []).filter(g => g.name && !g.type).map(g => g.name);
  for (const nm of ns) cod.delete("v:" + nm);
  return ns.find(nm => !nm.startsWith("#")) || null;
};

// a figure a call makes, until the plan knows what holds it (`figureOf`); the plan numbers its figures in the order the route
// makes them
const figurePlace = (key, label, line) => ({id: "w:Screen:fig:" + key, label, short: label, kind: "world", figure: label, ...(line ? {line} : {})});
// a step of an opened route is a call: what its function takes and gives, with what the call
// hands it and gets back, each value by the name that holds it; a library's operation has only those
const stepMorphism = (key, own, isAnchor, leaf) => {
  const info = treeInfo.get(key);
  if (!info) return morphism(key, own, isAnchor);
  const {step, on, site, fed} = info, dn = new Map(), cn = new Map(), beyond = new Set(), keep = new Set(), kept = new Set(), none = new Set();
  const m = step.startsWith("op:") ? {dom: new Map(), cod: new Map(), goes: new Map()} : morphism(step, own, isAnchor, {on, alts: callAlts(key), at: key, figure: key, label: stepLabel(key), leaf, built: info.built, fills: !info.built && isInit(step)});
  // what an opened body gives back, made from what its steps make, is a value of its own, never one of its inputs
  // and what it changes of a value it was handed goes out as what its steps made of it (`other.cells.clear()`)
  // an error is a value in the codomain `T + E` (#138): what a site the reader marks `raises` gives leaves the body as an
  // error, and a site marked `fails` hands on each of its callee's errors it names ("" for no type of the code's). An opened body
  // takes the errors its steps hand on and hands each kind on at its own moment, as its call does closed, up to the route
  const errKey = t => (t ? addPlace(typePlace(t)) : addPlace({id: "v:#error", label: "·", kind: "type", hue: hueOf(null), type: null, name: "#error"}));
  const inner = own && !leaf && !step.startsWith("op:") ? errorsOf(step) : new Set(), errs = new Set(), raised = new Set();
  const made = new Set(own && !leaf && !step.startsWith("op:") ? [...(arrowOf(step)?.gives_back ? (bodyOf(step, on).made_from || []).filter(x => !inner.has(x)) : []), ...(arrowOf(step)?.changes || [])] : []);
  for (const x of made) keep.add(addPlace(typePlace(x)));
  for (const t of inner) { const k = errKey(t); m.cod.set(k, false); errs.add(k); }
  for (const e of site?.fails || []) { const k = errKey(e); m.cod.set(k, false); errs.add(k); }
  // a body with no steps hands on what its own code fails with, at its own moment
  const own_fails = own && leaf && !step.startsWith("op:") ? byId.get(step)?.fails : null;
  if (own_fails != null) { const k = errKey(own_fails); m.cod.set(k, false); errs.add(k); }
  // the route of an exported class is its doors, each called by the entry: a door runs on the caller's instance, one value
  // of the class from beyond, and takes its parameters as a route does
  const door = isDoorOf(key);
  if (door && own) { const r = arrowOf(step)?.receiver; if (r) beyond.add(addPlace(typePlace(on || r))); }
  if (!site && own && (key === V.route || door)) {
    // a route's parameters are values with their names, there from its start: `report(c: Circle, q: Square)`
    // takes `Circle · c` and `Square · q`, two values, whatever family they stand in
    const f = byId.get(step), a = arrowOf(step) || {};
    for (const p of (f?.params || []).filter(p => !p.receiver)) {
      // one of no type of the code's, which no code of the program fills, holds none
      if (!(a.takes || []).some(x => writesType(p, x))) none.add(p.name);
      for (const x of (a.takes || []).filter(x => writesType(p, x))) {
        // the parameters of two doors are two values, each door called by itself: `door` tells them apart
        const k = addPlace({...typePlace(x), id: `t:${x}~${p.name}` + (door ? "^" + key : ""), name: p.name, ...(door ? {door: key} : {})});
        if (!made.has(x)) m.dom.delete("t:" + x);
        m.dom.set(k, false); dn.set(k, p.name); beyond.add(k);
      }
    }
  }
  if (site) {
    // a value whose type ty does not know is still the value its name holds; a value no name holds
    // (`#3`, one call's result handed straight to the next) is drawn without one
    // two values of one type a call hands on are two values, each by the name that holds it
    const held = h => addPlace(h.type ? (h.name ? {...typePlace(h.type), id: `t:${h.type}~${h.name}`, name: h.name} : typePlace(h.type)) : {id: "v:" + h.name, label: h.name.startsWith("#") ? "·" : h.name, kind: "type", hue: hueOf(null), type: null, name: h.name});
    // a name the module keeps (`df` under `global df`): where no step of the body made its value, it holds what rests in
    // that place, which the body reads itself (its own touch), no value from beyond
    const body = info.from && treeInfo.get(info.from)?.step;
    const globals = new Set((byId.get(body)?.touches || []).filter(t => t.kind === "global").map(t => t.what));
    // what the call hands by no name: the instance the body runs on, or a part of it (`self.store.has(self.url)`)
    const bare = new Set();
    for (const h of site.hands || []) {
      // a value the call hands by no name (the value a method runs on, `self.cells.extend(..)`) is a value all the same, not
      // the signature's type that one of a name stands for
      // what the command line gives comes from the entry, in place of the value it is parsed into
      if (fed?.has(h.name)) { if (h.type) m.dom.delete("t:" + h.type); m.dom.set(addPlace(entryPlace(V.route)), false); continue; }
      const k = held(h); if (!m.dom.has(k)) m.dom.set(k, false); if (h.name) dn.set(k, h.name); else { keep.add(k); bare.add(k); }
      if (h.name && globals.has(h.name)) kept.add(k);
    }
    // the parse of the command line, shown where the entry is opened, reads what the human typed
    if (site.command_line && ["cli", "script"].includes(byId.get(V.route)?.entry?.kind)) m.dom.set(addPlace(entryPlace(V.route)), false);
    for (const h of site.gives || []) { const k = held(h); if (!m.cod.has(k)) m.cod.set(k, false); if (h.name) cn.set(k, h.name); }
    // a call is handed the values the names in its arguments hold: where it hands values and none of a parameter's kind,
    // the call fills that parameter from what it hands (a projection, `prefix(settings.level)`, glued into the call; a
    // value of a type no reader knows), and the parameter is no value of its own. Where it hands nothing, the
    // signature's type stands for what its arguments are
    const hs = [...dn.keys(), ...bare], handed = new Set(hs.map(kindKey));
    // the value a method runs on too, where the call names it (`settings.mode.plan()` runs on a projection of `settings`)
    const recv = !site.on_receiver && arrowOf(step)?.receiver ? [on || arrowOf(step).receiver] : [];
    if (hs.length) for (const x of [...(arrowOf(step)?.takes || []), ...recv]) { const k = "t:" + x; if (m.dom.has(k) && !made.has(x) && !handed.has(kindKey(k))) m.dom.delete(k); }
    // a parameter the call writes an argument for holds what that argument hands, or none: its signature's type stands for
    // it no more (#157)
    const formal = (byId.get(step)?.params || []).filter(p => !p.receiver);
    const written = new Set((site.args || []).flatMap(s => (s?.at != null ? [formal[s.at]?.name] : s?.name != null ? [s.name] : [])).filter(Boolean));
    for (const x of arrowOf(step)?.takes || []) {
      const ps = formal.filter(p => writesType(p, x)), k = "t:" + x;
      if (ps.length && ps.every(p => written.has(p.name)) && m.dom.has(k) && !made.has(x)) m.dom.delete(k);
    }
    // what the step changes is the value it was handed, under the same name: `read_makefile(&mut g)`. A call that gives
    // anew what it is handed says which values it changes, each under the name it was handed (`fileAll(ledger.rows)` gives
    // `ledger`): the types its arrow changes are those values, no value of their own beside them. Where the call does not
    // say, a changed type is the value of its kind the call was handed
    const changes = arrowOf(step)?.changes || [], gives = new Set(arrowOf(step)?.gives || []);
    const explicit = (site.gives || []).some(g => g.name && (site.hands || []).some(h => h.name === g.name));
    // a change of the value the call runs on, where that is a part of another (`self.left.line(..)`), is a change of that
    // other, which the call gives anew: a lens's put (#172), no value of the part's type of its own
    // and so is a change of a parameter the call fills through a part of a value it hands (`lender.lend(self.left)`, #181)
    const part = (site.hands || []).some(h => h.type && throughOf(h, "receiver")), owned = changedOnlyThrough(step, site);
    for (const x of [...changes, ...(on && changes.includes(byId.get(step)?.cls) ? [on] : [])]) {
      if (explicit || (part && x === byId.get(step)?.cls) || owned.has(x)) { if (!gives.has(x) && !cn.has("t:" + x)) m.cod.delete("t:" + x); continue; }
      const kind = kindKey(addPlace(typePlace(x))), held = [...dn.keys()].find(d => kindKey(d) === kind);
      for (const k of m.cod.keys()) if (held && kindKey(k) === kind && !cn.has(k)) cn.set(k, dn.get(held));
    }
  }
  // what the body's own code uses outside the calls that are its steps (`print(store.path)`, `if done:`, `Ok(path)`), as the
  // reader gives it: taken at the border by the names that hold them, inside the frame
  // the instance a method runs on is a use by no name and of its class (#126)
  // what a module holds (`PLANS[mode]`, `DEFAULT_SETTINGS.months`): a name of a type the function does not declare, keep as a
  // global or name as its class; a body with no steps reads it by its own code too. The function declares its parameters and
  // the names its body binds, by a step or by its own code (`Node::binds`: a literal, an expression no step makes)
  const fnode = byId.get(step), declared = declaredIn(step);
  const kept_ = new Set((fnode?.touches || []).filter(t => t.kind === "global").map(t => t.what));
  const modular = u => !!u.name && !u.name.startsWith("#") && !!u.type && !declared.has(u.name) && !kept_.has(u.name) && u.name !== idName(u.type).name;
  const uses = (!own || step.startsWith("op:") ? [] : !leaf ? (fnode?.uses || []).filter(u => u.name || u.type) : (fnode?.uses || []).filter(modular).map(u => ({...u, arms: []}))).map(u => (modular(u) ? {...u, extern: true} : u));
  // what an opened step changes of a value it was handed goes out at its border as what its steps made of it: its own arrow
  // takes the value each name it changes holds at its end (`self`, `lines`), of whatever type
  if (own && !leaf && !step.startsWith("op:")) {
    const a = arrowOf(step) || {}, fn = byId.get(step), params = fn?.params || [];
    for (const nm of a.changed || []) {
      const p = params.find(q => q.name === nm), recv = (p ? p.receiver : ["self", "this"].includes(nm)) && a.receiver ? on || a.receiver : null;
      const type = recv || (p && (a.takes || []).find(t => writesType(p, t))) || "";
      if (p || recv) uses.push({name: nm, type, arms: [], changed: true});
    }
  }
  for (const u of uses) if (u.type) addPlace({...typePlace(u.type), id: `t:${u.type}~${u.name}`, name: u.name});
  // what a site that raises gives is an error, made where the site makes it
  if (site?.raises) for (const g of site.gives || []) raised.add(addPlace(g.type ? (g.name ? {...typePlace(g.type), id: `t:${g.type}~${g.name}`, name: g.name} : typePlace(g.type)) : {id: "v:" + g.name, label: "·", kind: "type", hue: hueOf(null), type: null, name: g.name}));
  return {dom: m.dom, cod: m.cod, dn, cn, goes: m.goes, beyond, keep, kept, uses, errs, raised, none, inner: new Set([...inner].map(errKey)), made: new Set([...made].map(x => "t:" + x))};
};
// build the nested picture: frames for open steps, pills for closed ones (siblings with the same places are one pill)
const pills = new Map(), frames = new Map();  // id -> {...}
// the arms of every choice a box stands in, up to the route, each by its choice's frame (`n:STEP~cN`, as a frame of the
// body's choices is named) and the arm, as `Site::arms` numbers them: two boxes that stand in different arms of one choice
// never run in one run, also where the arm's choice is one coproduct with the choice around it and has no frame of its own
const rawOf = (parent, arms) => {
  let f = parent;
  while (f && frames.get(f)?.synthetic) f = frames.get(f).parent;
  const F = frames.get(f), out = new Map(F?.raw || []);
  for (const [c, a] of arms || []) if (F?.step) out.set(`n:${F.step}~c${c}`, a);
  return out;
};
const build = (node, parent, caller) => {
  if (node.synthetic) {
    const fid = "n:" + node.id, one = node.when.length === 1;
    // a choice one value picks the branch of (a table's entries, `Item::Choice::by`) is named by that value
    const w = one ? node.when[0][1] : "", by = node.by ? `${node.by} is ` : "";
    const title = !one ? (node.by ? `one of · ${node.by}` : "one of") : !w ? "only sometimes" : w === "otherwise" ? "only otherwise" : node.named ? `${node.named} · if ${by}${w}` : `only when ${by}${w}`;
    // what decides a choice of one branch, apart from its title: a step that is the whole choice says it after its name (`compactOf`)
    const cond = !one ? null : node.named ? node.named : !w ? "sometimes" : w === "otherwise" ? "otherwise" : `if ${by}${w}`;
    frames.set(fid, {id: fid, step: null, parent, hue: node.hue, branch: node.branch, paths: node.paths, raw: rawOf(parent, node.arms), choice: true, synthetic: true, title, whens: one ? [] : node.when.filter(w => w[1]), ...(one ? {one: true, cond} : {})});
    return node.kids.flatMap(k => build(k, fid, caller));
  }
  // in the finest plan a call without calls of its own is a pill; an open step has a frame and its own arrow
  if (node.open && (node.id === V.route || node.kids.length)) {
    const fid = "n:" + node.id, kids = [];
    frames.set(fid, {id: fid, step: node.id, parent, hue: node.hue, branch: node.branch, raw: rawOf(parent, node.arms), choice: node.choice, anchor: node.id === V.route, ...(node.parse ? {parse: true} : {}), title: (node.id === V.route ? entryTitle(node.id) : stepLabel(node.id)) + (node.choice ? ` · one of ${oneOf(node.id)}` : "")});
    const lib = libraryClass(stepOf(node.id));
    // a library class that is the route starts at its public methods; met inside a route it is a call like another, with its own arrow
    const own = (lib && node.id === V.route) || node.id.startsWith("unit:") ? {dom: new Map(), cod: new Map(), goes: new Map()} : stepMorphism(node.id, true, node.id === V.route);
    const before = pills.size, back = node.kids.flatMap(k => build(k, fid, lib && node.id === V.route ? node.id : null));
    // opened, a step keeps the lines it had closed: its own arrow stands at its frame with what the closed box took and gave, so
    // the lines that crossed the box cross the frame; a value it hands on is at the moment the closed box had it, and a result
    // with no place of its own goes on to the step that called it from there
    if (caller) own.dom.set(addPlace(entryPlace(caller)), false);
    // in the finest plan the own arrow of an opened step is its border, not a step beside its steps: a value its
    // steps take from outside crosses the frame to them, and the own arrow keeps what its own body takes and what
    // the body gives back, handed on at the step's moment
    if (node.id !== V.route && !lib) {
      const inD = new Set([...pills.values()].slice(before).flatMap(P => [...P.D.keys()]));
      for (const k of [...own.dom.keys()]) if (/^[tv]:/.test(k) && inD.has(k) && !own.keep?.has(k)) own.dom.delete(k);
    }
    const hb = !!parent && !caller && node.id !== V.route && !lib && !/^(part|unit|op):/.test(node.id) && goesBack(node.id, own.cod, own.errs);
    const said = hb ? backName(node.id, own.cod) : null;
    if ((node.id === V.route ? !lib : !!caller) && givesBeyond(node.id, own.cod, own.errs)) own.cod.set(resultPlace(node.id), false);
    // what its own code uses outside its steps is its own arrow's, however its steps are planned
    if (own.dom.size || own.cod.size || own.uses?.length || hb || (back.length && !lib && !node.id.startsWith("unit:"))) {
      const oid = "o:" + node.id, own_ = {id: oid, steps: [node.id], D: own.dom, C: own.cod, dn: own.dn, cn: own.cn, goes: own.goes, parent: fid, hue: node.hue, own: true, beyond: own.beyond, none: own.none, keep: own.keep, made: own.made, ...(own.uses?.length ? {uses: own.uses} : {}), ...(own.errs?.size ? {errs: own.errs, inner: own.inner} : {}), ...(own.raised?.size ? {raised: own.raised} : {}), ...(said ? {said} : {}), ...(node.id !== V.route && !lib ? {border: true} : {})};
      pills.set(oid, own_);
      for (const b of back) b.backTo = oid;
      if (hb) return [own_];
    }
    return [];
  }
  // a step beyond the cut stands for the image of its whole body, made as a closed step's is (`cutArrow`). A call into a
  // function the route is already inside stays closed, a step with a body that is no leaf: its morphism is a closed step's,
  // what its call hands it and gives and what its function reaches, its body drawn in the frame it stands in
  const cut = !!node.cut, own = !node.cut && !node.recursive;
  const m = cut ? cutArrow(node.id) : stepMorphism(node.id, own, false, own);
  // the places of a cut step's image are known before what it hands on is read: a result of no type goes back (#183)
  if (cut) for (const pl of m.places.values()) addPlace(pl);
  const hb = parent && !caller && goesBack(node.id, m.cod, m.errs);
  const said = hb ? backName(node.id, m.cod) : null;
  if (caller && givesBeyond(node.id, m.cod, m.errs)) m.cod.set(resultPlace(node.id), false);
  if (caller) m.dom.set(addPlace(entryPlace(caller)), false);
  // a unit stands even when nothing crosses its edge, so that it can be opened
  if (!m.dom.size && !m.cod.size && !hb && !node.id.startsWith("unit:")) return [];
  const pill = {id: "n:" + node.id, steps: [node.id], D: m.dom, C: m.cod, dn: m.dn, cn: m.cn, goes: m.goes || new Map(), parent, hue: node.hue, branch: node.branch, raw: rawOf(parent, node.arms), ...(said ? {said} : {}), ...(m.keep?.size ? {keep: m.keep} : {}), ...(m.errs?.size ? {errs: m.errs} : {}), ...(m.raised?.size ? {raised: m.raised} : {}), ...(m.kept?.size ? {kept: m.kept} : {}), ...(m.uses?.length ? {uses: m.uses} : {}), ...(node.parse ? {parse: true} : {}), ...(cut ? {cut: true, mult: m.mult, split: m.split, holds: m.holds, types: m.types, ...(m.receiver ? {receiver: m.receiver} : {}), ...(m.fold ? {fold: m.fold} : {})} : {})};
  pills.set(pill.id, pill);
  return hb ? [pill] : [];
};
for (const t of tree || routeTree()) build(t, null);
// Reading back is no exception (mathematics.md, rule 4): inside a step that reads back what it wrote, the read is of
// the place as the step's own writers left it, a value at a moment, made and taken inside the step. The place keeps
// what the step leaves there, in the codomain; closed, the value is internal to the step and draws no line
const backOf = new Map();
for (const [fid, f] of frames) if (f.step && !f.synthetic && !f.anchor) { const rb = ordersOn(stepOf(f.step), treeInfo.get(f.step)?.on).reads_back; if (rb?.length) backOf.set(fid, new Set(rb)); }
if (backOf.size) {
  const chainUp = fid => { const c = []; for (let f = fid; f; f = frames.get(f)?.parent) c.push(f); return c; };
  const writers = new Map();
  for (const P of pills.values()) for (const X of P.C.keys()) if (X.startsWith("w:")) { if (!writers.has(X)) writers.set(X, []); writers.get(X).push(P); }
  const versionOf = (X, fid) => {
    const id = `v:back:${X}~in~${fid}`;
    if (!places.has(id)) places.set(id, {id, label: `${places.get(X)?.label || X} · in ${frames.get(fid).title}`, kind: "type", hue: hueOf(null), type: null, at: fid + "/~back", stands: X});
    return id;
  };
  for (const P of pills.values()) for (const X of [...P.D.keys()].filter(k => k.startsWith("w:"))) {
    const ws = (writers.get(X) || []).filter(Q => Q !== P);
    const S = chainUp(P.parent).find(fid => backOf.get(fid)?.has(X) && ws.some(Q => chainUp(Q.parent).includes(fid)));
    if (!S) continue;
    const v = versionOf(X, S), r = P.D.get(X);
    P.D.delete(X); P.D.set(v, r);
    if (P.mult?.D.has(X)) { P.mult.D.set(v, P.mult.D.get(X)); P.mult.D.delete(X); }
    for (const Q of ws) if (chainUp(Q.parent).includes(S) && !Q.C.has(v)) { Q.C.set(v, Q.C.get(X)); if (Q.mult?.C.has(X)) Q.mult.C.set(v, Q.mult.C.get(X)); }
  }
}
// a type a step takes and hands on is two moments of the data, not one box: memory is versioned in
// call order (a step that hands on T makes a new T, later steps take the latest). The overview has no
// order between its routes and so no moments: a type is the joint itself, one box that what makes it
// and what takes it share, whatever is open. Zoom does not touch the moments: an opened family opens
// at each of them
const isMem = k => k.startsWith("v:") || k.startsWith("t:");
// a place as a step's own writers left it, read back inside that step: its moment is inside the step, fixed where it was made
const inside = k => k.startsWith("v:back:");
const version = (k, v) => { if (!places.has(v)) places.set(v, {...places.get(k), id: v}); return v; };
// the arms of a choice make one value, at the choice's moment, the value it hands on past it: a choice in a body is a frame
// of its own; a step that is itself a choice (a call into a family, which runs one of the overrides) makes it at a moment inside the step, and hands on a value
// of its own at the step's moment
const choiceMoment = fid => (frames.get(fid).synthetic ? fid : fid + "|");
// the arm of a choice in a body a step stands in, and the step's own moment: an opened step's arrow hands on at the moment
// the closed step did, so opening it moves no value to another moment. The arms of a step that is a choice are what its
// call may run instead; the steps of its own body are in no arm
const armOf = P => {
  const F = P.own ? frames.get(P.parent) : P, c = frames.get(F?.parent);
  return c?.choice && (c.synthetic || treeInfo.get(F.step ?? F.steps?.[0])?.dispatch === c.step) ? {choice: F.parent, branch: F.branch} : null;
};
const ownMoment = P => (P.own ? P.parent : P.id);
// a value of a choice in a body is the choice's where it goes on past the choice and two of its arms make it, or where one
// arm makes anew a value the body named before, which the other arms keep (`if ..: series.push(..)`); a value one arm makes,
// or one each arm makes and uses itself, is its maker's
let armsMaking = null;
// the arms of a coproduct make one value however its variants differ: `Node::Bron(..)` in one arm, `Node::Begrip(..)` in the other
const valueOfArm = (c, k, names) => { const t = places.get(k)?.type, sum = t && SUM_OF.get(t); const nm = (names && names.get(k)) || ""; return `${c}|${sum ? "t:" + sum : kindKey(k)}|${nm.startsWith("#") ? "" : nm}`; };
const chainOf = P => planChain(P.parent);
// the choices of its body a box stands in, the innermost first, each with the branch of it the box stands in: a choice inside
// an arm stands in that arm as a step of it does, so what it makes is made in the arm
const levels = P => {
  const out = [];
  for (let F = P.own ? frames.get(P.parent) : P; F && frames.get(F.parent)?.synthetic; F = frames.get(F.parent)) out.push({choice: F.parent, branch: F.branch});
  return out;
};
// two boxes never run in one run where they stand in different arms of one choice
const apartArms = (x, y) => [...x].some(([c, a]) => y.has(c) && y.get(c) !== a);
// the frame of the body a choice is in
const bodyOfChoice = c => { let h = frames.get(c).parent; while (h && frames.get(h)?.synthetic) h = frames.get(h).parent; return h; };
const armsOf = () => {
  if (armsMaking) return armsMaking;
  armsMaking = new Map();
  const order = [...pills.values()], last = new Map();
  order.forEach((Q, i) => { for (const l of levels(Q)) last.set(l.choice, i); });
  const making = v => { if (!armsMaking.has(v)) armsMaking.set(v, {arms: new Set(), on: false, last: new Map()}); return armsMaking.get(v); };
  order.forEach(Q => {
    for (const l of levels(Q)) for (const x of Q.C.keys()) if (isMem(x)) {
      const m = making(valueOfArm(l.choice, x, Q.cn));
      m.arms.add(l.branch);
      m.last.set(l.branch, Q);
    }
  });
  // an arm that binds a name by the body's own code makes its value as an arm whose step gives it does (`Node::binds`, #158):
  // `let out = match f { "csv" => String::from(..), _ => format!(..) }`. A choice whose arms run no step has no frame: what
  // they bind is the body's own. The binding stands in each branch whose arms it runs in, and in an arm that runs no step in
  // an arm of its own
  const named = (t, nm) => (t ? addPlace({...typePlace(t), id: `t:${t}~${nm}`, name: nm}) : "v:" + nm);
  const along = (p, q) => p.every((x, i) => i >= q.length || (x[0] === q[i][0] && x[1] === q[i][1]));
  for (const [fid, F] of frames) if (F.step && !F.synthetic) for (const b of byId.get(stepOf(F.step))?.binds || []) {
    const R = b.arms || [], k = named(b.type, b.name);
    R.forEach(([c], depth) => {
      const cid = `${fid}~c${c}`, C = frames.get(cid);
      if (!C?.synthetic) return;
      const m = making(valueOfArm(cid, k, new Map([[k, b.name]]))), ins = (C.paths || []).flatMap((p, i) => (along(p, R) ? [i] : []));
      if (ins.length) for (const i of ins) m.arms.add(i);
      else m.arms.add("arm:" + R.slice(depth).map(x => x.join(":")).join("/"));
    });
  }
  // what a step after the choice, in the body that holds it and in no other arm of a choice around it, takes of it
  order.forEach((Q, i) => {
    const ch = chainOf(Q);
    for (const [c, j] of last) if (i > j && !ch.includes(c) && ch.includes(bodyOfChoice(c)) && !apartArms(armsAbove(Q), frames.get(c).raw || new Map())) for (const x of Q.D.keys()) armsMaking.get(valueOfArm(c, x, Q.dn)) && (armsMaking.get(valueOfArm(c, x, Q.dn)).on = true);
  });
  // and what the body's own code uses of it outside the choice (`fs::write(&path, out)` after the `match`)
  for (const Q of order) if (Q.own) for (const u of Q.uses || []) if (u.name) for (const c of last.keys()) {
    const h = bodyOfChoice(c), at = new Map([...armsAbove(Q), ...(u.arms || []).map(([x, b]) => [`${h}~c${x}`, b])]);
    if (h !== Q.parent || (u.arms || []).some(([x]) => `${h}~c${x}` === c) || apartArms(at, frames.get(c).raw || new Map())) continue;
    const k = named(u.type, u.name), m = armsMaking.get(valueOfArm(c, k, new Map([[k, u.name]])));
    if (m) m.on = true;
  }
  return armsMaking;
};
// the moment of what `P` makes of `k`: its own, or that of the choice it goes on past. Of what one arm makes of a value,
// the last is what it hands on past the choice, where two arms make it or it is made anew of a value named before the choice
// and kept by the other arms (`kept`, asked of each choice); a choice inside an arm is a maker in it, so what it hands on goes
// on past the choice around it by the same rule
const madeAt = (P, k, kept) => {
  const a = armOf(P);
  if (!a) return ownMoment(P);
  if (!frames.get(a.choice).synthetic) return choiceMoment(a.choice);
  const ls = levels(P);
  // an error an arm hands on or raises goes past the choices, whichever step of the arm fails or builds it: the errors of a
  // choice are one value. One a step's border hands on that its call does not (`rates::fetch(..)` handed, as the `Result` it
  // gives, to a step of the arm) stays the step's
  const key = P.own ? frames.get(P.parent)?.step : P.steps[0];
  if ((P.errs?.has(k) && treeInfo.get(key)?.site?.fails?.length) || P.raised?.has(k)) return choiceMoment(ls[ls.length - 1].choice);
  let at = null;
  for (const l of ls) {
    const m = armsOf().get(valueOfArm(l.choice, k, P.cn)), q = m?.last.get(l.branch);
    if (kept(l.choice) || (m && m.on && m.arms.size > 1 && (q === P || (!!at && !!q && chainOf(q).includes(at))))) at = l.choice;
  }
  return at ? choiceMoment(at) : ownMoment(P);
};
// in A, a value B makes by another step (`remade`) is one value: it stands at the moment of the step that makes it in B
const remadeAt = at => {
  const m = SIDE === "a" ? at.match(/^n:(.*)\/(\d+)$/) : null, to = m ? DIFF.remade[stepOf(m[1])]?.[m[2]] : null;
  return to == null ? at : `n:${m[1]}/${to}`;
};
// the values made so far, each in the scope of the step whose body made it: a name holds a value in that step and the steps
// inside it, and a step's own arrow hands on in the scope of its caller. A choice is no scope; its branches' values go on
const planChain = fid => { const c = []; for (let f = fid; f; f = frames.get(f)?.parent) c.unshift(f); return c; };
const latest = new Map(), madeIn = new Map(), armKey = new Map(), armValues = new Map();
const scopeOf = P => {
  // what a door of a class hands on goes back to the caller beyond the plan: the other doors, which have no order, do not take it
  if (isDoorOf(P.own ? frames.get(P.parent)?.step : P.steps[0])) return "door:" + P.id;
  let f = P.own ? frames.get(P.parent)?.parent : P.parent; while (f && frames.get(f)?.synthetic) f = frames.get(f).parent; return f || null;
};
// the arms of the choices in a body a step stands in: what one arm makes, no step of another arm of that choice takes
const armsAbove = P => new Map((P.own ? frames.get(P.parent) : P)?.raw || []);
// a name holds `NONE` where its call fills its parameter with no value of the plan, and a parameter more than one value fills
// holds the others beside the first (`also`)
const NONE = "∅";
const latestSet = (key, v, P, scope = scopeOf(P), param = false, also = []) => { if (!latest.has(key)) latest.set(key, []); latest.get(key).push({v, scope, arms: armsAbove(P), param, also}); };
const latestEntry = (key, P, inner = false, arms = null) => {
  const es = latest.get(key); if (!es) return null;
  const here = new Set(planChain(P.parent)), mine = arms || armsAbove(P);
  const apart = e => [...e.arms].some(([c, b]) => mine.has(c) && mine.get(c) !== b);
  // what the call hands an opened step crosses its frame from outside: at the frame's own arrow, neither a parameter nor a
  // value the body makes is what its call hands it, but for what the body gives back (`inner`)
  const outside = e => !inner && P.own && P.parent === e.scope;
  for (let i = es.length - 1; i >= 0; i--) if ((!es[i].scope || here.has(es[i].scope)) && !apart(es[i]) && !outside(es[i])) return es[i];
  return null;
};
const latestGet = (key, P, inner = false, arms = null) => { const e = latestEntry(key, P, inner, arms); return e && e.v !== NONE ? e.v : null; };
// whether the name a step takes `k` by holds no value here, and the other values that name holds beside `v`
const holdsNone = (P, k, nm = (P.dn && P.dn.get(k)) || "", within = false) => !!nm && latestEntry(kindKey(k) + "|" + nm, P, within)?.v === NONE;
const alsoOf = (P, k, nm, within, v) => {
  const e = v ? latestEntry(kindKey(k) + "|" + nm, P, within) : null, also = e && e.v === v ? e.also : [];
  const later = within || !v ? [] : laterRounds(P, k, nm).filter(w => w !== v && !also.includes(w));
  return later.length ? [...also, ...later] : also;
};
// in a loop a later round runs after every call of the round before (mathematics.md, "Who makes a path whole"): a call the loop
// runs is handed, by a name, also what a binding of that name after it in the loop made in the round before (`makersOf`), at
// that binding's moment (#354)
const madeBy = new Map();
const laterRounds = (P, k, nm) => {
  if (!nm || nm.startsWith("#")) return [];
  const info = treeInfo.get(P.own ? frames.get(P.parent)?.step : P.steps[0]), from = info?.from && treeInfo.get(info.from);
  if (info?.siteNo == null || !from) return [];
  const later = (makersOf(byId.get(from.step), info.siteNo, nm) || []).filter(j => j > info.siteNo);
  return later.flatMap(j => (madeBy.get(`${info.from}/${j}`) || []).filter(m => m.kind === kindKey(k) && m.name === nm).map(m => version(m.k, m.v)));
};
// what the call hands a step and what the function says it takes are one value when they are of one
// kind and at most one of them has a name: the value by the name and the type the call gives it.
// Two values of a kind with names of their own are two values
const oneOfKind = (m, names, keep) => {
  const out = new Map(), unnamed = new Map(), named = new Map();
  const has = k => !!names?.get(k);
  m.forEach((r, k) => {
    const kind = kindKey(k);
    // one name holds one value: what the arrow changes and what the call gives back under the name it was handed are one
    if (has(k)) { if ([...out.keys()].some(o => kindKey(o) === kind && names.get(o) === names.get(k))) return; if (!named.has(kind)) named.set(kind, k); out.set(k, r); return; }
    const prev = unnamed.get(kind);
    if (!prev) { unnamed.set(kind, k); out.set(k, r); return; }
    if (places.get(prev)?.type === kindOf(places.get(prev)?.type) && places.get(k)?.type !== places.get(prev)?.type) { out.delete(prev); unnamed.set(kind, k); out.set(k, r); }
  });
  for (const [kind, k] of unnamed) if (named.has(kind) && !keep?.has(k)) out.delete(k);
  return out;
};
for (const P of pills.values()) if (!P.steps[0].startsWith("unit:") && !P.cut) { P.D = oneOfKind(P.D, P.dn, P.keep); P.C = oneOfKind(P.C, P.cn); }
// what each step makes under a name and at which moment, read before any step takes it: a call in a loop takes what a later
// step of the loop makes (`laterRounds`). A step in an arm makes it at a moment its choice decides, which is left to the arm
for (const P of pills.values()) if (!P.steps[0].startsWith("unit:") && !armOf(P)) {
  const key = P.own ? frames.get(P.parent)?.step : P.steps[0], made = [];
  for (const k of P.C.keys()) { const nm = P.cn?.get(k); if (isMem(k) && !inside(k) && nm && !nm.startsWith("#")) made.push({k, kind: kindKey(k), name: nm, v: `${k}@${remadeAt(ownMoment(P))}`}); }
  if (key && made.length) madeBy.set(key, [...(madeBy.get(key) || []), ...made]);
}
// planned by itself, a step does not know its caller's values: a value it takes by a name its body did not make is the
// caller's value of that name where the caller has one, else the latest of its kind the body made (`X ~y?`)
const condOf = (k, nm) => { const id = k + "?"; if (!places.has(id)) places.set(id, {...places.get(k), id, name: nm, cond: true}); return id; };
// a route's parameters are there from its start: a step handed one by its name takes it, unless the body named
// another value so first
// a door's parameters are there from the door's start, for the steps inside it
for (const P of pills.values()) for (const k of P.beyond || []) if (P.dn.get(k)) latestSet(kindKey(k) + "|" + P.dn.get(k), k, P, P.own ? P.parent : scopeOf(P));
// a parameter of no type of the code's of a route or a door, which no code of the program fills, holds none
for (const P of pills.values()) for (const nm of P.none || []) latestSet("v:" + nm + "|" + nm, NONE, P, P.own ? P.parent : scopeOf(P), true);
// An override in a dispatch runs on the value its call runs on and takes what its call hands (mathematics.md, "Behavioural
// subtyping"): what its own signature takes of no name is the value the dispatch takes in its place. The receiver is the
// dispatch's of its kind; a parameter is the one the dispatch takes at its position, by the name the dispatch's own
// signature gives it, else the one of its kind
// the value a step takes for what it is handed by a name, else as the latest of its kind; false where it takes none
// `within`: at an opened step's own arrow, a value its body made (what it gives back), not one its call hands it
const bound = (P, k, nm = (P.dn && P.dn.get(k)) || "", within = false) => {
  const pl = places.get(k);
  // what a cut step takes by a name its body did not make: the value of that name here, else one the body made, inside it
  // (`k` is that value's own key and a `?`: a value of no type of the code's has its kind in the key, not in its type)
  if (pl?.cond) { const v = latestGet(kindKey(k.slice(0, -1)) + "|" + pl.name, P, within); return v || (alone ? null : false); }
  if (!isMem(k) || P.beyond?.has(k) || inside(k)) return null;
  // a parameter its call fills with no value holds none (#157)
  if (holdsNone(P, k, nm, within)) return false;
  // a name that holds a sum holds the sum, whichever variant the reader narrows it to
  const sum = nm && pl?.type && SUM_OF.get(pl.type), v = latestGet(kindKey(k) + "|" + nm, P, within) || (sum && latestGet("t:" + kindOf(sum) + "|" + nm, P, within));
  if (!v && P.kept?.has(k)) return false;
  const any = v ? null : latestGet(kindKey(k) + "|", P, within);
  // a step inside a step planned by itself takes by a name no step of its body made and no value of its kind the body
  // made: what the caller holds by that name, or what the body made of it beyond what the plan follows, a projection; no
  // value from beyond the route (#159)
  const inner = alone && P.id !== "n:" + tree[0].id && P.id !== "o:" + tree[0].id;
  if (v || any || !nm || nm.startsWith("#")) return v || ((any || inner) && alone && nm && !nm.startsWith("#") ? condOf(k, nm) : any);
  // a name no step of the route makes and nothing in scope holds is no value from beyond the route: the body that names it
  // binds it in a way the plan does not follow (a loop's or a closure's name, an arm's binding, a projection a call fills a
  // parameter with). It is a value of that body, in its frame, made there by no step (#159)
  // what a call hands is named in the body that makes the call: an opened step's own arrow is handed it by its caller's
  let f = P.own ? frames.get(P.parent)?.parent : P.parent;
  while (f && frames.get(f)?.synthetic) f = frames.get(f).parent;
  const declared = !!f && !frames.get(f)?.anchor && (byId.get(stepOf(frames.get(f).step))?.params || []).some(p => p.name === nm);
  // a name the body binds by its own code, no step of it (`items = []`, `mask = x > 0`), holds the value the body made there, in
  // its frame, also the route's and also in a step planned by itself (#237); a literal of no type of the code's is no value. A
  // parameter the body also binds anew (`x = x * mask`) is, in a step planned by itself, what its caller hands it: the
  // caller's to say, as it is with the step open
  if (f && ownBound(stepOf(frames.get(f).step)).has(nm) && !(alone && inner && declared)) return k.startsWith("t:") ? bodyMade(k, f, nm) : false;
  // a name the body's own function does not declare (a module's constant) is what the module holds: from beyond, as before,
  // also in a step planned by itself, whose caller does not hold it either (#183)
  if (alone) return inner && declared ? condOf(k, nm) : null;
  if (!declared) return null;
  return bodyMade(k, f, nm);
};
// the value of `k`'s kind the body of frame `f` holds by the name `nm`, made there by no step. It is made where the body
// binds the name: in the body's frame, or in the innermost choice whose arm binds it (`except E as error:`)
const bodyMade = (k, f, nm) => {
  const b = version(k, `${k}@${f}/~${nm}`), arms = (byId.get(stepOf(frames.get(f)?.step ?? ""))?.binds || []).find(x => x.name === nm)?.arms || [];
  const within = arms.map(([c]) => `${f}~c${c}`).filter(c => frames.has(c)).sort((x, y) => planChain(y).length - planChain(x).length);
  Object.assign(places.get(b), {at: `${f}/~${nm}`, bound: within[0] || f});
  return b;
};
// a name a body binds by its own code, outside its choices, holds the value the body made there, in its frame, for every
// step after the binding until a step makes it anew: in an arm, in a loop and straight on alike, so a change in one arm
// makes anew a value named before the choice (#366). A parameter the body binds anew is what its call hands it (#237). The
// value is made where a step first reads it
for (const [fid, F] of frames) if (F.step && !F.synthetic) {
  const id = stepOf(F.step), params = new Set((byId.get(id)?.params || []).map(p => p.name));
  for (const b of byId.get(id)?.binds || []) if (b.type && !b.arms?.length && !params.has(b.name)) {
    const key = "t:" + (b.type === V.route ? V.route : kindOf(b.type)) + "|" + b.name;
    if (!latest.has(key)) latest.set(key, []);
    latest.get(key).push({get v() { return bodyMade(addPlace({...typePlace(b.type), id: `t:${b.type}~${b.name}`, name: b.name}), fid, b.name); }, scope: fid, arms: new Map(), param: false, also: []});
  }
}
// the value of `k`'s kind made before the choice of one arm that made `v` in its arm, inside the frame of the own arrow `P`
const passedOn = (P, k, v) => {
  const e = (latest.get(kindKey(k) + "|") || []).find(x => x.v === v), at = places.get(v)?.at;
  const c = e && [...e.arms.keys()].find(c => frames.get(c)?.one && at !== c && planChain(c).includes(P.parent));
  if (!c) return null;
  const w = latestGet(kindKey(k) + "|", P, true, new Map([[c, -1]])), wat = places.get(w)?.at, f = P.parent;
  return w && w !== v && wat && (wat.startsWith(f + "/") || wat.startsWith(f + "|") || wat.startsWith(f + "~c")) ? w : null;
};
const viaDispatch = (P, k) => {
  const key = P.own ? frames.get(P.parent)?.step : P.steps[0], d = key && treeInfo.get(key)?.dispatch, Own = d && pills.get("o:" + d);
  if (!Own || !isMem(k) || P.dn?.get(k) || P.keep?.has(k) || !places.get(k)?.type) return null;
  const takes = [...Own.D.keys()].filter(isMem).map(x => { const b = bound(Own, x); return b === false ? null : b || x; }).filter(Boolean);
  const t = places.get(k).type, mine = byId.get(stepOf(key)), theirs = byId.get(stepOf(d));
  const args = n => (n?.params || []).filter(p => !p.receiver);
  // an override runs on the class of its key where that is known
  const i = t === (treeInfo.get(key)?.on || arrowOf(stepOf(key))?.receiver) ? -1 : args(mine).findIndex(p => writesType(p, t));
  // the override's parameter holds what the dispatch's parameter at that position holds, whatever the override's signature
  // names it, and none where that holds none (#157)
  const p = i >= 0 && args(theirs)[i];
  if (p?.name) {
    const x = (arrowOf(theirs.id)?.takes || []).find(x => writesType(p, x)), held = latestEntry((x ? "t:" + (x === V.route ? V.route : kindOf(x)) : "v:" + p.name) + "|" + p.name, Own, true);
    if (held) return held.v === NONE ? false : held.v;
  }
  const by = p?.name, named = by && takes.find(v => places.get(v)?.name === by);
  const recv = i < 0 && (treeInfo.get(d)?.on || arrowOf(stepOf(d))?.receiver), on = recv && takes.find(v => places.get(v)?.type === recv);
  return named || on || takes.find(v => kindKey(v) === kindKey(k)) || null;
};
// Inside an opened step a parameter holds the value its call hands it (#127): each value goes to the parameters its
// argument fills, as the call writes it (`fills`, #157), whatever its type. Inside a method, its receiver is the latest of
// its kind until the body makes another. A method called on a part of a value (`self.left.line(..)`) runs on that value, the
// projection glued into the call (#121); `receiverPart` keeps the fields of it the call reads (`left`, #172). A parameter
// filled through a projection is that projection: `paramPart` keeps, by the frame and the parameter's name, the value it holds
// and the fields of it the call reads (`other` of `self.left.lend(self.right)` is the board through `right`, #173)
const entered = new Set(), receiverAt = new Map(), receiverAlso = new Map(), receiverPart = new Map(), paramPart = new Map();
const sameValue = (a, b) => !!a && !!b && (originOf.get(a) || a) === (originOf.get(b) || b);
// the part of the value `v` that what the body of frame `c` hands by `h` is: the part the instance it runs on is, where `h`
// is that instance, or the part a parameter of it holds, where `h` is that parameter and still holds the value
const partIn = (c, h, v) => {
  const f = frames.get(c), self = f?.step && (byId.get(stepOf(f.step))?.params || []).find(p => p.receiver)?.name;
  if ((!h.name || h.name === self) && sameValue(receiverAt.get(c), v)) return receiverPart.get(c) || "";
  const p = h.name && paramPart.get(c)?.get(h.name);
  return p && sameValue(p.v, v) ? p.part : "";
};
const enter = fid => {
  if (!fid || entered.has(fid)) return;
  entered.add(fid);
  const f = frames.get(fid), info = f && !f.synthetic && !f.anchor && f.step && treeInfo.get(f.step), Own = info && pills.get("o:" + f.step);
  if (!info || !Own || stepOf(f.step).startsWith("op:")) return;
  const fn = byId.get(stepOf(f.step)), recv = arrowOf(stepOf(f.step))?.receiver;
  if (info.site) handTo(fid, f, info, Own, fn, recv);
  if (recv && !info.built && !receiverAt.has(fid)) {
    const [rv, part] = runsOn(f.step, f.parent, info, recv);
    if (rv) { receiverAt.set(fid, rv); if (part) receiverPart.set(fid, part); }
  }
  // it is a value of the class the method is written in too: inside the body the latest of that kind, and the value its name
  // holds (`self`), whichever subclass it is (`Source.read` run on a `Trimmed` by `super().read()`)
  const rv = receiverAt.get(fid), self = (fn?.params || []).find(p => p.receiver)?.name;
  if (rv) { const k = "t:" + kindOf(recv), also = receiverAlso.get(fid) || []; latestSet(k + "|", rv, Own, fid, true, also); if (self) latestSet(k + "|" + self, rv, Own, fid, true, also); }
};
// The instance the step `key` in frame `parent` runs on, where its call does not hand it by a name (`handTo`), and the part of
// it the call reads: the one the body its call is made in runs on (`self.f()`, `super().f()`, `Base.f(self)`), the one a call
// into a family runs on for the override it runs, and at a door of a class the caller's. A step planned by itself runs on its
// caller's instance as a door does: one value from beyond, the one its call hands for it or else one of the class it runs on,
// which its body names by its receiver whichever class a call it makes on it resolves to. A step beyond the cut runs on the
// same instance its body would run on opened: its arrow's receiver (`cutArrow`) is bound by this function as an opened frame's is
const runsOn = (key, parent, info, recv) => {
  const c = bodyFrame(parent), root = alone && !c, h = root && (info.site?.hands || []).find(x => x.type && (x.fills || []).includes("receiver"));
  const beyond = h ? `t:${h.type}` + (h.name ? `~${h.name}` : "") : "t:" + (info.on || recv);
  if (root) return [places.has(beyond) ? beyond : null, ""];
  if (info.dispatch) return [receiverAt.get("n:" + info.dispatch), receiverPart.get("n:" + info.dispatch) || ""];
  if (info.site?.on_receiver) return [receiverAt.get(c), receiverPart.get(c) || ""];
  return [isDoorOf(key) && places.has(beyond) ? beyond : null, ""];
};
// the instance box `P` runs on, where `k` is the value its arrow takes for it: an opened step's own arrow runs on what its
// frame runs on, a step beyond the cut and a leaf on what their call runs on here (`runsOn`). The receiver of every arrow,
// opened, cut or a leaf, is the one instance, whichever class the method that takes it is written in
const receiverOf = (P, k) => {
  const key = P.own ? frames.get(P.parent)?.step : P.steps[0], info = key && treeInfo.get(key), recv = info && arrowOf(stepOf(key))?.receiver;
  if (!recv || info.built || P.made?.has(k) || k !== (P.cut ? P.receiver : "t:" + (info.on || recv))) return null;
  if (P.own) enter(P.parent);
  const v = P.own ? receiverAt.get(P.parent) : runsOn(key, P.parent, info, recv)[0];
  return v ? nowOf(v, P) : null;
};
// the value `v` is at box `P`: what a step before it in its scope made of `v` anew (a method that changes the instance it runs
// on), else `v`. At an opened step's own arrow, what its call hands it, before its own steps
const nowOf = (v, P) => {
  const es = latest.get(kindKey(v) + "|") || [], here = new Set(planChain(P.parent)), mine = armsAbove(P);
  for (let i = es.length - 1; i >= 0; i--) {
    const e = es[i];
    if ((e.scope && !here.has(e.scope)) || (P.own && e.scope === P.parent) || [...e.arms].some(([c, b]) => mine.has(c) && mine.get(c) !== b)) continue;
    if (e.v !== NONE && sameValue(e.v, v)) return e.v;
  }
  return v;
};
// the frame of the body a frame's call is made in, through the choices between them
const bodyFrame = fid => { let c = fid; while (c && frames.get(c)?.synthetic) c = frames.get(c).parent; return c; };
const callerOf = fid => bodyFrame(frames.get(fid)?.parent);
// what a call hands a step's parameters: each value fills the parameters its argument is written for (`Site::args`,
// `Held::fills`): the value the call runs on (`receiver`), the parameter at a place after it (`{at: n}`), the parameter of a
// name (`{name: k}`); a spread fills each parameter from its place on, a spread of names each one the call writes no
// argument for. A parameter holds every value that fills it (`f(a.x + b.y)`), and none where the call writes an argument
// for it that hands no value (a literal, a constant) or writes none (it holds its default)
const handTo = (fid, f, info, Own, fn, recv) => {
  const site = info.site, params = fn?.params || [], args = params.filter(p => !p.receiver);
  // the receiver is of the class the call says it runs on, a subclass of the method's own where it says so
  const self = recv && !site.on_receiver && !info.built ? {receiver: info.on || recv, name: params.find(p => p.receiver)?.name} : null;
  // the parameter at a place: one that takes whatever is left (`*args`, `...xs`) takes every place from its own on
  const atPlace = n => { for (let i = 0; i < args.length; i++) if (args[i].rest || i === n) return [args[i]]; return []; };
  const byName = k => { const p = args.find(q => q.name === k && !q.rest) || args.filter(q => q.rest).pop(); return p ? [p] : []; };
  const written = new Set((site.args || []).flatMap(s => (s?.at != null ? atPlace(s.at) : s?.name != null ? byName(s.name) : [])));
  const slotted = s => s === "receiver" ? (self ? [self] : []) : s === "keywords" ? args.filter(p => !written.has(p)) : s?.at != null ? atPlace(s.at) : s?.name != null ? byName(s.name) : s?.spread != null ? args.slice(s.spread).filter(p => !written.has(p) || p.rest) : [];
  const holds = new Map([...(self ? [self] : []), ...args].map(p => [p, []]));
  let part = "";
  const parts = new Map();
  for (const h of site.hands || []) {
    const k = h.type ? (h.name ? `t:${h.type}~${h.name}` : "t:" + h.type) : "v:" + h.name;
    if (!places.has(k)) continue;
    // what the caller's name holds there: a parameter of its own may hold none, or more than one value
    const v = bound(Own, k);
    if (v === false && holdsNone(Own, k)) continue;
    const vs = [v || k, ...alsoOf(Own, k, h.name || "", false, v)];
    for (const s of h.fills || []) for (const p of slotted(s)) for (const w of vs) if (!holds.get(p).includes(w)) holds.get(p).push(w);
    // the part of the value each parameter holds: the fields the call reads of it, after those of the part the caller's name
    // holds (the part its caller runs on, or one a parameter of its caller holds)
    const was = partIn(callerOf(fid), h, v || k);
    if ((h.fills || []).includes("receiver") && self && !part) part = fieldPath(was, throughOf(h, "receiver"));
    for (const s of (h.fills || []).filter(s => s !== "receiver")) for (const p of slotted(s)) if (p.name && fieldPath(was, throughOf(h, s))) parts.set(p.name, {v: v || k, part: fieldPath(was, throughOf(h, s))});
  }
  if (parts.size) paramPart.set(fid, parts);
  for (const [p, vs] of holds) {
    // the receiver is the latest of its kind inside the body, and the value its name holds (`self`), with any other its call may
    // hand it (a loop's later round)
    if (p.receiver) { if (!vs.length) continue; const v = vs[0]; receiverAt.set(fid, v); if (vs.length > 1) receiverAlso.set(fid, vs.slice(1)); if (part) receiverPart.set(fid, part); latestSet(kindKey(v) + "|", v, Own, fid, true, vs.slice(1)); if (p.name) latestSet(kindKey(v) + "|" + p.name, v, Own, fid, true, vs.slice(1)); continue; }
    if (!p.name) continue;
    // a parameter is looked for by its own type and name: what fills it through a projection is of another type; one of
    // no type of the code's as a value of no type, whatever it holds
    const x = (arrowOf(stepOf(f.step))?.takes || []).find(t => writesType(p, t)), typed = x && "t:" + (x === V.route ? V.route : kindOf(x));
    const keys = typed ? [typed] : ["v:" + p.name, ...new Set(vs.filter(v => !v.startsWith("v:")).map(kindKey))];
    for (const key of keys) latestSet(key + "|" + p.name, vs.length ? vs[0] : NONE, Own, fid, true, vs.slice(1));
  }
};
// a value a step changes is the value it was handed, at a new moment: what each moment of it was made from
const originOf = new Map();
// the errors that go with a value, where the step that gives it gives them in one sum: a step of the body that made the call
// takes them with it; a body it is handed to takes the sum apart (`Ok(body) =>`, `Err(e) =>`), and its steps take a variant
const withErrors = new Map();
const errorsWith = (scope, v) => { const w = withErrors.get(v); return w && w.scope === scope ? w.errs : []; };
const stepAt = P => stepOf(P.own ? frames.get(P.parent)?.step : P.steps[0]);
const changesKind = (P, k) => (arrowOf(stepAt(P))?.changes || []).some(x => kindKey(addPlace(typePlace(x))) === kindKey(k));
// a step that changes the value it runs on, called on a part of another (`self.left.line(..)`), makes that other anew: a change
// made through a projection changes its owner, a lens's put (#172); so does one that changes a parameter its call fills through
// a part of another (`lender.lend(self.left)` makes the board anew, #181)
const changesOwner = (P, k) => {
  const site = treeInfo.get(P.own ? frames.get(P.parent)?.step : P.steps[0])?.site, n = byId.get(stepAt(P));
  if (!site || !n) return false;
  const of = h => h.type && kindKey(addPlace(typePlace(h.type))) === kindKey(k);
  if (changedThrough(n.id, site).some(c => of(c.h))) return true;
  if (!n.cls || !(arrowOf(n.id)?.changes || []).includes(n.cls)) return false;
  return (site.hands || []).some(h => throughOf(h, "receiver") && of(h));
};
// A figure rests in what holds it (#11): a method that keeps the figure it makes in a field of the value it runs on
// (`self.fig, self.ax = plt.subplots()`, `FIGURE_FIELDS`) keeps it in that value, so every step that runs on the value draws
// on the one figure it holds, whichever of them makes it; any other call that makes a figure makes one of its own. Planned by
// itself, a step beyond the cut does not know the value its caller hands it: a figure kept in that value (the one it runs on,
// `^recv`, or one it is handed, by the key its call hands it as) is held by it, and its caller says which value that is
// A value a body sets a field of to what another value holds (`other.fig = self.fig`, `self.fig = fig`, `Node::sets`) is that
// one's put: where the field is one it keeps its figure in, from then on it holds the figure that one holds, and so does
// every value made anew of it (#168). A part of a value holds a figure as a value does (#173): `self.right.take(self.left.fig,
// ..)` makes the board's `right` hold the figure its `left` holds. A part set to a whole value is that value, a lens's put
// (`self.left = left`, #179): what the value holds, and what lies below it, the part holds, so a chart that holds a figure
// draws on it there, and a figure lent to either is lent to both. `heldBy` keeps, by the value and the part, the value and
// the part that hold the figure there, and for a part set whole, the value and the part it was set to (`whole`)
const heldBy = new Map(), latestMoment = new Map();
// the value a part set whole was set to, at the latest moment the plan has made of it so far, with the part below it
const resolveWhole = (v, part = "") => {
  const m = heldBy.get(v);
  if (m?.get(part) && !m.get(part)[2]) return [v, part];
  const fs = part ? part.split(".") : [];
  for (let i = fs.length; i > 0; i--) { const w = m?.get(fs.slice(0, i).join(".")); if (w?.[2]) return resolveWhole(latestMoment.get(w[0]) || w[0], fieldPath(w[1], fs.slice(i).join("."))); }
  return [v, part];
};
const holderOf = (v, part = "") => { const [w, p] = resolveWhole(v, part), h = heldBy.get(w)?.get(p); return h ? [h[0], h[1]] : [originOf.get(w) || w, p]; };
const setHeld = (v, part, h) => {
  if (!heldBy.has(v)) heldBy.set(v, new Map());
  const m = heldBy.get(v);
  // a part set whole is that value from now on, whatever was lent to the part below it before
  if (h[2]) for (const p of [...m.keys()]) if (p.startsWith(part + ".")) m.delete(p);
  m.set(part, h);
};
// a part set to hold another's figure: where the part was set whole, the value it was set to is set so
const lendTo = (v, part, h) => { const [w, p] = resolveWhole(v, part); setHeld(w, p, h); };
const heldOf = v => [...(heldBy.get(v) || [])];
const heldKey = x => (x.type ? (x.name ? `t:${x.type}~${x.name}` : "t:" + x.type) : "v:" + x.name);
// what the values a step's sets name hold where its call runs: the value it runs on, a parameter by its name, each with the
// field of it the call fills that with, after the part of it the caller's name holds; a value handed as a part of another is
// of that other's class
const setsAt = (P, resolved, Cv) => {
  const key = P.own ? frames.get(P.parent)?.step : P.steps[0], info = treeInfo.get(key), n = byId.get(stepAt(P));
  if (!n?.sets?.length || !info?.site || P.cut) return;
  const params = n.params || [], self = params.find(p => p.receiver)?.name, args = params.filter(p => !p.receiver);
  let c = P.own ? frames.get(P.parent)?.parent : P.parent;
  while (c && frames.get(c)?.synthetic) c = frames.get(c).parent;
  const filling = h => {
    const recv = !h.name || h.name === self, at = args.findIndex(p => p.name === h.name);
    const fills = s => (recv ? s === "receiver" : s?.at === at || s?.name === h.name);
    const of = (x, s) => {
      const v = resolved.get(heldKey(x)), was = v ? partIn(c, x, v) : "";
      return {v, field: fieldPath(was, throughOf(x, s)), type: (was && places.get(v)?.type) || x.type || h.type};
    };
    const vs = (info.site.hands || []).flatMap(x => (x.fills || []).filter(fills).map(s => of(x, s))).filter(o => o.v);
    // the instance an initializer sets the fields of is the value its call builds
    if (!vs.length && recv && (info.built || isInit(n.id))) return [...Cv.keys()].filter(v => isMem(v) && [info.built, n.cls].includes(places.get(v)?.type)).map(v => ({v, field: "", type: places.get(v).type}));
    return vs.length || !recv || !info.site.on_receiver ? vs : [receiverAt.get(c)].filter(Boolean).map(v => ({v, field: receiverPart.get(c) || "", type: places.get(v)?.type || h.type}));
  };
  for (const s of n.sets) {
    // a figure follows only through the field it rests in: the field set is one the value keeps its figure in, and what it is
    // set to is a field another value keeps its figure in (`other.fig = self.fig`) or a whole value (`self.fig = fig`). A
    // parameter filled through a projection is that projection: `self.fig = fig` with `fig` filled by `first.title` sets the
    // field to `first.title`, which holds no figure. Through a part, the class of the part says (`figurePart`): a set on a
    // value `self.right.take(..)` runs on sets the fields of its part `right`, which keeps its figure there, to those of the
    // part `left` the call is handed
    // A part whose class holds a figure set to a value (`self.left = left`) is that value: the part is put whole (#179)
    const on = new Map(), whole = new Map(), add = (m, k, p) => { if (!m.has(k)) m.set(k, new Set()); m.get(k).add(p); };
    for (const o of filling(s.on)) {
      const path = fieldPath(o.field, s.field), part = figurePart(o.type, path), k = originOf.get(o.v) || o.v;
      if (part != null) add(on, k, part);
      else if (holdsFigures(classAt(o.type, path))) add(whole, k, path);
    }
    const values = (s.from || []).flatMap(filling).map(o => ({...o, path: fieldPath(o.field, s.of)}));
    const from = values.map(o => ({v: o.v, part: o.path ? figurePart(o.type, o.path) : ""})).filter(o => o.part != null);
    const put = values.filter(o => holdsFigures(classAt(o.type, o.path)));
    if (from.length) for (const v of Cv.keys()) for (const part of on.get(originOf.get(v) || v) || []) lendTo(v, part, holderOf(from[0].v, from[0].part));
    if (put.length) for (const v of Cv.keys()) for (const part of whole.get(originOf.get(v) || v) || []) setHeld(v, part, [originOf.get(put[0].v) || put[0].v, put[0].path, true]);
  }
};
// a figure a step planned by itself draws on in a value its caller holds: the caller says which value, and, where the step
// does not make sure of the part, whether it does (#184)
const heldFigure = (h, label, part = "", sure = true) => {
  const id = "w:Screen:fig:" + h + (part ? "." + part : "") + (sure ? "^held" : "^made");
  if (!places.has(id)) places.set(id, {id, label, short: label, kind: "world", figure: label, holder: h, ...(part ? {part} : {}), ...(sure ? {sure} : {})});
  return id;
};
// the value a closed step's call hands it to run on, where the call writes one (`other.f()`, `self.left.f()`), as the step
// takes it: what its kind's latest is in the body otherwise
const handedReceiver = (P, resolved) => {
  const site = !P.own && treeInfo.get(P.steps[0])?.site, h = site && !site.on_receiver && (site.hands || []).find(x => (x.fills || []).includes("receiver"));
  return h ? resolved.get(h.type ? (h.name ? `t:${h.type}~${h.name}` : "t:" + h.type) : "v:" + h.name) || null : null;
};
// the part of the value a step runs on that its call reads (#172): a method called on `self.left` runs on the value `self`
// holds, through its field `left`, after the part the body it is called in runs on
const partRunOn = (P, resolved) => {
  if (P.own) return receiverPart.get(P.parent) || "";
  const site = treeInfo.get(P.steps[0])?.site, c = bodyFrame(P.parent);
  if (site?.on_receiver) return receiverPart.get(c) || "";
  const h = (site?.hands || []).find(x => (x.fills || []).includes("receiver"));
  if (!h) return "";
  const v = handedReceiver(P, resolved);
  return fieldPath(v ? partIn(c, h, v) : "", throughOf(h, "receiver"));
};
// what a condition in the body of frame `b` reads by `h` (`Node::tests`): the instance the body runs on, with the part of it
// the body's call runs on, or the value a parameter of it holds, with the part the call fills it through
const readIn = (b, h) => {
  const f = frames.get(b), self = f?.step && (byId.get(stepOf(f.step))?.params || []).find(p => p.receiver)?.name;
  if (!h.name || h.name === self) return receiverAt.has(b) ? [receiverAt.get(b), receiverPart.get(b) || ""] : null;
  const p = paramPart.get(b)?.get(h.name), Own = pills.get("o:" + f?.step);
  if (p) return [p.v, p.part];
  const w = Own && h.type && latestGet(kindKey(addPlace(typePlace(h.type))) + "|" + h.name, Own, true);
  return w ? [w, ""] : null;
};
// Whether the figure a step makes in the part `part` of the value `v` is made sure of (#11): a condition that decides a choice
// the making stands in reads a field of that part of that value (`if self.ax is None:` for the slot `fig, ax`), in the body of
// the step itself (the arm that holds the line it is made on) or in a body that calls it. A condition that tests another field
// (`self.ax` for the slot `res_fig, res_ax`) makes nothing sure of the part, which the step then makes anew (#184)
const guarded = (P, v, part, line, at) => {
  const cls = places.get(originOf.get(v) || v)?.type, slotOf = (base, t) => figurePart(cls, fieldPath(base, t.field)) === part;
  const n = byId.get(stepAt(P)), self = (n?.params || []).find(p => p.receiver)?.name;
  const arms = (n?.arm_lines || []).flatMap(([a, b], i) => (line != null && a <= line && line <= b ? [n.arm_choices?.[i]] : []));
  if ((n?.tests || []).some(t => arms.includes(t.choice) && (!t.on.name || t.on.name === self) && slotOf(at, t))) return true;
  for (let f = P.own ? frames.get(P.parent)?.parent : P.parent; f; f = frames.get(f)?.parent) {
    const C = frames.get(f), choice = C?.synthetic && f.match(/~c(\d+)$/);
    if (!choice) continue;
    const b = bodyFrame(C.parent), m = byId.get(stepOf(frames.get(b)?.step || ""));
    for (const t of (m?.tests || []).filter(t => t.choice === Number(choice[1]))) {
      const [w, base] = readIn(b, t.on) || [];
      if (w && sameValue(w, v) && slotOf(base, t)) return true;
    }
  }
  return false;
};
const figureOf = (P, k, resolved, Cv) => {
  const key = P.own ? frames.get(P.parent)?.step : P.steps[0], n = byId.get(stepAt(P)), a = arrowOf(stepAt(P)), pl = places.get(k);
  const cls = treeInfo.get(key)?.on || a?.receiver || n?.cls;
  const receiver = () => handedReceiver(P, resolved) || (cls && latestGet(kindKey(addPlace(typePlace(cls))) + "|", P, true));
  let v, part = partRunOn(P, resolved);
  const at = part;
  if (P.cut) {
    if (!pl?.holder) return k;
    v = pl.holder === "^recv" ? receiver() : P.boundOf?.get(pl.holder);
    part = pl.holder === "^recv" ? fieldPath(part, pl.part) : pl.part || "";
  } else {
    if (!n?.cls || !(a?.changes || []).includes(n.cls) || !KEEPS_FIGURE.has(n.id)) return k;
    // the slot the binding that makes it keeps it in: one a value of a class with two holds apart from the other (#178)
    const slot = slotAtLine(n, pl?.line);
    if (slot == null) return k;
    v = receiver();
    part = fieldPath(part, slot);
  }
  // the value is held from its first moment: one made before the step planned by itself is its caller's. A part that holds
  // the figure another part holds draws on that one's (#173)
  let [o, held] = v ? holderOf(v, part) : [null, part];
  // made where a condition makes sure of the part, the figure is what the part holds, its own or one lent to it; made
  // otherwise it is the part's own, made anew, and the part holds it from then on: what was lent to it is put over (#184)
  const sure = !!pl?.sure || (!!v && guarded(P, v, part, P.cut ? null : pl?.line, at));
  if (v && !sure) {
    const [w, p] = resolveWhole(v, part);
    [o, held] = [originOf.get(w) || w, p];
    for (const x of Cv.keys()) if (isMem(x) && (originOf.get(x) || x) === (originOf.get(v) || v)) lendTo(x, part, [o, held]);
  }
  if (alone && (!o || !places.get(o)?.at)) return heldFigure(o || "^recv", pl?.figure ?? k, held, sure);
  // a holder the caller does not name leaves the figure the call's own
  if (!o) return P.cut ? addPlace(figurePlace(key, pl.figure)) : k;
  // a figure kept in a part of the value rests in that part: two parts hold two figures. It is one figure wherever what holds
  // it is reached, and is named where it is made: by the value that holds it there, its type and its name, whatever family
  // the view closes the type into, and the part (a chart's figure is the chart's, also once a board holds the chart, #179)
  const id = "w:Screen:fig:" + o + (held ? "." + held : "");
  if (!places.has(id)) {
    const at = originOf.get(v) || v, h = places.get(at), named = h?.type ? typeLabel(h.type) + (h.held ? ` · ${h.held}` : "") : h?.label || at;
    const label = named + (part ? "." + part : "");
    places.set(id, {id, label, short: label, kind: "world", figure: label});
  }
  return id;
};
for (const P of pills.values()) {
  // between units a type is the joint itself: one unit makes it, the next takes it
  if (P.steps[0].startsWith("unit:")) continue;
  for (const f of planChain(P.own ? frames.get(P.parent)?.parent : P.parent)) enter(f);
  // a value is taken by the name that holds it, else as the latest of its kind: an override runs on
  // the value its call runs on, and a subclass's value is its base's
  const Dv = new Map(), Cv = new Map(), name = (m, k) => (m && m.get(k)) || "", mult = P.mult && {D: new Map(), C: new Map()}, resolved = new Map(), madeOfKey = new Map();
  P.D.forEach((r, k) => {
    const via = viaDispatch(P, k), on = receiverOf(P, k), v = on || (via === false ? false : via || bound(P, k, name(P.dn, k), !!P.made?.has(k)));
    if (v === false) return;
    Dv.set(v || k, r);
    // the value the step runs on, or runs on a part of (`self.conv(x)`): which arrow is applied, a channel of its own
    // (`foldReceivers`)
    const site = treeInfo.get(P.own ? frames.get(P.parent)?.step : P.steps[0])?.site;
    const ran = onlyRuns(site) && (on || (!P.own && v && (site?.hands || []).some(h => h.type && (h.fills || []).includes("receiver") && kindKey(k) === "t:" + kindOf(h.type))));
    if (ran) (P.recv ||= new Set()).add(v || k);
    resolved.set(k, v || k);
    // a parameter more than one value fills hands them all, and a sum of a value and an error both
    for (const w of [...alsoOf(P, k, name(P.dn, k), !!P.made?.has(k), v), ...errorsWith(scopeOf(P), v)]) if (!Dv.has(w)) Dv.set(w, r);
    // what each value a step beyond the cut takes is bound to here: a figure its image keeps in one is that value's
    if (P.cut) (P.boundOf ||= new Map()).set(k, v || k);
    if (mult && P.mult.D.has(k)) mult.D.set(v || k, P.mult.D.get(k));
    // a value of a choice is what each arm made of it: a step after the choice takes them all
    if (armKey.has(v) && !armsAbove(P).has(places.get(v).at)) for (const w of armValues.get(armKey.get(v))) if (w !== v) Dv.set(w, r);
    if (v && P.keep?.has(k)) (P.kept ||= new Set()).add(v);
    // what an opened step gives back past a choice of one arm, where the arm does not run, is what was there before it:
    // `x ?? y` hands on the left's value, whose name, if it has one, the choice's value holds already
    const left = v && P.own && P.keep?.has(k) && passedOn(P, k, v);
    if (left && !Dv.has(left)) { Dv.set(left, r); P.kept.add(left); }
  });
  // a value the body uses itself is the one its name holds there, made inside or handed in; a name that holds none (a
  // result that went back, a literal) adds nothing
  // a use in an arm of a choice finds what that arm holds (`arms`, numbered as a site's)
  // an initializer runs on the value it builds, or, called by another (`super().__init__()`), on the one its caller builds:
  // a use of that value is of what the build makes, no value from beyond it
  const usesOf = treeInfo.get(P.own ? frames.get(P.parent)?.step : P.steps[0]), receiverName = (byId.get(stepAt(P))?.params || []).find(p => p.receiver)?.name;
  const building = !!usesOf && (!!usesOf.built || isInit(usesOf.step));
  for (const u of P.uses || []) {
    if (building && (!u.name || u.name === receiverName)) continue;
    const base = u.type ? `t:${u.type}~${u.name}` : "v:" + u.name, sum = u.type && SUM_OF.get(u.type);
    const arms = new Map([...armsAbove(P), ...(u.arms || []).map(([c, b]) => [`n:${frames.get(P.parent).step}~c${c}`, b])]);
    let v = latestGet(kindKey(base) + "|" + u.name, P, true, arms) || (sum && latestGet("t:" + kindOf(sum) + "|" + u.name, P, true, arms));
    // a use by no name is of the instance the method runs on (#126): the value its name holds (`self`), or what a step inside
    // made of it anew, else the latest of its class
    if (!u.name) {
      const self = (byId.get(stepAt(P))?.params || []).find(p => p.receiver)?.name, b = self && latestGet(kindKey(base) + "|" + self, P, true, arms);
      v = b && v && v !== b && (originOf.get(v) || v) === (originOf.get(b) || b) ? v : b || v;
    }
    // a name the body binds by its own code that no step made anew holds what the body made, in its frame (#237)
    if (!v && u.type && P.own && !latestEntry(kindKey(base) + "|" + u.name, P, true, arms) && ownBound(stepAt(P)).has(u.name)) v = bodyMade(base, P.parent, u.name);
    // a name of a type the body's function does not declare and no step makes (a module's constant, `DEFAULT_SETTINGS`) is
    // what the module holds, from beyond, as a call is handed it
    if (!v && u.extern && !latestEntry(kindKey(base) + "|" + u.name, P, true, arms)) v = base;
    // planned by itself, a body uses a parameter nothing here holds as a step of it takes one: the caller's value of that
    // name (`condOf`)
    if (!v && alone && u.name && !latestEntry(kindKey(base) + "|" + u.name, P, true, arms) && (byId.get(stepAt(P))?.params || []).some(p => !p.receiver && p.name === u.name)) v = condOf(base, u.name);
    if (!v) continue;
    // a name the step changes is taken where a step inside made it anew; the value its call handed it crosses the frame
    if (u.changed) { const at = places.get(v)?.at, f = P.parent; if (!at || !(at.startsWith(f + "/") || at.startsWith(f + "|") || at.startsWith(f + "~c"))) continue; }
    for (const w of [v, ...(u.name ? alsoOf(P, base, u.name, true, v) : []), ...errorsWith(P.parent, v)]) { if (!Dv.has(w)) Dv.set(w, false); (P.used ||= new Set()).add(w); }
  }
  const figs = [];
  P.C.forEach((r, k) => {
    if (places.get(k)?.figure != null) { figs.push([k, r]); return; }
    if (!isMem(k) || inside(k) || !V.route) { Cv.set(k, r); if (mult && P.mult.C.has(k)) mult.C.set(k, P.mult.C.get(k)); return; }
    const nm = name(P.cn, k), a = armOf(P);
    // a value of that name from before the choice, kept by the arms that do not make it anew; an opened step's arrow hands
    // on in its caller's scope
    const was = !!a && !!nm && !nm.startsWith("#") && latestGet(kindKey(k) + "|" + nm, P.own ? frames.get(P.parent) : P);
    const kept = c => !!was && !madeIn.get(c)?.has(was);
    const at = remadeAt(madeAt(P, k, kept)), v = version(k, `${k}@${at}`), ls = a ? levels(P) : [];
    for (const l of a && frames.get(a.choice).synthetic ? ls : a ? [a] : []) { if (!madeIn.has(l.choice)) madeIn.set(l.choice, new Set()); madeIn.get(l.choice).add(v); }
    const to = a && [a, ...ls].find(l => at === choiceMoment(l.choice));
    if (to) { const ak = valueOfArm(to.choice, k, P.cn); armKey.set(v, ak); if (!armValues.has(ak)) armValues.set(ak, []); if (!armValues.get(ak).includes(v)) armValues.get(ak).push(v); }
    if (mult && P.mult.C.has(k)) mult.C.set(v, P.mult.C.get(k));
    Object.assign(places.get(v), {at}, P.errs?.has(k) || P.raised?.has(k) ? {err: true} : {});
    if (nm && !nm.startsWith("#") && !k.startsWith("v:")) Object.assign(places.get(v), {label: `${places.get(k).label} · ${nm}`, held: nm});
    // a step that changes a value makes the value it was handed anew: the same value, at a new moment
    if (changesKind(P, k) || changesOwner(P, k)) { const ctx = P.own ? frames.get(P.parent) : P, was = latestGet(kindKey(k) + "|" + nm, ctx) || latestGet(kindKey(k) + "|", ctx); if (was && was !== v) { originOf.set(v, originOf.get(was) || was); latestMoment.set(originOf.get(v), v); } }
    // an error leaves by the border it is handed on across: no later step of the body takes it (#138)
    if (!places.get(v).err) { latestSet(kindKey(k) + "|" + nm, v, P); latestSet(kindKey(k) + "|", v, P); }
    Cv.set(v, r);
    madeOfKey.set(k, v);
  });
  // a value made anew holds the figure the moment it was made of held, in each part, and an opened step hands on what its
  // steps made of a value, also of one it runs on a part of; what a body sets of it may hand it another's
  const within = w => P.own && /^(\/|\||~c)/.test((places.get(w)?.at || "").slice(P.parent.length)) && (places.get(w)?.at || "").startsWith(P.parent);
  for (const v of Cv.keys()) if (isMem(v) && !heldBy.has(v) && (changesKind(P, v) || changesOwner(P, v))) {
    // of a value the step was handed from beyond (planned by itself), what its steps made of that value
    const of = w => (originOf.has(v) ? (originOf.get(w) || w) === originOf.get(v) : (within(w) && kindKey(w) === kindKey(v)) || (Dv.has(originOf.get(w)) && kindKey(originOf.get(w)) === kindKey(v)));
    // what a step inside made of it is later than what the step was handed: an opened step hands on that
    const all = [...Dv.keys()].filter(w => heldBy.has(w) && of(w)), inner = all.filter(within), ws = inner.length ? inner : all;
    if (ws.length && new Set(ws.map(w => JSON.stringify(heldOf(w)))).size === 1) heldBy.set(v, new Map(heldBy.get(ws[0])));
  }
  // a step beyond the cut makes a value it hands on hold what a value it was handed holds, beyond what it was made of held:
  // here, which values those are
  for (const [c, cp, d, dp, whole] of P.holds || []) { const v = madeOfKey.get(c), w = P.boundOf?.get(d); if (v && w) { if (whole) setHeld(v, cp, [originOf.get(w) || w, dp, true]); else lendTo(v, cp, holderOf(w, dp)); } }
  setsAt(P, resolved, Cv);
  for (const [k, r] of figs) { const f = figureOf(P, k, resolved, Cv); Cv.set(f, r); if (mult && P.mult.C.has(k)) mult.C.set(f, P.mult.C.get(k)); }
  // a call whose signature gives its error in the sum it gives (`Result<T, E>`) and which hands no error on gives the sum:
  // what takes its result takes its error with it (`store.save_rates(base, rates::fetch(..))`, #138)
  const info = treeInfo.get(P.own ? frames.get(P.parent)?.step : P.steps[0]);
  if (info?.site && !info.site.fails?.length && !info.site.raises && byId.get(stepOf(info.step ?? ""))?.returns?.fails) {
    const errs = [...Cv.keys()].filter(v => places.get(v)?.err);
    if (errs.length) for (const v of Cv.keys()) if (isMem(v) && !places.get(v)?.err) withErrors.set(v, {errs, scope: scopeOf(P)});
  }
  P.D = Dv; P.C = Cv;
  if (mult) P.mult = mult;
}
// Of what an opened body's steps make, its own arrow gives back what no step of the code inside takes: a value built only
// to be handed into another step (`Row(Reading(line))`) is that step's. One handed into a library's operation goes on in
// what the operation gives, and stays inside where that does (`query_map(.., |row| Ok(Expense { .. }))` gives the rows
// the body returns). Decided on the values at their moments, so a value made anew (`rates.insert(..)`) is not the one
// it was made from. A value from beyond the step that a step inside takes crosses the frame to that step, also where the
// signature takes it by no name (`report(job: Job, ..)` hands `job` on to `Message(..)`)
// an opened body takes every error its steps hand on that no step of it takes, each value by itself, up to the route: what
// the steps of its own body hand on, each at its own border, and in a call into a family what the overrides it may run
// hand on past it, at its inner moment. An error of no type of the code's is one kind, whatever its moment
const errKind = v => (places.get(v)?.type ? kindKey(v) : "v:" + places.get(v)?.name);
for (const P of pills.values()) if (P.own) {
  const fid = P.parent, F = frames.get(fid), family = !!F?.choice && !F.synthetic;
  if (!P.inner?.size && !family) continue;
  const kinds = new Set([...(P.inner || [])].map(errKind)), within = [...pills.values()].filter(Q => Q !== P && planChain(Q.parent).includes(fid));
  const takes = v => kinds.has(errKind(v)) || (family && places.get(v)?.at === fid + "|");
  for (const Q of within) if (scopeOf(Q) === fid) for (const v of Q.C.keys()) if (places.get(v)?.err && takes(v) && !within.some(R => R.D.has(v))) { P.D.set(v, false); (P.used ||= new Set()).add(v); }
}
const isOp = Q => stepOf(Q.steps[0]).startsWith("op:");
// the route's own arrow is a point on its border too: what it gives back is what no step inside takes
for (const P of pills.values()) if (P.own && (P.border || frames.get(P.parent)?.anchor)) {
  const fid = P.parent, within = [...pills.values()].filter(Q => Q !== P && planChain(Q.parent).includes(fid));
  const stays = (v, seen = new Set()) => !seen.has(v) && (seen.add(v), within.some(Q => Q.D.has(v) && (!isOp(Q) || (Q.C.size > 0 && [...Q.C.keys()].every(c => stays(c, seen))))));
  const madeHere = v => { const at = places.get(v)?.at; return !!at && (at.startsWith(fid + "/") || at.startsWith(fid + "|") || at.startsWith(fid + "~c")); };
  for (const v of P.kept || []) if (madeHere(v) && stays(v) && !P.used?.has(v)) P.D.delete(v);
  // what the signature takes by no name from beyond is the parameter a step inside takes by its name
  const beyond = v => !places.get(v)?.at && !places.get(v)?.name && v.startsWith("t:");
  const crosses = v => within.some(Q => Q.D.has(v) || (beyond(v) && [...Q.D.keys()].some(w => !places.get(w)?.at && places.get(w)?.type === places.get(v).type)));
  if (P.border) for (const v of [...P.D.keys()]) if (isMem(v) && !madeHere(v) && crosses(v) && !P.used?.has(v)) P.D.delete(v);
}
// a value no step makes is its type, from beyond; it keeps the name that holds it where a step takes two of one kind: they
// are two values (`consume(a, b)` takes two records, `report(c, q)` a Circle and a Square), also once their family closes
// them into one box. A value a step planned by itself takes by a name its caller holds (`condOf`) is the caller's to say:
// from beyond where the caller's value is, made in a frame where that is made there (#319). `splitBy` keeps, of each step,
// the values of each kind it takes from beyond or from its caller: each by its key in this plan, its name and whether it is
// its caller's. It is a set of such groups, each held once: which kinds are split is a function of the groups there are,
// and so is what a caller makes of them, never of how often one occurs. A step beyond the cut brings the groups of its body
// unfolded to its leaves, where a function its body reaches by many calls brings one group for each call; held once, they
// are as many as the groups that differ, not as many as the body has occurrences (#379)
const split = new Set(), splitBy = [];
const unmade = k => k.startsWith("t:") && !!places.get(k)?.name && !places.get(k).at;
const entry = k => (unmade(k) ? [k, places.get(k).name, !!places.get(k).cond] : null);
const groups = new Set();
for (const P of pills.values()) {
  // a step beyond the cut takes what the steps of its body take, each by itself: they decide, in its plan, and here is
  // what its caller holds of those that are its caller's
  const takes = P.cut
    ? P.split.map(([t, es]) => [t, es.map(([k, nm, cond]) => (!cond ? [k, nm, false] : P.boundOf?.has(k) ? entry(P.boundOf.get(k)) : null)).filter(Boolean)])
    : [P.D, P.C].flatMap(m => {
        const by = new Map();
        for (const k of m.keys()) { const e = entry(k); if (!e) continue; const t = kindOf(places.get(k).type); if (!by.has(t)) by.set(t, []); by.get(t).push(e); }
        return [...by];
      });
  for (const [t, es] of takes) {
    const g = JSON.stringify([t, es]);
    if (groups.has(g)) continue;
    groups.add(g);
    splitBy.push([t, es]);
    if (new Set(es.filter(e => !e[2]).map(e => e[1])).size > 1) split.add(t);
  }
}
// the figures of the route, numbered in the order its steps make them
if (!alone) {
  let n = 0;
  const no = new Set();
  for (const P of pills.values()) for (const k of P.C.keys()) {
    const pl = places.get(k);
    if (pl?.figure == null || no.has(k)) continue;
    no.add(k);
    pl.label = pl.short = `Figure ${++n} · ${pl.figure}`;
  }
}
// planned by itself, the instance the step runs on: its caller binds it to the instance the call runs on there (`runsOn`)
if (alone) enter("n:" + tree[0].id);
const receiver = alone ? receiverAt.get("n:" + tree[0].id) : undefined;
// the value each step with a body runs on, and the part of it the call reads
const ranOn = new Map([...receiverAt].map(([fid, v]) => [fid, {v, part: receiverPart.get(fid) || ""}]));
return {places, pills, frames, found, updated, split, splitBy, heldOf, originOf, receiver, ranOn};
};
// ---- a route is one finest plan, and every picture of it is its image under the quotient the reader has chosen ----
// Occurrences (the steps of the route, each a call), values (a type, the name that holds it, the moment it was made) and the
// places of the world are those of the finest plan `F`; what is open decides `q`, and a closed step is the block of the
// occurrences below it. Its domain is what the occurrences below it take and none of them makes, its codomain what its own
// arrow hands on and what they write: the lines that cross the block's border. A value made and taken inside a block is
// internal to it. Where a box stands, which side a place of the world is on and when a value was made are read off `F`.
const isOpenKey = key => key === V.route || V.open.steps.has(key) || V.open.functions.has(stepOf(key));
// `fineKeys`: the image of one step planned by itself (`cutArrow`), its places the finest plan's, not the view's
const imageOf = (F, opened, folded, {fineKeys = false} = {}) => {
  const {places: fp, pills: fPills, frames: fFrames} = F;
  const closedAt = new Map();
  // the outermost closed step above a frame, or the frame itself when it is closed and nothing above it is
  const closedOf = fid => {
    if (!fid) return null;
    if (closedAt.has(fid)) return closedAt.get(fid);
    const f = fFrames.get(fid), up = closedOf(f.parent), r = up || (f.synthetic || opened(f.step) ? null : fid);
    closedAt.set(fid, r);
    return r;
  };
  // the steps that only parse the command line are the entry's, while it is closed: the values they make are the entry's
  const entryId = "e:" + V.route;
  const hidden = new Set();
  if (folded) {
    const mark = fid => { for (const f of fFrames.values()) if (f.parent === fid && !hidden.has(f.id)) { hidden.add(f.id); mark(f.id); } };
    for (const f of fFrames.values()) if (f.parse) { hidden.add(f.id); mark(f.id); }
    for (const P of fPills.values()) if (P.parse || hidden.has(P.parent)) hidden.add(P.id);
  }
  const qId = new Map();
  // a value keeps its name where a step made it, where two of its type are taken at once, and where the route takes it by
  // a parameter of its own (`embed` of `forward(self, embed)`)
  const params = new Set((byId.get(V.route)?.params || []).filter(p => !p.receiver).map(p => p.name));
  const named = pl => !!pl.name && !pl.name.startsWith("#") && (!!pl.at || F.split.has(kindOf(pl.type)) || params.has(pl.name));
  const boxIn = (t, pl) => valueBox(t, {name: named(pl) ? pl.name : "", door: pl.door, at: pl.at});
  const q = k => {
    if (fineKeys) return k;
    if (qId.has(k)) return qId.get(k);
    const pl = fp.get(k);
    let id = k;
    if (pl && /^[tv]:/.test(k)) id = pl.at && hidden.has(pl.at) ? entryId : pl.type && k.startsWith("t:") ? boxIn(placeOfType(pl.type), pl) : k;
    qId.set(k, id);
    return id;
  };
  const places = new Map();
  // a value a constructor made, whatever a method made of it anew since
  const builtAt = k => { const at = fp.get(F.originOf?.get(k) || k)?.at; return !!at && !!treeInfo.get(at.slice(2))?.built; };
  const placeOf = (k, id) => {
    if (places.has(id)) return id;
    if (fineKeys) { places.set(id, fp.get(k)); return id; }
    const pl = fp.get(k);
    if (id === entryId) places.set(id, entryPlace(V.route));
    else if (pl?.type && k.startsWith("t:")) {
      const pid = placeOfType(pl.type), b = libOfBox(pid) ? libraryPlace(libOfBox(pid), [...fp.values()].map(p => p.type).filter(Boolean)) : typePlace(pid);
      places.set(id, {...b, id, label: b.label + (pl.held ? ` · ${pl.held}` : named(pl) ? ` · ${pl.name}` : ""), at: pl.at, name: named(pl) ? pl.name : undefined, held: pl.held, ...(pl.door ? {door: pl.door} : {}), ...(pl.err ? {err: true} : {}), ...(builtAt(k) ? {built: true} : {})});
    } else places.set(id, fp.get(k));
    return id;
  };
  // the own arrow of an opened step uses a value where the value was made: inside the step what its steps made there,
  // outside it what it hands on at the step's moment or takes from beyond
  const userFrame = (P, k) => {
    const F0 = fFrames.get(P.parent);
    if (!P.own || F0?.anchor) return P.parent;
    const at = fp.get(k)?.at;
    return P.border && at && (at.startsWith(P.parent + "/") || at.startsWith(P.parent + "|") || at.startsWith(P.parent + "~c")) ? P.parent : F0?.parent;
  };
  const users = new Map(), makers = new Map();
  // a value its body binds in a way the plan does not follow is made in that body's frame
  const note = (id, P, maker, k) => {
    const m = maker ? makers : users, b = fp.get(k)?.bound;
    if (!m.has(id)) m.set(id, []);
    m.get(id).push(userFrame(P, k));
    if (b && !maker) { if (!makers.has(id)) makers.set(id, []); if (!makers.get(id).includes(b)) makers.get(id).push(b); }
    if (maker) note(id, P, false, k);
  };
  const famId = pl => { const f = pl?.type && frameOf(pl.type); return f ? boxIn(f, pl) : null; };
  const within = (at, S) => !!at && (at.startsWith(S + "/") || at.startsWith(S + "|") || at.startsWith(S + "~c"));
  // a value of no moment (a type of the overview) is internal to a block that holds every step that makes or takes it: its
  // home, the smallest frame that holds them all, is the block or lies inside it
  const homeIn = (pl, S) => { for (let f = pl?.home; f; f = fFrames.get(f)?.parent) if (f === S) return true; return false; };
  const pills = new Map(), frames = new Map();
  for (const [fid, f] of fFrames) if (!closedOf(fid) && !hidden.has(fid)) frames.set(fid, {...f, closed: undefined});
  const add = (m, k, r) => { const id = q(k); placeOf(k, id); m.set(id, m.has(id) ? m.get(id) && r : r); return id; };
  // the lines a block draws on the finest plan, by channel: what does not change with what else is open
  const fineOf = incidence => incidence.map(([way, , k, r]) => `${way}${r ? "~" : ""}${k}`).sort().join(" ");
  const blocks = new Map(), pillBlock = new Map(), inc = new Map(), drop = new Map();
  for (const P of fPills.values()) {
    if (hidden.has(P.id)) continue;
    const c = closedOf(P.parent), id = c || P.id;
    if (!blocks.has(id)) blocks.set(id, {id, frame: c ? fFrames.get(c) : null, members: []});
    blocks.get(id).members.push(P);
    pillBlock.set(P.id, id);
  }
  // a call is a line of its own channel, from the caller's block to the callee's; a call inside one block is internal to it
  const calls = new Map();
  for (const [a, b] of F.calls || []) {
    const x = pillBlock.get("n:" + a), y = pillBlock.get("n:" + b);
    if (!x || !y || x === y) continue;
    if (!calls.has(x)) calls.set(x, new Set());
    calls.get(x).add(y);
    inc.set(`n:${a}|call|n:${b}`, {way: "K", P: "n:" + a, k: "n:" + b, p: x, c: y});
  }
  const called = new Set([...calls.values()].flatMap(s => [...s]));
  // the outermost step at or around frame `fid` that the value `k` comes into from outside it, and whether it runs on the
  // value and is handed it for nothing else: a step that runs on it reaches it inside only through its receiver, so every
  // line its body draws from it, at any depth, is its running on it; a step handed it as data takes it as an input, also
  // where a call inside runs on it
  const same = (a, b) => (F.originOf.get(a) || a) === (F.originOf.get(b) || b);
  const entered = (fid, k) => {
    const at = fp.get(k)?.at;
    let out = null;
    for (let f = fid; f; f = fFrames.get(f)?.parent) {
      const G = fFrames.get(f), site = G?.step && !G.synthetic && treeInfo.get(G.step)?.site;
      if (site && !within(at, f)) { const r = onlyRuns(site) && F.ranOn?.get(f); out = {f, runs: !!r && same(k, r.v)}; }
    }
    return out;
  };
  for (const B of blocks.values()) {
    const D = new Map(), C = new Map(), Dn = new Map(), Cn = new Map(), Dr = new Map(), Cr = new Map(), on = new Map(), onIn = new Map(), goes = new Map(), S = B.frame, back = S ? new Set(ordersOn(stepOf(S.step), treeInfo.get(S.step)?.on).reads_back || []) : null;
    const incidence = [];
    const hands = S ? treeInfo.get(S.step)?.site?.hands || [] : [];
    const handed = pl => !!pl && hands.some(h => (h.name && !h.name.startsWith("#") ? h.name === pl.name : !!h.type && h.type === pl.type));
    // the value a closed step runs on: every line its body draws from it is that one
    const ran = S && onlyRuns(treeInfo.get(S.step)?.site) ? F.ranOn?.get(S.id) : null;
    // a class has no arrow of its own: its border is its doors', so what a door gives back and no step of the class takes
    // leaves the class (its initializer's instance, a method's return)
    const doors = S && !F.generators && byId.get(S.step)?.kind === "class" && !fPills.has("o:" + S.step);
    const door = P => P.parent === S.id || (P.own && fFrames.get(P.parent)?.parent === S.id);
    const takenIn = doors ? new Set(B.members.flatMap(P => [...P.D.keys()])) : null;
    for (const P of B.members) {
      // a block of the code's hierarchy (a package, a part) is no composite: every line of its code is its own
      const mine = !S || P.id === "o:" + S.step || !!F.generators;
      for (const [way, m] of [["D", P.D], ["C", P.C]]) for (const [k, r] of m) {
        const pl = fp.get(k), isValue = /^[tv]:/.test(k);
        // a value made and taken inside the block is the block's own; a place it wrote and reads back is no input of it
        const leaves = doors && way === "C" && door(P) && !takenIn.has(k);
        if (S && isValue && !leaves && ((within(pl?.at, S.id) && !hidden.has(pl.at)) || homeIn(pl, S.id))) { drop.set(`${P.id}|${way}|${k}`, "internal"); continue; }
        if (S && way === "D" && !isValue && back.has(k)) { drop.set(`${P.id}|${way}|${k}`, "back"); continue; }
        // a value the step's own call is handed is its own arrow's input, whichever of its steps takes it inside
        incidence.push([way, P, k, mine ? r : !(way === "D" && isValue && handed(pl)), mine]);
      }
      // what the block reads back of what it wrote is no read of the place: the place stays in the block's codomain
      if (back) P.goes?.forEach((s, k) => { if (!goes.has(k)) goes.set(k, new Set()); for (const x of s) if (!back.has(k) || (x !== "read" && x !== "use")) goes.get(k).add(x); });
      else joinGoes(goes, P.goes);
    }
    for (const [way, P, k, r, mine] of incidence) {
      const id = add(way === "D" ? D : C, k, r);
      // the fine lines that one line of the picture stands for, and of them the ones it reaches through a step it calls; a
      // step beyond the cut brings the lines its body draws there, by channel, and under the fold of the command line the lines
      // of what its parse made (`cutArrow`)
      const n = way === "D" ? Dn : Cn, far = way === "D" ? Dr : Cr, [c, cr] = (folded && P.fold && way === "D" && k === entryId ? P.fold : P.mult?.[way]?.get(k)) || [1, r ? 1 : 0];
      n.set(id, (n.get(id) || 0) + c);
      // of the fine lines a line stands for, those on which a step runs on the value: a fine line is that, closed or open,
      // where the outermost step around it that the value comes into runs on it (`entered`), or, where it comes into none,
      // where its own call runs on it
      if (way === "D") {
        const G = entered(S ? S.id : P.parent, k), self = !S && !P.own && P.recv?.has(k);
        if (G ? G.runs : self) on.set(id, (on.get(id) || 0) + c);
        if (G?.runs && !self && G.f !== S?.id) onIn.set(id, {frame: G.f, part: F.ranOn.get(G.f).part});
      }
      const reached = mine ? cr : r ? c : 0;
      if (reached) far.set(id, (far.get(id) || 0) + reached);
      inc.set(`${P.id}|${way}|${k}`, {way, P: P.id, k, p: B.id, c: id});
      note(id, P, way === "C", k);
      const f = famId(fp.get(k));
      if (f) note(f, P, way === "C", k);
    }
    const out = B.members.find(P => P.backTo && !B.members.some(Q => Q.id === P.backTo));
    const back_ = out?.backTo;
    const K = calls.has(B.id) || called.has(B.id) ? {calls: calls.get(B.id) || new Set()} : {};
    if (!S) {
      const P = B.members[0];
      if (!D.size && !C.size && !back_ && !P.own && !K.calls) continue;
      pills.set(P.id, {...P, D, C, Dn, Cn, Dr, Cr, on, onIn, fine: fineOf(incidence), goes, ...K, ...(back_ ? {backTo: back_, backFrom: out.id, said: out.said} : {backTo: undefined})});
      continue;
    }
    if (!D.size && !C.size && !back_ && !K.calls) continue;
    pills.set(S.id, {id: S.id, steps: [S.step], D, C, Dn, Cn, Dr, Cr, on, onIn, ...(ran?.part ? {onPart: ran.part} : {}), fine: fineOf(incidence), dn: new Map(), cn: new Map(), goes, parent: S.parent, hue: S.hue, ...K, ...(back_ ? {backTo: back_, backFrom: out.id, said: out.said} : {})});
  }
  for (const P of [...pills.values()]) if (P.backTo && !pills.has(P.backTo)) delete P.backTo;
  for (const P of pills.values()) if (P.backTo) inc.set(`${P.backFrom}|back`, {way: "B", P: P.backFrom, k: P.backTo, p: P.id, c: P.backTo});
  // places with the same incidence are one block of the quotient with a multiplicity: the values that only one closed step takes
  // and no step makes are the same block (one neighbour, no maker), drawn as a count on the step and drawn apart when it opens.
  // A value the body makes in a frame of its own (`@`, made there by no step) stands in that frame, and a block of the
  // quotient holds no values of two frames: it is drawn by itself
  const joined = new Map(), at = new Map();
  for (const i of inc.values()) {
    if (i.way === "B" || i.way === "K") continue;
    const e = at.get(i.c) || {ways: new Set(), blocks: new Set()};
    e.ways.add(i.way); e.blocks.add(i.p); at.set(i.c, e);
  }
  const free = new Map();
  for (const [id, e] of at) {
    const pl = places.get(id);
    if (e.ways.size !== 1 || !e.ways.has("D") || e.blocks.size !== 1 || !pl || pl.at || !/^[tv]:/.test(id) || (pl.type && (opens(pl.type) || pl.type === V.route)) || famId(pl)) continue;
    const b = [...e.blocks][0], P = pills.get(b);
    if (!P || P.own || /^(unit|part):/.test(P.steps[0])) continue;
    if (!free.has(b)) free.set(b, []);
    free.get(b).push(id);
  }
  // a function of the overview opens to nothing, so what it takes stays drawn apart
  for (const [b, ids] of free) {
    if (ids.length < 2 || fineKeys || F.generators) continue;
    const P = pills.get(b);
    for (const id of ids) { P.D.delete(id); P.Dn?.delete(id); P.Dr?.delete(id); places.delete(id); joined.set(id, b); }
    P.folded = ids.length;
  }
  // where a box stands: in the smallest frame that holds all the steps that use it and the one that made it; a value no step
  // inside a step makes stands outside it, and a place of the world outside every step. In a plan of generators a type's home
  // is a fact of the plan (`F₀`'s, the smallest package that holds what makes and takes its family, or its library): the box
  // stands in the innermost frame drawn on the way to it, and so does the frame of its library
  const chainOf = fid => { const c = []; for (let f = fid; f; f = fFrames.get(f)?.parent) c.unshift(f); return c; };
  const stepFrame = f => !fFrames.get(f).synthetic && !fFrames.get(f).anchor;
  let homeAt = null;
  const homesOf = ids => {
    if (!homeAt) {
      homeAt = new Map();
      for (const [k, pl] of fp) if ("home" in pl) for (const b of new Set([q(k), famId(pl), libFrameOf(pl.type)])) if (b) { if (!homeAt.has(b)) homeAt.set(b, []); homeAt.get(b).push(pl.home); }
    }
    // the box a focus draws where it gives a type has the home of the type
    return ids.flatMap(id => homeAt.get(id) || homeAt.get(id.split("@" + OUT)[0]) || []);
  };
  const homeOf = (ids, world) => {
    const hs = F.generators && !world ? homesOf(ids) : [];
    if (hs.length) {
      let common = chainOf(hs[0]);
      for (const c of hs.slice(1).map(chainOf)) { let i = 0; while (i < common.length && i < c.length && common[i] === c[i]) i++; common = common.slice(0, i); }
      while (common.length && !frames.has(common[common.length - 1])) common.pop();
      return common.length ? common[common.length - 1] : null;
    }
    const cs = ids.flatMap(i => [...(users.get(i) || []), ...(makers.get(i) || [])]).map(chainOf), mk = ids.flatMap(i => makers.get(i) || []).map(chainOf);
    if (!cs.length || cs.some(c => !c.length)) return null;
    let common = cs[0];
    for (const c of cs.slice(1)) { let i = 0; while (i < common.length && i < c.length && common[i] === c[i]) i++; common = common.slice(0, i); }
    const i = common.findIndex(f => stepFrame(f) && (world || !mk.some(c => c.includes(f))));
    if (i >= 0) common = common.slice(0, i);
    while (common.length && !frames.has(common[common.length - 1])) common.pop();
    return common.length ? common[common.length - 1] : null;
  };
  return {places, pills, frames, homeOf, hidden, blocks, pillBlock, inc, drop, q, folded: joined};
};
// A step beyond the cut is the image of its whole body, made by the same `planBase` and `imageOf` as every closed step: its
// body unfolded one level, each of its calls cut in turn. Closing is a composite of closings (closing the calls, then the
// step, is closing the step), so this is the image of the body unfolded to its leaves, made without unfolding it: once for
// each function, call and set of callers that make its paths whole, whichever occurrence asks
const cutArrows = new Map(), makerSets = new Map(), siteIds = new WeakMap();
// the callers whose calls make a path whole for a touch the step reaches: the only ones its arrow depends on
const pathMakers = (step, on, alts = null) => {
  const k = `${SIDE}|${step}@${on || ""}${alts ? "!" + alts : ""}`;
  if (!makerSets.has(k)) makerSets.set(k, new Set([...reach(step, on, null, null, alts).nodes].flatMap(id => (byId.get(id)?.touches || []).flatMap(t => (t.by || []).flatMap(f => f.split("&").filter(g => !g.startsWith(USERS)))))));
  return makerSets.get(k);
};
let sites = 0;
const siteId = site => { if (!site) return "-"; if (!siteIds.has(site)) siteIds.set(site, ++sites); return siteIds.get(site); };
const cutArrow = key => {
  const i = treeInfo.get(key), made = pathMakers(i.step, i.on, callAlts(key));
  // unfolded, a call into a function already on the path stays closed (`routeTree`): the image depends on which of the
  // functions its body calls are on the path, as well as on the callers that make its paths whole (#237)
  const direct = new Set(callees(i.step, i.on, callAlts(key)).map(t => (byId.get(t)?.kind === "class" ? runsOf(t) || t : t)));
  const memo = [SIDE, i.step, i.on || "", siteId(i.site), [...(i.fed || [])].sort(), [...i.path, i.step].filter(f => made.has(f) || direct.has(f)).sort(), [...(i.before || [])].filter(f => made.has(f)).sort(), routeContext(key, i)].join("|");
  // a class route draws its own type apart from its kind: an arrow that holds neither that type nor the one of the route it
  // was made in is the same arrow in both
  const own = byId.get(V.route)?.kind === "class" && kindOf(V.route) !== V.route ? V.route : "";
  const hit = cutArrows.get(memo)?.find(r => r.own === own || (!r.types.has(r.own) && !r.types.has(own)));
  if (!hit) {
    const F = planBase([unfoldStep(key)]), P = imageOf(F, () => false, false, {fineKeys: true}).pills.get("n:" + key);
    // what the step hands on is at its own moment; the moment it has is its caller's to give
    const at = "@n:" + key, strip = k => (k.endsWith(at) ? k.slice(0, -at.length) : k);
    // the types its body holds, inside it as well as at its border: the route's fiber, on which its families are taken, is
    // the same whether the step is cut or open (#183)
    const r = {key, route: V.route, own, dom: new Map(), cod: new Map(), dn: new Map(), cn: new Map(), goes: P?.goes || new Map(), mult: {D: new Map(), C: new Map()}, places: new Map(), split: F.splitBy, errs: new Set(), types: typesOf(F)};
    // the instance it runs on, which its caller binds as it binds an opened step's (`runsOn`)
    if (F.receiver && P?.D?.has(F.receiver)) r.receiver = strip(F.receiver);
    // under the fold of the command line, what its parse makes inside the body is the entry's: the lines from the entry are
    // then the fine lines of what the parse made, each taken where its body takes it, as the route's own image counts them
    if (["cli", "script"].includes(byId.get(V.route)?.entry?.kind) && P?.D?.has("e:" + V.route)) {
      const Q = imageOf(F, () => false, true, {fineKeys: true}), B = Q.pills.get("n:" + key), e = "e:" + V.route;
      const fromEntry = [...(B?.D?.keys() || [])].filter(k => k === e || Q.hidden.has(F.places.get(k)?.at));
      if (Q.hidden.size && fromEntry.length) r.fold = fromEntry.reduce(([c, cr], k) => [c + (B.Dn?.get(k) || 1), cr + (B.Dr?.get(k) || 0)], [0, 0]);
    }
    for (const [way, m, n, far, names, into] of [["D", P?.D, P?.Dn, P?.Dr, r.dn, r.dom], ["C", P?.C, P?.Cn, P?.Cr, r.cn, r.cod]]) for (const [k, flag] of m || []) {
      // what it hands on keeps the name that holds it, also one its call gives by no name, which the caller's own code reads
      // (`#..`, `Node::uses`), and a value of no type of the code's, which is its name (#183)
      const s = strip(k), pl = F.places.get(k), nm = way === "D" ? pl?.name : pl?.held || (pl?.name?.startsWith("#") || k.startsWith("v:") ? pl?.name : undefined);
      into.set(s, flag);
      // an error it hands on is one by the value at its moment, whatever the place of its type says (#183)
      if (way === "C" && pl?.err) r.errs.add(s);
      r.mult[way].set(s, [n?.get(k) || 1, far?.get(k) || 0]);
      r.places.set(s, F.places.get(s) || {...pl, id: s, at: undefined});
      if (nm) names.set(s, nm);
    }
    // a value it hands on that its body made to hold, in a part, what a value it was handed holds in a part (`other.take(self
    // .fig, ..)`, `self.right.take(self.left.fig, ..)`): the caller says which values those are
    const handed = [...(P?.D?.keys() || [])];
    r.holds = [...(P?.C?.keys() || [])].flatMap(c => F.heldOf(c).flatMap(([cp, [h, hp, whole]]) => {
      if (h === (F.originOf.get(c) || c) && hp === cp) return [];
      const d = handed.find(d => (F.originOf.get(d) || d) === h);
      if (d) return [[strip(c), cp, strip(d), hp, !!whole]];
      const [e, ep] = handed.flatMap(d => F.heldOf(d).filter(([, [h2, hp2]]) => h2 === h && hp2 === hp).map(([dp]) => [d, dp]))[0] || [];
      return e ? [[strip(c), cp, strip(e), ep, !!whole]] : [];
    }));
    if (!cutArrows.has(memo)) cutArrows.set(memo, []);
    cutArrows.get(memo).push(r);
  }
  // planned by itself, a step's figures are its call's: the figures of another call of the step are this call's
  // its figures are named by the occurrence that makes them or the value that holds them: another call's are this call's
  // a command line's names come from the entry of the route the step is planned in
  const r = hit || cutArrows.get(memo).at(-1), fig = "w:Screen:fig:", esc = r.key.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), entry = "e:" + r.route;
  const re = k => (k === entry ? "e:" + V.route : r.key === key || !k.startsWith(fig) ? k : k.replace(new RegExp(esc + "(?=[/|~@^]|$)", "g"), key));
  const copy = m => new Map([...m].map(([k, v]) => [re(k), v]));
  // what it hands on as an error leaves by its border beside its result (#138)
  const errs = new Set([...r.errs].map(re));
  return {dom: copy(r.dom), cod: copy(r.cod), dn: copy(r.dn), cn: copy(r.cn), goes: copy(r.goes), mult: {D: copy(r.mult.D), C: copy(r.mult.C)}, places: new Map([...r.places].map(([k, pl]) => [re(k), k === entry ? entryPlace(V.route) : {...pl, id: re(k)}])), split: r.split, errs, holds: r.holds, types: r.types, receiver: r.receiver && re(r.receiver), fold: r.fold};
};
// What a step's arrow reads of the route it is planned in, beyond the calls that lead to it: which places the route serves
// that the step only gives their shape (`contentOf`), whether a touch it reaches is made whole by the route's users
// (`users_of`), the kind of the route (a notebook shows its figures, a command line feeds names from the entry), whether the
// step is a door of the route's class or builds it; and, where the arrow holds it, the route's own type that stands apart from its
// kind (`cutArrow`). Routes that agree on these plan the step to one arrow, so all routes of a kind make each arrow once
// of the touches a step reaches, those a route may serve (a shape, a connection, a test) and whether one is made whole by a
// route's users: what is the same in every route
const servable = new Map();
const servableOf = (step, on, alts) => {
  const k = `${SIDE}|${step}@${on || ""}${alts ? "!" + alts : ""}`;
  if (!servable.has(k)) {
    const touches = [...reach(step, on, null, null, alts).nodes].flatMap(id => [...(byId.get(id)?.touches || []), ...(byId.get(id)?.instead || [])]).filter(has);
    servable.set(k, {users: touches.some(t => (t.users_of || []).length || (t.by || []).some(f => f.includes(USERS))), shapes: touches.filter(t => t.test || t.shape || isOpen(t))});
  }
  return servable.get(k);
};
const routeContext = (key, i) => {
  const r = byId.get(V.route), {served} = contentOf([V.route], `${SIDE}|${V.route}|${V.kind}`), {users, shapes} = servableOf(i.step, i.on, callAlts(key));
  return [r?.entry?.kind || "", isDoorOf(key) ? 1 : 0, i.built || "", users ? V.route : "", shapes.map(t => (served(t) ? 1 : 0)).join("")].join("^");
};
// the types a plan holds: those of its places, and those the bodies of its steps beyond the cut hold
const typesOf = F => new Set([...[...F.places.values()].map(p => p.type).filter(Boolean), ...[...F.pills.values()].flatMap(P => [...(P.types || [])])]);
// Opening one more box must refine the picture and nothing else. For each box that can be opened (a closed step, a closed
// family), the picture with that box open is taken from the same finest plan and held to the one that is drawn: each of its
// boxes lies in one box of the drawn one, every line of the drawn one is the image of a line of the open one, and no line of
// the open one that crosses a block's border is missing from the drawn one
const refines = (A, B) => {
  const out = [], phi = [new Map(), new Map()];
  // a call is a channel of its own, a line between two blocks; one that falls inside a block is internal to it
  const between = i => i.way === "B" || i.way === "K", tag = i => (i.way === "K" ? "~calls" : "");
  const lines = M => new Set([...M.inc.values()].filter(i => !M.folded.has(i.c)).map(i => (i.way === "D" ? `${i.c}>${i.p}` : `${i.p}>${i.c}${tag(i)}`)));
  const mapTo = (i, way) => { const a = A.pillBlock.get(i.P), c = between(i) ? A.pillBlock.get(i.k) : (A.folded.get(A.q(i.k)) || A.q(i.k)); return a && c && !(i.way === "K" && a === c) ? (way === "D" ? `${c}>${a}` : `${a}>${c}${tag(i)}`) : null; };
  for (const i of B.inc.values()) {
    const a = A.pillBlock.get(i.P), c = between(i) ? A.pillBlock.get(i.k) : A.q(i.k);
    for (const [n, from, to] of [[0, i.p, a], [1, i.c, c]]) if (to) { if (phi[n].has(from) && phi[n].get(from) !== to) out.push(`box ${from} lies in ${phi[n].get(from)} and in ${to}`); phi[n].set(from, to); }
  }
  const la = lines(A), img = new Set();
  for (const [key, i] of B.inc) {
    // what a block made and takes inside is no line of its border
    const gone = A.drop.get(key);
    if (gone === "internal" && !A.places.has(A.q(i.k))) continue;
    const l = mapTo(i, i.way === "D" ? "D" : "C");
    if (l) img.add(l);
  }
  for (const l of la) if (!img.has(l)) out.push(`lost ${l}`);
  for (const l of img) if (!la.has(l)) { const [x, y] = l.split(">"); if (x !== y) out.push(`more ${l}`); }
  return out;
};
// A closed block of the code's hierarchy opens as the page opens it: a part into its packages, a package into what it holds
const openBlock = step => {
  if (step.startsWith("part:")) return ["part", step.slice(5), () => V.open.parts.add(step.slice(5))];
  if (step.startsWith("unit:")) return ["package", step.slice(5), () => V.open.units.add(step.slice(5))];
  if (step.startsWith("cls:")) return ["class", step.slice(4), () => V.open.classes.add(step.slice(4))];
  if (step.startsWith("fam:")) return ["base", step.slice(4), () => V.open.bases.add(step.slice(4))];
  return ["step", step, () => V.open.steps.add(step)];
};
const checkOpenings = (F, view, folded, opened = isOpenKey) => {
  const faults = [], open = V.open, was = Object.fromEntries(["steps", "families", "units", "parts", "classes", "bases", "libraries"].map(k => [k, new Set(open[k])]));
  const tries = [
    ...[...view.blocks.values()].filter(B => B.frame && !B.frame.synthetic).map(B => openBlock(B.frame.step)),
    ...[...new Set([...view.places.values()].filter(p => p.type && opens(p.type) && !open.families.has(p.type)).map(p => familyOf(p.type)))].map(f => ["family", f, () => open.families.add(f)]),
    ...[...view.places.values()].filter(p => libOfBox(p.type)).map(p => ["library", libOfBox(p.type), () => libOpen(libOfBox(p.type), true)]),
  ];
  for (const [kind, what, apply] of tries) {
    try { apply(); const B = imageOf(F, opened, folded); for (const f of refines(view, B)) faults.push(`opening ${kind} ${what}: ${f}`); }
    finally { for (const k of Object.keys(was)) open[k] = new Set(was[k]); }
  }
  return faults;
};
// `opened`: the boxes the reader has open; `coarsest`: the boxes open in the coarsest picture, only the route in a route
const coarsen = (F, opened = isOpenKey, coarsest = key => key === V.route) => {
  const foldable = ["cli", "script"].includes(byId.get(V.route)?.entry?.kind), folded = foldable && !V.open.places.has("e:" + V.route);
  const view = imageOf(F, opened, folded);
  // which side a place of the world stands on is decided by the coarsest picture
  const top = imageOf(F, coarsest, foldable);
  const roles = new Map();
  const role = k => { if (!roles.has(k)) roles.set(k, {reads: false, writes: false, open: false, used: false, found: F.found.has(k), updated: F.updated.has(k)}); return roles.get(k); };
  for (const P of top.pills.values()) for (const [k, s] of P.goes || []) {
    // whether a read is used is a fact of the step's body: what it gives reaches the step's codomain, or it is a check
    const r = role(k);
    r.reads ||= s.has("read"); r.writes ||= s.has("write"); r.open ||= s.has("open"); r.used ||= s.has("use");
  }
  // the storage quotient and the fold of the disk are taken on the places of the finest plan, whatever is open
  const ways = new Map();
  for (const P of F.pills.values()) for (const [way, m] of [["in", P.D], ["out", P.C]]) for (const k of m.keys()) { if (!ways.has(k)) ways.set(k, new Set()); ways.get(k).add(way); }
  return {places: view.places, pills: view.pills, frames: view.frames, folded: view.folded, roles, home: view.homeOf, fine: {places: F.places, pills: F.pills, ways}, oracle: window.ATLAS_ORACLE ? checkOpenings(F, view, folded, opened) : null};
};
// whether a step of a union runs a function whose own arrow B changed
const stepChanged = steps => !!DIFF && steps.some(s => byId.get(stepOf(s))?.ds === "changed");
// Siblings that draw the same lines on the finest plan (the same places, versions and channels) are one pill: a quotient of
// the picture's steps, so it is the same whatever else is open, and each of its lines stands for the lines of all of them. A
// call is a line of the plan as data is, so siblings are one pill only where they call and are called alike, and a call to a
// member is a call to the pill it joined. In a union, only siblings that both readings, or the same one, hold, and that changed
// alike. A step the reader opened stands on its own: opening the pill refines the quotient into its members. A box of the
// code's hierarchy (a part, a package) stands on its own
const siblings = C => {
  const {pills} = C, merged = new Map(), joinedTo = new Map(), callers = new Map();
  for (const P of pills.values()) for (const b of P.calls || []) { if (!callers.has(b)) callers.set(b, []); callers.get(b).push(P.id); }
  const counts = (P, n) => P[n] || new Map([...(n[0] === "D" ? P.D : P.C)].filter(([, r]) => n[1] === "n" || r).map(([k]) => [k, 1]));
  for (const P of [...pills.values()]) {
    if (P.own || P.hue || isBlock(P.steps[0]) || P.steps.some(st => V.open.steps.has(st))) continue;
    const lines = (P.fine ?? [...P.D.keys()].sort() + ">" + [...P.C.keys()].sort()) + "|" + [...(P.calls || [])].sort() + "<" + (callers.get(P.id) || []).sort();
    const key = (P.parent || "") + "|" + lines + "|" + (P.backTo || "") + "|" + [...(P.sides || [])].sort() + "|" + stepChanged(P.steps);
    const Q = merged.get(key);
    if (!Q) { merged.set(key, P); continue; }
    for (const n of ["Dn", "Cn", "Dr", "Cr"]) { const q = counts(Q, n); counts(P, n).forEach((c, k) => q.set(k, (q.get(k) || 0) + c)); Q[n] = q; }
    for (const n of ["aDn", "aCn", "aDr", "aCr", "on"]) if (Q[n] && P[n]) P[n].forEach((c, k) => Q[n].set(k, (Q[n].get(k) || 0) + c));
    if (Q.onIn && P.onIn) P.onIn.forEach((g, k) => { if (!Q.onIn.has(k)) Q.onIn.set(k, g); });
    Q.steps = [...Q.steps, ...P.steps]; P.D.forEach((r, k) => Q.D.set(k, Q.D.get(k) && r)); P.C.forEach((r, k) => Q.C.set(k, Q.C.get(k) && r)); joinGoes(Q.goes, P.goes);
    for (const [qs, ps] of [[Q.Ds, P.Ds], [Q.Cs, P.Cs]]) ps?.forEach((s, k) => qs.set(k, new Set([...(qs.get(k) || []), ...s])));
    joinedTo.set(P.id, Q);
    pills.delete(P.id);
  }
  for (const P of pills.values()) if (P.steps.length > 1) { joinedTo.set(P.id, P); P.id = "n:" + P.steps.join("+"); }
  C.pills = new Map([...pills.values()].map(P => [P.id, P]));
  const callee = b => joinedTo.get(b)?.id ?? b;
  for (const P of C.pills.values()) {
    if (P.calls) P.calls = new Set([...P.calls].map(callee));
    if (P.Ks) { const Ks = new Map(); P.Ks.forEach((s, b) => Ks.set(callee(b), new Set([...(Ks.get(callee(b)) || []), ...s]))); P.Ks = Ks; }
  }
  return C;
};
// The order of the places on the disk taken on a picture (`meetsOf`): a place that stands in a closed place is drawn as it,
// whose box stands for both, and an opened place that frames what the picture draws is a frame of its id around its own place.
// Each line to a place goes to the box it is drawn as; `C.meets` holds the frames (`frames`: id, title, the boxes in it and the
// frame around it) and the places of the picture the order took (`took`)
const meet = C => {
  const drawn = new Set([...C.places.keys()].filter(k => filePath(k)));
  const {to, parent, open} = meetsOf(drawn);
  const took = new Set([...to.keys(), ...to.values(), ...open]);
  for (const k of parent.keys()) if (!k.endsWith("~own")) took.add(k);
  C.meets = {frames: new Map(), took};
  if (!took.size) return C;
  const img = k => to.get(k) ?? (open.has(k) ? ownPlace(k) : k);
  const and = (m, f) => { if (!m) return m; const out = new Map(); m.forEach((r, k) => out.set(f(k), out.has(f(k)) ? out.get(f(k)) && r : r)); return out; };
  const sum = (m, f) => { if (!m) return m; const out = new Map(); m.forEach((n, k) => out.set(f(k), (out.get(f(k)) || 0) + n)); return out; };
  const union = (m, f) => { if (!m) return m; const out = new Map(); m.forEach((s, k) => out.set(f(k), new Set([...(out.get(f(k)) || []), ...s]))); return out; };
  for (const P of C.pills.values()) {
    P.D = and(P.D, img); P.C = and(P.C, img);
    for (const n of ["Dn", "Cn", "Dr", "Cr", "aDn", "aCn", "aDr", "aCr", "on"]) P[n] = sum(P[n], img);
    for (const n of ["Ds", "Cs"]) P[n] = union(P[n], img);
  }
  const members = new Map();
  for (const [p, c] of to) { if (!members.has(c)) members.set(c, [c]); members.get(c).push(p); }
  for (const [c, ms] of members) {
    const q = C.places.get(c), sides = q.sides && new Set(ms.flatMap(m => [...(C.places.get(m)?.sides || [])]));
    C.places.set(c, {...q, label: `${q.label} · ${ms.length - 1}`, short: `${q.short ?? q.label} · ${ms.length - 1}`, members: ms, folded: filePath(c), ...(sides ? {sides} : {})});
  }
  for (const p of to.keys()) C.places.delete(p);
  for (const q of open) {
    const p = C.places.get(q);
    C.places.delete(q);
    C.places.set(ownPlace(q), {...p, id: ownPlace(q), members: [q]});
    placeGlyph.set(ownPlace(q), placeGlyph.get(q));
    C.meets.frames.set(q, {id: q, label: p.label, short: p.short, dir: filePath(q), members: [q], kids: new Set(), parent: parent.get(q)});
  }
  for (const [k, q] of parent) C.meets.frames.get(q).kids.add(k);
  // a frame stands for the places of the finest plan its boxes stand for
  const finesIn = k => C.meets.frames.has(k) ? [...C.meets.frames.get(k).kids].flatMap(finesIn) : C.places.get(k)?.members || [k];
  for (const F of C.meets.frames.values()) F.members = finesIn(F.id);
  return C;
};
// The picture the page draws is the coarse plan with its siblings that draw alike merged (`siblings`) and its places ordered
// on the disk (`meet`). One reading of a union is not taken alone: the page takes the union of the two
const quotients = C => meet(siblings(C));
// A focus is the detail the reader asked for of its packages, so each of its boxes stands on its own, named: siblings that
// draw alike are merged where a picture has an order to keep short, never in a focus
const alike = C => (SIDE ? C : V.focus.size && !V.route ? meet(C) : quotients(C));
// ---- the overview is the image of one fine plan of generators ----
// A view with no route has no order between its arrows, so its fine plan `F₀` has no moments: the functions of the code,
// each with its own arrow (sentence 6: a package shows what its own code does, not what it reaches through another), a type
// as one place, what makes it and what takes it sharing it, and the places of the world. Its frames are the code's
// hierarchy: parts, packages, subpackages, modules. What the reader has open is the map `q`, as on a route: a function goes
// to its outermost closed package, and a type is internal to a closed package that holds every function that makes or takes
// it. A call is a line of its own channel, from the caller to the callee.
// Without the test code (`V.tests` off) `F₀` is built on the fiber of the code where the function is no test code: the
// functions, packages and parts of the program alone, and of the types and places what they make, take and touch. A
// package holds test code and ordinary code side by side, so the predicate is not saturated by the package quotient: the
// fiber is taken first, and what is open is the quotient of what is left
const overviewOpen = key => (key.startsWith("part:") ? V.open.parts.has(key.slice(5)) : key.startsWith("unit:") ? V.open.units.has(key.slice(5)) || V.open.flat.has(key.slice(5)) : key.startsWith("cls:") ? V.open.classes.has(key.slice(4)) : key.startsWith("fam:") ? V.open.bases.has(key.slice(4)) : true);
// The code's hierarchy goes on below a module, by composition and by base class (sentence 4). A class holds its constructor
// and its methods: `Self × A → B ≅ Self → (A → B)`, so the constructor gives an arrow and the class closed is one block,
// the value between its constructor and its methods internal to it (mathematics.md, "Currying: a class is the arrow it
// carries"). The classes of a package that keep the promise of one base are one block above them, named by the base and
// counting them (`BaseAggregator · 5`): the quotient by base class, taken on functions. A level with a single child is
// passed through, as a package's is: a class of one function is that function, a base of one class that class, a base
// whose only child is a base that one, and a base that holds every function of its package is the package.
// `leafOf` holds each function's package (a frame of `frames`, with its unit in `unitOfLeaf`); each function is moved to the
// innermost block that holds it
// whether a class is a base or keeps the promise of it, along the first base of the code's each names
const descends = (c, b) => { for (let x = c, i = 0; x && i < 64; x = (BASES.get(x) || []).find(y => byId.get(y) && !byId.get(y).library), i++) if (x === b) return true; return false; };
// the base of the code that has no base, and the mark of the block of a base's own classes, in a block's step
const NO_BASE = "~none", OWN_CLASSES = "~own";
// the code a class's block or a base's holds: the class with its functions; the classes of the base in the block's package
const blockHolds = step => {
  if (step.startsWith("cls:")) { const c = step.slice(4); return n => n.id === c || n.cls === c; }
  const [b, at] = step.slice(4).split("@"), own = at.endsWith(OWN_CLASSES), u = own ? at.slice(0, -OWN_CLASSES.length) : at;
  const classOf = n => (n.kind === "class" ? n.id : n.cls), codeBase = c => (BASES.get(c) || []).find(y => byId.get(y) && !byId.get(y).library);
  if (b === NO_BASE) return n => inUnit(n.id, u) && !codeBase(classOf(n));
  if (own) return n => inUnit(n.id, u) && (classOf(n) === b || codeBase(classOf(n)) === b);
  return n => inUnit(n.id, u) && descends(classOf(n), b);
};
// the blocks below a package that hold a symbol, opened: its class's, and each base's of the plan last made
const openBlocksOf = n => {
  const c = n.kind === "class" ? n.id : n.cls;
  if (!c) return;
  V.open.classes.add(c);
  for (const k of BLOCK_TITLE.keys()) if (k.startsWith("fam:") && blockHolds(k)(n)) V.open.bases.add(k.slice(4));
};
const isFunction = n => ["function", "method"].includes(n.kind);
// A base's block says how many boxes it holds: the classes whose functions stand in it, and the functions of no class. The
// count is the reading's that is drawn, of the functions that stand in its plan (`stand`)
const countBlocks = (frames, stand) => {
  const held = new Map();
  for (const [id, at] of stand) {
    const n = byId.get(id);
    if (!isFunction(n) || n.declared) continue;
    for (let f = frames.get(at); f; f = frames.get(f.parent)) if (f.said) { if (!held.has(f)) held.set(f, new Set()); held.get(f).add(n.cls && byId.has(n.cls) ? n.cls : id); }
  }
  for (const [f, boxes] of held) { f.title = `${f.said} · ${boxes.size}`; BLOCK_TITLE.set(f.step, f.title); }
};
const classBlocks = (frames, leafOf, unitOfLeaf, kept) => {
  for (const k of [...BLOCK_TITLE.keys()]) if (/^(cls|fam):/.test(k)) BLOCK_TITLE.delete(k);
  const byLeaf = new Map(), declared = [], restOf = new Map();
  for (const [id, leaf] of leafOf) {
    const n = byId.get(id);
    // a method its base only declares runs no body and has no arrow: no function a block counts
    if (!isFunction(n)) continue;
    if (n.declared) { declared.push([id, leaf, n.cls]); continue; }
    if (!byLeaf.has(leaf)) byLeaf.set(leaf, {all: 0, classes: new Map(), loose: []});
    const L = byLeaf.get(leaf);
    L.all++;
    if (!n.cls || !byId.has(n.cls)) { L.loose.push(id); continue; }
    if (!L.classes.has(n.cls)) L.classes.set(n.cls, []);
    L.classes.get(n.cls).push(id);
  }
  // the base of the code's a class keeps the promise of: the first it names, in the reading drawn and of the code drawn
  const baseOf = c => (BASES.get(c) || []).find(b => { const n = byId.get(b); return n && !n.library && n.kind === "class" && has(n) && kept(n) && edgeOn(c, b, "inherits"); }) || null;
  for (const [leaf, L] of byLeaf) {
    const unit = unitOfLeaf.get(leaf), kids = new Map(), roots = new Set(), count = new Map();
    for (const c of L.classes.keys()) {
      const seen = new Set([c]);
      let x = c;
      for (let b = baseOf(x); b && !seen.has(b); x = b, b = baseOf(x)) { seen.add(b); if (!kids.has(b)) kids.set(b, new Set()); kids.get(b).add(x); }
      if (x !== c) roots.add(x);
      for (const b of seen) count.set(b, (count.get(b) || 0) + (b === c ? 0 : 1));
    }
    // a class's block where it holds two functions or more, else its one function stands for it
    const place = (c, parent) => {
      const fns = L.classes.get(c) || [];
      let at = parent;
      if (fns.length > 1) {
        at = "n:cls:" + c;
        BLOCK_TITLE.set("cls:" + c, typeLabel(c));
        frames.set(at, {id: at, step: "cls:" + c, parent, hue: null, title: typeLabel(c)});
      }
      for (const id of fns) leafOf.set(id, at);
    };
    const size = b => (count.get(b) || 0) + (L.classes.has(b) ? 1 : 0);
    const functionsIn = b => (L.classes.get(b)?.length || 0) + [...(kids.get(b) || [])].reduce((n, k) => n + functionsIn(k), 0);
    const emit = (b, parent) => {
      const below = [...(kids.get(b) || [])];
      if (!below.length) { place(b, parent); return; }
      const through = size(b) < 2 || (below.length === 1 && !L.classes.has(b) && kids.has(below[0])) || functionsIn(b) === L.all;
      let at = parent;
      if (!through) {
        const step = `fam:${b}@${unit}`;
        at = "n:" + step;
        frames.set(at, {id: at, step, parent, hue: null, said: typeLabel(b), base: b});
      }
      // the quotient by base class sends a class to the base it names: the classes that name `b` itself are one block
      // beside the blocks of the bases below it, where there are both
      const own = [...(L.classes.has(b) ? [b] : []), ...below.filter(k => !kids.has(k))], deeper = below.filter(k => kids.has(k));
      let mine = at;
      if (!through && deeper.length && own.length > 1) {
        const step = `fam:${b}@${unit}${OWN_CLASSES}`;
        mine = "n:" + step;
        frames.set(mine, {id: mine, step, parent: at, hue: null, said: `only ${typeLabel(b)}`, base: b});
      }
      for (const c of own) place(c, mine);
      for (const k of deeper) emit(k, at);
    };
    const placed = new Set();
    for (const r of roots) { emit(r, leaf); const mark = b => { placed.add(b); (kids.get(b) || []).forEach(mark); }; mark(r); }
    // and what names no base is the class of the quotient that is left: one block beside the bases', where the package has
    // a base's block and two boxes or more outside it
    const bare = [...L.classes.keys()].filter(c => !placed.has(c)), based = [...frames.values()].some(f => f.parent === leaf && f.step.startsWith("fam:"));
    let rest = leaf;
    if (based && bare.length + L.loose.length > 1) {
      const step = `fam:${NO_BASE}@${unit}`;
      rest = "n:" + step;
      frames.set(rest, {id: rest, step, parent: leaf, hue: null, said: "no base class"});
      for (const id of L.loose) leafOf.set(id, rest);
    }
    for (const c of bare) place(c, rest);
    restOf.set(leaf, rest);
  }
  // a method a base declares stands where a call into the family runs one of its overrides: in the base's block, where
  // the base has one, else with what names no base
  for (const [id, leaf, c] of declared) { const at = `n:fam:${c}@${unitOfLeaf.get(leaf)}`; leafOf.set(id, frames.has(at) ? at : restOf.get(leaf) || leaf); }
};
// the place a part's routes are served at over HTTP: what requests them goes out to it, its routes come in from it
const httpAt = p => ({id: "w:Web:http:" + p, label: `HTTP(${p})`, short: `HTTP(${p})`, kind: "world"});
// The code of the routes of the kind the reader picked (`V.kind`): every function a route of the kind reaches (`runs`),
// and with them the class, the module and the packages each lies in (`around`); all the code where no kind is picked
const kindCodes = new Map();
const kindCode = () => {
  if (!V.kind) return null;
  const key = `${SIDE}|${V.kind}|${V.part}`;
  if (!kindCodes.has(key)) {
    const runs = new Set(), around = new Set();
    for (const e of overviewEntries()) for (const id of [e.id, ...reach(e.id, null, e.id).nodes]) {
      runs.add(id);
      // what a function stands in: its class by its own name, and its module, which a method written outside its class's module does not name
      for (const at of [id, byId.get(id)?.module || ""]) for (let i = at; i; i = i.includes(".") ? i.slice(0, i.lastIndexOf(".")) : "") around.add(i);
    }
    kindCodes.set(key, {runs, around});
  }
  return kindCodes.get(key);
};
// The map every reading of a comparison is drawn through (mathematics.md, "Yoneda: what changed"): the overview's fine plan
// last made with no reading picked, which of a comparison is the union's. A reading takes from it the block each function
// stands in and the home of each type, as it takes the libraries and homes that fold (`LIBRARIES`, `HOMED`) and the packages
// in focus (`FOCUS`): a plan of one reading makes none of them, so it is made after the union's (`united`)
let MAP = null;
// what `f` makes of the reading `s`
const inSide = (s, f) => { const was = SIDE; SIDE = s; try { return f(); } finally { SIDE = was; } };
const overviewBase = () => {
  const places = new Map(), pills = new Map(), frames = new Map(), leaves = [];
  const addPlace = p => { if (!places.has(p.id)) places.set(p.id, p); return p.id; };
  // in one reading of a union, a package is there while code of it is, and without the test code while code of the program
  // is; a level with a single child is passed through
  // the routes of a kind are a fiber of the program: the code a route of the kind reaches, and no other (`kindCode`), each
  // function with the lines the program's picture draws of it, so a path a caller outside the kind makes whole stays whole
  const tests = V.tests || V.kind === "test", mine = kindCode();
  const inProgram = n => tests || !testCode(n), kept = n => inProgram(n) && (!mine || !n || mine.around.has(n.id));
  const shown = u => (MAKEFILES.has(u) && (!V.kind || V.kind === "make")) || (!SIDE || held("u:" + u, n => inUnit(n.id, u))) && ((tests && !mine) || held(`u:${u}~program|${V.kind}|${tests}`, n => inUnit(n.id, u) && kept(n)));
  const units = (us, part, parent) => {
    for (const u of us.filter(shown)) {
      const fid = "n:unit:" + u, below = u.endsWith("$") || MAKEFILES.has(u) ? [] : unitsBelow(u);
      frames.set(fid, {id: fid, step: "unit:" + u, parent, hue: null, title: stepName("unit:" + u)});
      // a package opened by base class holds its functions itself, whatever module each is written in
      if (below.length > 1 && !V.open.flat.has(u)) units(below, part, fid);
      else leaves.push([u, part, fid]);
    }
  };
  const parts = multi && !V.part;
  if (parts) {
    for (const p of PARTS.filter(p => (!SIDE || held("p:" + p.id, n => partOf(n) === p.id)) && ((tests && !mine) || held(`p:${p.id}~program|${V.kind}|${tests}`, n => partOf(n) === p.id && kept(n))))) {
      const fid = "n:part:" + p.id;
      frames.set(fid, {id: fid, step: "part:" + p.id, parent: null, hue: null, title: stepName("part:" + p.id)});
      units(topUnits(p.id), p.id, fid);
    }
  } else units(topUnits(V.part || partOf({})), V.part || partOf({}), null);
  // each function of the code in the package that holds it, the smallest the overview opens to
  const leafOf = new Map();
  for (const n of OWN) {
    if (!has(n) || !kept(n) || (mine && !mine.runs.has(n.id))) continue;
    const l = leaves.find(([u, p]) => partOf(n) === p && inUnit(n.id, u));
    if (l) leafOf.set(n.id, l[2]);
  }
  const pillOf = id => {
    if (!pills.has("n:" + id)) pills.set("n:" + id, {id: "n:" + id, steps: [id], D: new Map(), C: new Map(), goes: new Map(), whole: new Map(), parent: leafOf.get(id), hue: null});
    return pills.get("n:" + id);
  };
  // the places a function's own code touches, but where the code only makes sure of a place the routes read or write. A
  // touch whose path its callers make whole is there where one conjunction of them is (`Touch::by`, a monotone formula):
  // each line keeps its formula (`whole`, none where the touch's own code makes the path whole), and without the test code
  // the formula is read with the test code false
  const content = () => contentOf(entries.filter(e => has(e) && e.entry.kind !== "test" && (!V.part || partOf(e) === V.part) && inProgram(e)).map(e => e.id), `${SIDE}|null|${V.part}|false|${tests}`);
  const {found, updated} = content();
  // the union of two readings draws a touch that either draws
  const readings = (DIFF && !SIDE ? ["a", "b"] : [SIDE]).map(s => [s, inSide(s, content).served]);
  const served = t => readings.every(([s, of]) => (s && !inReading(t, s)) || of(t));
  const conditionsOf = t => (t.by || []).length || (t.users_of || []).length
    ? [...(t.users_of || []).map(e => [e]), ...(t.by || []).map(f => f.split("&").map(g => (g.startsWith(USERS) ? g.slice(USERS.length) : g)))]
    : null;
  for (const id of leafOf.keys()) {
    const back = new Set(arrowOf(id)?.own_reads_back || []);
    for (const tc of (byId.get(id).touches || []).filter(has)) {
      if (served(tc) || (isIn(tc) && !tc.shape && back.has(tc.place.id))) continue;
      const cs = conditionsOf(tc);
      if (cs && !cs.some(c => c.every(g => inProgram(byId.get(g))))) continue;
      const P = pillOf(id), k = addPlace(worldPlaceOf(tc, true)), w = P.whole.get(k);
      go(P.goes, tc);
      (isIn(tc) ? P.D : P.C).set(k, false);
      P.whole.set(k, w === null || !cs ? null : [...(w || []), ...cs]);
    }
  }
  // a type of data that the code makes or takes is one place, from each function that makes it (gives it back, builds
  // it, changes it) to each that takes it: a function's codomain is what it gives back, whether or not another function
  // of the code takes it. The picture draws a family as one box, so a type's home is the smallest package that holds
  // every function that makes or takes a type of its family: a family no other package uses is internal to the package
  // that uses it, and one that a package makes and another takes crosses the border between them. A library closed is one
  // box too, so a type of a library that is a box of its own has the home of every type of the library
  const chainOf = fid => { const c = []; for (let f = fid; f; f = frames.get(f)?.parent) c.unshift(f); return c; };
  const homeOf = fids => {
    let common = null;
    for (const c of fids.map(chainOf)) { if (!common) { common = c; continue; } let i = 0; while (i < common.length && i < c.length && common[i] === c[i]) i++; common = common.slice(0, i); }
    return common?.length ? common[common.length - 1] : undefined;
  };
  const {makes, takes} = usesOf();
  const used = new Map();
  for (const t of new Set([...makes.keys(), ...takes.keys()])) {
    if (!isData(t)) continue;
    const mk = [...(makes.get(t) || [])].filter(x => leafOf.has(x)), tk = [...(takes.get(t) || [])].filter(x => leafOf.has(x));
    if (mk.length || tk.length) used.set(t, [mk, tk]);
  }
  // the library each type is of, where it holds two of the plan's types or more, is a box of its own: closed, all its types are
  // one box, so they share one home, as a family's do
  if (!SIDE) { HOMED = new Map(); HOME_TITLE = new Map(); LIBRARIES = librariesOf(used.keys()); }
  const block = t => libFrameOf(t) || familyOf(t);
  const kin = new Map(), homes = new Map();
  for (const [t, [mk, tk]] of used) { const f = block(t); if (!kin.has(f)) kin.set(f, []); kin.get(f).push(...mk, ...tk); }
  for (const [t, [mk, tk]] of used) {
    // a type every function that makes it hands on as an error is an error of the program: counted on those functions
    // where none takes it (`foldErrors`)
    const k = addPlace({...typePlace(t), home: undefined, ...(mk.length && mk.every(x => errorsOf(x).has(t)) ? {err: true} : {})});
    homes.set(k, kin.get(block(t)));
    for (const x of mk) pillOf(x).C.set(k, false);
    for (const x of tk) pillOf(x).D.set(k, false);
  }
  // between parts, a route served over HTTP comes in through its part's place, and a request to another part's routes goes out
  // to that part's
  if (parts) {
    for (const e of entries) if (has(e) && leafOf.has(e.id) && e.entry.kind === "route" && /^[A-Z|]+ \//.test(e.entry.label)) pillOf(e.id).D.set(addPlace(httpAt(partOf(e))), false);
    for (const e of D.edges) {
      if (e.kind !== "requests" || !has(e) || !leafOf.has(e.src)) continue;
      const a = partOf(byId.get(e.src)), b = partOf(byId.get(e.dst) || {});
      if (a !== b) pillOf(e.src).C.set(addPlace(httpAt(b)), false);
    }
  }
  // building a class runs its initializer: a call of that function. A class built from its fields runs no code of the
  // project's, and building it is the line to the type it makes, no call
  const calls = new Map();
  for (const e of D.edges) {
    const to = e.kind === "instantiates" ? runsOf(e.dst) : e.kind === "calls" ? e.dst : null;
    if (!to || !has(e) || e.src === to || !leafOf.has(to)) continue;
    // a function the program calls from outside the kind's code stands in the fiber, the call does not
    if (!leafOf.has(e.src)) { const n = mine && byId.get(e.src); if (n && !n.library && inProgram(n)) pillOf(to); continue; }
    pillOf(e.src); pillOf(to);
    calls.set(`${e.src}>${to}`, [e.src, to]);
  }
  // the hierarchy below a package is taken of the functions that stand in the plan, each then in its class or base, and a
  // type's home is the smallest block that holds every function that makes or takes a type of its family
  const stand = new Map([...leafOf].filter(([id]) => pills.has("n:" + id)));
  if (!SIDE) classBlocks(frames, stand, new Map(leaves.map(([u, , fid]) => [fid, u])), kept);
  else {
    const holds = new Set();
    for (const id of stand.keys()) { stand.set(id, MAP.stand.get(id)); for (let f = stand.get(id); f; f = MAP.frames.get(f).parent) holds.add(f); }
    for (const [fid, f] of MAP.frames) if (holds.has(fid) && !frames.has(fid)) frames.set(fid, {...f});
  }
  countBlocks(frames, stand);
  for (const P of pills.values()) P.parent = stand.get(P.steps[0]);
  for (const [k, users] of homes) places.get(k).home = SIDE ? MAP.places.get(k).home : homeOf(users.map(x => stand.get(x)));
  const F = {places, pills, frames, found, updated, calls: [...calls.values()], generators: true, split: new Set(), splitBy: [], heldOf: () => [], originOf: new Map()};
  if (SIDE) return F;
  // the program's own types by their home: the families that stand at one frame are one box, where there are two or more
  const byHome = new Map();
  for (const t of used.keys()) {
    if (libraryOf(t)) continue;
    const h = places.get("t:" + t)?.home || "";
    if (!byHome.has(h)) byHome.set(h, new Map());
    byHome.get(h).set(t, familyOf(t));
  }
  for (const [h, ts] of byHome) {
    if (new Set(ts.values()).size < 2) continue;
    const L = "~" + h;
    // the home no frame draws is the program, or the part the picture is the fiber over
    HOME_TITLE.set(L, h ? frames.get(h)?.title || h : V.part || D.root);
    LIBRARIES.set(L, new Set(ts.keys()));
    for (const [t, f] of ts) for (const x of [t, f, kindOf(t)]) HOMED.set(x, L);
  }
  MAP = {...F, stand};
  return F;
};
// ---- a focus is the fiber of F₀ over the packages in it, with the rest of the code around it ----
// The packages in focus are packages of `F₀`. The fiber over them is their functions with every place those make, take
// or touch; a type stands in its kind, the box it has while its family is closed, so the fiber holds each kind it touches
// whole. A library is a quotient of what the fiber holds, taken after it (fiber first, then the quotient, as a route takes
// its families on its own fiber): a box of its own where the fiber holds two of its types or more, and so is a home of the
// program's own types where the fiber holds two of its families (mathematics.md, "The types of one home"). The rest of the
// code is every other function, each in the coarsest package of `F₀` that holds no code in focus, and those packages in one frame, the rest. The focus's plan `F_U` is the fiber with the rest joined
// to it by the lines `F₀` draws between them: a line of the rest to a place of the fiber, a call between the rest and the
// fiber. What the rest does among itself is no line of the focus. A type's home is `F₀`'s, the smallest package that
// holds every function of the program that makes or takes it: in a package of the focus it stands there, above one it
// stands outside every package. What is open is the map `q_U`: a package of the focus as the reader has it open, the rest
// one block until it is opened, and then each of its packages a closed block (a package of the rest joins the focus,
// it does not open)
const focusBase = () => {
  const F0 = overviewBase(), fr = F0.frames;
  const unitAt = fid => (fr.get(fid)?.step.startsWith("unit:") ? fr.get(fid).step.slice(5) : null);
  const focused = new Map(), named = focusBlocks();
  const isFocused = fid => {
    if (!fid) return false;
    if (!focused.has(fid)) focused.set(fid, named.has(focusKey(fr.get(fid).step)) || isFocused(fr.get(fid).parent));
    return focused.get(fid);
  };
  // a function is in focus in a block that is, or by itself, by the name its box has (`focusedAs`)
  const alone = P => named.has(focusedAs(P.steps[0])), inFocus = P => !!P && (isFocused(P.parent) || alone(P));
  // a frame holds the focus when a block or a function of the focus lies in it or is it
  const holding = new Set();
  for (const fid of [...[...fr.keys()].filter(isFocused), ...[...F0.pills.values()].filter(alone).map(P => P.parent)]) for (let f = fid; f; f = fr.get(f).parent) holding.add(f);
  // a block of the rest: a package that holds no code in focus, or beside a class or base in focus a block of its package
  // that holds none; the rest's own are those that lie in no such block
  const apart = fid => !!fid && !holding.has(fid) && (!!unitAt(fid) || holding.has(fr.get(fid).parent));
  const restTop = fid => apart(fid) && !apart(fr.get(fid).parent);
  const restOf = fid => { let f = fid; while (f && !restTop(f)) f = fr.get(f).parent; return f; };
  // the block of `F₀`'s places a type's box is while its family is closed: its kind
  const rest = "n:unit:" + REST, kindIn = k => { const t = F0.places.get(k)?.type; return t ? "t:" + kindOf(t) : k; };
  const mine = [...F0.pills.values()].filter(inFocus);
  const kinds = new Set(mine.flatMap(P => [...P.D.keys(), ...P.C.keys()]).map(kindIn));
  const star = new Set([...F0.places.keys()].filter(k => kinds.has(kindIn(k))));
  // the libraries and the homes of the fiber: each with the types of it the fiber holds
  if (!SIDE) {
    LIBRARIES = librariesOf([...star].map(k => F0.places.get(k)?.type).filter(Boolean));
    for (const [L, ts] of LIBRARIES) if (HOME_TITLE.has(L) && new Set([...ts].map(familyOf)).size < 2) LIBRARIES.delete(L);
  }
  const pills = new Map();
  for (const P of F0.pills.values()) {
    if (inFocus(P)) { pills.set(P.id, isFocused(P.parent) ? P : {...P, parent: null}); continue; }
    const only = m => new Map([...m].filter(([k]) => star.has(k)));
    // a package of the rest never opens, so a function of it stands in its package, whatever class or base holds it there
    let parent = P.parent;
    while (parent && !apart(parent)) parent = fr.get(parent).parent;
    pills.set(P.id, {...P, parent, D: only(P.D), C: only(P.C), goes: only(P.goes), whole: only(P.whole)});
  }
  const calls = F0.calls.filter(c => c.some(f => inFocus(F0.pills.get("n:" + f))));
  // a function of the rest stands where it draws a line to the fiber or a call into it
  const called = new Set(calls.flat().map(f => "n:" + f));
  for (const [id, P] of pills) if (!inFocus(P) && !P.D.size && !P.C.size && !called.has(id)) pills.delete(id);
  const frames = new Map(), tops = [];
  for (const [fid, f] of fr) {
    if (isFocused(fid)) frames.set(fid, isFocused(f.parent) ? f : {...f, parent: null});
    else if (apart(fid)) { const top = restTop(fid); frames.set(fid, top ? {...f, parent: rest} : f); if (top) tops.push(focusKey(f.step)); }
  }
  const places = new Map([...star].map(k => { const pl = F0.places.get(k); return [k, "home" in pl ? {...pl, home: isFocused(pl.home) ? pl.home : undefined} : pl]; }));
  // the packages of the rest that share a type with the focus, each with the kinds of the types it shares, whatever is folded
  const shares = new Map();
  for (const P of pills.values()) {
    if (inFocus(P)) continue;
    const u = focusKey(fr.get(restOf(P.parent))?.step || ""), ts = [...P.D.keys(), ...P.C.keys()].filter(k => places.get(k)?.type).map(kindIn);
    if (!shares.has(u)) shares.set(u, new Set());
    ts.forEach(t => shares.get(u).add(t));
  }
  // the blocks around each block and each function; around a class that has no block, those that hold all its functions
  const above = new Map(), ups = fid => (fid ? [focusKey(fr.get(fid).step), ...ups(fr.get(fid).parent)] : []);
  const stands = (key, fid) => above.set(key, above.has(key) ? above.get(key).filter(u => ups(fid).includes(u)) : ups(fid));
  for (const P of F0.pills.values()) stands(focusedAs(P.steps[0]), P.parent);
  for (const f of fr.values()) stands(focusKey(f.step), f.parent);
  if (!SIDE) FOCUS = {
    rest: tops,
    around: [...shares].filter(([, s]) => s.size).map(([u, s]) => ({u, n: s.size})).sort((a, b) => b.n - a.n || a.u.localeCompare(b.u)),
    steps: new Set([...frames.values()].filter(f => isFocused(f.id)).map(f => f.step)),
    above,
  };
  if (tops.length) frames.set(rest, {id: rest, step: "unit:" + REST, parent: null, hue: null, title: stepName("unit:" + REST)});
  return {...F0, places, pills, frames, calls};
};
// the map `q_U`: a package of the focus is open as the reader has it, the rest while the reader has it open, and a package
// of the rest never
const focusOpen = key => (key === "unit:" + REST ? V.open.units.has(REST) : FOCUS.steps.has(key) && overviewOpen(key));
// The rest is one block, and the page draws it on both sides of the focus, as it draws a place of the world that is read
// and written: what it hands the focus on the left (`~in`), what it takes from it on the right (`~out`), its calls into
// the focus from the left and the focus's calls into it to the right. Opened, its packages stand so, in a frame on each
// side.
// the moment of the box a type has where the focus gives it, beside the one where the focus takes it
const OUT = "»out";
const restSides = C => {
  const rest = "n:unit:" + REST, open = C.frames.has(rest), twins = new Map(), side = new Map();
  const twinOf = (P, s) => (P.id === rest ? "n:unit:" + s : `n:unit:${s}:${focusKey(P.steps[0])}`);
  const pills = new Map(), frames = new Map([...C.frames].filter(([id]) => id !== rest));
  const none = () => new Map();
  for (const P of C.pills.values()) {
    if (P.id !== rest && P.parent !== rest) { pills.set(P.id, {...P, D: new Map(P.D), C: new Map(P.C), Dn: new Map(P.Dn || []), Cn: new Map(P.Cn || []), Dr: new Map(P.Dr || []), Cr: new Map(P.Cr || [])}); continue; }
    const a = twinOf(P, "~in"), b = twinOf(P, "~out"), parent = open ? "n:unit:" : null;
    const into = {...P, id: a, steps: [a.slice(2)], D: none(), Dn: none(), Dr: none(), C: new Map(P.C), Cn: new Map(P.Cn || []), Cr: new Map(P.Cr || []), parent: open ? parent + "~in" : null};
    const from = {...P, id: b, steps: [b.slice(2)], C: none(), Cn: none(), Cr: none(), D: new Map(P.D), Dn: new Map(P.Dn || []), Dr: new Map(P.Dr || []), calls: undefined, parent: open ? parent + "~out" : null};
    for (const T of [into, from]) if (!open || T.D.size || T.C.size || T.calls?.size) { pills.set(T.id, T); side.set(T.id, T === into ? "~in" : "~out"); }
    twins.set(P.id, b);
  }
  if (open) for (const s of ["~in", "~out"]) frames.set("n:unit:" + s, {...C.frames.get(rest), id: "n:unit:" + s, step: "unit:" + s, title: stepName("unit:" + s)});
  // a call into the rest goes to the side that takes
  for (const P of pills.values()) if (P.calls) P.calls = new Set([...P.calls].map(b => twins.get(b) || b).filter(b => pills.has(b)));
  // A type crosses the focus one way or both. The rest hands the focus what a function of the focus takes, and takes from
  // it what one gives: a line of the rest to a type the focus only gives, or from one it only takes, is what the rest does
  // among itself, no line of the focus. A type stands on the left where the focus takes it and on the right (`OUT`) where
  // the focus gives it, each box with the rest's lines of its side; one the focus takes and gives is drawn twice, as a
  // place of the world that is read and written is. A type no line of the focus reaches stands nowhere
  const places = new Map(C.places), taken = new Set(), given = new Set();
  for (const P of pills.values()) if (!side.has(P.id)) { for (const k of P.D.keys()) taken.add(k); for (const k of P.C.keys()) given.add(k); }
  const lines = (P, way) => [way, way + "n", way + "r"].map(n => P[n]).filter(Boolean);
  for (const [k, pl] of C.places) {
    if (!k.startsWith("t:") || !pl.type) continue;
    const out = given.has(k) ? valueBox(k.slice(2), {at: OUT}) : k;
    if (out !== k) places.set(out, {...pl, id: out, at: OUT});
    for (const P of pills.values()) {
      const s = side.get(P.id);
      if (s === "~in" && !taken.has(k)) lines(P, "C").forEach(m => m.delete(k));
      if (s === "~out" && !given.has(k)) lines(P, "D").forEach(m => m.delete(k));
      if (out !== k) for (const m of lines(P, s ? (s === "~out" ? "D" : "") : "C")) if (m.has(k)) { m.set(out, m.get(k)); m.delete(k); }
    }
    if (!taken.has(k)) places.delete(k);
  }
  // a package of the rest that no line and no call joins to the focus stands nowhere, and the rest closed stands on a side
  // where a line or a call joins it: on the left alone where none does, so that it can be opened
  const joined = P => P.D.size || P.C.size || P.calls?.size || [...pills.values()].some(Q => Q.calls?.has(P.id));
  for (const [id, P] of pills) if (side.has(id) && P.parent && !joined(P)) pills.delete(id);
  const [left, right] = ["n:unit:~in", "n:unit:~out"].map(id => pills.get(id));
  if (right && !right.parent && !joined(right)) pills.delete(right.id);
  else if (left && right && !left.parent && !joined(left)) pills.delete(left.id);
  return {...C, places, pills, frames};
};
// a route: its finest plan, built once from the code and independent of what is open
const routeBase = () => {
  FINE = true;
  try { const F = planBase(); FIBER = typesOf(F); return {...F, fiber: FIBER}; } finally { FINE = false; }
};
// ---- every picture is the image of one fine plan under the map that what is open defines ----
// The view state `V` holds what the reader looks at (a route, the routes of a kind, the packages in focus, one part, the
// test code or not), which decides the fine plan `F`, and what the reader has open (`V.open`), which decides the map `q`.
// Each view is its plan, its map, and the map of its coarsest picture, on which the side of a place is decided; the picture is
// `F/q`, made by the same `coarsen` for every view. What follows the image is a quotient of it or a way of drawing it: a closed
// box of the code's hierarchy that can be opened stands even where nothing crosses its edge, siblings that draw alike are one
// box and the places are ordered on the disk (`alike`), and the rest of a focus is drawn on both sides of it (`restSides`)
const VIEWS = {
  route: {fine: routeBase, opened: isOpenKey, coarsest: key => key === V.route, opens: () => false},
  focus: {fine: focusBase, opened: focusOpen, coarsest: () => false, opens: key => key === "unit:" + REST || FOCUS.steps.has(key), drawn: restSides},
  overview: {fine: overviewBase, opened: overviewOpen, coarsest: () => false, opens: () => true},
};
const viewOf = () => (V.route ? "route" : V.focus.size ? "focus" : "overview");
// The frames of the open libraries, each with the id of its library's closed box: every box of a type of a library that is
// a box of its own stands in the frame, a family's opened members with it, and the frame stands where its types' home is
const libFrameAt = (frame, box) => frame + (box.includes("@" + OUT) ? "@" + OUT : "");
const libraryFrames = places => {
  const frames = new Map();
  for (const p of places.values()) {
    const of = p.type && !libOfBox(p.type) && !libClosed(p.type) && libFrameOf(p.type);
    if (!of) continue;
    // a library whose types the focus takes and gives is a frame on each side
    const id = libFrameAt(of, p.id);
    if (!frames.has(id)) frames.set(id, {id, library: libOfBox(of.slice(2)), title: libTitle(libOfBox(of.slice(2))), kids: new Set()});
    frames.get(id).kids.add(p.id);
  }
  return frames;
};
// The picture with its errors counted (`mathematics.md`, "Errors counted on the arrow", #462). A step's codomain is `B + E`.
// An error a later step takes is an object between two arrows and stays; one that only leaves, handed on from border to
// border up to the route's, is the summand `E` of each step that hands it on. Each such error is taken out of the picture
// and counted where it was given: `errors` on a step and on the frame of an opened one, the labels of the types it handed
// on, and `errors` of the picture, all of them. Nothing else of the picture changes.
const foldErrors = C => {
  const pills = [...C.pills.values()], isErr = k => !!C.places.get(k)?.err;
  // an error is taken where a step uses it, and where a border that takes it hands it on to one that is
  const kept = new Set(pills.filter(P => !P.own).flatMap(P => [...P.D.keys()].filter(isErr)));
  for (let grew = true; grew;) {
    grew = false;
    for (const P of pills) if (P.own && [...P.C.keys()].some(k => kept.has(k))) for (const k of P.D.keys()) if (isErr(k) && !kept.has(k)) { kept.add(k); grew = true; }
  }
  const gone = k => isErr(k) && !kept.has(k), label = k => C.places.get(k).label;
  if (!pills.some(P => [...P.C.keys(), ...P.D.keys()].some(gone))) return C;
  const less = m => new Map([...m].filter(([k]) => !gone(k)));
  const out = new Map(), given = new Map();
  for (const P of pills) {
    const errors = [...new Set([...P.C.keys()].filter(gone).map(label))].sort();
    const Q = {...P};
    for (const [f, m] of Object.entries(P)) if (m instanceof Map && f !== "goes") Q[f] = less(m);
    if (errors.length) { if (P.own) given.set(P.parent, errors); else Q.errors = errors; }
    out.set(P.id, Q);
  }
  const frames = new Map([...C.frames].map(([id, f]) => [id, given.has(id) ? {...f, errors: given.get(id)} : f]));
  const all = [...new Set([...C.places.keys()].filter(gone).map(label))].sort();
  return {...C, pills: out, frames, places: new Map([...C.places].filter(([k]) => !gone(k))), errors: all};
};
// The picture with what its steps run on said by name (`mathematics.md`, "The receiver is a channel of its own", #461). A
// method call `model.forward(series)` applies the arrow the instance carries: the instance is which arrow runs, no input of
// the data it works on. A line of the picture that stands only for a step running on a value the code names is taken out
// and said on the step, `runsOn` (on the frame of an opened step that runs on it, for the lines its body draws), the names
// of the values. The value stays a box
// for what takes it as data; where running on it is all that is done with it and nothing makes it, its lines stay. Nothing
// else of the picture changes.
const foldReceivers = C => {
  const pills = [...C.pills.values()], named = k => C.places.get(k)?.built && C.places.get(k).name;
  const runs = (P, k) => !!named(k) && !!P.on?.get(k) && P.on.get(k) === P.Dn?.get(k);
  const lines = new Map(), ran = new Map();
  for (const P of pills) {
    for (const k of [...P.D.keys(), ...P.C.keys()]) lines.set(k, (lines.get(k) || 0) + 1);
    for (const k of P.D.keys()) if (runs(P, k)) ran.set(k, (ran.get(k) || 0) + 1);
  }
  const gone = (P, k) => runs(P, k) && lines.get(k) > ran.get(k);
  if (!pills.some(P => [...P.D.keys()].some(k => gone(P, k)))) return C;
  const out = new Map(), given = new Map(), say = (id, n) => given.set(id, [...new Set([...(given.get(id) || []), n])].sort());
  for (const P of pills) {
    const ks = [...P.D.keys()].filter(k => gone(P, k)), mine = [];
    for (const k of ks) {
      const g = P.onIn?.get(k);
      if (g) say(g.frame, named(k) + (g.part ? "." + g.part : ""));
      else if (P.own) say(P.parent, named(k));
      else mine.push(named(k) + (P.onPart ? "." + P.onPart : ""));
    }
    const Q = {...P};
    if (ks.length) for (const [f, m] of Object.entries(P)) if (m instanceof Map && /^a?D/.test(f)) Q[f] = new Map([...m].filter(([k]) => !ks.includes(k)));
    if (mine.length) Q.runsOn = [...new Set(mine)].sort();
    out.set(P.id, Q);
  }
  return {...C, pills: out, frames: new Map([...C.frames].map(([id, f]) => [id, given.has(id) ? {...f, runsOn: given.get(id)} : f]))};
};
// ---- compact: a value on its line, what every step of a frame shares on the frame ----
// A shaped value's rank family is named by its dtype and array type and its rank (`Float Tensor · 2D`, `shapes.rs`): the
// stem is what a frame can say once for all its lines, the rank what each line says itself
const rankOf = t => {
  const r = t && [t, kindOf(t), familyOf(t)].find(x => RANKS.has(x));
  if (!r) return null;
  const s = typeLabel(r), i = s.lastIndexOf(" · ");
  return i < 0 ? null : {stem: s.slice(0, i), rank: s.slice(i + 3)};
};
// the maps of a step that are lines, by way: what it takes (`D…`, what it runs on among them) and what it gives (`C…`)
const LINE_MAPS = {D: ["D", "Dn", "Dr", "aDn", "aDr", "Ds", "on", "onIn"], C: ["C", "Cn", "Cr", "aCn", "aCr", "Cs"]};
// A value in memory that can stand on its line: a type's value or a named one, no literal (`v:#`), no value read back into a
// choice (`v:back:`), no library closed into one box (that box is a box of the zoom, sentence 4). A family opened into its
// kinds refines the label of the value and leaves it on its line
const carriable = (k, p) => /^[tv]:/.test(k) && !k.startsWith("v:#") && !k.startsWith("v:back:") && !libOfBox(p.type);
// a step of the program: a call of a function the code defines, no operator, no library's function, no step's own arrow
const programStep = P => !P.own && P.steps.every(s => { const f = stepOf(s), n = byId.get(f); return !f.startsWith("op:") && !!n && !n.library; });
// The route drawn compact (`mathematics.md`, "String diagram: a value on its line", "What every arrow of a frame shares is the
// frame's"; #484), from the picture `C` and nothing else:
// - what every step of a frame shares (the value it runs on, its guard, the errors it hands on, the stem of the type of its
//   lines) the frame says once (`shares`), and each step leaves it unsaid (`framed`); the lines of the value every step runs on
//   are not drawn, but for a step that changes it, and the box goes with its last line. A step of a frame that runs on the
//   frame's value is named without its class (`framed.receiver`);
// - a choice that holds one step and nothing else is that step, with what decides the choice after its name (`choice`);
// - a value in memory one step makes and other steps take is the label of the lines from its maker to each of them
//   (`carried`), its box gone; a place of the world, a value no step makes, one two steps make, one no step takes and one
//   its maker takes again stay boxes, and so does a library closed into one box (`carriable`).
// The steps are the picture's, in its order: compact is a way of drawing the same picture.
const compactOf = C => {
  const pills = new Map([...C.pills].map(([id, P]) => {
    const Q = {...P};
    for (const f of [...LINE_MAPS.D, ...LINE_MAPS.C]) if (P[f] instanceof Map) Q[f] = new Map(P[f]);
    return [id, Q];
  }));
  const frames = new Map(C.frames), places = new Map(C.places);
  const stepFrame = fid => { let f = fid; while (f && frames.get(f)?.synthetic) f = frames.get(f).parent; return f || null; };
  const frameOfPill = P => (P.own ? P.parent : stepFrame(P.parent));
  const drop = (P, way, k) => { for (const f of LINE_MAPS[way]) P[f]?.delete(k); };
  const guardsOf = P => [...new Set(P.steps.flatMap(s => byId.get(stepOf(s))?.guards || []))].sort();
  for (const F of C.frames.values()) {
    if (F.synthetic || !F.step) continue;
    const dom = [...pills.values()].filter(P => programStep(P) && frameOfPill(P) === F.id);
    if (!dom.length) continue;
    const own = pills.get("o:" + F.step), shares = {};
    // the value the frame's own function runs on, and each of its steps on it: `self.scale(x)` inside `run`
    const fn = byId.get(stepOf(F.step)), cls = F.anchor ? byId.get(V.route)?.cls : treeInfo.get(F.step)?.on || fn?.cls;
    const recvOf = P => {
      if (P.steps.length !== 1 || !treeInfo.get(P.steps[0])?.site?.on_receiver) return null;
      const ks = [...P.D.keys()].filter(k => k.startsWith("t:") && places.get(k)?.type === cls);
      return ks.length === 1 ? ks[0] : null;
    };
    const ks = cls ? dom.map(recvOf) : [];
    if (ks[0] && ks.every(k => k === ks[0])) shares.receiver = {key: ks[0], name: (fn?.params || []).find(p => p.receiver)?.name || "self", type: cls};
    // every step is guarded: the frame names what every one is defined under, and what one is defined under besides, by step
    if (dom.every(P => guardsOf(P).length)) {
      shares.guards = guardsOf(dom[0]).filter(g => dom.every(P => guardsOf(P).includes(g)));
      shares.besides = dom.map(P => [P.id, guardsOf(P).filter(g => !shares.guards.includes(g))]).filter(([, gs]) => gs.length);
    }
    const es = dom.map(P => (P.errors || []).join(" + "));
    if (es[0] && es.every(e => e === es[0])) shares.errors = dom[0].errors;
    const values = [...new Set([...dom, ...(own ? [own] : [])].flatMap(P => [...P.D.keys(), ...P.C.keys()]))].filter(k => /^[tv]:/.test(k) && k !== shares.receiver?.key);
    const stems = values.map(k => rankOf(places.get(k)?.type)?.stem || null);
    if (stems[0] && stems.every(s => s === stems[0])) shares.family = stems[0];
    if (!Object.keys(shares).length) continue;
    frames.set(F.id, {...F, shares});
    for (const P of dom) {
      P.framed = {receiver: !!shares.receiver, guards: !!shares.guards, errors: !!shares.errors, family: !!shares.family};
      if (shares.errors) delete P.errors;
    }
    // a step that changes the value it runs on keeps its lines (`T × A → T`)
    if (shares.receiver) for (const P of [...dom, ...(own ? [own] : [])]) if (P.D.has(shares.receiver.key) && !P.C.has(shares.receiver.key)) drop(P, "D", shares.receiver.key);
  }
  const used = new Set([...pills.values()].flatMap(P => [...P.D.keys(), ...P.C.keys()]));
  for (const F of frames.values()) if (F.shares?.receiver && !used.has(F.shares.receiver.key)) places.delete(F.shares.receiver.key);
  // a choice of one step is that step: inner choices first, so that a step in two of them says both
  const gone = new Map();
  for (let again = true; again;) {
    again = false;
    for (const f of [...frames.values()]) {
      if (!f.synthetic || [...frames.values()].some(g => g.parent === f.id)) continue;
      const kids = [...pills.values()].filter(P => P.parent === f.id);
      if (kids.length !== 1 || kids[0].own) continue;
      const P = kids[0], text = f.cond || f.title;
      P.parent = f.parent;
      P.choice = P.choice ? {text: `${text} · ${P.choice.text}`, title: `${f.title} · ${P.choice.title}`, hue: f.hue} : {text, title: f.title, hue: f.hue};
      frames.delete(f.id);
      gone.set(f.id, f.parent);
      again = true;
    }
  }
  const up = f => { while (f && gone.has(f)) f = gone.get(f); return f; };
  // the stem a value's label leaves to its frames: where every step that makes or takes it stands in a frame that says it
  const makers = new Map(), takers = new Map(), add = (m, k, P) => { if (!m.has(k)) m.set(k, []); m.get(k).push(P); };
  for (const P of pills.values()) { for (const k of P.C.keys()) add(makers, k, P); for (const k of P.D.keys()) add(takers, k, P); }
  const stemLeft = k => {
    const r = rankOf(places.get(k)?.type), users = [...(makers.get(k) || []), ...(takers.get(k) || [])];
    return r && users.length && users.every(P => frames.get(frameOfPill(P))?.shares?.family === r.stem) ? r.stem : null;
  };
  const strip = (label, stem) => (stem && label.startsWith(stem + " · ") ? label.slice(stem.length + 3) : label);
  const carried = [];
  for (const [k, p] of C.places) {
    if (!places.has(k)) continue;
    const ms = makers.get(k) || [], ts = takers.get(k) || [], stem = stemLeft(k);
    const memory = carriable(k, p);
    if (!memory || ms.length !== 1 || !ts.length || ts.includes(ms[0])) {
      if (stem) places.set(k, {...p, label: strip(p.label, stem), stem});
      continue;
    }
    // a line says the value's name first, then what is left of its type; a family's count of kinds is its box's to open
    const name = p.name && !p.name.startsWith("#") ? p.name : "", rest = strip(p.label, stem).replace(/ \(\d+\)/, "");
    const label = name && rest.endsWith(" · " + name) ? `${name} · ${rest.slice(0, -(name.length + 3))}` : rest;
    const [M] = ms;
    for (const T of ts) carried.push({value: k, from: M.id, to: T.id, label, title: p.label, type: p.type || null, made: M.C.get(k), taken: T.D.get(k), n: T.Dn?.get(k) ?? 1, hue: T.hue});
    drop(M, "C", k);
    for (const T of ts) drop(T, "D", k);
    places.delete(k);
  }
  return {...C, pills, frames, places, carried, home: C.home && ((ids, world) => up(C.home(ids, world)))};
};
const plan = () => {
  const view = VIEWS[viewOf()];
  FIBER = null;
  if (!SIDE) LIBRARIES = null;
  cutArrows.clear();
  const F = view.fine(), C = coarsen(F, view.opened, view.coarsest);
  for (const [fid, f] of F.frames) {
    if (!isBlock(f.step) || !view.opens(f.step) || C.frames.has(fid) || C.pills.has(fid) || (f.parent && !C.frames.has(f.parent))) continue;
    C.pills.set(fid, {id: fid, steps: [f.step], D: new Map(), C: new Map(), Dn: new Map(), Cn: new Map(), Dr: new Map(), Cr: new Map(), goes: new Map(), parent: f.parent, hue: null});
  }
  alike(C);
  window.atlasPlan = {fine: F, coarse: C, opened: view.opened};
  const whole = view.drawn ? view.drawn(C) : C, folds = !SIDE, names = folds && viewOf() === "route";
  // compact closes every fold, whatever the folds are set to, and draws the route with what its steps share said once
  const compact = names && V.compact;
  const counted = (V.errors && !compact) || !folds ? whole : foldErrors(whole), named = (V.receivers && !compact) || !names ? counted : foldReceivers(counted);
  const drawn = compact ? compactOf(named) : named;
  return {...drawn, libraries: libraryFrames(drawn.places), calling: !!F.calls, fiber: F.fiber || null};
};

// two orders of ids as one: what both hold keeps its order, and between two such, what only the
// first holds comes before what only the second holds, as a diff interleaves lines
const interleave = (xs, ys) => {
  const inY = new Set(ys), out = [], done = new Set();
  const put = x => { if (!done.has(x)) { done.add(x); out.push(x); } };
  let j = 0;
  for (const x of xs) { if (inY.has(x)) while (j < ys.length) { const y = ys[j++]; if (y === x) break; put(y); } put(x); }
  while (j < ys.length) put(ys[j++]);
  return out;
};
// whether B renamed a node, or the class it is a member of: its label then reads `old → new`
const renamed = id => !!DIFF && !!id && (!!DIFF.renamed[id] || !!DIFF.renamed[byId.get(id)?.cls]);
// a label a union reads otherwise in A and in B: `old → new` for a rename, else as B reads it; the
// switch shows each reading's own
const unionLabel = (a, b, rename) => a === b ? {label: b} : {labels: {a, b}, label: rename ? `${a} → ${b}` : b};
// two readings as one picture: each planned by itself, in the overview and in a focus through the map
// of their union (`MAP`), then the union of the two, every place, pill, frame and line knowing the
// readings that hold it. A thing named otherwise in A reads `old → new`
const united = () => {
  FIBER = LIBRARIES = null;
  if (!V.route) VIEWS[viewOf()].fine();
  const [A, B] = ["a", "b"].map(s => inSide(s, () => { const p = plan(); p.info = new Map(treeInfo); p.parses = routeParses; return p; }));
  treeInfo.clear();
  for (const p of [A, B]) for (const [k, v] of p.info) treeInfo.set(k, v);
  routeParses = A.parses || B.parses;
  FIBER = A.fiber && B.fiber ? new Set([...A.fiber, ...B.fiber]) : null;
  const sidesOf = (a, b) => new Set([...(a ? ["a"] : []), ...(b ? ["b"] : [])]);
  const places = new Map(), pills = new Map(), frames = new Map();
  for (const id of interleave([...A.places.keys()], [...B.places.keys()])) {
    const a = A.places.get(id), b = B.places.get(id), p = {...(b || a), sides: sidesOf(a, b)};
    if (a && b) Object.assign(p, unionLabel(a.label, b.label, renamed(p.type)));
    places.set(id, p);
  }
  for (const id of interleave([...A.pills.keys()], [...B.pills.keys()])) {
    const a = A.pills.get(id), b = B.pills.get(id), P = {...(b || a), sides: sidesOf(a, b), D: new Map(), C: new Map(), Ds: new Map(), Cs: new Map(), goes: new Map(), fine: [a?.fine, b?.fine].join(" | ")};
    // a line has a count in each reading: the one drawn is B's, and A's is what it was
    if (a && b) for (const n of ["Dn", "Cn", "Dr", "Cr"]) if (a[n]) P["a" + n] = a[n];
    for (const [s, q] of [["a", a], ["b", b]]) {
      if (!q) continue;
      for (const [m, ms, from] of [[P.D, P.Ds, q.D], [P.C, P.Cs, q.C]]) from.forEach((r, k) => { m.set(k, m.has(k) ? m.get(k) && r : r); if (!ms.has(k)) ms.set(k, new Set()); ms.get(k).add(s); });
      if (q.backTo) P.backTo = q.backTo;
      // a call is in each reading that draws it
      if (q.calls) { P.calls ||= new Set(); P.Ks ||= new Map(); for (const b of q.calls) { P.calls.add(b); if (!P.Ks.has(b)) P.Ks.set(b, new Set()); P.Ks.get(b).add(s); } }
      joinGoes(P.goes, q.goes);
    }
    pills.set(id, P);
  }
  for (const id of interleave([...A.frames.keys()], [...B.frames.keys()])) {
    const a = A.frames.get(id), b = B.frames.get(id), F = {...(b || a), sides: sidesOf(a, b)};
    if (a && b) { const u = unionLabel(a.title, b.title, !!F.step && renamed(stepOf(F.step))); Object.assign(F, {labels: u.labels, title: u.label}); }
    frames.set(id, F);
  }
  // a step open in one reading and closed in the other is one box, the open one: its lines end at its frame, as the closed box's did
  for (const id of frames.keys()) pills.delete(id);
  const roles = new Map(A.roles);
  for (const [k, r] of B.roles) { const q = roles.get(k); roles.set(k, q ? Object.fromEntries(Object.keys(r).map(f => [f, q[f] || r[f]])) : r); }
  // where a box stands and what the storage quotient holds, from the readings that have them
  const oracle = A.oracle || B.oracle ? [...(A.oracle || []), ...(B.oracle || [])] : null;
  const home = A.home && B.home ? (ids, world) => B.home(ids, world) || A.home(ids, world) : null;
  let fine = null;
  if (A.fine && B.fine) {
    const ways = new Map(), fp = new Map([...A.fine.places, ...B.fine.places]);
    for (const f of [A.fine, B.fine]) for (const [k, w] of f.ways) ways.set(k, new Set([...(ways.get(k) || []), ...w]));
    fine = {places: fp, pills: new Map([...A.fine.pills, ...B.fine.pills]), ways};
  }
  return {places, pills, frames, roles, home, fine, oracle, calling: A.calling || B.calling};
};

// ---- the outline: what the blocks of a place use of one another ----
// The quotient of the uses by a set of blocks (docs/reference/mathematics.md, "Outline"), taken here from the finest cut the
// engine hands the page (`outline::cut::Cut`), so that opening a block asks no one; `engine/tests/outlines.rs` holds it to the
// engine's own answer. A block is an id of the hierarchy (a package, a module, `x$` for a module's own code, a class, a function) or
// a part; two readings drawn as one have no cut, since what their outline is is not derived
const CUT = D.outline || null;
const byText = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
// a part and a group may go by the name of a block of the code, and their ids tell them from it (`outline::tree`): `part:shop`,
// `group:Runs`. `groupName`: the name of the group an id is of, null for any other
const GROUP = "group:";
const groupName = id => (id?.startsWith(GROUP) ? id.slice(GROUP.length) : null);
const bareId = id => id.replace(/^(part|group):/, "");
// the names of the blocks `ids` beside one another, each the least that tells it apart, as `Blocks::new` gives them: the fewest of
// the id's last names that are the end of no other's, and what it holds beside the others where the whole names are alike, which no other
// block does; a part and a group by their own, and one that has a name in `known` by that
const namedApart = (ids, known = new Map()) => {
  const ends = ids.map(id => { if (known.has(id) || bareId(id) !== id) return [known.get(id) ?? bareId(id)]; const own = id.endsWith("$") ? " itself" : "", at = id.replace(/\$$/, "").split("."); return at.map((_, i) => at.slice(at.length - 1 - i).join(".") + own); });
  const names = ends.map((mine, i) => mine.find(e => ends.every((others, j) => i === j || !others.includes(e))) ?? mine.at(-1));
  for (;;) {
    const twice = names.filter((n, i) => names.indexOf(n) !== i);
    if (!twice.length) return new Map(ids.map((id, i) => [id, names[i]]));
    names.forEach((n, i) => { if (twice.includes(n)) names[i] = `${n} (${leftBy(ids[i], blocksWithin(ids[i], ids))[0] ?? ids[i]})`; });
  }
};
const lastName = id => { if (bareId(id) !== id) return bareId(id); const last = id.replace(/\$$/, "").split(".").pop().split("::").pop(); return id.endsWith("$") ? `${last} itself` : last; };
const idStandsIn = (inner, id) => inner.startsWith(id) && (inner.length === id.length || inner[id.length] === "." || inner[id.length] === "$");
// a block by the name the flowchart gives its box, so that a note on a package is on it in both views
const blockStepOf = id => (bareId(id) !== id ? id : ({class: "cls:", function: ""}[byId.get(id)?.kind] ?? "unit:") + id);
// the function a block is, where it is one
const functionOf = b => { const n = byId.get(b.id); return n?.kind === "function" ? n : null; };
const outlineOpen = id => { const [open, k] = openSet(id); return open.has(k); };
const codeOf = id => CUT.parts[id] || [id];
// a block, as which it is passed through: a part that holds one block is that block (`Hierarchy::id`)
const itself = id => (codeOf(id).length === 1 ? codeOf(id)[0] : id);
// What is drawn is a function of the view and the data: the outline where the view asks for it and the page has the cut of one
// reading, else the flowchart, of the same place. The view goes on asking, so the outline is back with the page of one reading
const drawnAs = () => (V.outline && CUT ? "outline" : "plaat");
// The view the address `hash` opens on, of a page that starts in `start`. The one it says. Without one, an address that names a
// place is a flowchart's, of the place the page was opened on; and one that names nothing is where the reading starts
const addressed = (hash, start) => {
  const said = (hash.match(/[#&]v=([^&]*)/) || [])[1];
  if (said) return JSON.parse(decodeURIComponent(said));
  const {outline, ...place} = start || {};
  return start && /[#&](p|at|file)=/.test(hash) ? place : start || null;
};
// `view` as an address says it, of a page that starts in `start`, so that `addressed` reads it back. The flowchart of the whole
// program says nothing, and needs no words where the page starts there
const viewSaid = (view, start) => (start || Object.keys(view).length ? `&v=${encodeURIComponent(JSON.stringify(view))}` : "");
// The view the page is in, written down: in the address, so that a picture can be linked, and what `atlas-code view --view` (an
// agent's) hands the page. An outline is a function of the place, the test code, the opened blocks, the groups and whether those in focus
// stand beside one another; a route shown before waits in its own tab. `takeView` is the way back
const viewData = () => {
  const o = {}, flows = drawnAs() !== "outline";
  if (V.outline) o.outline = true;
  if (V.route && flows) o.route = V.route;
  if (V.kind && flows) o.kind = V.kind;
  if (V.part) o.part = V.part;
  if (V.focus.size) o.focus = [...V.focus];
  if (saysBeside()) o.beside = true;
  if (V.groups) o.groups = V.groups;
  if (V.tests) o.tests = true;
  if (V.errors && flows) o.errors = true;
  if (V.receivers && flows) o.receivers = true;
  if (V.compact && flows) o.compact = true;
  const open = {};
  for (const [k, set] of Object.entries(V.open)) if (set.size && (flows || k === "parts" || k === "units")) open[k] = [...set];
  if (Object.keys(open).length) o.open = open;
  return o;
};
const takeView = o => {
  V.outline = !!o.outline;
  // an outline is of a place, and a route is none
  V.route = !V.outline && o.route || null;
  V.kind = !V.outline && o.kind || null;
  V.part = o.part || null;
  V.groups = Array.isArray(o.groups) && !o.groups.length ? null : o.groups ?? null;
  regroup(V.groups);
  V.focus = new Set((o.focus || []).map(groupAsked));
  for (const k of ["beside", "tests", "errors", "receivers", "compact"]) V[k] = !!o[k];
  for (const k of Object.keys(V.open)) V.open[k] = new Set((o.open || {})[k] || []);
  V.open.units = new Set([...V.open.units].map(groupAsked));
};
// a name in a view as an id: that of a group by its name, where no code has the name for its id
const groupAsked = name => (GROUPS.holds.has(GROUP + name) && !byId.has(name) && !CODE?.known.has(name) && !PACKAGES.has(name) && partNamed(name) === null ? GROUP + name : name);
// the view as it is drawn: what an agent is told is on the page, and what a note is written on
const drawnData = () => { const {outline, beside, ...o} = viewData(); return drawnAs() === "outline" ? {outline, ...(beside ? {beside} : {}), ...o} : o; };
// What a block, or a piece of the code, stands in by its id, itself first where it is a block, as the engine has it (`Tree::written`):
// the classes and functions it is written in, the own code of a package's module or that of the module where it is written in none, the
// module and the packages around it. `blockAround`: the first of these that is a block
const idsAbove = id => (id ? [id, ...idsAbove(id.slice(0, Math.max(0, id.lastIndexOf("."), id.lastIndexOf("::"))))] : []);
const PACKAGES = new Set(modules.flatMap(m => idsAbove(m.id).slice(1)));
const writtenAt = id => {
  const n = byId.get(id), code = n && n.kind !== "module", m = code ? n.module : id.replace(/\$$/, ""), own = m + "$";
  const within = code ? idsAbove(id).filter(k => k !== m && idStandsIn(k, m) && ["class", "function"].includes(byId.get(k)?.kind)) : [];
  return [...within, ...(id === own || (code && (!within.length || PACKAGES.has(m))) ? [own] : []), ...idsAbove(m)];
};
// The same in the program's tree with the groups of the view in it (`regroup`): everything the outline says of where a block stands is
// read from here, so nothing else in it asks whether a block is a group
const standsAt = id => {
  const {ways, moved} = GROUPS;
  if (!ways.has(id)) ways.set(id, moved.size ? wayOf(id, moved) : writtenAt(id));
  return ways.get(id);
};
const blockAround = id => standsAt(id).find(k => CUT.known.has(k)) ?? null;
// every block that stands in the block `id`, at any depth
const withinOutline = id => {
  const held = new Set(), walk = u => { for (const k of CUT.inside[u] || []) if (k !== id && !held.has(k)) { held.add(k); walk(k); } };
  walk(id);
  return held;
};
// Opening and closing a block, on what the view has open. A block closes with every block opened in it, so that it opens again
// as it did, and nothing else closes: a block that is asked for beside it stands in no other
const openSet = id => (id.startsWith("part:") ? [V.open.parts, id.slice(5)] : [V.open.units, id]);
const openOutline = id => { const [open, k] = openSet(id); open.add(k); };
const closeOutline = id => {
  const held = withinOutline(id), beside = outlinePlace().blocks.filter(b => standsWithin(b, id)), apart = new Set(beside.flatMap(b => [b, ...withinOutline(b)]));
  for (const b of [id, ...held].filter(b => !apart.has(b))) { const [open, k] = openSet(b); open.delete(k); }
};
// what is open in the block `id` stays open, and no other block does
const keepOpenIn = id => { for (const open of [...V.open.units]) if (!codeOf(id).some(h => standsAt(open).includes(h))) V.open.units.delete(open); };
// the blocks among `ids` that count: those with code of the program, and with test code where it is asked for. A level of one block
// that is no test code is passed through: `through` names the blocks on the way, a part that holds one block as that block, whose level is
// the part's where the cut has none by its name
const outlineLevel = (ids, tests, apart = [], through = []) => {
  const code = ids.filter(id => !CUT.bare.has(id)), alone = code.every(id => CUT.tests.has(id)), all = tests || alone, held = code.filter(id => all || !CUT.tests.has(id));
  const one = held.length === 1 && !alone && itself(held[0]);
  return (one && !through.includes(one) && insideOf(CUT.inside[one] ? one : held[0], tests, apart, [...through, one])) || {blocks: held, tests: all, through};
};
// whether the block `k` stands in the block `b` and is not it
const standsWithin = (k, b) => k !== b && codeOf(b).some(h => standsAt(k).includes(h));
// What the blocks `others` leave of the code of the block `b`: a part is the blocks it holds, and everything else is itself. An id stands so
// in one block (`Blocks::new`). `leftOf`: the block that is, the part as it is where they hold none of it and where several blocks are left;
// of one that is left it is that block, and of none it is none
const leftBy = (b, others) => codeOf(b).filter(h => !others.some(o => h === o || standsWithin(h, o)));
const leftOf = (b, others) => { const left = others.length ? leftBy(b, others) : null; return !left || left.length > 1 || left.length === codeOf(b).length ? [b] : left; };
// those of the blocks `among` that stand in the part `b`; none where `b` is no part, since that is itself whatever stands in it
const blocksWithin = (b, among) => (CUT.parts[b] ? among.filter(o => !CUT.parts[o] && standsWithin(o, b)) : []);
// What stands in a block, by the same rule, but for what stands in a block of `apart` that is asked for beside it; nothing where that
// is the block's own code alone, and in a block that is none. `insideOf` is of a block that opens or is passed through, which brings no
// test code to a picture without it: the place that is asked for alone does (`levelIn`)
const insideOf = (id, tests, apart, through) => { const level = levelIn(id, tests, apart, through); return level?.tests === tests ? level : null; };
const levelIn = (id, tests, apart = [], through = [id]) => {
  const beside = apart.filter(b => standsWithin(b, id)), one = itself(id);
  const level = CUT.inside[id] && !CUT.bare.has(id) && outlineLevel(CUT.inside[id].flatMap(k => leftOf(k, beside)), tests, apart, through);
  return level?.blocks?.length && !(level.blocks.length === 1 && level.through.at(-1) === one && [one, `${one}$`].includes(level.blocks[0])) ? level : null;
};
// what stands in a block beside the block itself, and the outermost blocks of the code: those of every part. They are the
// blocks of the uses, so a package's own module is one where a use ends in it, though the flowchart draws no box for it
const blocksIn = id => (CUT.inside[id] || []).filter(k => k !== id);
const outlineTops = () => CUT.top.flatMap(id => (CUT.parts[id] ? blocksIn(id) : [id]));
// the rest of the program around `ids`: the coarsest blocks none of them stands in and that stand in none of them
const outsideOf = (ids, tests) => {
  const code = new Set(ids.flatMap(codeOf)), around = new Set([...code].flatMap(standsAt)), out = [];
  const untouched = u => !around.has(u), inside = u => standsAt(u).some(k => code.has(k));
  const walk = id => {
    const of = codeOf(id);
    if (of.every(inside)) return;
    // what stands in a block of the same part is told by that
    if (of.every(untouched)) { out.push(...of.filter(u => !of.some(up => up !== u && standsAt(u).includes(up)))); return; }
    // the own code of a package's module, beside the classes and functions in it
    if (CUT.inside[id]?.includes(id)) out.push(id);
    blocksIn(id).forEach(walk);
  };
  CUT.top.forEach(walk);
  return out.filter(u => !CUT.bare.has(u) && (tests || !CUT.tests.has(u)));
};
// A block as it is asked for from outside what holds it: a module's own code (`shop.orders$`) is told from its classes and functions
// inside the module alone, and is the module beside other blocks. `askedAs`: the name it is put in focus by
const blockFrom = id => { const module = id.replace(/\$$/, ""); return standsAt(id)[1] === module && CUT.inside[module]?.some(k => ["class", "function"].includes(byId.get(k)?.kind)) ? module : id; };
const askedAs = id => { const b = blockFrom(id); return byId.get(b)?.kind === "class" ? "cls:" + b : b; };
// the names a package, a module, a class or a function can be typed by, each with its block
const blockNames = () => [...CUT.known].filter(id => !id.endsWith("$") && !CUT.bare.has(id)).map(id => ({name: bareId(id) === id ? short(id) : bareId(id), id}));
// The blocks a typed name can stand for, each with the whole name it goes by: a block by its id, else by its name in the program,
// else by the last of it; and by each of these a function after the other blocks, and a method, whose block is the one it is written
// in. Test code gives way to the program's, as in the text (`Hierarchy::find`). One is what the name stands for, and of several the
// name says none. A group's name is of the group (`Hierarchy::find`)
const blocksCalled = text => {
  if (CUT.known.has(GROUP + text)) return [{name: text, id: GROUP + text}];
  const names = blockNames().filter(b => !isGroup(b.id)).map(b => ({...b, last: lastName(b.id)})), code = OWN.filter(n => n.kind === "method" || n.kind === "composition").map(n => ({name: short(n.id), id: n.id, last: n.name, in: blockAround(n.id)}));
  const [functions, blocks] = [true, false].map(is => names.filter(b => (byId.get(b.id)?.kind === "function") === is)), ways = [b => b.id === text, b => b.name === text, b => b.last === text || b.id.endsWith("." + text)];
  const found = (ways.flatMap(goes => [blocks.filter(goes), [...functions, ...code].filter(goes)]).find(way => way.length) || []).map(b => ({name: b.name, id: blockFrom(b.in || b.id)})), own = found.filter(b => !CUT.tests.has(b.id));
  return [...new Map((own.length ? own : found).map(b => [b.id, b])).values()];
};
// The block a name in focus stands for, one for each name: a package the picture passes through (`shop`) is the block of those that
// stand in it, or the part they are all of. It is looked for in every part and group, wherever these stand (`codeTops`). None where the
// program has no block of that name
const codeTops = () => { const around = id => CUT.parts[id] || isGroup(id); return [...CUT.top, ...Object.keys(CUT.inside).filter(around).flatMap(blocksIn)].filter(id => !around(id)); };
const blockAsked = name => {
  const part = `part:${partNamed(name)}`, id = name.replace(/^cls:/, "");
  if (CUT.parts[part]) return part;
  // a module's own code that is no block is the module
  const own = [id, id.replace(/\$$/, "")].find(b => CUT.known.has(b)), of = own ? [own] : blocksOfCode(id, codeTops(), blocksIn), all = id => blocksIn(id).length === of.length && of.every(b => CUT.inside[id].includes(b));
  return (of.length > 1 ? Object.keys(CUT.inside).find(all) : of.find(b => CUT.known.has(b))) ?? null;
};
// The blocks in focus, by whatever names: of a part what the others leave of it, so it is none beside the one block that is all of it
const blocksInFocus = () => {
  const named = [...V.focus].map(blockAsked).filter(Boolean), code = b => codeOf(b).join(), blocks = [...new Set(named.map(b => (named.length > 1 ? blockFrom(b) : b)))];
  return blocks.flatMap(b => leftOf(b, blocksWithin(b, blocks))).sort((a, b) => byText(code(a), code(b)));
};
// Whether the view asks for the blocks in focus beside one another, which says something of two names at the least. It is said of the
// focus, so the flowchart keeps it for the outline of the same place, and so does a view whose code is gone for a while
const saysBeside = () => V.beside && V.focus.size > 1;
// The blocks the view asks for: those in focus, what stands in one alone; else of the part shown alone, else of the program. They are
// one place, drawn as what stands in it, unless the view sets them beside one another (`beside`). Test code is in the picture where
// the view asks for it, and where what is asked for brings it (`brought`): a place of nothing else, and a block of it that is set
// beside others by its name
const outlinePlace = () => {
  const named = blocksInFocus(), row = saysBeside() && named.length > 1;
  const asked = named.length ? named : CUT.parts[`part:${V.part}`] ? [`part:${V.part}`] : null;
  const levelOf = tests => (asked?.length === 1 && levelIn(asked[0], tests)) || outlineLevel(asked || CUT.top, tests || (row && asked.some(b => CUT.tests.has(b))));
  const level = levelOf(V.tests), beside = row && level.blocks.length > 1 && level.blocks.every(b => asked.includes(b));
  return {...level, asked, beside, brought: levelOf(false).tests, rest: outsideOf(level.blocks, level.tests)};
};
// of several blocks beside one another those that open, and those of them that are closed
const columnsThatOpen = () => {
  const {beside, blocks, tests} = outlinePlace(), opens = beside ? blocks.filter(b => insideOf(b, tests, blocks)) : [];
  return {opens, closed: opens.filter(b => !outlineOpen(b))};
};
// the strongly connected parts of the relation `next` over `ids`, those of more than one (Tarjan)
const rounds = (ids, next) => {
  const index = new Map(), low = new Map(), stack = [], out = [];
  const visit = v => {
    index.set(v, index.size); low.set(v, index.get(v)); stack.push(v);
    for (const w of next(v)) {
      if (!index.has(w)) { visit(w); low.set(v, Math.min(low.get(v), low.get(w))); }
      else if (stack.includes(w)) low.set(v, Math.min(low.get(v), index.get(w)));
    }
    if (low.get(v) === index.get(v)) { const held = stack.splice(stack.indexOf(v)); if (held.length > 1) out.push(held); }
  };
  for (const v of ids) if (!index.has(v)) visit(v);
  return out;
};
// the order among the blocks of one frame: `lines` are what they use of one another, `{from, to, uses, telling}`. The blocks of
// a cycle are one in the order and stand side by side; a block stands one below the lowest that uses it
const orderOf = (ids, lines, codeAt) => {
  const holds = (a, b) => byText(codeAt(a), codeAt(b));
  const cycles = rounds(ids, v => lines.filter(l => l.from === v).map(l => l.to)).map(held => {
    const links = lines.filter(l => held.includes(l.from) && held.includes(l.to)).sort((x, y) => x.uses - y.uses || holds(x.from, y.from) || holds(x.to, y.to));
    return {blocks: held.sort(holds), links, against: links.length > 1 && links[1].uses > links[0].uses ? links[0] : null};
  }).sort((x, y) => holds(x.blocks[0], y.blocks[0]));
  const one = id => cycles.find(c => c.blocks.includes(id))?.blocks[0] ?? id, depth = new Map(ids.map(id => [one(id), 0]));
  const above = lines.map(l => [one(l.from), one(l.to)]).filter(([a, b]) => a !== b);
  for (let grew = true; grew;) { grew = false; for (const [a, b] of above) if (depth.get(b) <= depth.get(a)) { depth.set(b, depth.get(a) + 1); grew = true; } }
  const layers = Array.from({length: ids.length ? Math.max(...depth.values()) + 1 : 0}, () => []);
  for (const id of ids) { const at = layers[depth.get(one(id))], c = cycles.find(c => c.blocks.includes(id)); if (!c) at.push(id); else if (!at.includes(id)) at.push(...c.blocks); }
  return {layers, cycles};
};
// What the block `b` of an outline is for, in its author's words, by what it holds, as `Outline::of` has it: a part what its one package is
// for, else what the package of its name is
const docOf = ({id, holds}) => {
  const code = CUT.parts[id] ? holds.filter(h => !isGroup(h)) : [id], of = code.length === 1 ? code[0] : code.find(h => `part:${h}` === id);
  return byId.get(of?.replace(/\$$/, ""))?.doc || "";
};
// The outline the view asks for. `frames`: the picture and each opened block, each with the blocks in it in their order and the
// lines between them, an opened block counting as the one it is: outside it stands the picture it had closed. `blocks`: those that
// are closed, and the rest of the program. `lines`: what those use of one another, the finer quotient the lines of the frames stand
// for (`standsFor`). An opened block is a frame and nothing else: what a closed one says is said of it, and closing it gives it back
const outlineOf = () => {
  const place = outlinePlace(), {tests, rest} = place, frames = new Map(), blocks = new Map();
  // the code a block holds, of a part without the blocks in it that are asked for beside it
  const holdsOf = id => leftBy(id, blocksWithin(id, place.blocks));
  const fill = (key, parent, id, level) => {
    const F = {key, parent, id, through: level.through, held: [], names: namedApart(level.blocks)};
    frames.set(key, F);
    for (const b of level.blocks) {
      // a module's own code stands in the block that is opened under the same id
      const own = level.through.includes(b), k = own ? `own:${b}` : blockStepOf(b), inner = !own && insideOf(b, tests, place.blocks);
      F.held.push(k);
      if (inner && outlineOpen(b)) fill(k, key, b, inner);
      else blocks.set(k, {key: k, parent: key, id: b, holds: holdsOf(b), opens: !!inner});
    }
  };
  fill("", null, null, place);
  if (rest.length) blocks.set(REST, {key: REST, parent: "", id: null, holds: rest, rest: true, above: new Map(), below: new Map()});
  const all = [...blocks.values()], codeAt = k => blocks.get(k)?.holds || holdsOf(frames.get(k).id);
  // the box each piece of the code stands in, of `boxes`: the one that holds the finest of its frames
  const homes = boxes => {
    const at = new Map(boxes.flatMap(k => codeAt(k).map(h => [h, k])));
    return CUT.pieces.map(p => (p.test && !tests ? null : at.get(p.frames.find(f => at.has(f))) ?? null));
  };
  // a constant or an alias is no piece of the graph: it goes by the module that writes it, and has no kind
  const name = i => { const {said, at: n, value} = CUT.names[i], node = D.nodes[n]; return {name: said, id: value ? `${node.id}.${said}` : node.id, kind: value ? undefined : node.kind}; };
  // the order names stand in, as `Quotient::ranked` gives it: by how often they are used, by how much their uses say, by name
  const ranked = names => names.sort((x, y) => y.uses - x.uses || x.says - y.says || byText(x.name, y.name) || byText(x.id, y.id));
  const timesOf = u => u.names.reduce((n, [, times]) => n + times, 0);
  // the quotient of the uses by the boxes `home` puts the pieces in: what one box uses of another is one line, with the names it
  // uses and the use that says most of it
  const linesBy = home => {
    const lines = new Map();
    for (const u of CUT.uses) {
      const from = home[u.from], to = home[u.to];
      if (from === null || to === null || from === to) continue;
      const key = `${from}>${to}`;
      if (!lines.has(key)) lines.set(key, {from, to, uses: 0, names: new Map(), telling: u.telling});
      const L = lines.get(key);
      L.uses += timesOf(u);
      if (u.telling[0] < L.telling[0]) L.telling = u.telling;
      for (const [as, uses, says] of u.names) {
        // a method is offered by its class where the box holds the class, and by itself where another does
        const {class: c} = CUT.names[as], of = c && home[c[1]] === to ? c[0] : as, n = L.names.get(of);
        L.names.set(of, n ? {uses: n.uses + uses, says: Math.min(n.says, says)} : {uses, says});
      }
    }
    return [...lines.values()].map(L => {
      const [, by, of, line] = L.telling, [user, used] = [by, of].map(name);
      return {...L, names: ranked([...L.names].map(([i, n]) => ({...name(i), ...n}))), telling: {user: user.name, used: used.name, src: user.id, dst: used.id, line}};
    });
  };
  const home = homes([...blocks.keys()]), lines = linesBy(home), add = (m, k, n) => m.set(k, (m.get(k) || 0) + n);
  // of a group what it holds, and of a block what groups took from it, said of a part of one package as of that package, but for the own
  // code of the module whose inside its frame shows, which never held what is written beside it
  const one = place.asked?.length === 1, lacks = id => takenFrom(id).map(t => ({id: t.id, name: calledAt(t.id, id), group: groupName(t.group)}));
  const insideShown = F => F.through.at(-1) ?? (one ? place.asked[0] : null), isIn = b => b.id?.endsWith("$") && b.id === insideShown(frames.get(b.parent));
  for (const b of all) Object.assign(b, {group: isGroup(b.id), called: (GROUPS.holds.get(b.id) || []).map(id => calledAt(id, b.id)), without: b.rest || isIn(b) ? [] : lacks(b.holds.length === 1 ? b.holds[0] : b.id)});
  // so does an opened block, and the place, but for what is opened there or stands in a block of it, as in a folder
  const of = place.through.at(-1), shown = place.blocks.flatMap(codeOf);
  for (const F of frames.values()) F.without = F.key ? lacks(F.id) : one ? lacks(place.asked[0]).filter(({id}) => !(of && standsAt(of).includes(id)) && !standsAt(id).some(up => shown.includes(up))) : [];
  for (const b of all) Object.assign(b, {doc: docOf(b), runs: new Set(), functions: 0, entries: [], touches: new Map()});
  CUT.pieces.forEach((p, i) => {
    const b = blocks.get(home[i]);
    if (!b) return;
    b.functions += p.functions || 0;
    b.entries.push(...(p.entries || []));
    for (const t of p.touches || []) { if (!b.touches.has(t.kind)) b.touches.set(t.kind, {kind: t.kind, glyph: t.glyph, times: 0, places: new Set()}); const k = b.touches.get(t.kind); k.times += t.times; if (tests || !t.test) k.places.add(t.place); }
  });
  for (const [from, to, functions] of CUT.runs) { const a = home[from], b = blocks.get(home[to]); if (a !== null && b && a !== b.key) for (const f of functions) b.runs.add(f); }
  for (const b of all) {
    const offers = new Map();
    for (const L of lines) if (L.to === b.key) for (const {uses, says, ...n} of L.names) {
      const key = `${n.kind || "value"} ${n.id}`, of = offers.get(key) || offers.set(key, {...n, uses: 0, says, by: []}).get(key);
      of.uses += uses; of.says = Math.min(of.says, says); of.by.push({block: L.from, uses});
    }
    b.interface = ranked([...offers.values()]).map(({says, ...n}) => n);
    b.open = {used: b.runs.size, of: b.functions, functions: [...b.runs].map(i => D.nodes[i].id).sort(byText)};
    const ways = new Map();
    for (const [, kind, label] of b.entries.sort((x, y) => x[0] - y[0])) { if (!ways.has(kind)) ways.set(kind, []); ways.get(kind).push(label); }
    b.entries = [...ways].map(([kind, labels]) => ({kind, labels}));
    b.touches = [...b.touches.values()].sort((x, y) => byText(x.kind, y.kind)).sort((x, y) => y.times - x.times).map(k => ({kind: k.kind, glyph: k.glyph, places: k.places.size ? [...k.places].sort(byText) : [k.kind]}));
    delete b.runs; delete b.functions;
  }
  // the rest goes by those of its packages that have a use here, above those that use the blocks and below those the blocks use,
  // named apart from one another and from the blocks of the place
  const around = blocks.get(REST);
  if (around) {
    const packageAt = i => CUT.pieces[i].frames.find(f => rest.includes(f));
    for (const u of CUT.uses) {
      const from = home[u.from], to = home[u.to];
      if (from === null || to === null || from === to) continue;
      if (from === REST) add(around.above, packageAt(u.from), timesOf(u));
      if (to === REST) add(around.below, packageAt(u.to), timesOf(u));
    }
    const near = rest.filter(h => around.above.has(h) || around.below.has(h)), names = namedApart([...near, ...place.blocks], frames.get("").names);
    around.packages = near.map(h => ({name: names.get(h), holds: [h]}));
  }
  // the lines and the order of each frame are those among the blocks it holds, and the rest stands in the frame of the place alone
  for (const F of frames.values()) {
    const stands = homes(around && !F.key ? [...F.held, REST] : F.held);
    // what stands in a block asked for beside one around it is of no frame in that one
    F.home = F.key ? stands.map((k, i) => (frames.get(F.parent).home[i] === F.key ? k : null)) : stands;
    F.lines = linesBy(F.home);
    Object.assign(F, orderOf(F.held, F.lines.filter(L => L.from !== REST && L.to !== REST), k => codeAt(k).join()));
    for (const c of F.cycles) { for (const L of c.links) L.round = true; if (c.against) c.against.against = true; }
  }
  return {place, tests, frames, blocks, lines, most: Math.max(1, ...frames.get("").lines.map(L => L.uses))};
};
// whether a line is marked as one that runs against the flow of the code: the thinnest link of a cycle, but none that ends at a group, of
// which nobody has said what it is for (`Outline::warns`)
const warns = L => !!L.against && ![L.from, L.to].some(isGroup);
// the name of the box `k` among those of the frame `F`
const nameIn = (O, F, k) => F.names.get((O.blocks.get(k) || O.frames.get(k)).id);
// a line by its two ends, as the page and an agent name it; and where it ends in the picture: at a block, or at the rest, which
// stands above the blocks as far as it uses them and below them as far as they use it
const lineId = L => `${L.from}>${L.to}`;
const endsOf = L => [L.from === REST ? "rest:above" : L.from, L.to === REST ? "rest:below" : L.to];
// whether the box `k` is `f` or stands in it, at any depth
const boxIn = ({blocks, frames}, k, f) => { for (; k; k = (blocks.get(k) || frames.get(k))?.parent) if (k === f) return true; return false; };
// What pointing shows, of the lines between the innermost blocks in the picture: those a line of a frame stands for, whose uses add
// up to its own; and those that start or end in a box, a block, the title of an opened one or a side of the rest
const standsFor = (O, L) => O.lines.filter(l => boxIn(O, l.from, L.from) && boxIn(O, l.to, L.to));
const linesAt = (O, k) => O.lines.filter(l => endsOf(l).some(e => boxIn(O, e, k)));
// what the block `key` uses of the others and what they use of it, a line for each, the thickest first
const linesOf = (lines, key) => {
  const at = end => lines.filter(l => l[end] === key).sort((x, y) => y.uses - x.uses || byText(x.from, y.from) || byText(x.to, y.to));
  return {uses: at("from"), usedBy: at("to")};
};
// the box of an outline that a piece of the code stands in: its block, else the smallest opened one around it; none in the rest
const outlineHome = ({blocks, frames}, id) => {
  const opened = [...frames.values()].filter(F => F.key), closed = [...blocks.values()].filter(b => !b.rest), all = [...opened, ...closed].map(b => b.id);
  const boxes = new Map([...opened.flatMap(F => leftBy(F.id, blocksWithin(F.id, all)).map(h => [h, F.key])), ...closed.flatMap(b => b.holds.map(h => [h, b.key]))]);
  return standsAt(byId.get(id)?.kind === "module" ? `${id}$` : id).map(k => boxes.get(k)).find(Boolean) ?? null;
};
// ---- the groups of a view: nodes put into the program's tree (docs/reference/mathematics.md, "Grouping") ----
// A view is read from an address, where there is no engine to ask, so the page puts the groups where the engine does
// (`outline::tree`): what a group names stands in it, and it stands in the smallest block of the code that all of it stands in.
// `regroup` gives the cut of the tree they make, and the outline is taken of that as it is of the code's own. The engine's outline of
// a grouping, and its words on what it cannot place and on what it refuses, are the page's (`engine/tests/outlines.rs`)
//
// `holds`: what each group holds, by its id; `outside`: the block it is said to stand outside, of those that are; `moved`: what stands
// elsewhere than the code says, with where; `unknown`: the names of no one block; `empty`: the groups of nothing the program has; `refused`: why there are none. Once each stands in its place, `ways`: what a
// thing stands in; `was`: the code groups name, by what holds it in the code; `gone`: the blocks and groups of which nothing is left
const NO_GROUPS = {holds: new Map(), outside: new Map(), moved: new Map(), unknown: [], empty: [], refused: null, ways: new Map(), was: new Map(), gone: new Set()};
let GROUPS = NO_GROUPS;
const isGroup = id => groupName(id) !== null;
// the cut as the engine hands it, of the code's own tree; none in a page of two readings, where a group is the code it names and no more
const CODE = CUT && {...CUT, tests: new Set(CUT.tests), bare: new Set(CUT.bare), known: new Set([...CUT.top, ...Object.keys(CUT.inside), ...Object.values(CUT.inside).flat()])};
// `id` and what it stands in as the code has it, up to its part
const headOf = id => id.split(".")[0].replace(/\$$/, "");
const PART_AROUND = new Map(CUT ? Object.entries(CUT.parts).flatMap(([part, held]) => [...held, ...CUT.inside[part]].map(id => [headOf(id), part])) : []);
const partAround = id => PART_AROUND.get(headOf(id)) ?? `part:${UNITS.tops[0]?.[0] ?? D.root}`;
const codeWay = id => (bareId(id) === id ? [...writtenAt(id), partAround(id)] : [id]);
// `id` and what it stands in: as the code has it up to the first thing a group names, then the group and those around it, and on from
// where the outermost of them stands (`Tree::way`)
const wayOf = (id, moved) => {
  const out = [];
  for (let next = codeWay(id); ;) {
    const i = next.findIndex(up => moved.has(up));
    if (i < 0) return [...out, ...next];
    out.push(...next.slice(0, i + 1));
    let at = moved.get(next[i]);
    for (; isGroup(at); at = moved.get(at)) out.push(at);
    if (!at) return out;
    next = codeWay(at);
  }
};
// Names in words: `a, b and c`; `fewOf`, of more than three the first two and how many more there are; and `firstOf`, the first `most` of
// them as the engine says them
const allOf = names => [names.slice(0, -1).join(", "), names.at(-1)].filter(Boolean).join(" and ");
const fewOf = names => (names.length > 3 ? `${names.slice(0, 2).join(", ")} and ${names.length - 2} more` : allOf(names));
const firstOf = (names, most) => (names.length <= most + 1 ? names.join(", ") : `${names.slice(0, most).join(", ")}, + ${names.length - most}`);
// What goes by a name, by each name it goes by: its id, the ends of that, and its last name (`orders`, `shop.orders`; `shop itself`)
const under = (by, key, item) => { if (!by.has(key)) by.set(key, []); by.get(key).push(item); };
const byNames = (items, idOf = id => id) => {
  const by = new Map();
  for (const item of items) { const id = idOf(item), steps = id.split("."); for (const name of new Set([lastName(id), ...steps.map((_, i) => steps.slice(i).join("."))])) under(by, name, item); }
  return by;
};
const kindIs = (id, ...kinds) => kinds.includes(byId.get(id)?.kind);
// The names a group can hold something by, each with what goes by it: the packages and modules, then what else a module holds, then the
// classes and functions; and what stays with its class, and with its module (`Hierarchy::named`). Made once a view has groups
let NAMES = null;
const namesOf = () => {
  if (NAMES) return NAMES;
  const own = id => id.endsWith("$") && !PACKAGES.has(id.slice(0, -1)), known = CODE?.known ?? new Set([...[...UNITS.tops, ...Object.entries(UNITS.kids)].flatMap(([, ids]) => ids), ...modules.map(m => m.id + "$")]), blocks = [...known].filter(id => bareId(id) === id && !own(id) && !kindIs(id, "class", "function")).sort(byText);
  // the own code of a module is a block where it holds something, or where the module holds nothing else
  const others = [...new Set(modules.flatMap(m => writtenAt(m.id + "$")))].filter(id => !id.endsWith("$") || (own(id) && (known.has(id) || !CODE?.inside[id.slice(0, -1)]))).sort(byText);
  const code = OWN.filter(n => !["module", "external"].includes(n.kind)), held = code.filter(n => writtenAt(n.id).filter(id => kindIs(id, "class", "function")).join() === n.id);
  // a constant and an alias the graph has by what reads or imports them, what sets them and what a function changes
  const values = [
    ...D.edges.filter(e => ["imports", "reads"].includes(e.kind) && e.via).map(e => [e.dst, e.via]),
    ...D.nodes.flatMap(n => n.touches || []).filter(t => t.kind === "global" && t.artifact.includes(".")).map(t => [t.artifact.slice(0, t.artifact.lastIndexOf(".")), t.artifact.split(".").pop()]),
    ...modules.flatMap(m => [...(m.binds || []), ...(m.sites || []).flatMap(s => s.gives || [])].filter(b => b.name).map(b => [m.id, b.name])),
  ].filter(([m]) => byId.has(m) && !byId.get(m).library && !kindIs(m, "external"));
  return (NAMES = {blocks: new Set([...blocks, ...modules.map(m => m.id), ...PACKAGES]), goBy: [blocks, others].map(ids => byNames(ids)), held: byNames(held.map(n => n.id)), code: byNames(code, n => n.id), values: byNames(values, ([m, value]) => `${m}.${value}`)});
};
// whether the code of `id` counts, as the code has it: code of the program, or test code too where `tests` are asked for
const countsIn = (id, tests) => {
  if (byId.has(id) && !kindIs(id, "module")) return tests || !testCode(byId.get(id));
  if (CODE && (CODE.known.has(id) || PART_AROUND.has(id))) return !CODE.bare.has(id) && (tests || !CODE.tests.has(id));
  return modules.some(m => (id.endsWith("$") ? m.id + "$" === id : idStandsIn(m.id, id)) && (tests || !m.test));
};
// The ids the name `name` in a grouping is of: the block it is, else those of the blocks that go by it, else the classes and functions;
// those of the program where its tests have the name too, and of several the one that stands furthest out, whose id has the fewest
// names, where there is one. A name of a piece of the code that no group can hold is refused with what it stays with
const idsOf = name => {
  const {blocks, goBy, held, code, values} = namesOf(), part = `part:${name.replace(/^part:/, "")}`;
  // the whole id of one is of that one, though the ids of others may end in it
  if (blocks.has(name) || [...goBy, held].some(by => by.get(name)?.includes(name))) return [name];
  if (UNITS.tops.some(([p]) => part === `part:${p}`)) return [part];
  const all = [...goBy, held].map(by => by.get(name)).find(ids => ids?.length);
  if (all) {
    const own = all.filter(id => countsIn(id, false)), of = own.length ? own : all, depth = id => idsAbove(id).length, least = Math.min(...of.map(depth)), out = of.filter(id => depth(id) === least);
    return out.length === 1 ? out : of;
  }
  const up = n => n.cls ?? (kindIs(idsAbove(n.id)[1], "class") ? idsAbove(n.id)[1] : null), classes = (code.get(name) || []).map(up).filter(Boolean);
  const [what, holder, of] = classes.length ? ["method", "class", classes] : ["constant or an alias", "module", (values.get(name) || []).map(([m]) => m)], ids = [...new Set(of)].sort(byText).map(id => `\`${id}\``);
  if (ids.length) throw {refused: ids.length === 1 ? `it is a ${what} of the ${holder} ${ids[0]} and stays with it. Name ${ids[0]}.` : `it is a ${what} of each of ${firstOf(ids, 5)}, and stays with its ${holder}. Name the ${holder}.`};
  return [];
};
// what the page says beside a picture of a name in a grouping that is of no one block
const unknownSaid = ({id, group, several, apart}) => (apart ? `The group ${group} is to stand outside \`${id}\`, which is around nothing it holds, so that changes nothing.` : several.length ? `\`${id}\`, which the group ${group} names, is the name of ${several.length} of them: ${allOf(several)}.` : `No block, class or function goes by \`${id}\`, which the group ${group} names.`);
const onALine = text => text.trim().split(/\s+/).join(" ");
// The groups of a view as they are read, each name on one line. `refused`, thrown: why they are none. What has not the form of groups is
// refused as `Grouping::of` refuses it, in one sentence of the page's own: an address written by hand is the one way it comes here
const readGroups = given => {
  const FORM = "`groups` is a list of groups, each with a `name`, what it `holds` and, where it stands further out than that, the block it stands `outside`.";
  const read = (g, within) => {
    const {name: called, holds, outside, ...more} = g ?? {};
    if (typeof called !== "string" || !called.trim() || !Array.isArray(holds) || (outside !== undefined && (typeof outside !== "string" || !outside.trim())) || Object.keys(more).length) throw {refused: FORM};
    const name = onALine(called);
    if (name === LABEL.rest) throw {refused: `A group in ${within} has the name \`${name}\`, by which an outline says what stands around its blocks.`};
    return {name, holds: holds.map(h => (typeof h === "string" ? onALine(h) : read(h, `the group \`${name}\``))), ...(outside ? {outside: onALine(outside)} : {})};
  };
  if (!Array.isArray(given)) throw {refused: FORM};
  return given.map(g => read(g, "`groups`"));
};
// what each of the groups `given` holds (`Groups::of`)
const groupsOf = given => {
  const T = {...NO_GROUPS, holds: new Map(), outside: new Map(), moved: new Map(), ways: new Map(), unknown: [], empty: []}, seen = new Map();
  // what the name `name` in the group `group` is of, `can` saying what it does there
  const named = (name, group, can) => { try { return idsOf(name); } catch (e) { throw e.refused ? {refused: `The group \`${group}\` cannot ${can} \`${name}\`: ${e.refused}`} : e; } };
  const saidOf = g => g.holds.map(h => (typeof h === "string" ? `\`${h}\`` : `the group \`${h.name}\``)).join(", ");
  const fill = group => {
    const {name} = group, id = GROUP + name, other = seen.get(name), own = new Set();
    if (other) throw {refused: `Two groups go by the name \`${name}\`: one holds ${saidOf(other)}, the other ${saidOf(group)}.`};
    seen.set(name, group);
    for (const held of group.holds) {
      if (typeof held !== "string") { if (fill(held)) own.add(GROUP + held.name); continue; }
      const found = named(held, name, "hold");
      if (found.length !== 1) { T.unknown.push({id: held, group: name, several: found}); continue; }
      const at = T.moved.get(found[0]);
      if (at && at !== id) throw {refused: `\`${found[0]}\` stands in two groups, \`${bareId(at)}\` and \`${name}\`. A piece of the code stands in one.`};
      T.moved.set(found[0], id);
      own.add(found[0]);
    }
    const out = own.size && group.outside ? named(group.outside, name, "stand outside") : null;
    if (out?.length === 1) T.outside.set(id, out[0]); else if (out) T.unknown.push({id: group.outside, group: name, several: out});
    if (own.size) T.holds.set(id, [...own].sort(byText)); else T.empty.push(name);
    return own.size > 0;
  };
  given.forEach(fill);
  T.unknown.sort((a, b) => byText(a.id, b.id) || byText(a.group, b.group));
  T.empty.sort(byText);
  if (!T.holds.size) throw {refused: `Nothing is left of the grouping, which is to hold blocks, classes and functions of the program. ${T.unknown.map(unknownSaid).join(" ") || "It names none."}`};
  return T;
};
// The groups `given`, each in its place: in the smallest block that holds blocks and that all of its code stands in, or in the next one out of
// the block it is said to stand outside; as far as the group it is written in reaches, and else in that group itself; and where the block
// stands in a group it is not written in, beside that group (`Tree::place`). Those that are refused are none, with why
const placed = given => {
  if (!given) return NO_GROUPS;
  let T;
  try { T = groupsOf(readGroups(given)); } catch (e) { if (!e.refused) throw e; return {...NO_GROUPS, refused: e.refused}; }
  if (!CUT) return T;
  // one that is to stand outside a block that is around nothing it holds stands where it would
  for (const [id, block] of T.outside) if (!codeNamed(id, T.holds).some(code => codeWay(code).slice(1).includes(block))) T.unknown.push({id: block, group: groupName(id), several: [], apart: true});
  T.unknown.sort((a, b) => byText(a.id, b.id) || byText(a.group, b.group));
  const {holds, moved} = T, codes = [...moved.keys()].sort(byText), was = new Map();
  const above = id => { const all = rowAround(id, holds); return all.slice(Math.min(all.indexOf(T.outside.get(id)) + 1, all.length - (PART_AROUND.size ? 0 : 1))); };
  // what holds the code of a block stands above it, so the groups around a block are in their places before those inside it
  for (const [id, up] of [...holds.keys()].sort(byText).map(id => [id, above(id)]).sort((a, b) => a[1].length - b[1].length)) {
    const around = [...holds].find(([, held]) => held.includes(id))?.[0], way = up.length ? wayOf(up[0], moved) : [];
    const within = around ? way.slice(0, Math.max(0, way.indexOf(around))) : way, at = within[within.findLastIndex(isGroup) + 1] ?? around;
    if (at) moved.set(id, at);
  }
  for (const code of codes) for (const up of codeWay(code).slice(1)) under(was, up, code);
  return {...T, was};
};
// what of the code all that a group names stands in, the innermost first: the places it can have
const rowAround = (id, holds) => { const [first, ...ways] = codeNamed(id, holds).map(code => codeWay(code).slice(1)); return first.filter(up => ways.every(way => way.includes(up))); };
// the code a group and the groups in it name; an id of the code is itself
const codeNamed = (id, holds = GROUPS.holds) => (holds.get(id) || [id]).flatMap(held => (held === id ? [id] : codeNamed(held, holds)));
// What groups took from the block `id`, each with where it is now: the outermost group around it that does not hold the block as well,
// else the group that names it beside the block (`Tree::taken`)
const takenFrom = id => {
  const {moved, was} = GROUPS, gone = [...new Set(codeNamed(id).flatMap(code => was.get(code) || []))].filter(code => !standsAt(code).includes(id)).sort(byText), around = gone.length && new Set(standsAt(id));
  return gone.map(code => { const way = standsAt(code), met = way.findIndex(up => around.has(up)); return {id: code, group: (met < 0 ? way : way.slice(0, met)).findLast(isGroup) ?? moved.get(code)}; });
};
// what `id` is called beside the block `block` it is said of: a group by its name, and code by its id from where that block stands
// (`Tree::called`)
const calledAt = (id, block) => {
  if (isGroup(id)) return `${groupName(id)} (a group)`;
  const from = standsAt(block).find(up => !isGroup(up))?.replace(/\$$/, "") ?? "part:", whole = id => bareId(id).replace(/\$$/, " itself");
  return from.startsWith("part:") ? whole(id) : id.startsWith(from + ".") ? whole(id.slice(from.length + 1)) : lastName(id);
};
// What the code has in the block `id` (`Hierarchy::written`): of a package the picture passes through, which is a block where a group
// names it, the outermost of the blocks that stand in it; of a module of neither classes nor functions, its own code
const writtenIn = id => {
  if (CODE.inside[id]) return CODE.inside[id];
  const below = PACKAGES.has(id) ? new Set([...CODE.known].filter(u => u !== id && idStandsIn(u, id) && (byId.get(u)?.kind ?? "module") === "module")) : new Set();
  return below.size ? [...below].filter(u => !writtenAt(u).slice(1).some(up => below.has(up))).sort(byText) : [`${id}$`];
};
// The cut the outline is taken of: of the program's tree with the groups `given` in it. What stands in each block (`Hierarchy::level`),
// what is left of a block that groups took something from, and where nothing is, that it is none (`Hierarchy::counts`)
const regroup = given => {
  const had = GROUPS;
  GROUPS = placed(given);
  if (!CUT || (GROUPS === NO_GROUPS && had === GROUPS && CUT.known)) return;
  const {holds, moved, was} = GROUPS, groups = [...holds.keys()].sort(byText), cut = {...CODE};
  if (groups.length) {
    // what stands in the block `at` and in no other block of it, where `held` is all that does as the code has it
    const level = (at, held) => {
      const all = new Set(held), next = id => standsAt(id).slice(1).find(up => up === at || isGroup(up) || all.has(up)) ?? "", stays = id => { const up = next(id); return id === at || up === at || !isGroup(up); };
      return [...held.filter(stays), ...groups.filter(id => next(id) === at)];
    };
    // the levels around what a group names and where a group stands, which alone are other than the code's
    cut.inside = {...CODE.inside};
    for (const at of new Set([...was.keys(), ...moved.keys(), ...groups.map(id => moved.get(id))])) {
      if (!at || isGroup(at) || (!CODE.inside[at] && (/^part:|\$$/.test(at) || kindIs(at, "class", "function")))) continue;
      const held = level(at, writtenIn(at));
      // but for one of which nothing is left but its own code, which holds nothing else either
      if (CODE.inside[at] || CODE.inside[`${at}$`] || held.join() !== `${at}$`) cut.inside[at] = held;
    }
    for (const id of groups) cut.inside[id] = level(id, holds.get(id).filter(held => !isGroup(held)));
    cut.top = level(PART_AROUND.size ? "" : partAround(""), CODE.top);
    // a part around one group and nothing else is not that group, and goes by its own id (`Hierarchy::part`)
    const inPart = Object.fromEntries(Object.entries(CODE.parts).map(([part, held]) => [part, [...held.filter(id => standsAt(id).includes(part)), ...groups.filter(id => standsAt(id)[1] === part)]]));
    cut.parts = Object.fromEntries(Object.entries(inPart).map(([part, held]) => [part, held.length === 1 && isGroup(held[0]) ? [part] : held]));
    cut.known = new Set([...cut.top, ...Object.keys(cut.inside), ...Object.values(cut.inside).flat()]);
    // the blocks groups took something from, those of them in which something is left that does something, and whether nothing at all is left
    // in one, no block either that they took nothing from (`Hierarchy::is_emptied`)
    const lack = new Set([...was.keys(), ...moved.keys()].filter(id => !isGroup(id) && takenFrom(id).length)), left = [p => !p.test && !p.idle, p => p.idle !== "always"].map(does => new Set(CUT.pieces.filter(does).flatMap(p => standsAt(p.id)).filter(id => lack.has(id))));
    const emptied = (id, tests) => lack.has(id) && !left[+tests].has(id) && !cut.inside[id]?.some(k => k !== id && counts(k, tests));
    const counts = (id, tests) => { const held = holds.get(id) || inPart[id]; return held ? held.some(id => counts(id, tests)) : !emptied(id, tests) && countsIn(id, tests); };
    const other = new Set([...groups, ...lack, ...Object.keys(cut.parts)]), those = (code, is) => new Set([...[...code].filter(id => !other.has(id)), ...[...other].filter(is)]);
    cut.bare = those(CODE.bare, id => !counts(id, true));
    cut.tests = those(CODE.tests, id => counts(id, true) && !counts(id, false));
    GROUPS.gone = new Set([...lack].filter(id => emptied(id, true)));
    for (const id of groups) if (codeNamed(id).every(code => GROUPS.gone.has(code))) GROUPS.gone.add(id);
  }
  Object.assign(CUT, cut);
  for (const p of CUT.pieces) p.frames = standsAt(p.id);
};
regroup(null);

// ---- the steps a reader takes on the groups of a view (docs/reference/mathematics.md, "An outline as a picture", steps) ----
// A step is a function of the groups of the view and of what is asked, and a gesture and its button ask the same one. It gives the groups
// after it (`groups`) and what it is about, by ids: what stands elsewhere by it (`moved`), what that stood in and stands in no longer (`of`),
// what it stands in now (`at`), what shows it in the picture before it and after (`was`, `now`), the group blocks go into (`to`) and the two
// ids of one that is called otherwise (`called`); or why it is none (`why`). It names the code by the ids of the blocks, which are each of one, and leaves a
// name of no one block as it is written.
// `wayUp`: what a thing stands in up to its part, where the view has no groups too
const wayUp = id => wayOf(id, GROUPS.moved);
const heldId = h => (typeof h === "string" ? h : GROUP + h.name);
const groupsByIds = given => {
  const idOf = name => { try { const ids = idsOf(name); return ids.length === 1 ? ids[0] : name; } catch (e) { if (!e.refused) throw e; return name; } };
  const read = ({outside, ...g}) => ({...g, holds: g.holds.map(h => (typeof h === "string" ? idOf(h) : read(h))), ...(outside ? {outside: idOf(outside)} : {})});
  return given ? readGroups(given).map(read) : [];
};
// what holds each thing the groups `groups` name, by its id: a group, or none for a group in none; the outer ones first
const holdersIn = (groups, by = null, out = new Map()) => { for (const h of groups) { out.set(heldId(h), by); if (typeof h !== "string") holdersIn(h.holds, heldId(h), out); } return out; };
// the groups `given` names, also where they are refused; none where they have not the form of groups
const groupsIn = given => { try { return [...holdersIn(groupsByIds(given)).keys()].filter(isGroup).sort(byText); } catch (e) { if (!e.refused) throw e; return []; } };
// `groups` without what goes by one of `ids`, and that (`found`); and with `more` in the group `to`, or in none
const liftOut = (groups, ids) => {
  const found = new Map(), left = held => held.flatMap(h => { const it = typeof h === "string" ? h : {...h, holds: left(h.holds)}; if (!ids.includes(heldId(h))) return [it]; found.set(heldId(h), it); return []; });
  return {rest: left(groups), found};
};
const giveTo = (groups, to, more) => (to ? groups.map(h => (typeof h === "string" ? h : {...h, holds: heldId(h) === to ? [...h.holds, ...more] : giveTo(h.holds, to, more)})) : [...groups, ...more]);
// without the groups that hold nothing
const withoutEmpty = groups => groups.flatMap(h => { if (typeof h === "string") return [h]; const holds = withoutEmpty(h.holds); return holds.length ? [{...h, holds}] : []; });
// The step `make` makes of the groups as they are. It leaves no group that holds nothing, and none that is said to stand outside a block
// that is around nothing it holds. None where nothing stands elsewhere by it and the groups are those there were, or where what comes of it
// would be refused. Of groups that are refused nothing stands anywhere, so nothing comes `out` of what it stands in
const groupStep = (make, out = false) => {
  try {
    if (GROUPS.refused && out) throw {refused: GROUPS.refused};
    const before = groupsByIds(V.groups), {groups, moved: asked, was, now, ...about} = make(before), full = withoutEmpty(groups);
    const left = placed(full.length ? full : null).unknown.reduce((held, {apart, group}) => (apart ? standsOutside(held, GROUP + group, null) : held), full);
    const {refused, holds, moved: ways} = placed(left.length ? left : null), there = ids => ids.filter(id => !isGroup(id) || holds.has(id));
    // what each stood in and stands in, as far as the picture tells it
    const picture = pictureOf(), stood = id => placeIn(wayUp(id), GROUPS.moved, picture), stands = id => placeIn(wayOf(id, ways), ways, picture), moved = there(asked).filter(id => stood(id) !== stands(id));
    if (about.to && refused) throw {refused};
    if (!moved.length && sameSaid(groupsIn(groups), groupsIn(before))) throw {refused: "nothing changes by it"};
    const once = ids => [...new Set(ids)].filter(Boolean), of = moved.filter(id => !wayOf(id, ways).includes(stood(id))).map(stood);
    return {groups: left.length ? left : null, ...about, moved, was: was ?? moved, now: there(now ?? moved), of: once(of), at: once(moved.map(stands))};
  } catch (e) { if (!e.refused) throw e; return {why: e.refused}; }
};
const sameSaid = (a, b) => JSON.stringify(a) === JSON.stringify(b);
// what the picture is of, and what it passes through on the way there, the last of these the one its blocks stand in. The one block of a part
// stands for that part, where no level of the code has it and the view does not ask for it
const pictureOf = () => { const {asked, through} = outlinePlace(); return [...(asked || []), ...through.map(id => (LEVELS.has(id) || asked?.includes(id) ? id : Object.keys(CUT.parts).find(part => itself(part) === id) ?? id))]; };
// Where a group stands (docs/reference/mathematics.md, "Grouping", further out), as far as the picture tells it. `placeIn`: what the first of
// `way`, a thing and what it stands in, stands in there: a group, a block that a level or a group has, what the picture itself is of, or
// none (null). `standsOutside`: `groups` with the group `id` outside `block`, or outside none. `placesFor`: the places it can have, from the
// smallest block around what it holds out, each with the block it is outside of there; which of them it has, the `next` one around that, and
// the one in it that it goes `back` to. `standingIn`: `groups` with it in the place `to`, where it can have that, and `standIn` with those of
// `ids` that are groups
const LEVELS = new Set(CODE ? [...CODE.top, ...Object.values(CODE.inside).flat()] : []);
const placeIn = (way, moved = GROUPS.moved, picture = pictureOf()) => way.slice(1).find(up => isGroup(up) || LEVELS.has(up) || moved.has(up) || picture.includes(up)) ?? null;
const standsOutside = (groups, id, block) => groups.map(h => { if (typeof h === "string") return h; const {outside, ...g} = h, out = heldId(h) === id ? block : outside; return {...g, holds: standsOutside(h.holds, id, block), ...(out ? {outside: out} : {})}; });
const placesFor = (groups, id) => {
  const {holds, outside} = placed(withoutEmpty(groups)), row = [null, ...rowAround(id, holds)], picture = pictureOf(), around = (p, q) => q.at !== null && p.at !== q.at && (p.at === null || q.way.includes(p.at, q.way.indexOf(q.at)));
  const places = row.map(out => { const {moved} = placed(withoutEmpty(standsOutside(groups, id, out))), way = wayOf(id, moved); return {out, way, at: placeIn(way, moved, picture)}; }), at = Math.max(0, row.indexOf(outside.get(id))), now = places[at];
  return {places, now, next: places.slice(at + 1).find(p => around(p, now)), back: places.slice(0, at).findLast(p => around(now, p))};
};
const standingIn = (groups, id, to) => { const there = placesFor(groups, id).places.find(p => p.at === to); return there ? standsOutside(groups, id, there.out) : groups; };
const standIn = (groups, ids, to) => ids.filter(isGroup).reduce((held, id) => standingIn(held, id, to), groups);
// a name for a new group that no other has: `group 1`, or that of the block `of`
const nameFor = (groups, of) => {
  const taken = holdersIn(groups), as = n => (of ? lastName(of.replace(/\$$/, "")) + (n > 1 ? ` ${n}` : "") : `group ${n}`);
  for (let n = 1; ; n++) if (!taken.has(GROUP + as(n))) return as(n);
};
// the innermost group all of `ids` stand in
const groupAround = ids => standsAt(ids[0]).slice(1).filter(isGroup).find(up => ids.every(id => standsAt(id).slice(1).includes(up))) ?? null;
// that the block `to` can take each of `ids`, without which the groups are `rest`: one it stands in would take it along
const canTake = (to, ids, rest) => { const around = ids.find(id => wayUp(to).includes(id)) ?? (isGroup(to) && !holdersIn(rest).has(to) ? ids[0] : null); if (around) throw {refused: `${lastName(to)} stands in ${lastName(around)}`}; };
// Which of the blocks `ids` the group `id` goes with: a group is written beside the block of the code it stands in, and goes where that goes.
// `withInner`: `ids`, and the groups that go with one of them
const goesWith = (id, ids, by) => { const way = standsAt(id).slice(1), up = way.indexOf(by.get(id)); return isGroup(id) ? way.slice(0, up < 0 ? way.length : up).find(k => ids.includes(k)) : undefined; };
const withInner = (ids, by) => [...ids, ...[...by.keys()].filter(id => !ids.includes(id) && goesWith(id, ids, by))];
// The blocks `ids` as one group, in the innermost group they all stand in, outside which nothing changes so. Of one block that others come to
// (`on`), in the group that one stands in, and by its name
const asOneGroup = (ids, on = null) => groupStep(groups => {
  const all = withInner(ids, holdersIn(groups)), {rest, found} = liftOut(groups, all), name = nameFor(groups, on);
  if (on) canTake(on, ids.slice(1), rest);
  return {groups: standIn(giveTo(rest, groupAround(on ? [on] : ids), [{name, holds: all.map(id => found.get(id) ?? id)}]), ids, GROUP + name), to: GROUP + name, moved: ids, now: [GROUP + name]};
});
// the blocks `ids` in the group `to`, each in the group itself
const intoGroup = (ids, to) => groupStep(groups => {
  const all = withInner(ids, holdersIn(groups)), {rest, found} = liftOut(groups, all);
  canTake(to, ids, rest);
  return {groups: standIn(giveTo(rest, to, all.map(id => found.get(id) ?? id)), ids, to), to, moved: ids, now: [to]};
});
// `groups` with each of `ids` no longer in the group that holds it, but in the one `upOf` says, or in none. Code that stands there by where
// it is written is named no more, and a group that goes with a block goes where that stands then
const releasedFrom = (groups, ids, upOf) => {
  const by = holdersIn(groups), all = withInner(ids, by), {rest, found} = liftOut(groups, all), order = [...by.keys()].filter(id => found.has(id));
  const wayIn = (held, id) => wayOf(id, placed(withoutEmpty(held)).moved), give = (held, up, id) => (up || isGroup(id) ? giveTo(held, up, [found.get(id)]) : held);
  let held = order.reduce((held, id) => give(held, upOf(id), id), rest);
  for (const id of order.filter(id => !isGroup(id))) {
    const unnamed = liftOut(held, [id]).rest;
    if (wayIn(unnamed, id).includes(upOf(id))) held = unnamed;
    const up = wayIn(held, id).slice(1).find(isGroup) ?? null, along = liftOut(held, order.filter(k => goesWith(k, all, by) === id));
    held = giveTo(along.rest, up, [...along.found.values()]);
  }
  return held;
};
// what holds the group that holds `id`
const beyond = groups => { const by = holdersIn(groups); return id => by.get(by.get(id)) ?? null; };
// The blocks `ids` out of what they stand in: code out of the group that names it, and a group out of the group it is written in, or, where
// it stands in a block of the code, in the next place out. Those that nothing of the kind is around stay as they are
const outOfGroups = ids => groupStep(groups => {
  const by = holdersIn(groups), next = id => placesFor(groups, id).next;
  const leaves = new Map(ids.map(id => [id, isGroup(id) ? placeIn(wayUp(id)) : by.get(id)]).filter(([id, up]) => up && (up === by.get(id) || next(id)))), moved = [...leaves.keys()], held = moved.filter(id => leaves.get(id) === by.get(id));
  const further = (groups, id) => standsOutside(groups, id, next(id).out);
  return {groups: moved.filter(id => !held.includes(id)).reduce(further, releasedFrom(groups, held, beyond(groups))), moved};
}, true);
// the group `id` back in the block it was taken out of last
const backIn = id => groupStep(groups => {
  const {back} = placesFor(groups, id);
  return {groups: back ? standingIn(groups, id, back.at) : groups, moved: [id]};
}, true);
// The group `id` taken apart: all it holds out of it. Of a grouping that is refused nothing stands anywhere, and the group goes with what it holds
const takenApart = id => groupStep(groups => {
  const held = [...holdersIn(groups)].filter(([, by]) => by === id).map(([held]) => held);
  return {groups: liftOut(GROUPS.refused ? groups : releasedFrom(groups, held, beyond(groups)), [id]).rest, moved: held, was: [id]};
});
// the group `id` by the name `text`
const calledNow = (id, text) => groupStep(groups => {
  const name = onALine(text), now = GROUP + name, call = held => held.map(h => (typeof h === "string" ? h : {...h, name: heldId(h) === id ? name : h.name, holds: call(h.holds)}));
  if (name === LABEL.rest) throw {refused: `${name} is what an outline calls the program around its blocks`};
  if (now !== id && holdersIn(groups).has(now)) throw {refused: `${name} is taken by another group`};
  return {groups: call(groups), moved: [], was: [id], now: [now], called: [id, now]};
});
// the blocks `ids` in no group but the one the block `to` stands in, and a group in `to` itself, where it can stand there. `to` is none for the
// outermost level
const released = (ids, to) => groupStep(groups => {
  const up = to && groupAround([to]);
  return {groups: standIn(releasedFrom(groups, ids, () => up), ids, to), moved: ids, now: to ? [to] : ids};
}, true);
// The blocks `blocks` dropped on the block `to`: into it where it is a group; released, where they stand in it by that; and else in one group
// with it
const droppedOn = (blocks, to) => {
  const ids = blocks.filter(id => id !== to);
  if (isGroup(to) || !ids.length) return intoGroup(ids, to);
  const step = released(ids, to), {moved} = placed(step.why ? V.groups : step.groups);
  return ids.every(id => wayOf(id, moved).slice(1).includes(to)) ? step : asOneGroup([to, ...ids], to);
};
// Dropped on the ground of the picture `O`, which is what its blocks stand in: a group is taken out there of the block it is dragged from. Code
// is not, nor is anything where the picture is of several blocks, which has no ground
const droppedOutside = (ids, O) => {
  const at = pictureOf().at(-1) ?? null;
  return ids.every(isGroup) && !(O.place.asked?.length > 1) ? (isGroup(at) ? intoGroup : released)(ids, at) : {why: "the ground takes groups alone"};
};
// The name of a block in what is said of a step: a group is said to be one where code goes by its name, and so is a part
const CODE_NAMES = new Set([...(CODE?.known || []), ...PACKAGES].filter(id => bareId(id) === id).map(id => lastName(id.replace(/\$$/, ""))));
const saidName = id => (bareId(id) !== id && CODE_NAMES.has(bareId(id)) ? (isGroup(id) ? "the group " : "the part ") : "") + lastName(id);
// what a step does with what it moves, in words: out of what that stood in, or back in what it stands in
const wayOut = ({of, at}) => (of.length ? `out of ${allOf(of.map(saidName))}` : `back in ${allOf(at.map(saidName))}`);
// what letting go on `to`, or on the ground (null), does by the step `step`
const dropSaid = (to, step) => {
  const n = step.moved.filter(id => id !== to).length;
  return (n > 1 ? `${n} blocks ` : "") + (!to ? wayOut(step) : `${step.to === to ? "into" : step.to ? "one group with" : "back in"} ${saidName(to)}`);
};
// What can be done with the blocks `ids` that a reader chose, each step with its words. Where the groups are refused no group can be made, and
// that one says why
const groupOffers = ids => {
  const into = to => ({say: `into ${saidName(to)}`, title: `what else is chosen stands in ${saidName(to)}`, step: intoGroup(ids.filter(id => id !== to), to)});
  const one = asOneGroup(ids), out = outOfGroups(ids), back = ids.length === 1 && isGroup(ids[0]) ? backIn(ids[0]) : {why: "it is no group"};
  return [
    {say: "as one group", title: one.why ? notDrawn(one.why) : "these blocks under one name, as a block of the picture", step: one, names: true},
    ...(ids.length > 1 ? ids.filter(isGroup).map(into) : []),
    {say: !out.why && wayOut(out), title: "they stand where they would without that group, or in what is around that block", step: out},
    {say: !back.why && wayOut(back), title: "it stands there again", step: back},
  ].filter(offer => !offer.step.why || offer.step === one);
};
// Makes the groups of the view others by `change`, and keeps what is looked at in the picture. Of several blocks in focus those that go into the
// group `to` are there by that one, and so is a group of which all went into it. Any other block of which nothing is left is there by where what
// stood in it stands now: what a group held each as itself, and the rest by the group that has it, or by itself where none has. What is in the
// view `as` it is to be is left as that has it
const following = (change, {moved, to = null, called = []}, as = {}) => {
  const held = GROUPS.holds, look = name => { const id = blockAsked(name); return {id, code: CUT.pieces.map(p => p.id).filter(code => id && wayUp(code).includes(id))}; };
  const part = V.part && !V.focus.size ? `part:${V.part}` : null, asked = new Map([...V.focus, ...(part ? [part] : [])].map(name => [name, look(name)]));
  change();
  const now = id => (id === called[0] ? called[1] : id), none = id => isGroup(id) && held.has(id) && !GROUPS.holds.has(now(id)), several = V.focus.size > 1;
  const left = ({id, code}) => {
    const each = k => (none(k) ? held.get(k).flatMap(each) : [now(k)]), own = isGroup(id) ? held.get(id)?.flatMap(each) ?? [] : [], around = new Set(wayUp(id));
    const ways = code.map(wayUp).filter(way => ![id, ...own].some(k => way.includes(k))), rest = ways.map(way => { const met = way.findIndex(up => around.has(up)), out = met < 0 ? way : way.slice(0, met); return out.findLast(isGroup) ?? out.at(-1); });
    return [...new Set([...own, ...rest].filter(k => !GROUPS.gone.has(k)).map(askedAs))];
  };
  const looked = name => {
    const it = asked.get(name) ?? look(name), {id} = it;
    if (!id) return [name];
    if (to && (none(id) || (several && moved.includes(id)))) return [to];
    const by = none(id) || GROUPS.gone.has(now(id)) ? left(it) : isGroup(id) ? [now(id)] : [];
    return by.length ? by : [name];
  };
  V.focus = new Set([...V.focus].flatMap(name => (as.focus?.includes(name) ? [name] : looked(name))));
  V.open.units = new Set([...V.open.units].flatMap(id => (none(id) ? [] : [now(id)])));
  const by = part ? looked(part) : [part];
  if (by[0] !== part) { V.focus = new Set(by); V.part = null; }
};
// takes the step `step` on the view
const followStep = step => following(() => { V.groups = step.groups; regroup(step.groups); }, step);
// The steps taken and those taken back, the last at the end, each with the view it was taken on (`from`) and the one it gave (`gave`). What
// changes the groups of the view is a step, whoever asks for it: `change` is run, and kept with what is known `about` it. It gives what is kept
const STEPS = {taken: [], undone: []};
const keepStep = (change, about = {moved: [], was: [], now: []}) => {
  const from = viewData();
  change();
  const gave = viewData();
  if (sameSaid(from.groups, gave.groups)) return null;
  STEPS.taken.push({from, gave, ...about});
  STEPS.undone = [];
  return STEPS.taken.at(-1);
};
// The view `view` with what is different between `from` and `gave` made different in it, and what else was changed in it since left as it is:
// of a list, what was opened since stays open. What the reader looks at is changed where they look at that still
const viewWith = (view, {from, gave}) => {
  const lists = (a = [], b = [], c = []) => [...c.filter(k => a.includes(k) || !b.includes(k)), ...a.filter(k => !b.includes(k) && !c.includes(k))];
  const made = (a, b, c) => {
    const out = {...a};
    for (const k of new Set([...Object.keys(b), ...Object.keys(c)])) if (!sameSaid(b[k], c[k])) out[k] = k === "open" ? made(a[k] || {}, b[k] || {}, c[k] || {}) : k !== "groups" && k !== "focus" && Array.isArray(b[k] ?? c[k]) ? lists(a[k], b[k], c[k]) : k === "groups" || sameSaid(a[k], b[k]) ? c[k] : a[k];
    return out;
  };
  return made(view, from, gave);
};
// The last step that was taken (`taken` to `undone`), turned to lead `back`, or the last that was taken back, turned again. `stood`: where the page
// stood before it and after. `takeTurn` takes it on the view, which `set` puts in place: what the reader went to look at since stays in the
// picture as it does with a step
const turnStep = (from, to) => {
  const step = STEPS[from].pop(), swap = pair => pair && [...pair].reverse();
  if (step) STEPS[to].push({...step, back: !step.back, from: step.gave, gave: step.from, was: step.now, now: step.was, called: swap(step.called), stood: swap(step.stood)});
  return step ? STEPS[to].at(-1) : null;
};
const takeTurn = (step, set = takeView) => following(() => set(viewWith(viewData(), step)), step.back ? {...step, to: null} : step, step.gave);
// where a thing stands that stands in `at`, in words, `said` giving the name of a block
const inSaid = (at, said = saidName) => (!at ? "beside the parts" : at.startsWith("part:") && !PART_AROUND.size ? "at the top" : `in ${said(at)}`);
// the box of the picture `O` that shows `id`: its own, else that of the block it stands in
const boxOwn = (O, id) => [...O.frames.values(), ...O.blocks.values()].find(b => b.id === id)?.key ?? null;
const boxShowing = (O, ids, of = id => boxOwn(O, id) ?? outlineHome(O, id)) => ids.map(of).find(Boolean) ?? null;
// The box of a step in the picture after it, asked of the picture `O` before the step is taken and then of the one after: `to`, which shows the
// block the step is about, and is lit; and `from`, the box of `O` whose place that takes, which is its own where it stood there, else the one
// that showed the block, or what the step was about before
const stepBoxes = (O, {was, now, moved}) => {
  const from = boxOwn(O, now[0]) ?? boxShowing(O, was);
  return after => { const to = boxShowing(after, now) ?? boxShowing(after, moved); return {to, from: O.blocks.has(to) || O.frames.has(to) ? to : from}; };
};
// What a step did that the picture `O` does not show: where what it moved stands now, and which groups are gone by it. What is taken `back` is
// as it was, and says nothing of them
const stepSaid = (O, {from, gave, moved, now, called = [], back}) => {
  const by = new Map(), where = id => { const [, at, up] = wayUp(id); return inSaid(at) + (isGroup(at) && up && inSaid(up) !== "at the top" ? `, ${inSaid(up)}` : ""); };
  if (!now.every(id => boxOwn(O, id))) for (const id of moved.filter(id => !boxOwn(O, id))) under(by, where(id), saidName(id));
  const has = groupsIn(gave.groups), gone = back ? [] : [...placed(from.groups).holds.keys()].filter(id => !has.includes(id) && id !== called[0]).map(lastName);
  const said = [...by].map(([at, names], i) => `${fewOf(names)} ${i ? "" : "now "}${names.length > 1 ? "stand" : "stands"} ${at}`);
  return [...said, ...(gone.length ? [`${fewOf(gone)} ${gone.length > 1 ? "are" : "is"} gone, and undo brings ${gone.length > 1 ? "them" : "it"} back`] : [])].join("; ");
};

// ---- the outline as a picture: what each block says of itself, and the graph the layout places ----
const CARD = {w: 360, max: 440, pad: 14, bar: 44, sign: 14, chip: 18, gap: 12, rest: 26};
// what the world starts in a block, in words; a name it exports is what it offers, and stands in the panel
const STARTS = {make: ["make target", "make targets"], cli: ["command", "commands"], script: ["script", "scripts"], route: ["route", "routes"], mcp: ["MCP tool", "MCP tools"], notebook: ["notebook", "notebooks"], export: ["exported name", "exported names"]};
const startsSaid = e => `${e.labels.length} ${(STARTS[e.kind] || [e.kind, e.kind])[e.labels.length === 1 ? 0 : 1]}`;
const LABEL = {rest: "the rest"};
// where no line is drawn Atlas follows no use, which is not to say that there is none
const NO_USE = {blocks: "Atlas follows no use between them", columns: "Atlas follows no use between the columns", rest: "Atlas follows no use between it and these blocks"};
// `words` in lines of at most `width`, at most `most` of them, by what `size` says of a text: the last line ends in what
// `left` says of the words that do not fit
const packed = (words, sep, width, most, size, left) => {
  const lines = [];
  let i = 0;
  while (i < words.length && lines.length < most) {
    let line = "", n = i;
    const last = lines.length === most - 1;
    while (n < words.length) {
      const longer = line + (line ? sep : "") + words[n], over = n + 1 < words.length && last ? left(words.length - n - 1) : "";
      if (line && size(longer + over) > width) break;
      line = longer; n++;
    }
    lines.push(last && n < words.length ? line + left(words.length - n) : line);
    i = n;
  }
  return lines;
};
const cutTo = (text, width, size) => { if (size(text) <= width) return text; let t = text; while (t && size(t + "…") > width) t = t.slice(0, -1); return t.trimEnd() + "…"; };
const times = (n, one, many = one + "s") => `${n} ${n === 1 ? one : many}`;
// how often the others use a block: every use of every name it offers
const timesUsed = b => b.interface.reduce((n, name) => n + name.uses, 0);
// How much of a block the others use, as its card says it: the count of its functions, and the bar it fills, `CARD.bar` long. A
// block of which one function is used shows that it is. A block of types or constants is used and runs nothing for the others, so
// it says how often it is used, and has no bar: an empty one stands on a block that Atlas follows no use of. So does a function, of which
// the others run all or nothing
const openSaid = b => {
  const {used, of} = b.open, uses = timesUsed(b);
  if (functionOf(b) || (!used && uses)) return {text: times(uses, "use"), bar: null};
  return of ? {text: `${used} / ${of}`, bar: used && Math.max(4, CARD.bar * used / of)} : null;
};
// the same in full, where the pointer is on it and in the panel
const usedSaid = b => {
  const {used, of} = b.open, uses = timesUsed(b);
  return [uses ? `used ${times(uses, "time")}` : "Atlas follows no use of it", ...(functionOf(b) ? [] : [of ? `${used} of ${times(of, "function")} used from outside` : "it holds no functions"])].join(" · ");
};
// The arrow of a function as its signature writes it: each thing it takes, and what it gives, with the signs of its language.
// `signatureSaid`, on one line; `signed`, in at most two lines of a card, with as many parameters as leave room for what it gives
const signatureOf = n => {
  const said = p => (p.rest ? "…" : "") + p.name + (p.type ? ": " + p.type : ""), plain = t => t.replace(/\s+/g, " "), typed = langOf(n) === "typescript";
  return {takes: (n.params || []).map(p => plain(said(p))), close: typed && n.returns ? "):" : ")", gives: n.returns ? (typed ? "" : "-> ") + plain(n.returns.written) : ""};
};
const signatureSaid = n => { const {takes, close, gives} = signatureOf(n); return `(${takes.join(", ")}${close} ${gives}`.trim(); };
const signed = (n, width, size) => {
  const {takes, close, gives} = signatureOf(n);
  for (let k = takes.length; ; k--) {
    const shown = [...takes.slice(0, k), ...(k < takes.length ? [`+ ${takes.length - k}`] : [])], words = shown.length ? shown.map((t, i) => (i ? "" : "(") + t + (i < shown.length - 1 ? "," : close)) : ["(" + close];
    const lines = packed([...words, ...(gives ? [gives] : [])], " ", width, Infinity, size, () => "");
    if (!k || (lines.length < 3 && lines.every(t => size(t) <= width))) return lines.slice(0, 2).map(t => cutTo(t, width, size));
  }
};
// the places of one kind a block touches, in the words of its card: the one the code names by that name, a value of the program's
// own by its last; more than one by their kind and how many
const placeSaid = ({kind, places}) => {
  if (places.length > 1) return `${kind} ${places.length}`;
  const named = /^\w+\((.*)\)$/s.exec(places[0])?.[1] ?? places[0];
  return modules.some(m => idStandsIn(named, m.id)) ? lastName(named) : named;
};
const NO_PURPOSE = "no purpose written";
// a block by its `name` in a title, where a group says that it is one
const groupSaid = (id, name) => name + (isGroup(id) ? ", a group" : "");
// what a block is for, in its author's words; of a group, that it is one and what it holds
const purposeSaid = b => (b.group ? `a group: ${b.called.join(", ")}` : b.doc || NO_PURPOSE);
// what groups took from a block, by the group it is in now; `takenOn`, in the room of a card, on one line where that has it all or has the
// groups and at least a name, else with the groups on lines of their own. The names give way to the groups, which are the point of it
const takenSaid = without => { const by = new Map(); for (const t of without) under(by, t.group, t.name); return `without ${[...by].map(([group, names]) => `${names.join(", ")}, now in ${group}`).join("; ")}`; };
const takenOn = (without, inner, size) => {
  const whole = takenSaid(without), names = without.map(t => t.name), by = [...new Set(without.map(t => t.group))];
  if (size(whole) <= inner) return [whole];
  const listed = (lead, all, tail) => {
    const room = inner - size(lead + tail), cut = all.map(name => cutTo(name, room - (all.length > 1 ? size(", + 99") : 0), size));
    return lead + packed(cut, ", ", room, 1, size, n => `, + ${n}`)[0] + tail;
  };
  const lead = "now in ", where = packed(by, ", ", inner - size(lead), 1, size, n => `, + ${n}`)[0], one = `, ${lead}${where}`;
  if (size(`without ${names[0]}, + 99${one}`) <= inner) return [listed("without ", names, one)];
  return [listed("without ", names, ","), ...packed((lead + where).split(" ").map(word => cutTo(word, inner, size)), " ", inner, 2, size, () => "…")];
};
// what a closed block says: on one line its name and how much of it is used from outside; what it is for; the names it offers, or of a
// function its signature; and
// on one line what the world starts in it and the places it touches, those that find no room by the sign of their kind alone. Each
// row with its place in the box. `size` is the width of a text in a role of the type; of a block among many (`few` is false) the
// card is its name. A card is as wide as its title asks for, within bounds, or `wide`
const cardOf = (b, title, few, size, wide = 0) => {
  const rows = [], opens = b.opens ? size("opens", "▸ ") : 0, open = few ? openSaid(b) : null;
  const right = open ? size("open", open.text) + (open.bar === null ? 0 : 8 + CARD.bar) + 14 : 0;
  const w = wide || Math.ceil(Math.min(CARD.max, Math.max(few ? CARD.w : 72, opens + size("title", title) + right + 2 * CARD.pad))), inner = w - 2 * CARD.pad;
  const more = n => ` · + ${n}`, fits = (role, left) => t => cutTo(t, inner - left, x => size(role, x));
  let y = few ? 9 : 6;
  const row = (kind, h, said) => { rows.push({kind, y, h, ...said}); y += h; };
  row("title", 25, {text: fits("title", opens + right)(title), opens, open});
  if (few) {
    // a group holds what it does where a block has its purpose, which leaves a line for what groups took from it
    const said = t => size("doc", t), lead = "a group: ", held = b.group && packed(b.called.map(name => cutTo(name, inner - said(lead + ", + 99"), said)), ", ", inner - said(lead), 1, said, n => `, + ${n}`);
    const purpose = b.doc ? packed(b.doc.split(/\s+/).map(fits("doc", 14)), " ", inner, b.without.length ? 1 : 2, said, () => "…") : [NO_PURPOSE];
    if (held) row("holds", 17, {text: lead + held[0], all: [purposeSaid(b)]});
    else for (const text of purpose) row("doc", 17, {text: text.replace(/[\s,;:([]+…$/, "…"), gap: !b.doc});
    if (b.without.length) for (const text of takenOn(b.without, inner, said)) row("without", 17, {text, all: [takenSaid(b.without)]});
    const fn = functionOf(b), offers = b.interface.map(n => fits("name", size("name", more(b.interface.length)))(n.name));
    const names = fn ? signed(fn, inner, t => size("name", t)) : packed(offers, " · ", inner, 1, t => size("name", t), more);
    if (names.length) y += 3;
    for (const text of names) row("name", 17, {text, all: fn ? [signatureSaid(fn)] : b.interface.map(n => `${n.name} ${n.uses}`)});
    const starts = b.entries.filter(e => e.kind !== "export");
    const chips = [...(starts.length ? [{glyph: "cmd", role: "doc", text: starts.map(startsSaid).join(" · ")}] : []), ...b.touches.map(t => ({glyph: t.glyph, role: "chip", text: placeSaid(t), places: t.places}))];
    if (chips.length) {
      y += 4;
      const held = [], asks = c => Math.min(150, size(c.role, c.text));
      let x = 0;
      for (const [i, c] of chips.entries()) {
        // a long name has the room those after it leave
        const after = chips.slice(i + 1).reduce((n, d) => n + CARD.gap + CARD.chip + asks(d), 0), room = Math.max(150, inner - x - CARD.chip - after);
        const text = cutTo(c.text, room, t => size(c.role, t)), wide = CARD.chip + size(c.role, text), left = (chips.length - i - 1) * (CARD.sign + CARD.gap), fits = x + wide + left <= inner;
        // a sign that stands in the row already says the kind, and stands for these places too
        const same = !fits && held.find(h => h.glyph === c.glyph && h.places);
        if (same) { same.places = [...same.places, ...c.places]; continue; }
        held.push({...c, x, text: fits ? text : "", said: c.text, w: fits ? wide : CARD.sign});
        x += held.at(-1).w + CARD.gap;
      }
      row("kinds", 18, {chips: held});
    }
  }
  return {w, h: y + (few ? 9 : 5), rows, title, used: usedSaid(b)};
};
// the rest of the program on one side of the blocks, a bar no higher than its words: its packages that have a line there, the one
// with the most uses first; where nothing of it has, that is what it says
const restCard = (b, side, w, size) => {
  const uses = p => b[side].get(p.holds[0]) || 0, near = b.packages.filter(uses).sort((x, y) => uses(y) - uses(x) || byText(x.name, y.name));
  const x = size("rest", LABEL.rest) + 16;
  if (!near.length) w = Math.max(w, x + size("name", NO_USE.rest) + 2 * CARD.pad);
  const inner = w - 2 * CARD.pad - x, named = near.length ? near.map(p => p.name + (isGroup(p.holds[0]) ? " (a group)" : "")) : [NO_USE.rest];
  const text = packed(named.map(n => cutTo(n, inner - (named.length > 1 ? 50 : 0), t => size("name", t))), " · ", inner, 1, t => size("name", t), n => ` · + ${n}`)[0];
  return {w, h: CARD.rest, title: LABEL.rest, rest: true, rows: [{kind: "rest", y: 4, h: 18, text: LABEL.rest}, {kind: "name", y: 5, h: 17, x, text}]};
};
// Where a card of size `w` by `h` stands in the window `win`, between `top` and `bottom`, what is free of the page's bars: beside the
// picture, else beside what is pointed at (`at`), else in a corner, in the first of these where it covers least of what is pointed at
// and of what is lit
const cardAt = ({w, h}, {w: wide, top: from = 0, bottom: to}, at, lit, picture) => {
  const edge = 8, off = 14, near = .5, inside = (x, least, most) => Math.max(least + edge, Math.min(x, most - edge)), top = inside(at.top - 6, from, to - h);
  const spots = [...(picture ? [[picture.right + off, top], [picture.left - off - w, top]] : []), [at.right + off, top], [at.left - off - w, top], [at.left, at.bottom + off], [at.left, at.top - off - h],
    [wide - w - edge, from + edge], [wide - w - edge, to - h - edge], [edge, from + edge], [edge, to - h - edge]].filter(([x, y]) => x >= edge - near && y >= from + edge - near && x + w <= wide - edge + near && y + h <= to - edge + near);
  const covers = ([x, y]) => [at, ...lit].reduce((s, r) => s + Math.max(0, Math.min(x + w, r.right) - Math.max(x, r.left)) * Math.max(0, Math.min(y + h, r.bottom) - Math.max(y, r.top)), 0);
  const [left, down] = spots.reduce((a, b) => (!a || covers(b) < covers(a) ? b : a), null) || [inside(at.left, 0, wide - w), top];
  return {left, top: down};
};
// What holds of the order of a picture, in words, as its lines have it: that each block uses only what stands below it, or to its
// right in a row of columns, but for those of a cycle. A frame whose blocks are all of one cycle has no order to speak of. It names
// two cycles at most; the links that run against the order show every one
const orderSaid = O => {
  const frames = [...O.frames.values()], [place, ...opened] = frames, {beside} = O.place;
  const linked = F => F.lines.some(L => L.from !== REST && L.to !== REST), ordered = F => linked(F) && !F.cycles.some(c => c.blocks.length === F.held.length);
  const rounds = frames.flatMap(F => F.cycles.map(c => fewOf(c.blocks.map(k => nameIn(O, F, k)))));
  const said = rounds.length ? `${rounds[0]} use one another${rounds[1] ? `, and so do ${rounds[1]}` : ""}` : "";
  if (!frames.some(linked)) return O.blocks.size - (O.blocks.has(REST) ? 1 : 0) > 1 ? NO_USE[beside ? "columns" : "blocks"] : "";
  if (!beside) return frames.some(ordered) ? `${said && `${said}; else `}each uses only what stands below it` : `${said}, so none stands above another`;
  const right = ordered(place), below = opened.some(ordered);
  const order = right ? `each uses only what stands to its right${below ? ", and inside a column what stands below it" : ""}` : below ? "inside a column each uses only what stands below it" : "";
  return [linked(place) ? "" : NO_USE.columns, said && order ? `${said}; else ${order}` : said || order].filter(Boolean).join("; ");
};
// Which blocks are shown without all they hold, since some of it is asked for as a block of its own: `metrics` where its class
// `Repeats` stands beside it. The own code of the module that is opened never held what is written beside it
const withoutSaid = O => O.place.blocks.filter(b => !O.place.through.includes(b)).flatMap(b => {
  const apart = O.place.blocks.filter(k => standsWithin(k, b)), names = O.frames.get("").names, out = apart.filter(k => !apart.some(a => standsWithin(k, a))).map(k => names.get(k)), one = out.length === 1;
  return out.length ? [`${names.get(b)} is shown without ${fewOf(out)}, which ${O.place.beside ? `${one ? "stands" : "stand"} beside it` : one ? "is a block of its own" : "are blocks of their own"}`] : [];
});
// The same of what groups took: a closed block says it itself, of an opened one and of the place it stands here
const takenHere = O => [...O.frames.values()].flatMap(F => {
  const by = new Map(), name = F.key ? O.frames.get(F.parent).names.get(F.id) : lastName(O.place.asked?.[0] ?? "");
  for (const t of F.without) under(by, t.group, t.name);
  return [...by].map(([group, names]) => `${name} is shown without ${fewOf(names)}, which ${names.length > 1 ? "stand" : "stands"} in ${group}`);
});
// The groups that are not in the picture, each with the block it stands in and why (`Hierarchy::elsewhere`): nothing is left of it, it
// holds one block alone, which is opened in its place, it stands in another block, or it holds test code alone and the outline none
const groupsAway = O => {
  const {through} = O.place, drawn = new Set([...O.blocks.values(), ...O.frames.values()].map(b => b.id).concat(through.at(-1))), {gone, holds, empty} = GROUPS;
  const away = [...holds.keys()].sort(byText).filter(id => !drawn.has(id)).map(id => {
    const at = standsAt(id)[1] ?? "", why = gone.has(id) || gone.has(at) ? "empty" : through.includes(id) ? "opened" : !O.tests && (CUT.tests.has(id) || CUT.bare.has(id)) ? "test" : "there";
    return {id, name: groupName(id), at, why};
  });
  return [...empty.map(name => ({id: GROUP + name, name, at: "", why: "empty"})), ...away];
};
// the groups of the view, those of nothing the program has last, each with why it is not in the picture, where it is not (`groupsAway`). Of
// a grouping that is refused they are those it names, so that one of them can be taken apart
const groupsStand = O => {
  if (GROUPS.refused) return groupsIn(V.groups).map(id => ({id, name: groupName(id), at: "", why: "refused"}));
  const away = new Map(groupsAway(O).map(g => [g.id, g])), at = O.place.through.at(-1), all = [...GROUPS.holds.keys(), ...GROUPS.empty.map(name => GROUP + name)];
  return all.map(id => away.get(id) ?? {id, name: groupName(id), at: standsAt(id)[1] ?? "", why: id === at || id === O.place.asked?.join() ? "opened" : ""});
};
// The row over an outline `O`, in its order: the way back from the last step and the way to take it again (`turns`), each with how many steps are
// left; the folds of the picture, `folds`, as the page has them; and the groups of the view, each with where it stands, in words (`where`), the
// name of that as `cut` leaves it, and whether its name `tells` that. It does so wherever the reader is, but for what all of the program stands
// in. What a step can change stands after the two ways, so that each is where it was when it is pressed again
const rowOf = (O, folds, cut = saidName) => {
  const tells = at => !!at && inSaid(at) !== "at the top" && !CUT.top.every(id => wayUp(id).slice(1).includes(at));
  const groups = (O ? groupsStand(O) : []).map(g => ({...g, where: inSaid(g.at, cut), tells: tells(g.at)}));
  const turns = [{text: "undo", left: STEPS.taken.length, again: false}, {text: "redo", left: STEPS.undone.length, again: true}];
  return [...(groups.length || turns.some(t => t.left) ? [{turns}] : []), ...folds.map(fold => ({fold})), ...groups.map(group => ({group}))];
};
const notDrawn = why => `The groups are not drawn. ${why}`;
// what there is to say of a grouping beside the picture: the names of no one block, the groups nothing is left of, or why it is refused
const groupsSaid = O => {
  const {refused, unknown} = GROUPS, none = groupsAway(O).filter(g => g.why === "empty").map(g => g.name);
  return refused ? [notDrawn(refused)] : [...unknown.map(unknownSaid), ...(none.length ? [`Nothing is left of the group${none.length > 1 ? "s" : ""} ${allOf(none)}.`] : [])];
};
// what stands under the title: the order, what the bar on a block says, the way in, and how to see what a line to an opened block
// stands for; each where the picture has one
const outlineSays = O => {
  const blocks = [...O.blocks.values()].filter(b => !b.rest), few = b => O.frames.get(b.parent).held.length <= CUT.glance;
  const crosses = [...O.frames.values()].some(F => F.lines.some(L => O.frames.has(L.from) || O.frames.has(L.to)));
  return [orderSaid(O), ...withoutSaid(O), ...takenHere(O), blocks.some(b => few(b) && openSaid(b)?.bar) && "the bar: how many of its functions the others use", blocks.some(b => b.opens) && "click a block to open it", crosses && "point at a line or a block: which of the blocks inside use which"].filter(Boolean);
};
// The lines under the title, each at most `wide` by what `size` says of a text: what the picture says of itself, and on lines of their own
// what there is to say of its groups. A sentence with a name too long for a line runs on over the next ones
const NO_CODE = "Atlas finds no code here: no module, no class and no function.";
const saysUnder = (O, wide, size) => {
  const wrapped = text => packed(text.split(" "), " ", wide, 4, size, () => " …"), own = O.blocks.size ? outlineSays(O) : [takenHere(O)[0] ?? NO_CODE];
  // of many names that say nothing it says the first, and how many more there are
  const said = groupsSaid(O), names = GROUPS.unknown.length, most = names > 6 ? 5 : names, groups = [...said.slice(0, most), ...(most < names ? [`and ${names - most} more names that say nothing`] : []), ...said.slice(names)];
  const lines = own.some(text => size(text) > Math.max(wide, 900)) ? own.flatMap(wrapped) : packed(own, " · ", wide, 4, size, () => "");
  return [...lines, ...groups.flatMap(wrapped)];
};
// How the page stands on an outline: in `win`, the part of the window that is free, the picture `whole` and in it the block `at`
// that was opened or closed last, if one was. The whole of it, as large as fits, as long as the names on the blocks can be read;
// where they would be smaller than that they are as large as that, and the block stands whole in the window, at its top where it
// is larger, with as much of the picture around it as there is
const READABLE = 11 / 20;
const standOn = (win, whole, at, most = 1.4) => {
  const fits = Math.min(win.w / whole.w, win.h / whole.h, most), k = at ? Math.max(fits, Math.min(READABLE, most)) : fits;
  const along = (from, room, start, size, b, held) => {
    const [c, w] = size * k <= room + 1e-6 ? [start, size] : [b, held];
    return w * k > room + 1e-6 ? from - c * k : from + (room - w * k) / 2 - c * k;
  };
  return standWithin(win, whole, {k, x: along(win.x, win.w, whole.x, whole.w, at?.x, at?.w), y: along(win.y, win.h, whole.y, whole.h, at?.y, at?.h)});
};
// The page stands on the picture `whole` as `at` has it, `k` times its size and moved by `x` and `y`, but that the window `win` does not look past
// the picture: one that is larger than the window fills it, and a smaller one stands in it whole
const standWithin = (win, whole, {k, x, y}) => {
  const along = (from, room, start, size, at) => { const ends = [from - start * k, from + room - (start + size) * k]; return Math.max(Math.min(...ends), Math.min(at, Math.max(...ends))); };
  return {k, x: along(win.x, win.w, whole.x, whole.w, x), y: along(win.y, win.h, whole.y, whole.h, y)};
};
// How far a picture moves so that the box `at` of it stands whole in `win`, both as they are on the screen: not at all where it does, and
// else as little as brings it in, some way from the side it comes in at. Of a box larger than that its start is brought in
const EDGE = 14;
const intoSight = (win, at) => {
  const along = (from, room, start, size) => {
    const edge = Math.min(EDGE, Math.max(0, (room - size) / 2));
    if (start >= from && start + size <= from + room) return 0;
    return size > room || start < from ? from + edge - start : from + room - edge - start - size;
  };
  return {x: along(win.x, win.w, at.x, at.w), y: along(win.y, win.h, at.y, at.h)};
};
// Where the page stands after a step on the picture `whole`, of a reader who stands as `onFit` says and has the picture as `has`: one who asked
// for the whole of it has the whole, and stays on it. For any other no step fits it anew: it has the size it had, the block the step was about,
// `at`, is in sight in `free`, and the window `win` does not look past the picture
const standAfter = (win, free, whole, {onFit, has, at}) => {
  if (onFit === "whole") return {onFit, ...standOn(win, whole, null)};
  const {x, y, k} = has, by = at ? intoSight(free, {x: x + k * at.x, y: y + k * at.y, w: k * at.w, h: k * at.h}) : {x: 0, y: 0};
  return {onFit: null, ...standWithin(win, whole, {k, x: x + by.x, y: y + by.y})};
};
// the block that was opened last of those the picture has as a frame, by its key: where a page stands that comes with blocks open
const lastOpened = O => {
  const frames = [...O.frames.values()].filter(F => F.key), ids = [...[...V.open.parts].map(p => `part:${p}`), ...V.open.units];
  return frames.reduce((a, b) => (!a || ids.indexOf(b.id) > ids.indexOf(a.id) ? b : a), null)?.key ?? null;
};
// The way of a line pointing draws under the blocks, from the box `P` to the box `Q`, as the four points of one curve: from side to
// side where one stands beside the other, else out at the left of both and back in, past what stands between them. It leaves a block
// low on its side and comes in high on it, so that the two are told apart. The rest is as wide as the picture, so a line of it runs
// down beside the block at its other end: from above at its right, clear of the titles, and to below at its left
const curveOf = (P, Q, {above = false, below = false} = {}) => {
  const at = (x, y) => ({x, y}), y1 = P.y + .66 * P.h, y2 = Q.y + .34 * Q.h;
  if (above) { const x = Q.x + Q.w + 12; return [at(x, P.y + P.h), at(x, y2), at(x, y2), at(Q.x + Q.w, y2)]; }
  if (below) { const x = P.x - 12; return [at(P.x, y1), at(x, y1), at(x, y1), at(x, Q.y)]; }
  const right = Q.x - P.x - P.w, left = P.x - Q.x - Q.w;
  if (Math.max(right, left) < 20) { const x = Math.min(P.x, Q.x) - 40 - Math.min(80, Math.abs(y2 - y1) * .15); return [at(P.x, y1), at(x, y1), at(x, y2), at(Q.x, y2)]; }
  const [x1, x2, dx] = right > left ? [P.x + P.w, Q.x, Math.max(40, right * .45)] : [P.x, Q.x + Q.w, -Math.max(40, left * .45)];
  return [at(x1, y1), at(x1 + dx, y1), at(x2 - dx, y2), at(x2, y2)];
};
// Where the page stands of the picture `whole` where no block was opened or closed under the reader's eyes: of a row of columns on the
// first, with what stands over it, and the row runs on to the right; else on the block opened last
const startsOn = (O, pos, whole) => {
  const at = pos.get(O.place.beside ? inLine(O.frames.get(""))[0] : lastOpened(O));
  return at && O.place.beside ? {...at, y: whole.y, h: at.y + at.h - whole.y} : at;
};
// How thick a line of `uses` is drawn, on one scale for the picture: `most` is the thickest line of the place with every block
// closed, so that opening one leaves the other lines as they were. The square root lets a line of six be told from one of forty
// and from one of a hundred, and a picture of few uses draws thin lines
const lineWidth = (uses, most) => 1 + 4 * Math.sqrt(uses / Math.max(most, 40));
// The rows the blocks of a frame stand in, at most `most` beside one another. A block stands in the first row below all that use
// it that has room, one with a longer way below it before one with a shorter; the blocks of a cycle stand side by side, as wide as
// they are. With room for the widest layer the rows are the layers of the order. Blocks of one layer have no order among them, so
// a layer folded over several rows still says of each block that it uses only what stands below it
const rowsOf = ({held, cycles, lines}, most) => {
  const one = new Map(held.map(k => [k, cycles.find(c => c.blocks.includes(k))?.blocks || [k]])), units = [...new Set(one.values())];
  const between = lines.map(L => [one.get(L.from), one.get(L.to)]).filter(([a, b]) => a && b && a !== b), below = new Map(), rows = [];
  const way = u => { if (!below.has(u)) below.set(u, Math.max(0, ...between.filter(([a]) => a === u).map(([, b]) => 1 + way(b)))); return below.get(u); };
  for (let left = units; left.length;) {
    const ready = left.filter(u => !between.some(([a, b]) => b === u && left.includes(a))).sort((a, b) => way(b) - way(a)), row = [];
    for (const u of ready) if (!row.length || row.flat().length + u.length <= most) row.push(u);
    left = left.filter(u => !row.includes(u));
    rows.push(units.filter(u => row.includes(u)).flat());
  }
  return rows;
};
// How large a picture of `w` by `h` is drawn in `room`, the space the window has for it: at most at its own size
const drawnIn = (room, w, h) => Math.min(1, room.w / w, room.h / h);
// How the blocks of a frame stand in the window: the rows of those that have a line, and the grid of those that have none, which
// have no order and stand apart from it, beside the rows or below them. Both are as wide as draws them largest in `room`, by the
// size of a closed block (`cell`), so that opening one leaves them as they are; a layer is folded only where that draws the picture
// a quarter larger. Where the blocks use the rest their lines run out below them, so there is no grid there
const frameStands = (F, cell, room) => {
  const tied = new Set(F.lines.flatMap(L => [L.from, L.to])), beside = F.lines.some(L => L.to === REST);
  const pick = ({held, cycles, lines}) => ({held: held.filter(k => tied.has(k)), cycles, lines}), widest = rows => Math.max(0, ...rows.map(r => r.length));
  const T = pick(F), wide = {w: r => widest(r) * cell.w, h: r => r.length * cell.h}, zoom = rows => drawnIn(room, wide.w(rows), wide.h(rows));
  const layers = rowsOf(T, Infinity);
  let rows = layers;
  for (let most = widest(layers) - 1; most > 0; most--) { const folded = rowsOf(T, most); if (zoom(folded) > Math.max(1.25 * zoom(layers), zoom(rows))) rows = folded; }
  const loose = F.held.filter(k => !tied.has(k)), grids = [];
  for (let cols = loose.length; cols > 0; cols--) {
    const w = cols * cell.w, h = Math.ceil(loose.length / cols) * cell.h;
    if (!rows.length) { grids.push({cols, zoom: drawnIn(room, w, h)}); continue; }
    grids.push({cols, beside: true, zoom: drawnIn(room, wide.w(rows) + w, Math.max(wide.h(rows), h))});
    if (!beside) grids.push({cols, zoom: drawnIn(room, Math.max(wide.w(rows), w), wide.h(rows) + h)});
  }
  const best = grids.reduce((a, b) => (!a || b.zoom > a.zoom + 1e-9 ? b : a), null);
  const grid = best && {beside: !!best.beside, rows: Array.from({length: Math.ceil(loose.length / best.cols)}, (_, i) => loose.slice(i * best.cols, (i + 1) * best.cols))};
  return {rows, grid};
};
// The outline laid out by `lay`, which takes a graph and gives where each box of it stands (ELK, layered, top to bottom), in a
// window with `room` for it. Each frame is a graph of its own, with an opened block in it as one box of the size its own graph has:
// so in every frame a row (`frameStands`) is a layer of the layout, every line between two rows runs down, and what is opened in a
// block has no part in where the others stand. The blocks of a cycle share a row, and a link between them turns at a point below
// both. The rest stands in no row: above the blocks as far as it uses them, below them as far as they use it
//
// Blocks asked for beside one another are columns (`columnsLaid`)
const outlineLaid = async (size, lay, room = {w: 1380, h: 640}) => {
  const O = outlineOf();
  return {O, ...(O.place.beside ? columnsLaid(O, size) : trimmed(await frameLaid(O, "", size, lay, room)))};
};
// A picture as wide as what stands in it: the rest reaches over the blocks and the lines it has, and not beside them
const trimmed = P => {
  const bars = ["rest:above", "rest:below"].filter(k => P.pos.has(k)), boxes = [...P.pos].filter(([k]) => !bars.includes(k)).map(([, q]) => q);
  for (const k of bars) {
    const ends = [...P.links].flatMap(([id, l]) => (l.a === k ? [P.runs.get(id)[0].x] : l.b === k ? [P.runs.get(id).at(-1).x] : [])), q = P.pos.get(k);
    const over = [...ends.flatMap(x => [x - 16, x + 16]), ...boxes.flatMap(b => [b.x, b.x + b.w])], x = Math.min(...(over.length ? over : [q.x])), to = Math.max(...over, x + q.w);
    Object.assign(q, {x, w: to - x});
    P.cards.get(k).w = q.w;
  }
  const xs = [...[...P.pos.values()].flatMap(q => [q.x, q.x + q.w]), ...[...P.runs.values()].flat().map(q => q.x)], left = xs.length ? Math.min(...xs) : 0;
  const by = q => ({...q, x: q.x - left});
  return {...P, pos: new Map([...P.pos].map(([k, q]) => [k, by(q)])), runs: new Map([...P.runs].map(([k, pts]) => [k, pts.map(by)])), w: xs.length ? Math.max(...xs) - left : 0};
};
// how far blocks stand apart, from side to side and from row to row, where each says what it is for and where it is a name
const APART = {few: {side: 32, row: 38}, many: {side: 22, row: 28}};
// an opened block: its title, the way to close it, stands at the left above what is in it, and names the levels passed through on
// the way in, each name as long as a card's
const FRAME = {title: 38, top: 44, pad: 20};
const titleOf = (O, F, fits = name => name) => `▾ ${[groupSaid(F.id, fits(O.frames.get(F.parent).names.get(F.id))), ...F.through.slice(1).map(id => groupSaid(id, fits(lastName(id))))].join(" › ")}`;
// A picture laid out: `pos`, where each box stands; `runs`, the points each line goes through; `cards`, what each box says;
// `links`, the lines by their ids; `stands`, the rows and the grid of each frame. `putIn` puts one in another, its corner at `x`, `y`
const picture = () => ({pos: new Map(), runs: new Map(), cards: new Map(), links: new Map(), stands: new Map()});
const putIn = (into, P, x, y) => {
  const by = q => ({...q, x: q.x + x, y: q.y + y});
  for (const [k, q] of P.pos) into.pos.set(k, by(q));
  for (const [id, pts] of P.runs) into.runs.set(id, pts.map(by));
  for (const m of ["cards", "links", "stands"]) for (const [k, v] of P[m]) into[m].set(k, v);
};
// the sides the rest of the program stands on: above the blocks where it uses them, below them where they use it, and above them
// where neither is
const stripsOf = rest => (rest ? ["above", "below"].filter(side => rest[side].size || (side === "above" && !rest.below.size)) : []);
// One frame of an outline laid out in rows, with the frames in it, as a picture `w` by `h`
const frameLaid = async (O, key, size, lay, room) => {
  const short = name => cutTo(name, CARD.max, t => size("title", t));
  // a level of more blocks than a reader oversees at a glance is drawn by its names and its order, and what each block says stands
  // on it once it is opened, or under the pointer. It is asked of a level and not of the picture, so that opening one block
  // leaves what the others say as it was
  const {frames, blocks} = O, F = frames.get(key), few = F.held.length <= CUT.glance, gap = few ? APART.few : APART.many;
  const root = {id: key || "root", children: [], edges: []}, P = picture(), {pos, runs, cards, links} = P, inner = new Map();
  const put = (n, layer) => root.children.push({...n, layoutOptions: {"elk.partitioning.partition": String(layer), "elk.alignment": "TOP"}});
  const name = k => nameIn(O, F, k), rest = key ? null : blocks.get(REST);
  const cell = few ? {w: CARD.w + gap.side, h: 116 + gap.row} : {w: Math.max(...F.held.map(k => size("title", name(k)))) + 44 + gap.side, h: 36 + gap.row};
  const {rows, grid} = frameStands(F, cell, room), last = 2 * rows.length + 1;
  P.stands.set(key, {rows, grid});
  const box = async k => {
    if (frames.has(k)) {
      const Q = await frameLaid(O, k, size, lay, room);
      inner.set(k, Q);
      cards.set(k, {title: name(k), frame: true, few, says: titleOf(O, frames.get(k), short), whole: titleOf(O, frames.get(k))});
      return {id: k, width: Q.w, height: Q.h};
    }
    const card = cardOf(blocks.get(k), name(k), few, size);
    cards.set(k, {...card, few});
    return {id: k, width: card.w, height: card.h};
  };
  for (const [i, row] of rows.entries()) for (const k of row) put(await box(k), 2 * i + 1);
  for (const side of stripsOf(rest)) {
    // as wide as the widest row, so that its lines fall straight down past the blocks
    const widest = Math.max(CARD.w, ...rows.map(l => l.reduce((w, k) => w + (cards.get(k).w || CARD.w) + gap.side, -gap.side)));
    const card = restCard(rest, side, widest, size), id = `rest:${side}`;
    put({id, width: card.w, height: card.h}, side === "above" ? 0 : last);
    cards.set(id, {...card, few: true});
  }
  for (const L of F.lines) {
    const id = lineId(L), [a, b] = endsOf(L), edge = (from, to, more = "") => root.edges.push({id: id + more, sources: [from], targets: [to]});
    links.set(id, {line: L, a, b});
    if (!L.round) { edge(a, b); continue; }
    const text = warns(L) ? [L.telling.user, `→ ${L.telling.used}`] : [], w = Math.max(28, ...text.map(t => size("link", t) + 10)), by = `turn:${id}`;
    put({id: by, width: w, height: text.length ? 36 : 2}, 2 * rows.findIndex(l => l.includes(a)) + 2);
    edge(a, by);
    edge(b, by, "<");
    Object.assign(links.get(id), {by, text});
  }
  const {pad, top} = key ? FRAME : {pad: 0, top: 0};
  root.layoutOptions = {
    "elk.algorithm": "layered", "elk.direction": "DOWN", "elk.edgeRouting": "ORTHOGONAL", "elk.partitioning.activate": "true", "elk.separateConnectedComponents": "false",
    // the placing that draws the straightest lines takes seconds where there are hundreds
    "elk.layered.nodePlacement.strategy": root.edges.length > 250 ? "BRANDES_KOEPF" : "NETWORK_SIMPLEX",
    "elk.layered.considerModelOrder.strategy": "NONE", ...(few ? {} : {"elk.layered.mergeEdges": "true"}),
    "elk.layered.spacing.nodeNodeBetweenLayers": String(gap.row), "elk.spacing.nodeNode": String(gap.side), "elk.spacing.edgeNode": few ? "18" : "12", "elk.spacing.edgeEdge": few ? "12" : "8",
    "elk.layered.spacing.edgeNodeBetweenLayers": few ? "17" : "12", "elk.layered.spacing.edgeEdgeBetweenLayers": few ? "9" : "6",
    "elk.padding": `[top=${top},left=${pad},bottom=${pad},right=${pad}]`,
  };
  // the layout is the page's, which keeps it and hands it out again for the same graph: what stands beside it is put in a copy
  const laid = root.children.length ? await lay(root) : {children: [], edges: [], width: 0, height: 0}, children = [...laid.children];
  let {width: w, height: h} = laid, down = 0;
  // the grid: each column as wide as its widest block, each row as high as its highest
  if (grid) {
    const cells = [];
    // one after another: the page lays out one graph at a time, and drops the one it is at for the next it is asked for
    for (const row of grid.rows) { const boxes = []; for (const k of row) boxes.push(await box(k)); cells.push(boxes); }
    const wide = cells[0].map((_, i) => Math.max(...cells.map(r => r[i]?.width || 0)));
    const x0 = grid.beside ? w - pad + 2 * gap.side : pad;
    let y = grid.beside ? Math.min(...rows.flat().map(k => children.find(c => c.id === k).y)) : children.length ? h - pad + (rows.length ? 2 * gap.side : gap.row) : top;
    for (const row of cells) {
      let x = x0;
      for (const [i, c] of row.entries()) {
        if (!inner.has(c.id)) cards.get(c.id).w = c.width = wide[i];
        children.push({...c, x, y}); w = Math.max(w, x + c.width + pad); x += wide[i] + gap.side;
      }
      y += Math.max(...row.map(c => c.height));
      h = Math.max(h, y + pad);
      y += gap.side;
    }
    // the rest reaches below the grid too: beside rows less high than that it stands further down, and what runs to it runs on
    const at = children.findIndex(c => c.id === "rest:below"), below = children[at];
    down = below ? Math.max(0, y - gap.side + gap.row - below.y) : 0;
    if (down) { children[at] = {...below, y: below.y + down}; h = Math.max(h, below.y + down + below.height); }
  }
  for (const c of children) {
    pos.set(c.id, {x: c.x, y: c.y, w: c.width, h: c.height});
    if (inner.has(c.id)) putIn(P, inner.get(c.id), c.x, c.y);
  }
  // a link of a cycle comes to both its ends from below, so at its second end it is laid out from the block down
  const legs = new Map(laid.edges.map(e => [e.id, sharp(e.sections.flatMap(s => [s.startPoint, ...(s.bendPoints || []), s.endPoint]))]));
  for (const L of F.lines) {
    const id = lineId(L), leg = legs.get(id);
    runs.set(id, L.round ? turned(leg, legs.get(`${id}<`), !links.get(id).text.length) : L.to === REST ? [...leg.slice(0, -1), {...leg.at(-1), y: leg.at(-1).y + down}] : leg);
  }
  if (key) {
    const title = size("title", titleOf(O, F, short)) + 8;
    pos.set(`title:${key}`, {x: pad, y: 0, w: title, h: FRAME.title});
    w = Math.max(w, title + 2 * pad);
  }
  return {...P, w, h, root};
};
// The blocks of a frame in one line, a row of columns or a list: what uses stands before what it uses. The blocks of a cycle have no
// order among them, so they stand next to one another, first the one that uses the others most and is used by them least; and so
// does each layer, by what its blocks use and are used by in the frame
const inLine = F => {
  const nets = lines => { const by = new Map(); for (const L of lines) { by.set(L.from, (by.get(L.from) || 0) + L.uses); by.set(L.to, (by.get(L.to) || 0) - L.uses); } return k => by.get(k) || 0; };
  const net = nets(F.lines.filter(L => L.from !== REST && L.to !== REST)), all = held => held.reduce((n, k) => n + net(k), 0), sorted = (list, by) => [...list].sort((a, b) => by(b) - by(a));
  const cycle = new Map(F.cycles.map(c => [c.blocks[0], sorted(c.blocks, nets(c.links))])), later = new Set(F.cycles.flatMap(c => c.blocks.slice(1)));
  return F.layers.flatMap(layer => sorted(layer.filter(k => !later.has(k)).map(k => cycle.get(k) || [k]), all).flat());
};
// How `lines` run past the boxes in `order`: straight to a neighbour (`straight`, by how far on it stands), every other in a lane,
// the first on its side that is free. The lines that come into one box from one side share a lane, and it is theirs alone where it
// passes, so a side has no more lanes than there are boxes. `sides`: whether what runs back has a side of its own. For each line
// its lane, none for a straight one, and for each side how many there are
const lanesOf = (order, lines, straight, sides) => {
  const at = new Map(order.map((k, i) => [k, i])), into = new Map(), lane = new Map(), taken = [[], []];
  for (const L of lines) {
    const i = at.get(L.from), j = at.get(L.to), key = `${i < j}|${L.to}`;
    if (straight(j - i)) { lane.set(L, null); continue; }
    if (!into.has(key)) into.set(key, {side: sides && i > j ? 1 : 0, from: j, to: j, lines: []});
    const S = into.get(key);
    S.from = Math.min(S.from, i); S.to = Math.max(S.to, i); S.lines.push(L);
  }
  for (const S of [...into.values()].sort((a, b) => a.to - a.from - (b.to - b.from))) {
    const side = taken[S.side], free = side.findIndex(held => held.every(T => S.to < T.from || S.from > T.to)), n = free < 0 ? side.length : free;
    (side[n] ||= []).push(S);
    for (const L of S.lines) lane.set(L, n);
  }
  return {at, lane, many: taken.map(side => side.length)};
};
// An opened column: its blocks in a list, one card wide whatever they are, so that it is as wide as its lanes ask for and no wider.
// A line to the next block runs between the two, one that runs down at their left and one that runs back up at their right. An
// opened block in it is a list in the list
const LIST = {side: 18, lane: 7, port: 12, few: 20, many: 12};
const listLaid = (O, key, size) => {
  const F = O.frames.get(key), few = F.held.length <= CUT.glance, P = picture(), order = inLine(F);
  const {at, lane, many: [down, up]} = lanesOf(order, F.lines, on => on === 1, true), left = LIST.side + LIST.lane * down;
  const inner = new Map(order.filter(k => O.frames.has(k)).map(k => [k, listLaid(O, k, size)])), wide = Math.max(CARD.w, ...[...inner.values()].map(Q => Q.w));
  let y = FRAME.top;
  for (const k of order) {
    const Q = inner.get(k), name = nameIn(O, F, k), card = Q ? {title: name, frame: true, h: Q.h, says: Q.says, whole: Q.whole} : cardOf(O.blocks.get(k), name, few, size, CARD.w);
    P.pos.set(k, {x: left, y, w: wide, h: card.h});
    P.cards.set(k, {...card, w: wide, few});
    if (Q) putIn(P, Q, left, y);
    y += card.h + LIST[few ? "few" : "many"];
  }
  // a line leaves a block low on its side and comes in high on it, near the title where the block is opened
  const port = (q, part) => q.y + part * Math.min(q.h, 120);
  for (const L of F.lines) {
    const id = lineId(L), a = P.pos.get(L.from), b = P.pos.get(L.to), n = lane.get(L), back = at.get(L.from) > at.get(L.to);
    const x = back ? left + wide + LIST.port + LIST.lane * n : left - LIST.port - LIST.lane * n, side = back ? left + wide : left, out = port(a, .68), into = port(b, .32);
    P.links.set(id, {line: L, a: L.from, b: L.to});
    P.runs.set(id, n === null ? [{x: left + wide / 2, y: a.y + a.h}, {x: left + wide / 2, y: b.y}] : [{x: side, y: out}, {x, y: out}, {x, y: into}, {x: side, y: into}]);
  }
  const whole = titleOf(O, F), says = cutTo(whole, wide, t => size("title", t));
  P.pos.set(`title:${key}`, {x: LIST.side, y: 0, w: size("title", says) + 8, h: FRAME.title});
  P.stands.set(key, {rows: order.map(k => [k]), grid: null});
  return {...P, says, whole, w: left + wide + LIST.side + LIST.lane * up, h: y - LIST[few ? "few" : "many"] + FRAME.pad};
};
// Several blocks beside one another: a column for each, what uses at the left of what it uses, with the rest of the program as a
// strip above them and one below. A line between two neighbours runs straight from the one to the other, there and back at a height
// of its own; every other runs in a lane above the columns. In the gap between two columns each of these has a place, so that no two
// run over one another there
const ROW = {gap: 84, lane: 14, over: 20, foot: 46};
const columnsLaid = (O, size) => {
  const F = O.frames.get(""), few = F.held.length <= CUT.glance, P = picture(), order = inLine(F), rest = O.blocks.get(REST), sides = stripsOf(rest);
  const {at, lane, many: [lanes]} = lanesOf(order, F.lines.filter(L => L.from !== REST && L.to !== REST), on => Math.abs(on) === 1, false);
  const above = sides.includes("above"), top = (above ? CARD.rest : 0) + (above || lanes ? ROW.over + ROW.over + ROW.lane * lanes : 0), cols = [];
  let x = 0;
  for (const k of order) {
    const name = nameIn(O, F, k), Q = O.frames.has(k) && listLaid(O, k, size), card = Q ? {title: name, frame: true, w: Q.w, h: Q.h, says: Q.says, whole: Q.whole} : cardOf(O.blocks.get(k), name, few, size);
    P.pos.set(k, {x, y: top, w: card.w, h: card.h});
    P.cards.set(k, {...card, few});
    if (Q) putIn(P, Q, x, top);
    cols.push(P.pos.get(k));
    x += card.w + ROW.gap;
  }
  let w = x - ROW.gap, h = Math.max(...cols.map(q => q.y + q.h));
  for (const side of sides) {
    const card = restCard(rest, side, w, size), y = side === "above" ? 0 : h + ROW.foot;
    P.cards.set(`rest:${side}`, {...card, few: true});
    P.pos.set(`rest:${side}`, {x: 0, y, w: card.w, h: card.h});
    if (side === "below") h = y + card.h;
    w = Math.max(w, card.w);
  }
  // how high a line stands in the gap after the column `i`: at a height of the lower of the two, `most` at most
  const height = (i, part, most) => top + Math.min(most, part * Math.min(cols[i].h, cols[i + 1].h));
  for (const L of F.lines) {
    const id = lineId(L), [a, b] = endsOf(L), p = P.pos.get(a), q = P.pos.get(b), n = lane.get(L), i = at.get(L.from), j = at.get(L.to), on = (...pts) => pts.map(([x, y]) => ({x, y}));
    P.links.set(id, {line: L, a, b});
    const run = () => {
      if (L.from === REST) { const x = q.x + .72 * q.w; return on([x, p.y + p.h], [x, q.y]); }
      if (L.to === REST) { const x = p.x + .28 * p.w; return on([x, p.y + p.h], [x, q.y]); }
      if (n === null) { const y = i < j ? height(i, .6, 86) : height(j, .8, 118); return i < j ? on([p.x + p.w, y], [q.x, y]) : on([p.x, y], [q.x + q.w, y]); }
      const over = top - ROW.over - ROW.lane * n;
      if (i < j) { const [out, into, x1, x2] = [height(i, .25, 24), height(j - 1, .25, 24), p.x + p.w + 20, q.x - 24]; return on([p.x + p.w, out], [x1, out], [x1, over], [x2, over], [x2, into], [q.x, into]); }
      const [out, into, x1, x2] = [height(i - 1, .42, 40), height(j, .42, 40), p.x - 36, q.x + q.w + 32];
      return on([p.x, out], [x1, out], [x1, over], [x2, over], [x2, into], [q.x + q.w, into]);
    };
    P.runs.set(id, run());
  }
  P.stands.set("", {rows: [order], grid: null});
  return {...P, w, h, root: {id: "root", children: order.map(id => ({id})), edges: [...P.links].map(([id, {a, b}]) => ({id, sources: [a], targets: [b]}))}};
};
// the points of a line, each once, and none it goes to and comes straight back from: the two ends at a turn stand some way apart
const sharp = pts => pts.reduce((out, q) => {
  const near = (a, b) => Math.abs(a - b) <= .5, back = ([p, m]) => (near(p.y, m.y) && near(m.y, q.y) && (m.x - p.x) * (q.x - m.x) < 0) || (near(p.x, m.x) && near(m.x, q.x) && (m.y - p.y) * (q.y - m.y) < 0);
  while (out.length > 1 && back(out.slice(-2))) out.pop();
  const last = out.at(-1);
  if (!last || !near(last.x, q.x) || !near(last.y, q.y)) out.push(q);
  return out;
}, []);
// A link of a cycle, from the run down out of the one block and the run down out of the other. Where words stand at the turn it runs
// over them. Where none do it turns as soon as it is below both blocks, and goes from the one to the other without the way to a
// turning point that lies beside them both: the lane of the one farther from that point runs past the other. A block right above
// the point has no lane of its own, and the line comes to it from the other's
const turned = (out, into, high) => {
  const t = out.at(-1).x, foot = l => (l.length > 2 ? l.at(-3).x : t), lane = l => (l.length > 2 ? l.at(-2).y : -Infinity), [a, b] = [foot(out), foot(into)];
  if (high && (t - a) * (t - b) > 0) {
    const y = lane(Math.abs(t - a) > Math.abs(t - b) ? out : into);
    return sharp([...out.slice(0, -3), {x: a, y}, {x: b, y}, ...into.slice(0, -3).reverse()]);
  }
  const y = Math.max(lane(out), lane(into));
  return sharp([...out.slice(0, -1), {x: t, y}, {x: into.at(-1).x, y}, ...into.slice(0, -1).reverse()]);
};

// where a place of the world stands, by what the route does with its content (counted on the coarsest picture): left what
// it finds and uses, right what it leaves there, between the steps what one leaves for a later one to use, twice what it
// finds and changes; one the code goes to without saying which way stands between
const sideOfRoles = (rs, otherwise) => {
  const any = f => rs.some(r => r[f]);
  // what it only makes sure of before it reads it (a file downloaded where it is missing) is its input, between the steps
  // that fill and use it
  // what it reads there only to check or count it does not use: the place keeps what the route leaves there
  if (any("reads") && any("writes")) return !any("used") ? "out" : any("found") && any("updated") ? "both" : "mid";
  if (any("reads")) return "in";
  if (any("writes")) return "out";
  if (any("open")) return "mid";
  return otherwise();
};
// ---- how a picture is laid out ----
// A layer keeps the order the code gives its boxes and lines in (ELK's model order) in a picture of up to this many
// lines. ELK sorts each layer against every line that passes through it, which grows with the square of the layer:
// free in the pictures of a route or a package (at most about 200 lines), twenty seconds in one of 750 (#320), where
// the boxes are too many to read an order in. Beyond it ELK orders a layer by its crossings alone.
const ORDERED_LINES = 400;
// the overview's columns, in the order they stand (mathematics.md, "Layered drawing")
const COLUMNS = ["in", "code", "type", "out"];
// The options a picture is laid out with, set on the ELK graph `root` it is drawn from: one function for every view, so
// that what holds of the layout holds of each (`engine/tests/layout.rs`). `loose`: a picture whose code gives its boxes no
// order (a focus, the overview), placed by its lines alone. `columnOf`: the overview, each box at the top of the picture
// in the column `columnOf` names of `COLUMNS`. The columns are partitions of the layers and nothing else: a box keeps no
// layer constraint beside its partition. ELK puts a box whose every line runs into the last layer, constrained there,
// in the layer before it, and refuses a line out of that box to any other layer; the partitions draw such lines, from
// each column to the next. A partition orders the layers and leaves every box free to have the lines it has (#471)
const layOut = (root, {loose = false, columnOf = null, down = false} = {}) => {
  const lines = root.edges.length;
  // boxes are placed by Brandes–Köpf, which grows about linearly with the lines, so a picture of a few
  // hundred lines opens at once; network simplex straightens long lines a little at ten times the cost
  root.layoutOptions = {"elk.algorithm": "layered", "elk.direction": "RIGHT", "elk.hierarchyHandling": "INCLUDE_CHILDREN", "elk.edgeRouting": "ORTHOGONAL", "elk.layered.spacing.nodeNodeBetweenLayers": "56", "elk.spacing.nodeNode": "16", "elk.layered.nodePlacement.strategy": "BRANDES_KOEPF", "elk.spacing.edgeNode": "14", "elk.layered.spacing.edgeNodeBetweenLayers": "16", "elk.layered.considerModelOrder.strategy": lines <= ORDERED_LINES ? "NODES_AND_EDGES" : "NONE"};
  // a route drawn compact runs top to bottom: a label is wide and low, so a layer of them costs little height, and the
  // picture reads the way its code does; a branch goes sideways
  if (down) root.layoutOptions["elk.direction"] = "DOWN";
  // a loose picture's boxes are placed by their lines alone, straight where they can be (network simplex, while the lines
  // are few enough to afford it); each line stays a line of its own, so that it can be followed from box to box
  if (loose) Object.assign(root.layoutOptions, {"elk.layered.considerModelOrder.strategy": "NONE", "elk.layered.spacing.edgeEdgeBetweenLayers": "5", "elk.layered.spacing.edgeNodeBetweenLayers": "10", "elk.layered.spacing.nodeNodeBetweenLayers": "36", ...(lines <= ORDERED_LINES ? {"elk.layered.nodePlacement.strategy": "NETWORK_SIMPLEX"} : {})});
  // every line of the overview runs through the gaps between its columns, so the gaps are wide enough to keep each line
  // apart from the next
  if (columnOf) {
    Object.assign(root.layoutOptions, {"elk.partitioning.activate": "true", "elk.layered.spacing.edgeEdgeBetweenLayers": "9", "elk.layered.spacing.nodeNodeBetweenLayers": "64"});
    for (const c of root.children) {
      const o = (c.layoutOptions ||= {});
      delete o["elk.layered.layering.layerConstraint"];
      o["elk.partitioning.partition"] = String(COLUMNS.indexOf(columnOf(c)));
    }
  }
  return root;
};
