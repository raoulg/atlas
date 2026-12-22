# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Counts the mockup's blocks on a graph: `uv run count.py GRAPH_JSON PICTURES_JSON OUT_JSON`.

GRAPH_JSON is what `atlas-code analyze` writes for the program. Fills each block's names and numbers and each line's
width, and stops where a line is drawn that the graph does not hold, or one it holds is not drawn.
"""
import json, sys, math
from collections import defaultdict, Counter
graph, spec, out = sys.argv[1:]
p=next(iter(json.load(open(graph))["projects"].values())); S=json.load(open(spec)); N={n["id"]:n for n in p["nodes"]}
# what `layers` reads as a dependence; an import counts where no code of the importing module uses what it names
DEP={"calls","instantiates","inherits","requests","takes","returns","has","variant"}
mod=lambda i:N[i].get("module") or i
used={(mod(e["src"]),x) for e in p["edges"] if e["kind"] in DEP and e["src"] in N and e["dst"] in N for x in (e["dst"],mod(e["dst"]))}
USES=[e for e in p["edges"] if e["src"] in N and e["dst"] in N and (e["kind"] in DEP or e["kind"]=="imports" and (e["src"],e["dst"]) not in used)]
fn=lambda n:n["kind"] in("function","method")
def count(G):
    def group(i):
        n=N.get(i)
        if not n or n.get("library") or n["kind"]=="external" or "|" in i: return None
        m=n.get("module") or i; best=None
        for g,bs in G.items():
            for b in bs:
                if (m==b or m.startswith(b+".")) and (best is None or len(b)>best[1]): best=(g,len(b))
        return best and best[0]
    inside,doors,names,L=Counter(),defaultdict(set),defaultdict(Counter),defaultdict(Counter)
    for i,n in N.items():
        if fn(n) and group(i): inside[group(i)]+=1
    for e in USES:
        a,b=group(e["src"]),group(e["dst"]); d=N.get(e["dst"])
        if not a or not b or a==b: continue
        L[a,b][e["src"],e["dst"]]+=1
        if d["kind"]!="module": names[b][(d.get("cls") or e["dst"]).split(".")[-1]]+=1
        if fn(d) and e["kind"]=="calls": doors[b].add(e["dst"])
    return inside,doors,names,L
for s in S["sections"]:
    for q in s["panels"]:
        if "groups" not in q: continue
        inside,doors,names,L=count(q["groups"]); drawn={(l["from"],l["to"]) for l in q["links"]}
        show={b["key"] for b in q["blocks"]}
        real={k for k in L if set(k)<=show and k[1]!=q.get("rest")}
        assert drawn==real,(q["title"],"not in graph",drawn-real,"not drawn",real-drawn)
        for b in q["blocks"]:
            k=b["key"]
            if b.get("outside"): continue
            top=[n for n,_ in names[k].most_common(b.get("show",4))]; more=len(names[k])-len(top)
            b["names"]=top+([f"+ {more}"] if more>0 else []); b["open"]=[len(doors[k]),inside[k]]
            if not names[k]: b["names"],b["open"]=[],None
        for l in q["links"]:
            l["w"]=round(1.2+math.log2(1+sum(L[l["from"],l["to"]].values()))*0.45,1)
        q["count"]=q["count"].replace("{lines}",str(len(q["links"])))
        print(q["title"],q["count"],{b["key"]:(b.get("names"),b.get("open")) for b in q["blocks"]})
json.dump(S,open(out,"w"))
