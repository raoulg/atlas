// The marks a reader's group gets, drawn on a page whose data holds the grouping (group.py).
(M => {
  const NS = "http://www.w3.org/2000/svg", el = (t, a, p, text) => { const x = document.createElementNS(NS, t); for (const k in a) x.setAttribute(k, a[k]); if (text) x.textContent = text; p?.appendChild(x); return x; };
  const last = id => id.split(".").pop(), groups = M.groups, of = b => b.dataset.block;
  const said = id => { const p = id.split("."); return p.length > 2 ? p.slice(1).join(".") : last(id); };
  document.head.appendChild(Object.assign(document.createElement("style"), {textContent: `
    .mygroup > rect.bg{stroke:var(--focus);stroke-width:1.6}
    .mygroup .behind{fill:var(--bg);stroke:var(--focus);stroke-width:1.2;opacity:.75}
    .mygroup .title{fill:var(--focus)}
    .oholds{fill:var(--focus)}
    .owithout{fill:var(--ink-2)}
    .yours{display:inline-flex;gap:6px;align-items:center}
    .yours .chip{border:1px solid var(--focus);color:var(--focus);border-radius:20px;padding:3px 10px;font:400 12.5px var(--mono);background:var(--bg)}
    .yours .step{border:1px solid var(--line-2);background:var(--bg);font:400 13px var(--sans);padding:3px 10px;color:var(--ink)}
    .yours .step.off{opacity:.4}
    .frame.mygroup > rect{stroke:var(--focus)} .frame.mygroup .ftitle{fill:var(--focus)} .drop > rect.bg, .drop > rect{stroke-width:3.2} .ghost > rect.bg{fill:var(--bg-2,#fff) !important;stroke:var(--focus) !important;stroke-dasharray:none !important} .ghost{opacity:.97;filter:drop-shadow(0 6px 10px rgba(0,0,0,.22))} .leaving{opacity:.35}`}));
  for (const b of document.querySelectorAll(".oblock")) {
    const id = of(b), holds = groups[id];
    if (holds) {
      b.classList.add("mygroup");
      const r = b.querySelector("rect.bg"), w = +r.getAttribute("width"), h = +r.getAttribute("height");
      for (const d of [10, 5]) b.insertBefore(el("rect", {class: "behind", x: d, y: d, width: w, height: h - 2 * d, rx: 12}), b.firstChild);
      const gap = b.querySelector(".gap, .odoc");
      if (gap) { gap.setAttribute("class", "oholds"); const names = holds.map(said).sort(); gap.textContent = `a group: ${names.length > 5 ? names.slice(0, 4).join(", ") + ", + " + (names.length - 4) : names.join(", ")}`; }
    }
    const without = M.without[id];
    if (without) {
      const docs = [...b.querySelectorAll(".odoc")], t = docs[1] || docs[0];
      if (docs[1]) docs[0].textContent = docs[0].textContent.replace(/[,:]? ?\S*$/, "…");
      if (t) { t.setAttribute("class", "owithout"); t.textContent = `without ${without.map(([h]) => last(h)).join(", ")}, now in ${last(without[0][1])}`; }
    }
  }
  for (const f of document.querySelectorAll("g.frame")) if (groups[f.dataset.block]) f.classList.add("mygroup");
  // a line that ends at a group has no colour of a warning
  const at = k => k?.replace(/^unit:/, "");
  for (const l of document.querySelectorAll(".sedge.against")) if (groups[at(l.dataset.a)] || groups[at(l.dataset.b)]) {
    l.classList.remove("against"); l.nextElementSibling?.classList.remove("against");
    document.querySelectorAll("text.olink").forEach(x => x.style.display = "none");
  }
  const row = document.createElement("span"); row.className = "yours"; row.style.marginLeft = "14px";
  row.innerHTML = `<span class="lbl">YOUR GROUPS</span>` + Object.keys(groups).map(g => `<span class="chip">${last(g)} ✕</span>`).join("") + `<span class="step">undo</span><span class="step off">redo</span>`;
  const lbl = [...document.querySelectorAll("span,b,div,label")].find(x => x.children.length === 0 && x.textContent.trim().toLowerCase() === "folded" && x.offsetParent);
  if (lbl) lbl.parentElement.appendChild(row); else { row.style.cssText = "position:absolute;left:14px;top:98px;z-index:5"; document.body.appendChild(row); }
  return Object.keys(groups).length;
})(window.MOCK)
