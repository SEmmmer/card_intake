/* Current profiles are read from the local cache when this page is opened. */
window.mountIntakePages = function (api) {
  "use strict";
  const { invoke, esc, fmt, baseName } = api;
  const $ = id => document.getElementById(id);
  const pages = ["intake", "imports", "profiles"];
  const labels = { documented: "Documented", confirmed: "Confirmed on camera", candidate: "Needs confirmation", unknown: "Unmapped" };
  const perPage = 30;
  const scrollPositions = {};
  let active, files = [], key = "", view = null, page = 0, revision = 0, dirty = true;
  let before = "", difference = null;

  function activate(id) {
    if (!pages.includes(id)) id = "intake";
    if (active === id) return;
    const scroll = document.scrollingElement || document.documentElement;
    if (active) scrollPositions[active] = scroll.scrollTop;
    active = id;
    pages.forEach(name => {
      const chosen = name === id, tab = $("tab-" + name);
      tab.setAttribute("aria-selected", String(chosen));
      tab.tabIndex = chosen ? 0 : -1;
      $("page-" + name).hidden = !chosen;
    });
    scroll.scrollTop = scrollPositions[id] || 0;
    if (id === "profiles") refresh(false);
  }
  pages.forEach((id, i) => {
    const tab = $("tab-" + id);
    tab.addEventListener("click", () => { activate(id); if (location.hash !== "#" + id) location.hash = id; });
    tab.addEventListener("keydown", e => {
      const targets = { ArrowLeft: (i + 2) % 3, ArrowRight: (i + 1) % 3, Home: 0, End: 2 };
      if (!(e.key in targets)) return;
      e.preventDefault();
      const target = $("tab-" + pages[targets[e.key]]);
      target.focus(); target.click();
    });
  });
  window.addEventListener("hashchange", () => activate(location.hash.slice(1)));

  function message(text) { $("profile-state").textContent = text; }
  async function refresh(force) {
    if (!invoke) { message("Open Card Intake to view the current profiles on this computer."); return; }
    const token = ++revision;
    if (!view) message("Reading current profiles…");
    try {
      const next = await invoke("current_profiles");
      if (token !== revision) return;
      const old = files.find(f => f.key === key);
      const selected = (!old || key === files[0]?.key ? next[0] : next.find(f => f.key === key)) || next[0];
      files = next;
      $("profile-picker").hidden = files.length < 2;
      $("profile-files").innerHTML = files.map(f => '<option value="' + esc(f.key) + '">' + esc(f.key) + '</option>').join("");
      if (!selected) {
        key = ""; view = null; dirty = false;
        $("profile-content").hidden = true;
        message("No current profiles yet. Import a card containing saved camera settings.");
        return;
      }
      $("profile-files").value = selected.key;
      if (force || dirty || !view || selected.key !== key || selected.modified !== old?.modified || selected.size !== old?.size) {
        await load(selected.key, selected.key === key && selected.modified === old?.modified && view ? view.section : 0);
      } else { message(""); }
    } catch (e) { if (token === revision) message("Couldn't read current profiles. " + e); }
  }
  async function load(selected, section) {
    const token = ++revision;
    if (key !== selected) { before = ""; $("profile-search").value = ""; $("profile-status").value = "all"; }
    key = selected;
    difference = null;
    $("profile-content").hidden = true;
    message("Reading profile entries…");
    try {
      const data = await invoke("read_current_profile", { key: selected, section });
      if (token !== revision) return;
      if (before && !files.some(f => f.key === before)) before = "";
      let compareError = "";
      if (before && !data.raw_pages) {
        try {
          const diff = await invoke("compare_current_profiles",{key:selected,before,digest:data.digest,section});
          if (token !== revision) return;
          difference = diff;
        } catch (error) {
          if (token !== revision) return;
          compareError=String(error); before="";
        }
      }
      view = data; dirty = false; page = 0;
      renderOverview();
      renderRows();
      $("profile-content").hidden = false;
      message(compareError);
    } catch (e) {
      if (token !== revision) return;
      view = null; dirty = true;
      message("Couldn't read this current profile. " + e);
    }
  }
  function pairs(items) {
    return items.map(([k,v]) => '<div><dt>' + esc(k) + '</dt><dd>' + esc(v) + '</dd></div>').join("");
  }
  function backupPath(digest) {
    if (!digest) return "";
    for (const job of api.imports()) {
      for (const entry of job.profiles || []) {
        const b = entry.backup;
        if (b && (b.root || job.nas_root) && b.status !== "staged" && String(b.path).split(/[\\/]/).includes(digest)) return api.importedPath(b.root || job.nas_root, b.path);
      }
    }
    return "";
  }
  function sourceText(source) {
    if (source.startsWith("https://github.com/camset-dev/camset/"))
      return '<a href="' + esc(source) + '" target="_blank" rel="noopener noreferrer">Camset · α1 II firmware 4.00</a>';
    if (source === "https://www.amustard.com/underwater-settings-for-sony-a7r-vi/")
      return '<a href="' + esc(source) + '" target="_blank" rel="noopener noreferrer">Alex Mustard · α7R VI settings</a>';
    return esc(source);
  }
  function renderOverview() {
    const p = view.profile, raw = !!view.raw_pages;
    const knownSlots = view.highlights.some(h => h.fields.some(([name]) => name === "Still memory names"));
    const fields = (p.fields || []).filter(([name]) => !(knownSlots && /^MR\d+$/.test(name)));
    const facts = [["File", baseName(p.source)], ...fields, ["File size", fmt(p.size) + " bytes"]];
    if (p.modified) facts.push(["Local copy updated", String(p.modified).replace("T"," ").replace(/\.\d+$/,"")]);
    if (!raw) facts.push(["Record layout", fmt(view.total) + " entries · " + fmt(view.sections.length) + " sections"]);
    const paths = [["On card",p.source],["Current on this computer",view.path]];
    const backup = backupPath(view.digest);
    if (backup) paths.push(["NAS backup",backup]);
    if (view.digest) paths.push(["SHA-256",view.digest]);
    if (view.layout) paths.push(["Layout fingerprint",view.layout],["Local mapping",view.mapping_path]);
    const highlights = view.highlights.map(h => h.fields.map(([name,value]) =>
      '<div class="prof-highlight"><h4>' + esc(name) + '</h4><div class="prof-value">' + esc(value) +
      '</div><small class="muted">' + esc(labels[h.status]) + ' · ' + sourceText(h.source) + '</small></div>').join("")).join("");
    $("profile-overview").innerHTML = '<div class="muted">' + esc(p.kind) + '</div><h3>' + esc(p.model || baseName(p.source)) +
      '</h3><dl class="prof-facts">' + pairs(facts) + '</dl>' + (highlights ? '<div class="prof-highlights">' + highlights + '</div>' : '') +
      '<details><summary>File locations and identification</summary><dl class="prof-paths">' + pairs(paths) + '</dl>' +
      (view.reference_license ? '<details><summary>Camset mapping license</summary><pre class="prof-hex">' + esc(view.reference_license) + '</pre></details>' : '') + '</details>' +
      (view.notice ? '<p class="health-note">' + esc(view.notice) + '</p>' : '');
    $("profile-section-label").hidden = raw;
    $("profile-raw-label").hidden = !raw;
    $("profile-status").disabled = raw;
    $("profile-compare-box").hidden = raw || files.length < 2;
    $("profile-compare").innerHTML = '<option value="">All entries in this file</option>' + files.filter(f => f.key !== key)
      .map(f => '<option value="' + esc(f.key) + '">' + esc(f.key) + '</option>').join("");
    $("profile-compare").value = before;
    const changes = difference ? difference.counts.reduce((n,v) => n+v,0) : 0;
    $("profile-compare-note").textContent = raw ? "" : difference ?
      fmt(changes) + (changes === 1 ? " record differs" : " records differ") + " across all sections. The table shows the selected section’s changes." :
      "To identify an unmapped setting, save two profiles under different names with just that menu option changed. Import both, then compare them here.";
    if (raw) {
      $("profile-status").value = "all";
      $("profile-raw-page").max = view.raw_pages;
      $("profile-raw-page").value = view.section + 1;
    } else {
      $("profile-section").innerHTML = view.sections.map((s,i) => '<option value="' + i + '">' + esc(s.name) + ' (' +
        (difference ? fmt(difference.counts[i]) + " changed" : fmt(s.count)) + ')</option>').join("");
      $("profile-section").value = view.section;
    }
  }
  function match(row, query, status) {
    if (status === "known" && row.status !== "documented" && row.status !== "confirmed") return false;
    if (status !== "all" && status !== "known" && status !== row.status) return false;
    if (!query) return true;
    return [row.id,row.id.replace(/^0x0+/,"0x"),row.preview,row.raw,...row.fields.flat()].some(s => String(s).toLowerCase().includes(query));
  }
  function renderRows() {
    if (!view) return;
    const status = $("profile-status").value, query = $("profile-search").value.trim().toLowerCase();
    const counts = { documented: 0, confirmed: 0, candidate: 0, unknown: 0 };
    const filtered = [];
    view.rows.forEach((r,i) => {
      if (difference && !Object.hasOwn(difference.previous,r.offset)) return;
      counts[r.status]++; if (match(r,query,status)) filtered.push(i);
    });
    const text = view.raw_pages ? "Raw page " + fmt(view.section+1) + " of " + fmt(view.raw_pages)
      : Object.keys(counts).map(k => fmt(counts[k]) + " " + labels[k].toLowerCase()).join(" · ");
    $("profile-counts").textContent = text;
    page = Math.max(0,Math.min(page,Math.ceil(filtered.length/perPage)-1));
    const start = page*perPage, end = Math.min(start+perPage,filtered.length);
    $("profile-rows").innerHTML = filtered.slice(start,end).map(i => {
      const r=view.rows[i], first=r.fields[0];
      const name=first ? first[0] + (r.fields.length>1 ? " (+" + (r.fields.length-1) + ")" : "") : view.raw_pages ? "Raw bytes" : "Unmapped record";
      const value=first ? first[1].split("\n")[0] : r.preview || r.raw.slice(0,16);
      return '<details class="prof-row" data-row="' + i + '"><summary><code>' + esc(r.id) + '</code><strong>' + esc(name) +
        '</strong><span>' + esc(value) + '</span><span class="prof-status ' + r.status + '">' + (view.raw_pages ? "" : esc(labels[r.status])) +
        '</span></summary><div class="prof-row-body"></div></details>';
    }).join("") || '<p class="muted">No entries match these filters in this section.</p>';
    document.querySelectorAll("#profile-rows .prof-row").forEach(el => el.addEventListener("toggle", () => {
      if (el.open && !el.lastElementChild.hasChildNodes()) renderEntry(el.lastElementChild,view.rows[Number(el.dataset.row)]);
    }));
    $("profile-range").textContent = filtered.length ? fmt(start+1) + "–" + fmt(end) + " of " + fmt(filtered.length) : "0 entries";
    $("profile-prev").disabled = !start;
    $("profile-next").disabled = end>=filtered.length;
  }
  function renderEntry(container,row) {
    const meta = "Offset 0x" + row.offset.toString(16).toUpperCase() + " · " + row.count + " × " + row.size + " bytes";
    const bound = { key, digest:view.digest, section:view.section, offset:row.offset };
    const data = row.fields.map(([name,value]) => '<div><b>' + esc(name) + '</b><div class="prof-value">' + esc(value) + '</div></div>').join("");
    const source = row.source ? '<p class="prof-meta">Mapping · ' + sourceText(row.source) + '</p>' : '';
    const canConfirm = !view.raw_pages && (row.status === "unknown" || row.status === "candidate" || row.source === "Local mapping");
    const previous = difference ? '<details open><summary>Previous raw bytes</summary><pre class="prof-hex">' +
      esc((difference.previous[row.offset].match(/.{1,2}/g)||[]).join(" ")) + '</pre></details>' : '';
    const bytes = row.raw.match(/../g) || [];
    let interpreted = "";
    if (!view.raw_pages && bytes.length) {
      const binary = Uint8Array.from(bytes, b => parseInt(b,16));
      const getters = {1:"getInt8",2:"getInt16",4:"getInt32",8:"getBigInt64"};
      if (getters[row.size]) {
        const numbers = new DataView(binary.buffer), values = [];
        for (let i=0; i<binary.byteLength; i+=row.size) values.push(numbers[getters[row.size]](i,true).toString());
        interpreted += '<details><summary>Signed integer values (little-endian)</summary><pre class="prof-hex">' + values.join(", ") + '</pre></details>';
      }
      if (binary.length >= 3) {
        const strings = [];
        for (let start=0; start<binary.length;) {
          let end=start;
          while (end<binary.length && binary[end]>=32 && binary[end]<127) end++;
          if (end-start>=3) {
            const text=new TextDecoder("ascii").decode(binary.subarray(start,end));
            if (text.trim()) strings.push("+0x" + start.toString(16).toUpperCase() + "  " + text);
          }
          start=end+1;
        }
        if (strings.length) interpreted += '<details><summary>Printable text and byte offsets</summary><pre class="prof-hex">' + esc(strings.join("\n")) + '</pre></details>';
      }
    }
    container.innerHTML = '<p class="prof-meta">' + esc(meta) + '</p>' + data + source + interpreted +
      previous +
      '<details' + (view.raw_pages || row.status === "unknown" ? ' open' : '') + '><summary>Raw bytes</summary><pre class="prof-hex">' + esc(bytes.join(" ")) + '</pre></details>' +
      (canConfirm ? '<p>Which menu setting and value does the camera show for this entry?</p><form class="prof-edit">' +
      '<label>Camera menu setting<input name="setting" required maxlength="240"></label><label>Value on camera<input name="observed" required maxlength="1024"></label>' +
      '<button class="btn-small" type="submit">Confirm mapping</button><span role="status"></span></form>' : '');
    const form=container.querySelector("form");
    if (!form) return;
    if (row.fields.length===1) form.elements.setting.value=row.fields[0][0];
    form.addEventListener("submit", async e => {
      e.preventDefault();
      const name=form.elements.setting.value.trim(), value=form.elements.observed.value.trim();
      if (!name || !value) return;
      const button=form.querySelector("button"), feedback=form.querySelector("[role=status]");
      button.disabled=true; feedback.textContent="Saving…";
      try {
        await invoke("confirm_profile_mapping",{confirmation:{...bound,name,value}});
        if (key!==bound.key || view?.digest!==bound.digest || view.section!==bound.section) return;
        await load(key,bound.section);
        if (view?.digest===bound.digest) message("Saved to the local mapping.");
      } catch(error) { feedback.textContent=String(error); button.disabled=false; }
    });
  }

  $("profile-refresh").addEventListener("click",() => refresh(true));
  $("profile-files").addEventListener("change",e => load(e.target.value,0));
  $("profile-compare").addEventListener("change",e => { before=e.target.value; load(key,view.section); });
  $("profile-section").addEventListener("change",e => load(key,Number(e.target.value)));
  $("profile-raw-page").addEventListener("change",e => { if (e.target.checkValidity() && e.target.value) load(key,Number(e.target.value)-1); });
  $("profile-status").addEventListener("change",() => { page=0; renderRows(); });
  $("profile-search").addEventListener("input",() => { page=0; renderRows(); });
  $("profile-prev").addEventListener("click",() => { page--; renderRows(); });
  $("profile-next").addEventListener("click",() => { page++; renderRows(); });
  activate(location.hash.slice(1));
  return { currentChanged() {
    dirty=true;
    if (active==="profiles") {
      if (document.querySelector(".prof-row[open] form")) message("A new profile was cached. Refresh to inspect it.");
      else refresh(true);
    }
  }};
};
