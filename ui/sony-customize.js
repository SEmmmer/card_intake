/* Physical controls and Fn positions on the ILCE-7RM6. Record IDs below are
   read-only links to the profile decoder. An unknown assignment leaves its slot open. */
window.sonyCustomize = (() => {
  "use strict";
  const banks = {
    still:    { name: ["Still function menu", "照片功能菜单"], record: 0x045A, field: "Still", label: "照片" },
    movie:    { name: ["Movie function menu", "视频功能菜单"], record: 0x0466, field: "Movie", label: "视频" },
    playback: { name: ["Playback function menu", "播放功能菜单"], record: 0x13C3, field: "Playback", label: "播放" }
  };
  // Coordinates locate physical keys on the app's rear, top and lens diagrams.
  // The three ID columns correspond to still, movie and playback assignments.
  const rear1 = [
    ["AEL Button", "AEL按钮", 89, 23, 0x0431, 0x044B, 0x0456],
    ["AF-ON Button", "AF-ON按钮", 75, 26, 0x0432, 0x044C, null],
    ["Custom Button 1", "C1 自定义按钮", 60, 24, 0x0424, 0x043E, 0x044F],
    ["Custom Button 3", "C3 自定义按钮", 11, 25, 0x0426, 0x0440, 0x0451],
    ["Custom Button 4", "C4 自定义按钮", 88, 87, 0x0427, 0x0441, 0x0452]
  ];
  const rear2 = [
    ["Multi-selector center", "多选择器中央按钮", 75, 42, 0x042C, 0x0446],
    ["Center Button", "中央按钮功能", 79, 69, 0x042D, 0x0447],
    ["Left Button", "左按钮功能", 69, 69, 0x042E, 0x0448],
    ["Right Button", "右按钮功能", 89, 69, 0x042F, 0x0449],
    ["Down Button", "下按钮", 79, 83, 0x0430, 0x044A]
  ];
  const playbackFn = ["Fn Button", "Fn按钮功能", 78, 51, null, null, 0x0459];
  const top = [
    ["MOVIE Button", "MOVIE按钮", 81, 30, 0x0433, 0x044D, 0x0457],
    ["Custom Button 2", "C2 自定义按钮", 62, 34, 0x0425, 0x043F, 0x0450],
    ["Illumination Button", "照明按钮", 72, 50, null, null, null]
  ];
  const lens = [["Focus Hold Button", "对焦保持按钮", 48, 49, 0x0434, 0x044E]];
  const wheels = [
    ["Front dial", "前转盘", 81, 25, 0x041C, 0x0436],
    ["Rear Dial L", "后转盘 L", 57, 52, 0x041E, 0x0438],
    ["Rear Dial R", "后转盘 R", 84, 56, 0x0420, 0x043A],
    ["Control Wheel", "控制拨轮", 75, 82, 0x0422, 0x043C]
  ];

  function observation(record, field) {
    if (!field) return { assignment:true };
    const [alias, raw] = field;
    const suffix = " (α1 II reference)";
    const crossBody = raw.endsWith(suffix);
    return {
      assignment:true, alias, reading: crossBody ? raw.slice(0, -suffix.length) : raw,
      origin: crossBody ? "reference" : record.origin, recordId: record.id
    };
  }
  function fnBank(bank, readings, stillSlots) {
    const spec = banks[bank];
    const record = readings.get(spec.record)?.[0];
    const slots = Array.from({ length: 12 }, (_, i) => {
      const col = i % 6 + 1;
      const en = "Fn Menu (" + spec.field + "): " + (i < 6 ? "Upper " : "Lower ") + col;
      const zh = spec.label + " Fn · " + (i < 6 ? "上排 " : "下排 ") + col;
      // Unknown codes can produce sparse fields, so place by the decoded slot name.
      const field = record?.fields.find(([n]) => n === en || n === en + " · element " + (i + 1));
      const slot = { name:[en, zh], ...observation(record, field) };
      if (bank === "movie" && slot.reading === "Follow Fnct Menu") slot.follows = stillSlots[i];
      return slot;
    });
    return { bank, name:spec.name, children:slots };
  }
  function keySection(id, name, physical, column, readings) {
    return { id, name, children:physical.map(([en, zh, x, y, ...ids]) => {
      const record = readings.get(ids[column])?.[0];
      const slot = { name:[en, zh], point:[x, y], ...observation(record, record?.fields[0]) };
      if (slot.reading === "Follow Custom") {
        if (column === 1) {
          const still = readings.get(ids[0])?.[0];
          slot.follows = { name:["Still · " + en, "照片 · " + zh], ...observation(still, still?.fields[0]) };
        } else if (column === 2) slot.followShooting = true;
      }
      return slot;
    }) };
  }
  function dialSection(bank, readings) {
    const still = bank === "still";
    const entries = wheels.map(([en, zh, x, y, stillId, movieId]) => {
      const first = still ? stillId : movieId;
      // The movie template labels its two storage banks as M/other. Their exact
      // correspondence to this camera's flexible/auto modes is unverified.
      const labels = still ? [["M mode","M 模式"],["Other modes","其他模式"]]
        : [["Movie assignment 1","视频分配 1"],["Movie assignment 2","视频分配 2"]];
      const children = labels.map((name, i) => {
        const record = readings.get(first + i)?.[0];
        return { name, ...observation(record, record?.fields[0]) };
      });
      return { name:[en, zh], point:[x, y], children };
    });
    const flag = readings.get(still ? 0x0E63 : 0x0E64)?.[0];
    const name = still ? ["Separate M mode and other modes", "将 M 模式和其他模式分开"]
      : ["Separate flexible exposure and intelligent auto", "将灵活曝光模式和智能自动模式分开"];
    entries.push({ name, ...observation(flag, flag?.fields[0]) });
    return { id:"dials", name:["Dial / wheel","转盘/拨轮"], children:entries };
  }
  function sections(kind, readings) {
    if (kind === "fn-shoot") {
      const still = fnBank("still", readings);
      return [still, fnBank("movie", readings, still.children)];
    }
    if (kind === "fn-play") return [fnBank("playback", readings)];
    const play = kind === "playback";
    const column = { still:0, movie:1, playback:2 }[kind];
    const groups = play
      ? [keySection("rear", ["Rear","后侧"], [...rear1, playbackFn], column, readings)]
      : [keySection("rear1", ["Rear 1","后侧1"], rear1, column, readings),
         keySection("rear2", ["Rear 2","后侧2"], rear2, column, readings)];
    groups.push(keySection("top", ["Top","上侧"], top, column, readings));
    if (!play) {
      groups.push(keySection("lens", ["Lens","镜头"], lens, column, readings), dialSection(kind, readings));
    }
    // The α1 II template has a C5. The α7R VI documents C1–C4 and a separate light button.
    const c5 = readings.get([0x0428, 0x0442, 0x0453][column])?.[0];
    if (c5) groups.push({ id:"unplaced", name:["Unplaced reference","未归位的参考记录"],
      children:[{ name:["C5 on reference body","参考机型的 C5"], ...observation(c5, c5.fields[0]) }] });
    return groups;
  }

  function render(node, pages, api) {
    const { esc, title, l, assignment, row } = api;
    const entries = [];
    const buttons = (slots, format) => slots.map((slot, i) => {
      const index = entries.push(slot) - 1;
      return format(slot, i, index);
    }).join("");
    let html;
    let pageNumber;
    if (pages[0].bank) {
      html = '<div class="custom-fn">' + pages.map(page =>
        '<section aria-label="' + esc(title(page.name)) + '"><h4>' + esc(title(page.name)) + '</h4>' +
        '<div class="custom-fn-grid">' + buttons(page.children, (slot, i, index) => {
          const value = assignment(slot);
          return '<button type="button" class="custom-fn-slot" data-area="entry" data-index="' + index +
            '" aria-label="' + esc(title(slot.name) + " · " + value + (slot.follows ? l(" · follows still", " · 沿用照片") : "")) + '"><small>' +
            l(i < 6 ? "Upper " : "Lower ", i < 6 ? "上" : "下") + (i % 6 + 1) +
            (slot.follows ? l(" · Still", " · 沿用照片") : slot.origin === "reference" ? l(" · Ref.", " · 参考") : "") +
            '</small><strong>' + esc(value) + '</strong></button>';
        }) + '</div></section>').join("") + '</div>';
    } else {
      const parts = pages.filter(p => p.id !== "unplaced");
      const page = parts.find(p => p.id === (node.selectedSection || node.startSection)) || parts[0];
      pageNumber = (parts.indexOf(page) + 1) + " / " + parts.length;
      const pageButtons = parts.map((p, i) => '<button type="button" data-area="keypage" data-index="' + i +
        '" aria-pressed="' + (p === page) + '">' + esc(title(p.name)) + '</button>').join("");
      const list = buttons(page.children, (slot, i, index) => {
        const keyName = title(slot.name);
        return '<button type="button" class="custom-key-row" data-area="entry" data-index="' + index + '">' +
          (slot.point ? '<i>' + (i + 1) + '</i>' : '') + '<span>' + esc(keyName) +
          (slot.follows ? l(" · Still", " · 沿用照片") : slot.origin === "reference" ? l(" · Ref.", " · 参考") : "") +
          '</span><strong>' + esc(assignment(slot)) + '</strong></button>';
      });
      const view = page.id.startsWith("rear") ? "rear" : page.id;
      const spots = page.children.map((slot, i) => !slot.point ? "" :
        '<button type="button" class="custom-key-spot" data-area="keyspot" data-index="' + i +
        '" style="--x:' + slot.point[0] + '%;--y:' + slot.point[1] + '%" aria-label="' +
        esc(title(slot.name)) + '" title="' + esc(title(slot.name)) + '">' + (i + 1) + '</button>').join("");
      html = '<div class="custom-keys"><nav class="custom-key-pages" aria-label="' + l("Button location","按键部位") +
        '">' + pageButtons + '</nav><div class="custom-key-panel"><div class="custom-key-list" aria-label="' +
        esc(title(page.name)) + '">' + list + '</div><div class="custom-key-drawing ' + view + '" role="group" aria-label="' +
        esc(title(page.name) + l(" controls","键位示意")) + '"><i class="key-outline"></i><i class="key-screen"></i>' +
        '<i class="key-wheel"></i>' + spots + '</div></div>';
      const extra = pages.find(p => p.id === "unplaced");
      if (extra) html += '<details class="custom-unplaced"' + (node.unplacedOpen ? " open" : "") + '><summary>' +
        esc(title(extra.name)) + '</summary>' + buttons(extra.children, (slot, i, index) => row(slot, index, "entry")) + '</details>';
      html += '</div>';
    }
    return { html, entries, pageNumber };
  }
  return { sections, render };
})();

