/* Current profiles are read from the local cache when this page is opened. */
window.mountIntakePages = function (api) {
  "use strict";
  const { invoke, esc, fmt, baseName } = api;
  const $ = id => document.getElementById(id);
  const pages = ["intake", "imports", "profiles"];
  const labels = { documented: "Documented", confirmed: "Confirmed on camera", inferred: "Inferred from scale",
    profile_inference: "Inferred from profiles", global_match: "Matches global encoding", reference: "Other-layout reference", linked: "Linked record", candidate: "Needs confirmation", unknown: "Unmapped" };
  const statusOptions = Array.from($("profile-status").options, option => [option, option.textContent]);
  const perPage = 30;
  const scrollPositions = {};
  let active, files = [], key = "", view = null, page = 0, revision = 0, dirty = true;
  let before = "", difference = null;
  let targets = [], picked = "", checking = false, checked = false, targetError = "";
  let writing = false, writeResult = null;
  let sourcePicked = "", saving = false, saveResult = null;
  const emulator = window.mountProfileEmulator(api);

  function activate(id) {
    if (!pages.includes(id)) id = "intake";
    if (active === id) return;
    const scroll = document.scrollingElement || document.documentElement;
    if (active) scrollPositions[active] = scroll.scrollTop;
    active = id;
    if (id !== "profiles") emulator.leave();
    pages.forEach(name => {
      const chosen = name === id, tab = $("tab-" + name);
      tab.setAttribute("aria-selected", String(chosen));
      tab.tabIndex = chosen ? 0 : -1;
      $("page-" + name).hidden = !chosen;
    });
    scroll.scrollTop = scrollPositions[id] || 0;
    if (id === "profiles") { refresh(false); pollTargets(); }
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
  async function refresh(force, preferredKey) {
    if (!invoke) { message("Open Card Intake to view the current profiles on this computer."); return; }
    const token = ++revision;
    if (!view) message("Reading current profiles…");
    try {
      const next = await invoke("current_profiles");
      if (token !== revision) return;
      const old = files.find(f => f.key === key);
      const selected = next.find(f => f.key === preferredKey) ||
        (!old || key === files[0]?.key ? next[0] : next.find(f => f.key === key)) || next[0];
      files = next;
      $("profile-picker").hidden = files.length < 2;
      $("profile-files").innerHTML = files.map(f => '<option value="' + esc(f.key) + '">' + esc(f.key) + '</option>').join("");
      if (!selected) {
        key = ""; view = null; dirty = false;
        emulator.setProfile("",null);
        $("profile-content").hidden = true;
        message("No current profiles yet. Save a profile from an inserted card to view it here.");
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
    if (key !== selected || section === 0) $("profile-vary").checked = false;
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
      emulator.setProfile(key,view);
      renderOverview();
      renderWrite();
      renderRows();
      $("profile-content").hidden = false;
      message(compareError);
    } catch (e) {
      if (token !== revision) return;
      view = null; dirty = true;
      emulator.setProfile("",null);
      message("Couldn't read this current profile. " + e);
    }
  }
  function pairs(items) {
    return items.map(([k,v]) => '<div><dt>' + esc(k) + '</dt><dd>' + esc(v) + '</dd></div>').join("");
  }
  function targetId(t) { return JSON.stringify([t.root,t.id,t.serial]); }
  function selectedCard(id) { return targets.length === 1 ? targets[0] : targets.find(t => targetId(t) === id); }
  function writeScope(target) { return JSON.stringify([key,view?.digest,view?.card_source,target && targetId(target)]); }

  function updateCardPicker(select, id, placeholder) {
    select.replaceChildren();
    if (targets.length !== 1) select.add(new Option(placeholder,""));
    for (const t of targets) select.add(new Option(t.label + " · " + t.root,targetId(t)));
    select.value = targets.length === 1 ? targetId(targets[0]) : id;
  }

  async function pollTargets() {
    if (active !== "profiles" || !invoke || checking || writing || saving) return;
    if (api.busy()) { renderWrite(); return; }
    checking = true;
    try {
      const next = await invoke("profile_write_targets");
      if (!checked || targetError || JSON.stringify(next) !== JSON.stringify(targets)) {
        targets = next;
        if (!targets.some(t => targetId(t) === picked)) picked = "";
        if (!targets.some(t => targetId(t) === sourcePicked)) sourcePicked = "";
        updateCardPicker($("profile-target"),picked,targets.length ? "Choose a card" : "No card detected");
        updateCardPicker($("profile-source"),sourcePicked,"选择来源卡");
      }
      targetError = "";
    } catch (e) {
      targets = []; picked = ""; sourcePicked = ""; targetError = String(e);
      $("profile-target").replaceChildren(new Option("Card list unavailable",""));
      $("profile-source").replaceChildren();
    } finally {
      checking = false; checked = true; renderWrite();
    }
  }

  function renderSave(busy) {
    const card = selectedCard(sourcePicked);
    if (saveResult && card && saveResult.card !== targetId(card)) saveResult = null;
    $("profile-source-picker").hidden = targets.length < 2;
    $("profile-source").disabled = busy || saving;
    $("profile-save").disabled = !card || busy || saving;
    const status = saving ? "正在读取并校验卡中的配置文件…" : saveResult?.message ||
      (busy ? "当前任务完成后即可保存配置。" : targetError ? "无法读取存储卡列表。" + targetError :
      !checked ? "正在检测存储卡…" : !targets.length ? "请插入存有相机配置的存储卡。" :
      !card ? "请选择要读取的存储卡。" : "来源卡：" + card.label + " · " + card.root);
    if ($("profile-save-status").textContent !== status) $("profile-save-status").textContent = status;
  }

  async function saveProfiles() {
    const card = selectedCard(sourcePicked);
    if (!card || saving || api.busy()) return;
    saving = true;
    saveResult = null;
    api.profileWriting(true,"Saving camera profiles to this computer");
    renderWrite();
    try {
      const camera = api.cameraOnCard(card);
      const result = await invoke("save_card_profiles", {
        card: {root:card.root,id:card.id,serial:card.serial ?? null},
        camera: camera?.model || null, cameraSerial: camera?.serial || camera?.internal_serial || null
      });
      let message = "这张卡上未找到支持的相机配置文件。";
      if (result.keys.length) {
        const same = result.keys.length - result.updated;
        const counts = [];
        if (result.updated) counts.push("已保存 " + fmt(result.updated) + " 个配置文件");
        if (same) counts.push(fmt(same) + " 个配置与本地相同，已跳过");
        message = counts.join("，") + "。保存位置：" + result.directory;
        if (result.error) message += "。保存中断：" + result.error;
        if (result.updated || !view || key !== result.keys[0]) await refresh(true, result.keys[0]);
      }
      saveResult = {card:targetId(card), message};
    } catch (e) {
      saveResult = {card:targetId(card), message:"保存配置失败。" + e};
    } finally {
      saving = false; api.profileWriting(false); renderWrite(); pollTargets();
    }
  }

  function renderWrite() {
    const target = selectedCard(picked), busy = api.busy();
    renderSave(busy);
    emulator.setTargets(targets,busy);
    if (writeResult?.scope !== writeScope(target)) writeResult = null;
    const conflict = !!writeResult?.existing;
    $("profile-target").disabled = writing || targets.length < 2;
    $("profile-write").disabled = busy || writing || conflict || !target || !view?.card_source || !!view?.edited_copy;
    $("profile-conflict").hidden = !conflict || writing;
    $("profile-replace").disabled = busy;
    $("profile-destination").textContent = target && view?.card_source ? api.importedPath(target.root,view.card_source) : "";
    const status = writing ? "Writing and verifying the profile…" : writeResult?.message || (
      !view ? "" : view.edited_copy ? "Open this saved copy in Emulator → Changes to write it to a card." : !view.card_source ? "Import the original card to record the destination for this version."
      : busy ? "Waiting for the current job to finish." : targetError ? "Couldn't list cards. " + targetError
      : !checked ? "Checking card readers…" : !targets.length ? "Insert a camera card to write this profile."
      : !target ? "Choose which card to write to." : "");
    if ($("profile-write-status").textContent !== status) $("profile-write-status").textContent = status;
  }

  async function writeProfile(replacing) {
    const card = selectedCard(picked), scope = writeScope(card);
    if (!view?.card_source || view.edited_copy || !card || writing || api.busy()) return;
    const replace = replacing && writeResult?.scope === scope ? writeResult.existing : null;
    if (replacing && !replace) return;
    const selection = { key, digest:view.digest, source:view.card_source, replace };
    const target = {root:card.root,id:card.id,serial:card.serial ?? null};
    writing = true; writeResult = null;
    api.profileWriting(true); renderWrite();
    try {
      const result = await invoke("write_current_profile",{selection,target});
      if (result.status === "conflict") {
        writeResult = {scope, existing:result.existing, message:"A different file is already on the card at " + result.path +
          " (" + fmt(result.existing.bytes) + " bytes, xxHash64 " + result.existing.xxh64 + ")."};
      } else {
        writeResult = {scope, message:(result.status === "identical" ? "Already identical. " : "Written. ") +
          "Verified " + fmt(result.check.bytes) + " bytes on the card · xxHash64 " + result.check.xxh64};
      }
    } catch (e) { writeResult = {scope,message:"Couldn't write this profile. " + e}; }
    finally {
      writing = false; api.profileWriting(false); renderWrite(); pollTargets();
    }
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
    const guide = source.match(/https:\/\/helpguide\.sony\.net\/ilc\/2620\/v1\/en\/contents\/[a-zA-Z0-9_]+\.html$/);
    if (guide) return esc(source.slice(0, guide.index)) +
      '<a href="' + esc(guide[0]) + '" target="_blank" rel="noopener noreferrer">Sony α7R VI Help Guide</a>';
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
    const paths = [["On card",view.card_source || "Original card path unavailable"],["Current on this computer",view.path]];
    const backup = backupPath(view.digest);
    if (backup) paths.push(["NAS backup",backup]);
    if (view.digest) paths.push(["SHA-256",view.digest]);
    if (view.layout) paths.push(["Layout fingerprint",view.layout],["Local mapping",view.mapping_path]);
    const highlights = entries => entries.map(h => h.fields.map(([name,value]) =>
      '<div class="prof-highlight"><h5>' + esc(name) + '</h5><div class="prof-value">' + esc(value) + '</div></div>').join("")).join("");
    const grid = entries => '<div class="prof-highlights">' + highlights(entries) + '</div>';
    const saved = view.memory_highlights || [];
    const savedNames = new Set(saved.flatMap(entry => entry.fields.map(([name]) => name)));
    const matches = new Map();
    if (view.section && !raw && view.memory_observation?.registered !== false) {
      for (const row of view.rows) {
        if (row.status !== "global_match") continue;
        const name = row.fields[0]?.[0];
        if (name && !savedNames.has(name)) matches.set(name,row);
      }
    }
    const observation = view.memory_observation;
    const registration = observation ? '<p>' + (observation.registered ?
      (observation.selectable === false ? "Registered · selection disabled" : "Registered") : "Unregistered") + '</p>' : '';
    const memory = saved.length || matches.size || observation
      ? '<section><h4>' + esc(view.sections[view.section].name) + '</h4>' + registration + grid(saved) +
        (matches.size ? '<details><summary>Settings matching global encodings (' + fmt(matches.size) +
          ')</summary>' + grid([...matches.values()]) + '</details>' : '') + '</section>' : '';
    const main = view.highlights.slice(0,8), more = view.highlights.slice(8);
    const global = !main.length ? '' : view.section
      ? '<details><summary>Global settings</summary>' + grid(view.highlights) + '</details>'
      : '<section><h4>Global settings</h4>' + grid(main) +
        (more.length ? '<details><summary>' + fmt(more.length) + ' more global settings</summary>' + grid(more) + '</details>' : '') + '</section>';
    $("profile-overview").innerHTML = '<div class="muted">' + esc(p.kind) + '</div><h3>' + esc(p.model || baseName(p.source)) +
      '</h3><dl class="prof-facts">' + pairs(facts) + '</dl>' +
      memory + global +
      '<details><summary>File locations and identification</summary><dl class="prof-paths">' + pairs(paths) + '</dl>' +
      (view.reference_license ? '<details><summary>Camset mapping license</summary><pre class="prof-hex">' + esc(view.reference_license) + '</pre></details>' : '') + '</details>' +
      (view.notice ? '<p class="health-note">' + esc(view.notice) + '</p>' : '');
    $("profile-section-label").hidden = raw;
    $("profile-raw-label").hidden = !raw;
    $("profile-status").disabled = raw;
    const summary = view.memory_summary;
    $("profile-vary-label").hidden = $("profile-memory-summary").hidden = !summary;
    if (!summary) $("profile-vary").checked = false;
    $("profile-memory-summary").textContent = summary ? fmt(summary.records) + " distinct records across " +
      fmt(summary.sections) + " memory sections. " + fmt(summary.varying) + (summary.varying === 1 ? " differs" : " differ") + " in value or presence." : "";
    $("profile-compare-box").hidden = raw || files.length < 2;
    $("profile-compare").innerHTML = '<option value="">All entries in this file</option>' + files.filter(f => f.key !== key)
      .map(f => '<option value="' + esc(f.key) + '">' + esc(f.key) + '</option>').join("");
    $("profile-compare").value = before;
    const changes = difference ? difference.counts.reduce((n,v) => n+v,0) : 0;
    $("profile-compare-note").textContent = raw ? "" : difference ?
      fmt(changes) + (changes === 1 ? " record differs" : " records differ") + " across all sections. The table shows the selected section’s changes." :
      "Choose another cached profile to compare its settings with this file.";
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
  function matchesSearch(row, query) {
    if (!query) return true;
    return [row.id,row.id.replace(/^0x0+/,"0x"),row.preview,row.raw,...row.fields.flat()].some(s => String(s).toLowerCase().includes(query));
  }
  function renderRows() {
    if (!view) return;
    const status = $("profile-status").value, query = $("profile-search").value.trim().toLowerCase();
    const varying = $("profile-vary").checked;
    const counts = Object.fromEntries([...Object.keys(labels), "known", "conflict"].map(k => [k,0]));
    const filtered = [];
    view.rows.forEach((r,i) => {
      if (difference && !Object.hasOwn(difference.previous,r.offset)) return;
      if (varying && !r.memory_values?.length) return;
      if (!matchesSearch(r,query)) return;
      const statuses = new Set([r.status, ...(r.field_statuses || [])]);
      if (r.conflict) statuses.add("conflict");
      if (statuses.has("documented") || statuses.has("confirmed")) statuses.add("known");
      for (const level of statuses) counts[level]++;
      if (status === "all" || statuses.has(status)) filtered.push(i);
    });
    for (const [option,label] of statusOptions) {
      const count = counts[option.value];
      option.textContent = !view.raw_pages && count !== undefined ? label + " (" + fmt(count) + ")" : label;
    }
    $("profile-raw-count").hidden = !view.raw_pages;
    $("profile-raw-count").textContent = view.raw_pages ? "Raw page " + fmt(view.section+1) + " of " + fmt(view.raw_pages) : "";
    page = Math.max(0,Math.min(page,Math.ceil(filtered.length/perPage)-1));
    const start = page*perPage, end = Math.min(start+perPage,filtered.length);
    $("profile-rows").innerHTML = filtered.slice(start,end).map(i => {
      const r=view.rows[i], first=r.fields[0];
      const name=first ? first[0] + (r.fields.length>1 ? " (+" + (r.fields.length-1) + ")" : "") : view.raw_pages ? "Raw bytes" : "Unmapped record";
      const value=first ? first[1].split("\n")[0] : r.preview || r.raw.slice(0,16);
      const id = first ? "" : ' <code>' + esc(r.id) + '</code>';
      const pending = r.status === "candidate" ? ' <small class="muted">' + labels.candidate + '</small>' : "";
      return '<details class="prof-row" data-row="' + i + '"><summary><strong>' + esc(name) + id +
        '</strong><span>' + esc(value) + pending + '</span></summary><div class="prof-row-body"></div></details>';
    }).join("") || '<p class="muted">No entries match these filters in this section.</p>';
    document.querySelectorAll("#profile-rows .prof-row").forEach(el => el.addEventListener("toggle", () => {
      if (el.open && !el.lastElementChild.hasChildNodes()) renderEntry(el.lastElementChild,view.rows[Number(el.dataset.row)]);
    }));
    $("profile-range").textContent = filtered.length ? fmt(start+1) + "–" + fmt(end) + " of " + fmt(filtered.length) : "0 entries";
    $("profile-prev").disabled = !start;
    $("profile-next").disabled = end>=filtered.length;
  }
  function renderEntry(container,row) {
    const meta = row.id + " · Offset 0x" + row.offset.toString(16).toUpperCase() + " · " + row.count + " × " + row.size + " bytes";
    const bound = { key, digest:view.digest, section:view.section, offset:row.offset };
    const data = row.fields.map(([name,value], i) => {
      const status = row.field_statuses?.[i];
      const hint = status && status !== "confirmed" && status !== row.status ? ' <small class="muted">' + esc(labels[status]) + '</small>' : '';
      return '<div><b>' + esc(name) + '</b><div class="prof-value">' + esc(value) + hint + '</div></div>';
    }).join("");
    const reference = row.reference_id ? ' · α1 II record ' + esc(row.reference_id) : '';
    const mapping = view.raw_pages ? "" : '<p class="prof-meta">' + esc(labels[row.status]) +
      (row.source ? ' · ' + sourceText(row.source) : '') + reference + '</p>';
    const canConfirm = !view.raw_pages && (["unknown","candidate","inferred","profile_inference","global_match","reference","linked"].includes(row.status) || row.source === "Local mapping");
    const memory = row.memory_values?.length ? '<details open><summary>Values across memory sections</summary><dl class="prof-paths">' +
      pairs(row.memory_values.map(v => [v.sections.map(i => view.sections[i].name).join(", "), v.raw || "(empty)"])) + '</dl></details>' : '';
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
    container.innerHTML = data + (row.conflict ? '<p class="health-note">' + esc(row.conflict) + '</p>' : '') + memory + previous +
      '<details' + (view.raw_pages || row.status === "unknown" ? ' open' : '') + '><summary>Raw bytes</summary><pre class="prof-hex">' + esc(bytes.join(" ")) + '</pre></details>' +
      '<details><summary>Technical details</summary><p class="prof-meta">' + esc(meta) + '</p>' + mapping + interpreted + '</details>' +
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

  $("profile-refresh").addEventListener("click",() => { refresh(true); pollTargets(); });
  $("profile-save").addEventListener("click",saveProfiles);
  $("profile-source").addEventListener("change",e => { sourcePicked=e.target.value; saveResult=null; renderSave(api.busy()); });
  $("profile-target").addEventListener("change",e => { picked=e.target.value; renderWrite(); });
  $("profile-write").addEventListener("click",() => writeProfile(false));
  $("profile-replace").addEventListener("click",() => writeProfile(true));
  $("profile-keep").addEventListener("click",() => {
    writeResult={scope:writeScope(selectedCard(picked)),message:"Kept the file on the card."}; renderWrite();
  });
  $("profile-files").addEventListener("change",e => load(e.target.value,0));
  $("profile-compare").addEventListener("change",e => { before=e.target.value; load(key,view.section); });
  $("profile-section").addEventListener("change",e => load(key,Number(e.target.value)));
  $("profile-raw-page").addEventListener("change",e => { if (e.target.checkValidity() && e.target.value) load(key,Number(e.target.value)-1); });
  $("profile-status").addEventListener("change",() => { page=0; renderRows(); });
  $("profile-vary").addEventListener("change",() => {
    if ($("profile-vary").checked && view?.section === 0) { load(key,1); return; }
    page=0; renderRows();
  });
  $("profile-search").addEventListener("input",() => { page=0; renderRows(); });
  $("profile-prev").addEventListener("click",() => { page--; renderRows(); });
  $("profile-next").addEventListener("click",() => { page++; renderRows(); });
  activate(location.hash.slice(1));
  return { pollTargets, currentChanged() {
    dirty=true;
    if (active==="profiles") {
      if (document.querySelector(".prof-row[open] form")) message("A new profile was cached. Refresh to inspect it.");
      else refresh(true);
    }
  }};
};
