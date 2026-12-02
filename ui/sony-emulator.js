window.mountProfileEmulator = function (api) {
  "use strict";
  const { invoke, esc } = api,
    $ = (id) => document.getElementById(id);
  let owner = null,
    original = null,
    base = null,
    menu = null,
    controls = new Map(),
    versions = [];
  let active = false,
    diff = false,
    loading = false,
    saving = false,
    modelError = "",
    notice = "",
    loadId = 0,
    previewId = 0;
  const drafts = new Map();
  let draft = null,
    cards = [],
    cardKey = "",
    busy = false,
    preparing = false,
    writing = false,
    ticket = null,
    cardGeneration = 0,
    keyArmed = false,
    writeMessage = "";
  const idOf = (t) => JSON.stringify([t.root, t.id, t.serial ?? null]);
  const actualCard = () => cards.find((t) => idOf(t) === cardKey);
  const chosenVersion = () => versions.find((v) => v.id === base?.version);
  const screen = window.mountSonyScreen($("emu-screen"), {
    esc,
    menu: () => menu,
    controls: () => Array.from(controls.values()),
    control: (name) => controls.get(name),
    value: (name) =>
      draft?.edits.get(name) ?? draft?.changes.find((c) => c.name === name)?.after ?? controls.get(name)?.value,
    set: edit,
    languageChanged: renderDiff
  });

  function tabs(ids, index) {
    ids.forEach((id, i) => {
      const tab = $(id),
        selected = i === index;
      tab.setAttribute("aria-selected", String(selected));
      tab.tabIndex = selected ? 0 : -1;
      $(tab.getAttribute("aria-controls")).hidden = !selected;
    });
  }
  function wireTabs(ids, change) {
    ids.forEach((id, i) => {
      $(id).addEventListener("click", () => change(i));
      $(id).addEventListener("keydown", (e) => {
        const next = { ArrowRight: 1 - i, ArrowLeft: 1 - i, Home: 0, End: 1 }[e.key];
        if (next === undefined) return;
        e.preventDefault();
        $(ids[next]).focus();
        change(next);
      });
    });
  }
  wireTabs(["profile-details-tab", "emulator-tab"], (i) => {
    active = i === 1;
    tabs(["profile-details-tab", "emulator-tab"], i);
    if (active && !loading && !menu) {
      if (base) load();
      else browse();
    }
    if (!active) cancelWrite();
  });
  function showDiff(flag) {
    diff = flag;
    tabs(["emu-menu-tab", "emu-diff-tab"], flag ? 1 : 0);
    if (!flag) cancelWrite();
    renderDiff();
  }
  wireTabs(["emu-menu-tab", "emu-diff-tab"], (i) => showDiff(i === 1));

  function cancelWrite() {
    cardGeneration++;
    ticket = null;
    keyArmed = false;
    preparing = false;
    writeMessage = "";
    renderCard();
  }
  function renderVersions() {
    const select = $("emu-version");
    select.replaceChildren();
    if (original) select.add(new Option("Camera original · " + api.baseName(original.key), ""));
    for (const v of versions) select.add(new Option(v.label + " · " + api.baseName(v.key), v.id));
    if (!select.options.length) select.add(new Option("Menu reference", ""));
    select.value = base?.version || "";
    select.disabled = loading || saving || select.options.length < 2;
  }
  function selectBase(next) {
    cancelWrite();
    base = next;
    menu = null;
    controls.clear();
    modelError = "";
    notice = "";
    loading = false;
    ++loadId;
    ++previewId;
    const key = base && JSON.stringify(base);
    if (key && !drafts.has(key))
      drafts.set(key, { edits: new Map(), changes: [], error: "", pending: false, label: "", saveId: null });
    draft = key ? drafts.get(key) : null;
    if (draft) draft.pending = false;
    $("emu-label").value = draft?.label || "";
    renderVersions();
    renderDiff();
    if (active) screen.reset();
    if (active && base) load();
  }
  function setProfile(key, view) {
    const identity = view && JSON.stringify([key, view.digest]);
    if (identity === owner?.identity) return;
    if (!view) {
      if (owner || !base) {
        owner = null;
        original = null;
        versions = [];
        selectBase(null);
        if (active) browse();
      }
      return;
    }
    const saved = view.edited_copy;
    owner = { key: saved?.key || key, identity };
    original = saved ? null : { key, version: null, digest: view.digest };
    versions = saved ? [saved] : [];
    selectBase(saved ? { key: saved.key, version: saved.id, digest: saved.digest } : original);
  }
  $("emu-version").addEventListener("change", (e) => {
    const saved = versions.find((v) => v.id === e.target.value);
    selectBase(saved ? { key: saved.key, version: saved.id, digest: saved.digest } : original);
  });
  async function browse() {
    const sequence = ++loadId;
    loading = true;
    renderVersions();
    try {
      const saved = await invoke("saved_profile_edits");
      if (sequence !== loadId) return;
      versions = saved;
      if (saved.length) {
        const v = saved[0];
        selectBase({ key: v.key, version: v.id, digest: v.digest });
        return;
      }
      notice = "Import an α7R VI profile to edit settings.";
      screen.reset();
    } catch (e) {
      if (sequence === loadId) {
        modelError = String(e);
        screen.reset();
      }
    } finally {
      if (sequence === loadId) {
        loading = false;
        renderVersions();
        renderDiff();
      }
    }
  }
  async function load() {
    const sequence = ++loadId;
    loading = true;
    renderVersions();
    renderDiff();
    try {
      const data = await invoke("open_profile_emulator", { base });
      if (sequence !== loadId) return;
      menu = data;
      versions = data.versions || [];
      controls = new Map(data.controls.map((c) => [c.name, c]));
      modelError = "";
      screen.reset();
      if (draft.edits.size) await preview();
    } catch (e) {
      if (sequence !== loadId) return;
      modelError = String(e);
      menu = null;
      screen.reset();
      try {
        const saved = await invoke("saved_profile_edits");
        if (sequence === loadId) versions = saved;
      } catch {
        /* Keep the profile read error visible. */
      }
    } finally {
      if (sequence === loadId) {
        loading = false;
        renderVersions();
        renderDiff();
      }
    }
  }
  function edit(name, value) {
    const c = controls.get(name);
    if (!draft || !c || loading || saving || writing) return false;
    if (
      c.text_limit &&
      (value.length > c.text_limit ||
        /[^ -~]/.test(value) ||
        (name === "Still photo filename prefix" && !/^[A-Z0-9][A-Z0-9_]{2}$/.test(value)))
    ) {
      notice = "Use the characters and length accepted by this camera setting.";
      renderDiff();
      return false;
    }
    if (value === c.value) draft.edits.delete(name);
    else draft.edits.set(name, value);
    draft.saveId = null;
    notice = "";
    cancelWrite();
    preview();
    return true;
  }
  const edits = () => Array.from(draft.edits, ([name, value]) => ({ name, value }));
  async function preview() {
    const sequence = ++previewId,
      session = draft;
    session.error = "";
    session.changes = [];
    session.pending = !!session.edits.size;
    renderDiff();
    if (!session.pending) return;
    try {
      const result = await invoke("preview_profile_edits", { base, edits: edits() });
      if (sequence === previewId) session.changes = result;
    } catch (e) {
      if (sequence === previewId) session.error = String(e);
    } finally {
      if (sequence === previewId) {
        session.pending = false;
        renderDiff();
        screen.render();
      }
    }
  }
  function renderDiff() {
    const requested = !!draft?.edits.size,
      saved = chosenVersion();
    const proposed = Array.from(draft?.edits || [], ([name, after]) => ({
      name,
      before: controls.get(name)?.value || "",
      after
    }));
    const changes = requested ? (draft.changes.length ? draft.changes : proposed) : saved?.changes || [];
    $("emu-count").textContent = String(changes.length);
    $("emu-diff-title").textContent = requested
      ? "Changes to this profile"
      : saved
        ? saved.label
        : "Changes to this profile";
    $("emu-state").textContent =
      modelError ||
      draft?.error ||
      (loading ? "Opening camera profile…" : draft?.pending ? "Checking changes…" : notice || menu?.mapping_notice || "");
    $("emu-save-box").hidden = !!saved && !requested;
    $("emu-save").disabled =
      !menu || saving || loading || !requested || !!draft?.error || !!draft?.pending || !draft?.changes.length;
    $("emu-label").disabled = saving;
    $("emu-file").hidden = !saved || !menu?.path;
    $("emu-file-path").textContent = saved ? menu?.path || "" : "";
    $("emu-diff").innerHTML = changes.length
      ? '<table class="emu-diff-table"><thead><tr><th>Setting</th><th>Before</th><th>After</th><th></th></tr></thead><tbody>' +
        changes
          .map(
            (c) =>
              "<tr><td>" +
              esc(screen.controlName(c.name)) +
              "</td><td><del>" +
              esc(screen.settingValue(c.name, c.before || "—")) +
              "</del></td><td><ins>" +
              esc(screen.settingValue(c.name, c.after || "—")) +
              "</ins></td><td>" +
              (requested && draft.edits.has(c.name)
                ? '<button type="button" class="btn-quiet" data-undo="' +
                  esc(c.name) +
                  '"' +
                  (saving ? " disabled" : "") +
                  ">Undo</button>"
                : requested
                  ? "<small>Linked</small>"
                  : "") +
              "</td></tr>"
          )
          .join("") +
        "</tbody></table>"
      : '<p class="muted">No changes in this session.</p>';
    renderCard();
  }
  $("emu-diff").addEventListener("click", (e) => {
    const name = e.target.closest("[data-undo]")?.dataset.undo;
    if (!name || saving) return;
    draft.edits.delete(name);
    draft.saveId = null;
    notice = "";
    preview();
    screen.render();
  });
  $("emu-label").addEventListener("input", (e) => {
    if (draft) {
      draft.label = e.target.value;
      draft.saveId = null;
    }
  });
  $("emu-save").addEventListener("click", async () => {
    if ($("emu-save").disabled || saving) return;
    const session = draft,
      sequence = loadId,
      ref = base;
    saving = true;
    session.saveId ||= crypto.randomUUID();
    renderDiff();
    renderVersions();
    try {
      const v = await invoke("save_profile_edits", {
        base: ref,
        edits: edits(),
        label: session.label,
        id: session.saveId
      });
      drafts.delete(JSON.stringify(ref));
      if (sequence !== loadId) return;
      versions = [v, ...versions.filter((old) => old.id !== v.id)];
      selectBase({ key: ref.key, version: v.id, digest: v.digest });
      notice = "Saved a separate copy · " + v.label;
    } catch (e) {
      if (sequence === loadId) notice = String(e);
    } finally {
      saving = false;
      renderVersions();
      renderDiff();
    }
  });

  function renderCard() {
    const visible = !!base?.version && !!menu && !draft?.edits.size;
    $("emu-write-box").hidden = !visible;
    $("emu-card").disabled = writing || cards.length < 2;
    $("emu-prepare").disabled = !visible || busy || preparing || writing || !!ticket || !actualCard();
    $("emu-write-confirm").hidden = !ticket || !visible;
    $("emu-write").disabled = writing || busy;
    $("emu-write-path").textContent = ticket?.path || "";
    $("emu-write-status").textContent =
      writeMessage || (visible && !cards.length ? "Insert a camera card to write this copy." : "");
  }
  function setTargets(next, isBusy) {
    const oldKey = cardKey;
    if (JSON.stringify(cards) !== JSON.stringify(next)) {
      cards = next;
      if (cards.length === 1) cardKey = idOf(cards[0]);
      else if (!cards.some((c) => idOf(c) === cardKey)) cardKey = "";
      const select = $("emu-card");
      select.replaceChildren();
      if (cards.length !== 1) select.add(new Option(cards.length ? "Choose a card" : "No card detected", ""));
      for (const c of cards) select.add(new Option(c.label + " · " + c.root, idOf(c)));
      select.value = cardKey;
    }
    if (oldKey !== cardKey || (isBusy && !busy && !writing)) cancelWrite();
    busy = isBusy;
    renderCard();
  }
  $("emu-card").addEventListener("change", (e) => {
    cardKey = e.target.value;
    cancelWrite();
  });
  $("emu-cancel-write").addEventListener("click", cancelWrite);
  $("emu-prepare").addEventListener("click", async () => {
    if ($("emu-prepare").disabled || !actualCard()) return;
    const sequence = ++cardGeneration,
      c = actualCard();
    preparing = true;
    writeMessage = "Checking available card slots…";
    renderCard();
    try {
      const result = await invoke("prepare_edited_profile_write", {
        base,
        target: { root: c.root, id: c.id, serial: c.serial ?? null }
      });
      if (sequence !== cardGeneration) return;
      ticket = result;
      writeMessage = "Double-click to write, or activate the confirmation twice with the keyboard.";
    } catch (e) {
      if (sequence === cardGeneration) writeMessage = String(e);
    } finally {
      if (sequence === cardGeneration) {
        preparing = false;
        renderCard();
      }
    }
  });
  async function write() {
    if (!ticket || writing || busy || !active || !diff || draft?.edits.size) return;
    const sequence = cardGeneration,
      token = ticket.token;
    ticket = null;
    keyArmed = false;
    writing = true;
    writeMessage = "Writing and verifying the card…";
    api.profileWriting(true);
    renderCard();
    try {
      const result = await invoke("write_edited_profile", { token });
      if (sequence === cardGeneration)
        writeMessage =
          (result.status === "identical" ? "Already on card · " : "Verified on card · ") + result.path;
    } catch (e) {
      if (sequence === cardGeneration) writeMessage = String(e);
    } finally {
      writing = false;
      api.profileWriting(false);
      busy = api.busy();
      renderCard();
    }
  }
  $("emu-write").addEventListener("dblclick", write);
  $("emu-write").addEventListener("keydown", (e) => {
    if (e.repeat && ["Enter", " "].includes(e.key)) e.preventDefault();
  });
  $("emu-write").addEventListener("click", (e) => {
    if (e.detail !== 0 || !ticket) return;
    if (keyArmed) write();
    else {
      keyArmed = true;
      writeMessage = "Activate again to confirm this card write.";
      renderCard();
    }
  });
  $("emu-write").addEventListener("blur", () => {
    keyArmed = false;
  });
  return { setProfile, setTargets, leave: cancelWrite };
};
