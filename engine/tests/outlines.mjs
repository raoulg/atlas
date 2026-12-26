// The outline the page draws, as data: `node outlines.mjs PLAN_JS ASKED_JSON` reads a list of programs, each the page's data
// and the views it is asked for, and prints for each view what the model says of it (`outlineOf` in `viewer/plan.js`): every
// block by what it holds, the lines between them, and each frame with its own lines and its order. Of a program that names `places` it prints the kind of each
// (`worldKindOf`), and of one that asks for its `pieces` what each piece of the finest cut stands in. `engine/tests/outlines.rs`
// compares these with the engine's and with the graph.
import fs from "node:fs";
import {limited} from "./outlines_end.mjs";

const [planJs, askedJson] = process.argv.slice(2);
const model = fs.readFileSync(planJs, "utf8") + "\nreturn {V, CUT, outlineOf, focusBlocks, worldKindOf, takeView, groupsSaid, groupsAway};";
const answers = JSON.parse(fs.readFileSync(askedJson, "utf8")).map(({data, views, places, pieces}) => {
  const M = limited(new Function("D", "window", model)(data, {}), data.root);
  if (places) return places.map(M.worldKindOf);
  if (pieces) return M.CUT.pieces.map(p => p.frames);
  return views.map(view => {
    M.takeView({...view, outline: true});
    // a coordinate the outline does not read leaves it as it is: a route shown before, and what is open in it
    Object.assign(M.V, {route: data.nodes.find(n => n.entry)?.id || null, kind: "script", errors: true, receivers: true, compact: true});
    for (const k of Object.keys(M.V.open)) if (!["parts", "units"].includes(k)) M.V.open[k] = new Set(data.nodes.map(n => n.id));
    const O = M.outlineOf(), {place, frames, blocks, lines, tests} = O;
    const said = k => (blocks.has(k) ? blocks.get(k).holds.join("+") : `opened ${frames.get(k).id}`);
    const drawn = l => ({from: said(l.from), to: said(l.to), uses: l.uses, names: l.names.map(({name, id, uses}) => ({name, id, uses}))});
    const one = ({doc, interface: names, open, entries, touches, rest, packages, group, called, without}) => ({doc, group, called, without, interface: names.map(n => ({...n, by: n.by.map(b => ({block: said(b.block), uses: b.uses})).sort((x, y) => (x.block < y.block ? -1 : 1))})), open, entries, touches: touches.map(({kind, places}) => ({kind, places})), rest: !!rest, packages: packages || []});
    return {
      tests, place: place.blocks, beside: place.beside,
      // the blocks passed through on the way in, after the one that is asked for
      through: place.through.slice(place.asked?.length === 1 ? 1 : 0),
      // the blocks the flowchart of the same view is of
      flowchart: [...M.focusBlocks()].sort(),
      blocks: Object.fromEntries([...blocks].map(([k, b]) => [said(k), one(b)])),
      opens: [...blocks].filter(([, b]) => b.opens).map(([k, b]) => [b.id, said(k)]),
      // what the page says of the groups beside the blocks
      groups: M.groupsSaid(O), away: M.groupsAway(O),
      lines: lines.map(drawn),
      frames: [...frames.values()].map(F => ({
        of: F.id || "", without: F.without, through: F.through.slice(1),
        names: Object.fromEntries(F.held.map(k => [said(k), F.names.get((blocks.get(k) || frames.get(k)).id)])),
        lines: F.lines.map(drawn),
        layers: F.layers.map(l => l.map(said)),
        cycles: F.cycles.map(c => ({
          blocks: c.blocks.map(said),
          links: c.links.map(l => ({from: said(l.from), to: said(l.to), uses: l.uses, against: l === c.against})),
          // the words of the thinnest link are those of the line of the picture that runs against the order
          telling: c.against ? F.lines.filter(l => l.against && c.blocks.includes(l.from) && c.blocks.includes(l.to)).map(({telling: {user, used, line}}) => ({user, used, line})) : null,
        })),
      })),
    };
  });
});
process.stdout.write(JSON.stringify(answers));
