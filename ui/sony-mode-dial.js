// The upper wheel turns past a fixed index on the left. Its position is local to the emulator.
window.mountSonyModeDial = function (api) {
  "use strict";
  const wheel = document.getElementById("emu-mode-wheel");
  const face = wheel.querySelector(".emu-wheel-face");
  const readout = document.getElementById("emu-dial-setting");
  const action = document.getElementById("emu-dial-action");
  const lower = document.querySelector(".emu-dial");
  const stops = ["AUTO", "P", "A", "S", "M", "1", "2", "menu"];
  const labels = {
    AUTO: ["Intelligent Auto", "智能自动"],
    P: ["Program Auto", "程序自动"],
    A: ["Aperture Priority", "光圈优先"],
    S: ["Shutter Priority", "快门优先"],
    M: ["Manual Exposure", "手动曝光"],
    menu: ["Select from menu", "从菜单选择"],
    flexible: ["Flexible Exposure", "灵活曝光"]
  };
  const memoryCodes = Array.from({ length: 10 }, (_, i) => "MR" + (i + 1));
  const menuSelection = { still: "A", movie: "A", sq: "A" };
  const step = 360 / stops.length;
  let position = "A",
    rotation = -stops.indexOf(position) * step,
    gesture = null,
    suppressClick = false;

  function code() {
    if (position === "menu") return menuSelection[api.medium()];
    return position === "1" || position === "2" ? "MR" + position : position;
  }
  function memory(slot = code()) {
    if (!memoryCodes.includes(slot)) return null;
    const kind = { still: "Still", movie: "Movie" }[api.medium()];
    const key = kind + " " + slot;
    const record = kind && api.menu()?.memories?.find((m) => m.name === key || m.name.startsWith(key + " · "));
    const title = kind ? (api.value(key + " title") ?? record?.name.slice(key.length + 3)) : "";
    return { slot, title: title || "", fields: record?.fields || [], matches: record?.matches || {},
      estimated_position: record?.estimated_position || false, observation:record?.observation ||
        (api.medium() === "sq" && api.menu()?.other_banks_unregistered ? { registered:false } : undefined),
      focus_area_limits:record?.focus_area_limits || [], menu_readings:record?.menu_readings || [] };
  }
  function name(value) {
    const mr = memory(value);
    if (mr) return mr.title ? mr.slot + " · " + mr.title : mr.slot;
    return api.l(...labels[value]);
  }
  function options() {
    const regular = stops.slice(0, 5);
    if (api.medium() === "movie") regular.push("flexible");
    return [...regular, ...memoryCodes];
  }
  function selectMenu(value) {
    if (position !== "menu" || !options().includes(value) || unavailable(value)) return false;
    menuSelection[api.medium()] = value;
    return true;
  }
  function unavailable(value) {
    const o = memory(value)?.observation;
    return o?.registered === false ? api.l("Unregistered","未注册") :
      o?.selectable === false ? api.l("Selection disabled","已禁用选择") : "";
  }
  const buttons = stops.map((stop, i) => {
    const b = document.createElement("button");
    b.type = "button";
    b.setAttribute("role", "radio");
    b.dataset.detent = stop;
    b.style.setProperty("--mark-angle", i * step + "deg");
    const label = document.createElement("span");
    label.textContent = stop === "menu" ? "✱" : stop;
    b.append(label);
    face.append(b);
    return b;
  });
  function render() {
    const selected = code();
    document.getElementById("emu-wheel-label").textContent = api.l("Mode dial", "模式转盘");
    if (!gesture) face.style.setProperty("--dial-angle", rotation + "deg");
    for (const b of buttons) {
      const stop = b.dataset.detent;
      const detail = stop === "1" || stop === "2" ? name("MR" + stop) : name(stop);
      const title = (stop === "menu" ? "✱" : stop) + " · " + detail;
      b.setAttribute("aria-label", title);
      b.title = title;
      b.tabIndex = stop === position ? 0 : -1;
      b.setAttribute("aria-checked", String(stop === position));
    }
    const recalled = memoryCodes.includes(selected);
    const text = recalled || selected === "flexible" ? name(selected) : selected + " · " + name(selected);
    if (readout.textContent !== text) readout.textContent = text;
    action.hidden = position !== "menu" && !recalled;
    action.textContent =
      position === "menu" ? api.l("Choose shoot mode", "选择照相模式") : api.l("View memory", "查看记忆位");
    lower.setAttribute("aria-label", api.l("Still, Movie and S&Q dial", "静止影像、动态影像和 S&Q 旋钮"));
    for (const button of lower.querySelectorAll("[data-mode]")) {
      const medium = button.dataset.mode;
      button.setAttribute("aria-pressed", String(medium === api.medium()));
      button.textContent =
        medium === "still" ? api.l("Still", "照片") : medium === "movie" ? api.l("Movie", "视频") : "S&Q";
    }
  }
  const wrapped = (i) => ((i % stops.length) + stops.length) % stops.length;
  function turn(index, angle) {
    const next = wrapped(index);
    const delta = wrapped(next - stops.indexOf(position) + stops.length / 2) - stops.length / 2;
    rotation = angle ?? rotation - delta * step;
    position = stops[next];
    buttons[next].focus({ preventScroll: true });
    api.changed(position);
  }
  function angleAt(e, box) {
    return (
      (Math.atan2(e.clientY - box.top - box.height / 2, e.clientX - box.left - box.width / 2) * 180) / Math.PI
    );
  }
  function nearLock(e, box) {
    return (
      Math.hypot(e.clientX - box.left - box.width / 2, e.clientY - box.top - box.height / 2) < box.width * 0.16
    );
  }
  wheel.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || e.isPrimary === false || gesture) return;
    suppressClick = false;
    const box = wheel.getBoundingClientRect();
    gesture = {
      id: e.pointerId,
      box,
      previous: nearLock(e, box) ? null : angleAt(e, box),
      delta: 0,
      dragged: false
    };
    wheel.classList.add("is-pressed");
    e.target.setPointerCapture?.(e.pointerId);
  });
  wheel.addEventListener("pointermove", (e) => {
    if (!gesture || e.pointerId !== gesture.id) return;
    if (nearLock(e, gesture.box)) {
      gesture.previous = null;
      return;
    }
    const angle = angleAt(e, gesture.box);
    if (gesture.previous !== null) gesture.delta += ((angle - gesture.previous + 540) % 360) - 180;
    gesture.previous = angle;
    if (Math.abs(gesture.delta) >= 7) gesture.dragged = true;
    if (!gesture.dragged) return;
    wheel.classList.add("is-turning");
    face.style.setProperty("--dial-angle", rotation + gesture.delta + "deg");
  });
  function release(e) {
    if (!gesture || e.pointerId !== gesture.id) return;
    const { delta, dragged } = gesture;
    gesture = null;
    wheel.classList.remove("is-turning", "is-pressed");
    if (dragged) {
      suppressClick = true;
      if (e.type === "pointerup") {
        const steps = Math.round(delta / step);
        if (steps) {
          turn(stops.indexOf(position) - steps, rotation + steps * step);
          return;
        }
      }
    }
    face.style.setProperty("--dial-angle", rotation + "deg");
  }
  for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) wheel.addEventListener(type, release);
  wheel.addEventListener("click", (e) => {
    if (suppressClick && e.detail) {
      suppressClick = false;
      return;
    }
    const button = e.target.closest("[data-detent]");
    if (button) turn(stops.indexOf(button.dataset.detent));
  });
  wheel.addEventListener("keydown", (e) => {
    if (gesture) return;
    const i = stops.indexOf(position);
    const next = {
      ArrowLeft: i - 1,
      ArrowUp: i - 1,
      ArrowRight: i + 1,
      ArrowDown: i + 1,
      Home: 0,
      End: stops.length - 1
    }[e.key];
    if (next === undefined || e.altKey || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    turn(next);
  });
  action.addEventListener("click", () => api.changed(position, true));
  render();
  return { render, code, name, options, selectMenu, unavailable, memory, viaMenu: () => position === "menu" };
};
