/* The offline LCD follows the α7R VI tab → group → item → value navigation. */
window.mountSonyScreen = function (host, api) {
  "use strict";
  const { esc } = api;
  const $ = (id) => document.getElementById(id);
  const catalog = window.sonyMenuCatalog;
  const order = ["star", "home", "shoot", "exposure", "focus", "play", "network", "setup"];
  const colors = {
    star: "#71858b",
    home: "#66949c",
    shoot: "#ce244d",
    exposure: "#bc3273",
    focus: "#8559af",
    play: "#386ca2",
    network: "#627a45",
    setup: "#987341"
  };
  const icons = {
    star: '<path d="m12 2 3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1z"/>',
    home: '<path d="m2 11 10-8 10 8M5 10v11h5v-7h4v7h5V10"/>',
    shoot: '<path d="M2 7h5l2-3h6l2 3h5v14H2z"/><circle cx="12" cy="13" r="4"/>',
    exposure: '<rect x="3" y="3" width="18" height="18" rx="1"/><path d="M4 20 20 4M6 8h6M9 5v6M13 16h5"/>',
    focus: '<path d="M2 8V3h5m10 0h5v5M2 16v5h5m10 0h5v-5"/><circle cx="12" cy="12" r="4"/>',
    play: '<rect x="2" y="5" width="20" height="14" rx="1"/><path d="m10 8 6 4-6 4z"/>',
    network:
      '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18M5 7h14M5 17h14"/>',
    setup: '<path d="M3 7h18v13H3zM8 7V4h8v3M3 12h18m-11 0v2h4v-2"/>'
  };
  const words = {
    Auto: "自动",
    On: "开",
    Off: "关",
    Manual: "手动",
    Standard: "标准",
    High: "高",
    Mid: "中",
    Low: "低",
    Single: "单张拍摄",
    Daylight: "日光",
    Shade: "阴影",
    Cloudy: "阴天",
    Wide: "广域",
    Center: "中央",
    Zone: "区",
    Multi: "多重",
    Electronic: "电子快门",
    Mechanical: "机械快门",
    Human: "人",
    Animal: "动物",
    Bird: "鸟",
    Insect: "昆虫",
    Airplane: "飞机",
    Contrast: "对比度",
    Highlights: "高光",
    Shadows: "阴影",
    Fade: "褪色",
    Saturation: "饱和度",
    Sharpness: "锐度",
    "Sharpness range": "锐度范围",
    Clarity: "清晰度",
    Normal: "标准",
    Enable: "允许",
    Disable: "禁止",
    Large: "大",
    Medium: "中",
    Small: "小",
    "No limit": "无限制",
    Fine: "精细",
    "Extra fine": "超精细",
    "Lossless compressed": "无损压缩",
    "Compressed (HQ)": "压缩（HQ）",
    "Continuous Hi+": "高速连拍 Hi+",
    "Continuous Hi": "高速连拍 Hi",
    "Continuous Mid": "中速连拍 Mid",
    "Continuous Lo": "低速连拍 Lo",
    "Self-timer (single)": "自拍定时（单张）",
    "Self-timer (continuous)": "自拍定时（连拍）",
    Incandescent: "白炽灯",
    Flash: "闪光灯",
    "Underwater Auto": "水中自动",
    "Auto 2": "自动 2",
    "Fluorescent: Warm White": "荧光灯：暖白色",
    "Fluorescent: Cool White": "荧光灯：冷白色",
    "Fluorescent: Day White": "荧光灯：昼白色",
    "Fluorescent: Daylight": "荧光灯：日光色",
    "Fill-flash": "强制闪光",
    "Rear sync": "后帘同步",
    "Slow sync": "低速同步",
    "Entire screen average": "整个屏幕平均",
    Highlight: "强光",
    "Spot: Large": "点测光：大",
    "Spot: Standard": "点测光：标准",
    "Spot XS": "点：XS",
    "Tracking: Center Fix": "跟踪：中间固定",
    "Expand Spot": "扩展点",
    "Balanced emphasis": "平衡强调",
    Release: "释放优先",
    "Focus priority": "对焦优先",
    "Silent priority": "静音优先",
    "Viewfinder (manual)": "取景器（手动）",
    "Monitor (manual)": "显示屏（手动）",
    "Sunny weather": "晴朗天气",
    "Animal/Bird": "动物/鸟",
    "Car/train": "汽车/火车",
    Eye: "眼睛",
    "Eye/head": "眼睛/头部",
    "Eye/head/body": "眼睛/头部/身体",
    "Right eye": "右眼",
    "Left eye": "左眼",
    "Bird priority": "鸟优先",
    "Animal priority": "动物优先",
    "Not a target": "非识别目标",
    "Small crop level": "小幅裁切",
    "Medium crop level": "中幅裁切",
    "Large crop level": "大幅裁切",
    Crop: "裁切",
    "Do not crop": "不裁切",
    "Auto start": "自动开始",
    "Start when tracking": "跟踪时开始",
    "Touch focus": "触碰对焦",
    "Touch tracking": "触碰跟踪",
    "Touch AE": "触碰AE",
    "Touch focus + AE": "触碰对焦 + AE",
    "Touch tracking + AE": "触碰跟踪 + AE",
    "Shutter half press": "半按快门",
    "AF button": "AF按钮",
    "Shutter half press or AF button": "半按快门或AF按钮",
    "Shutter only": "仅快门",
    "Follow individual settings": "遵循各项设置",
    "On except shutter": "开（快门除外）",
    "On (fastest)": "开（速度优先）",
    "On (stability)": "开（稳定优先）",
    Counter: "计数器",
    "Time code": "时间码",
    "User bit": "用户位",
    Light: "灯光",
    White: "白色",
    Ambience: "氛围",
    Fast: "快",
    Faster: "较快",
    Slow: "慢",
    Slower: "较慢",
    Shortest: "最短",
    Fixed: "固定",
    Variable: "可变",
    Stable: "稳定",
    Responsive: "灵敏",
    "ST (Standard)": "ST（标准）",
    "PT (Portrait)": "PT（人像）",
    "NT (Neutral)": "NT（中性）",
    "VV (Vivid)": "VV（生动）",
    "VV2 (Vivid 2)": "VV2（生动 2）",
    "FL (Film)": "FL（胶片）",
    "FL2 (Film 2)": "FL2（胶片 2）",
    "FL3 (Film 3)": "FL3（胶片 3）",
    "IN (Instant)": "IN（即时）",
    "SH (Soft Highkey)": "SH（柔和高调）",
    "BW (Black & White)": "BW（黑白）",
    "SE (Sepia)": "SE（棕褐色）"
  };
  const names = {
    "ISO sensitivity": "ISO",
    "Auto ISO lower limit": "ISO AUTO 最小值",
    "Auto ISO upper limit": "ISO AUTO 最大值",
    "Drive mode": "拍摄模式",
    "Preset white balance": "白平衡",
    "Still image file format": "文件格式",
    "JPEG/HEIF switch": "JPEG/HEIF切换",
    "Focus mode": "对焦模式",
    "Focus area": "对焦区域",
    "Recognition target": "识别目标",
    "Creative Look": "创意外观",
    "Picture profile": "图片配置文件",
    "Movie file title": "视频文件标题",
    "Exposure step": "曝光步级", "Movie file numbering": "视频文件序号", "Movie file name format": "视频文件名格式",
    "Touch panel · Shooting screen": "拍摄画面", "Touch panel · Footer icon touch": "页脚图标触摸",
    "Touch panel · Swipe right": "右划", "Touch panel · Swipe left": "左划", "Touch panel · Icons when monitor flipped": "显示屏翻转时的图标",
    "Black level": "黑电平", "Black gamma range": "黑伽马范围", "Black gamma level": "黑伽马等级",
    "Auto knee maximum point": "自动膝点最大点", "Auto knee sensitivity": "自动膝点灵敏度",
    "Color phase": "色彩相位", "Detail adjust mode": "细节调节模式",
    "Detail V/H balance": "细节垂直/水平平衡", "Detail B/W balance": "细节黑白平衡",
    "Detail limit": "细节限制", "Detail crispening": "细节锐化", "Highlight detail": "高光细节",
    "Monitor brightness mode": "亮度模式",
    "Manual monitor brightness": "手动亮度",
    "Lens shading compensation": "阴影补偿",
    "Chromatic aberration compensation": "色差补偿",
    "Distortion compensation": "失真补偿",
    "White balance color temperature (stored)": "色温",
    "Stored continuous shooting speed": "连拍速度",
    "Stored single self-timer delay": "自拍定时（单张）",
    "Stored continuous self-timer": "自拍定时（连拍）",
    "Still photo filename prefix": "设置文件名",
    "Recording frame rate": "录制帧率",
    "Stored proxy quality": "Proxy录制设置",
    "Proxy file format": "Proxy文件格式",
    "Bulb timer": "BULB定时器",
    "Bulb timer duration": "曝光时间",
    "Subject recognition in AF": "AF时的被摄体识别",
    "Auto white balance fine adjustment · amber/blue": "白平衡微调 · 琥珀色/蓝色",
    "Auto white balance fine adjustment · green/magenta": "白平衡微调 · 绿色/洋红色",
    "JPEG/HEIF quality": "JPEG/HEIF 影像质量",
    "JPEG/HEIF image size": "JPEG/HEIF 影像尺寸",
    "Movie file format": "视频文件格式",
    "Stored frame rate for XAVC S HD": "XAVC S HD 帧率",
    "Record setting for XAVC S HD at 60p": "XAVC S HD 60p 录制设置",
    "S&Q capture frame rate": "拍摄帧速率",
    "S&Q recording frame rate for XAVC S HD": "XAVC S HD 慢和快录制帧率",
    "S&Q record setting for XAVC S HD at 60p": "XAVC S HD 60p 慢和快录制设置",
    "Time-lapse shooting interval": "缩时拍摄间隔",
    "Time-lapse recording frame rate for XAVC S HD": "XAVC S HD 缩时录制帧率",
    "Time-lapse record setting for XAVC S HD at 24p": "XAVC S HD 24p 缩时录制设置",
    "ISO AUTO minimum shutter speed": "ISO AUTO 最低快门速度",
    "ISO AUTO minimum shutter speed preset": "最低快门速度预设",
    "Interval between shots": "拍摄间隔",
    "Interval shooting start delay": "拍摄开始时间",
    "Interval shooting number of shots": "拍摄次数",
    "Interval shooting AE tracking sensitivity": "AE跟踪灵敏度",
    "Interval shooting interval priority": "拍摄间隔优先",
    "Interval shooting shutter type": "间隔拍摄快门类型",
    "Exposure bracket order": "阶段曝光顺序",
    "Focus bracket order": "对焦阶段拍摄顺序",
    "Focus bracket step width": "对焦步幅",
    "Focus bracket number of shots": "拍摄张数",
    "Focus bracket shooting interval": "拍摄间隔",
    "Focus bracket first-frame exposure lock": "锁定首张曝光",
    "Priority in AF-C": "AF-C优先级设置",
    "Priority in AF-S": "AF-S优先级设置",
    "Manual SteadyShot focal length": "手动防抖焦距",
    "SteadyShot adjustment": "防抖调整",
    "Silent mode": "静音模式",
    "Silent mode aperture drive in AF": "静音模式下的AF光圈驱动",
    "Stored soft skin strength": "美肤效果强度",
    "Movie self-timer delay": "视频自拍定时时间",
    "Movie self-timer repetition": "重复自拍定时",
    "Pre-capture trigger": "预拍摄触发",
    "Pre-capture recording time": "预拍摄记录时间",
    "Noise reduction shooting RAW type": "降噪拍摄RAW文件类型",
    "Noise reduction shooting image count": "降噪拍摄张数",
    "Auto framing crop level": "裁切程度",
    "Auto framing movie recording / streaming": "动态影像录制/流式传输",
    "Framing operation mode": "取景操作模式",
    "Framing tracking speed": "取景跟踪速度",
    "Saved exposure": "已保存的曝光",
    "Stored exposure": "区段内存储的曝光",
    "Saved exposure mode": "已保存的曝光模式",
    "Movie resolution": "视频分辨率",
    "Shutter When Pwr OFF": "关机时快门"
  };
  Object.assign(names, { Gamma:"伽玛", "Knee mode":"膝点模式", "Manual knee point":"手动膝点",
    "Manual knee slope":"手动膝点斜率", "Color mode":"色彩模式", "Detail level":"细节等级" });
  for (const category of catalog)
    for (const group of category.groups)
      for (const item of group.items) {
        if (item.controls?.length === 1 && !item.controls[0].startsWith("@"))
          names[item.controls[0]] ??= item.name[1].split(/[:：]\s*/).at(-1);
      }
  let language = "zh",
    mode = "still",
    tab = "shoot",
    group = 0,
    stack = [],
    actions = [],
    menuRows = [],
    searchRows = [],
    focusArea = "group",
    mainPage = 0;
  const l = (en, zh) => (language === "zh" ? zh : en);
  const title = (pair) => pair[language === "zh" ? 1 : 0];
  const dial = window.mountSonyModeDial({
    l,
    medium: () => mode,
    menu: api.menu,
    value: api.value,
    changed: openDial
  });
  const shootModeItem = { name: ["Shoot Mode", "照相模式"], shootMode: true };
  function memoryPanel() {
    const mr = dial.memory();
    const label = dial.name(mr.slot);
    return { name: [label, label], memoryPreview: true };
  }
  function openDial(position, focus = false) {
    stack = position === "menu" ? [shootModeItem] : dial.memory() ? [memoryPanel()] : [];
    render(focus);
  }
  function readSetting(name) {
    const mr = dial.memory();
    if (!mr || /^(Still|Movie) MR\d+ title$/.test(name)) return api.value(name);
    const savedName = name === "White balance color temperature (stored)" ? "Stored color temperature" : name;
    return mr.fields.find(([field]) => field === savedName)?.[1];
  }
  const unidentified = (val) => /^(Untested combination \(|USB value .*menu label unverified)/.test(val);
  const value = (val) => {
    if (unidentified(val)) return l("Unidentified value", "待解读");
    if (val === "Default marker · S HD used 6M and HS HD used 9M")
      return l("S HD: 6M / HS HD: 9M", "S HD：6M / HS HD：9M");
    if (language !== "zh") return val;
    if (words[val]) return words[val];
    if (val.endsWith(" (inferred)")) return value(val.slice(0, -" (inferred)".length)) + "（推定）";
    const menuValue = {"Series":"系列","Date + Title":"日期＋标题","Icon display: Left":"图标显示：左侧",
      "Icon display: Right":"图标显示：右侧","Flip":"翻转","Allowed (ticked)":"已勾选","Excluded":"未勾选"}[val];
    if (menuValue) return menuValue;
    if (val.startsWith("Unmapped value (")) return val.replace("Unmapped value", "待解读编码");
    if (val.includes(", "))
      return val
        .split(", ")
        .map((v) => words[v] || v)
        .join("、");
    return val
      .replace(
        /^(\d+) (seconds|shots|images\/s|images)$/,
        (_, n, unit) => n + { seconds: " 秒", shots: " 张", images: " 张", "images/s": " 张/秒" }[unit]
      )
      .replace(/^Level (\d+)$/, "级别 $1")
      .replace(" (Standard)", "（标准）");
  };
  const controlName = (name) => {
    if (language !== "zh") return name;
    if (names[name]) return names[name];
    const fnSlot = /^Fn Menu \((Still|Movie|Playback)\): (Upper|Lower) (\d+)/.exec(name);
    if (fnSlot) return {Still:"照片",Movie:"视频",Playback:"播放"}[fnSlot[1]] + " Fn · " +
      (fnSlot[2] === "Upper" ? "上排 " : "下排 ") + fnSlot[3];
    const mySlot = /^My Menu (\d+): item (\d+)/.exec(name);
    if (mySlot) return "我的菜单 " + mySlot[1] + " · 位置 " + mySlot[2];
    const subject =
      /^(Airplane|Animal|Animal\/bird|Bird|Car\/train|Human|Insect) (recognition parts|recognition priority|recognition sensitivity|tracking persistence|tracking shift range)$/.exec(
        name
      );
    if (subject)
      return (
        (words[subject[1]] || "动物/鸟") +
        " · " +
        {
          "recognition parts": "识别部位",
          "recognition priority": "识别优先级",
          "recognition sensitivity": "识别灵敏度",
          "tracking persistence": "跟踪持续性",
          "tracking shift range": "跟踪切换范围"
        }[subject[2]]
      );
    if (name.startsWith("Electronic shutter continuous speed · "))
      return "电子快门连拍速度 · " + name.split(" · ")[1];
    const mr = /^(Still|Movie) MR(\d+) title$/.exec(name);
    if (mr) return (mr[1] === "Still" ? "静止影像" : "动态影像") + " MR" + mr[2];
    const parts = name.split(" · ");
    if (parts.length === 2 && words[parts[1]]) return parts[0] + " · " + words[parts[1]];
    return name;
  };
  const tr = (name) => esc(value(String(name || "—")));
  const settingValue = (name, v) =>
    api.control(name)?.text_limit ||
    /^(Still|Movie) MR\d+ title$/.test(name) ||
    name === "Still photo filename prefix"
      ? v
      : value(v);
  const tabs = Object.fromEntries(catalog.map((t) => [t.id, t]));
  tabs.home = { name: ["Main", "主"], groups: [] };
  const svg = (id) =>
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" aria-hidden="true">' +
    icons[id] +
    "</svg>";
  function groups(id) {
    return tabs[id].groups
      .map((g) => {
        const items = [];
        for (const item of g.items.filter(
          (i) => i.mode === "both" || (mode === "still" ? i.mode === "still" : i.mode === "movie")
        )) {
          const en = item.name[0].split(/:\s*/),
            zh = item.name[1].split(/[:：]\s*/);
          if (en.length < 2 || zh.length < 2) {
            items.push(item);
            continue;
          }
          let parent = items.find((x) => x.children && x.name[0] === en[0]);
          if (!parent) {
            parent = { name: [en[0], zh[0]], children: [] };
            items.push(parent);
          }
          parent.children.push({ ...item, name: [en.slice(1).join(": "), zh.slice(1).join("：")] });
        }
        if (g.referenceRecords && !dial.memory()) {
          indexReadings();
          const records = g.referenceRecords.filter(id => byId.has(id));
          if (records.length) items.push({ name:["References awaiting a menu assignment", "本组待定位的参考记录"], records });
        }
        return { ...g, items };
      })
      .filter((g) => g.items.length);
  }
  function setting(name, label) {
    return { name: label || [name, controlName(name)], control: name };
  }
  const origins = {
    camera: ["Camera reading", "机身读数"],
    unverified: ["Needs confirmation", "待核实"],
    unknown: ["Unidentified", "待解读"],
    reference: ["α1 II reference · unverified", "α1 II 参考 · 待核实"],
    same_model: ["Same-model profile comparison", "同型号配置比对"],
    local: ["Local annotation", "本地标注"],
    conflict: ["Conflicting local annotation", "有冲突的本地标注"],
    memory: ["Matches global encoding · unverified", "与全局编码吻合 · 待核实"]
  };
  const shortcutNames = {
    "Not set":"未设定", "Follow Fnct Menu":"遵照照片功能菜单", "Follow Custom":"遵照自定义",
    "Illumination On":"照明开",
    "SteadyShot":"防抖", "Face Memory":"人脸登记", "Image Quality Settings":"影像质量设置",
    "Anti-flicker Shoot.":"防闪烁拍摄", "Wireless Flash":"无线闪光", "Regist. Face Priority":"登记的人脸优先",
    "Rec. Media Settings":"摄像媒体设置", "Send":"发送", "Playback Filter Condition":"播放筛选条件",
    "FTP Trans. (This Img.)":"FTP传输（这个影像）", "Play Set of Multi Media":"多个媒体卡播放设置",
    "Display as Group":"以组显示", "Pre-Capture":"预拍摄", "ISO AUTO Min. SS":"ISO AUTO最低快门速度",
    "Ext. Flash Firing Set.":"外置闪光灯闪光设置", "Switch Silent Mode":"切换静音模式",
    "Focus Standard":"对焦标准", "Zebra Display Select":"切换斑马线显示", "Recog. Target Select":"识别目标选择",
    "Subject Recog in AF":"AF时的被摄体识别", "Recall Custom hold 1":"调出自定义保持 1",
    "Reg. AF Area+AF On":"已注册AF区域+AF开启", "Anti-flicker Tv Scan":"防闪烁快门扫描",
    "APS-C S35/Full Frame":"APS-C S35/全画幅", "Zoom Operation (W)":"变焦操作（广角）",
    "Zoom Operation (T)":"变焦操作（远摄）", "Var. Shutter Select":"可变快门选择",
    "Av/Tv (Av in M mode)":"Av/Tv（M 模式为 Av）", "Av/Tv (Tv in M mode)":"Av/Tv（M 模式为 Tv）",
    "On (ticked)":"开", "Off (unticked)":"关", "Function Menu":"功能菜单", "White Balance":"白平衡"
  };
  const catalogNames = new Map(catalog.flatMap(t => t.groups.flatMap(g => g.items.map(i => i.name))));
  function assignment(slot) {
    if (slot.follows?.reading !== undefined) return assignment(slot.follows);
    if (slot.followShooting) return l("Follow Custom", "遵循自定义");
    if (slot.children) {
      const [first, second] = slot.children;
      if (first.reading !== undefined && first.reading === second.reading) return assignment(first);
      if (first.reading !== undefined || second.reading !== undefined) return l("View assignments","查看分配");
    }
    if (slot.reading === undefined) return l("Unidentified","待解读");
    const raw = slot.reading;
    if (language !== "zh") return raw;
    if (raw.startsWith("Unmapped shortcut (")) return raw.replace("Unmapped shortcut", "待解读的快捷功能");
    return shortcutNames[raw] || names[raw] || catalogNames.get(raw) || value(raw);
  }
  let indexed, byId = new Map(), byName = new Map();
  const customPages = new Map();
  function indexReadings() {
    const menu = api.menu();
    if (indexed !== menu) {
      indexed = menu; byId = new Map(); byName = new Map();
      customPages.clear();
      for (const r of menu?.readings || []) {
        const local = r.origin === "local" || r.origin === "conflict";
        const map = local ? byName : byId, key = local ? r.fields[0][0].toLowerCase() : r.id;
        if (!map.has(key)) map.set(key, []);
        map.get(key).push(r);
      }
    }
  }
  function focusLimitRows(item) {
    const mr = dial.memory();
    indexReadings();
    const options = [];
    for (const id of item.records) {
      const reading = mr ? mr.focus_area_limits.find(r => r.id === id) : byId.get(id)?.[0];
      const field = reading?.fields.find(([name]) => name.startsWith("Focus Area Limit: "));
      if (!field) continue;
      const name = field[0].slice("Focus Area Limit: ".length);
      const tracking = name.startsWith("Tracking: ");
      if (tracking && mode !== "still") continue;
      const area = tracking ? name.slice("Tracking: ".length) : name;
      const label = {Wide:"广域", Zone:"区", "Center Fix":"中间固定", "Expand Spot":"扩展点"}[area]
        || area.replace(/^Spot:? /, "点 ").replace(/^Custom /, "自定义 ");
      options.push({name:[name, (tracking ? "跟踪：" : "") + label], reading:field[1], recordId:id,
        origin:reading.field_statuses?.[0] === "unknown" ? "unknown" : reading.origin});
    }
    return options;
  }
  function evidence(item) {
    if (!item.records && !item.controls && !item.localNames) return [];
    indexReadings();
    const mr = dial.memory();
    const rows = mr ? mr.menu_readings.filter(r => item.records?.includes(r.id)) :
      (item.records || []).flatMap(id => byId.get(id) || []);
    for (const name of mr ? [] : [...(item.controls || []), ...(item.localNames || [])]) {
      for (const r of byName.get(name.toLowerCase()) || []) {
        const measured = api.control(name)?.value;
        if (r.origin === "conflict" || measured !== r.fields[0][1]) rows.push({ ...r, measured });
      }
    }
    return Object.keys(origins).flatMap(origin => {
      const records = rows.filter(r => r.origin === origin);
      return records.length ? [{ name: origins[origin], origin, recordsToShow: records }] : [];
    });
  }
  function memoryRows(mr) {
    if (!mr) return [];
    const saved = mr.fields.map(([n,v]) => ({ name:[n,controlName(n)], reading:v }));
    if (mr.estimated_position) saved.unshift({ name:["Memory position", "记忆位位置"],
      reading:l("Inferred from bank order", "按记忆区顺序推定"), origin:"same_model" });
    if (mr.observation) saved.unshift({ name:["Registration", "注册状态"],
      reading:mr.observation.registered ? (mr.observation.selectable === false ? l("Registered · selection disabled","已注册 · 已禁用选择") : l("Registered","已注册")) : l("Unregistered","未注册") });
    else if (mr.estimated_position) saved.unshift({ name:["Registration", "注册状态"], reading:l("Unverified","待确认") });
    const matches = Object.entries(mr.matches || {});
    if (matches.length) saved.push({ name: origins.memory, origin:"memory",
      children: matches.map(([n,v]) => ({ name:[n,controlName(n)], reading:v, origin:"memory" })) });
    return saved;
  }
  function children(item) {
    if (item.focusAreaLimit) return focusLimitRows(item);
    if (item.custom) {
      if (dial.memory()) return [];
      indexReadings();
      if (!customPages.has(item.custom)) {
        const pages = window.sonyCustomize.sections(item.custom, byId);
        for (const page of pages) {
          page.customParent = item.custom;
          page.parentName = item.name;
        }
        customPages.set(item.custom, pages);
      }
      return customPages.get(item.custom);
    }
    if (item.memoryPreview) return memoryRows(dial.memory());
    if (item.recordsToShow) return item.recordsToShow.flatMap(r => r.fields.map(([n,v], i) => {
      const crossBody = v.endsWith(" (α1 II reference)");
      const level = r.field_statuses?.[i];
      return { name:[n,controlName(n)], reading:crossBody ? v.slice(0,-" (α1 II reference)".length) : v, crossBody,
        origin:crossBody ? "reference" : ({unknown:"unknown", reference:"reference", candidate:"unverified",
          profile_inference:"same_model", confirmed:"camera"}[level] || item.origin), recordId:r.id, measured:r.measured };
    }));
    if (item.children) return item.children;
    if (item.control || item.note) return [];
    const out = [];
    for (const id of item.controls || []) {
      if (id === "@proxyToggle") out.push({ name: ["Proxy Recording", "Proxy录制"] });
      else if (id === "@preCaptureToggle") out.push({ name: ["Pre-Capture", "预拍摄"] });
      else if (id === "@memories") {
        const kind = { still: "Still", movie: "Movie" }[mode];
        const memories = (api.menu()?.memories || []).filter((m) => kind && m.name.startsWith(kind + " MR"));
        for (const mr of memories.sort((a, b) => a.name.localeCompare(b.name, "en", { numeric: true }))) {
          const slot = mr.name.split(" · ")[0];
          const savedName = api.value(slot + " title") ?? mr.name.split(" · ")[1];
          const label = slot.split(" ")[1] + (savedName ? " · " + savedName : "");
          out.push({
            name: [label, label],
            children: memoryRows(mr),
            note: ["No shooting values have been decoded for this memory.", "此记忆位尚无已解读的拍摄参数。"]
          });
        }
      } else if (id === "@titles") {
        for (const c of api.controls())
          if (
            mode !== "sq" &&
            c.name.startsWith(mode === "still" ? "Still MR" : "Movie MR") &&
            c.name.endsWith(" title")
          )
            out.push(setting(c.name));
      } else if (id === "@looks") {
        const style = readSetting("Creative Look")?.split(" ")[0];
        for (const c of api.controls()) if (c.name.startsWith(style + " · ")) out.push(setting(c.name));
      } else if (id === "@movieFilename") {
        if (dial.memory()) continue;
        indexReadings();
        const current = key => byId.get(key)?.flatMap(r => r.fields)[0]?.[1];
        const title = current(0x0b71);
        if (current(0x02bb) === "Date + Title" && title && title !== "—")
          out.push({ name:["Filename example","文件名示例"], reading:"YYYYMMDD_" + title + "1234" });
      } else if (id === "@picture") {
        if (dial.memory()) continue;
        const details = api.menu()?.picture_details || {};
        const refs = api.menu()?.picture_reference_details || {};
        const slots = [...new Set([...Object.keys(details), ...Object.keys(refs)])];
        if (slots.length) {
          for (const slot of slots.sort((a,b) => Number(a.slice(2))-Number(b.slice(2)))) {
            const children = (details[slot] || []).map(([n,v]) => ({ name:[n,controlName(n)], reading:v }));
            if (refs[slot]?.length) children.push({ name: origins.reference, origin:"reference",
              children:refs[slot].map(([n,v]) => ({ name:[n,controlName(n)], reading:v, origin:"reference" })) });
            out.push({ name:[slot,slot], children });
          }
          continue;
        }
        for (const [, v] of api.menu()?.picture_profiles || [])
          for (const line of v.split("\n")) {
            const [n, ...rest] = line.split(" · ");
            out.push({ name: [n, n], reading: rest.join(" · ") });
          }
      } else out.push(setting(id));
    }
    return out.concat(evidence(item));
  }
  function state(item) {
    if (item.shootMode) return dial.viaMenu() ? "edit" : "read";
    if (item.origin === "camera") return item.follows ? state(item.follows) : "read";
    if (item.origin === "unknown") return "gap";
    if (item.origin) return "hint";
    if (item.reading !== undefined) return "read";
    if (item.control) {
      if (dial.memory()) return readSetting(item.control) !== undefined ? "read" :
        Object.hasOwn(dial.memory().matches, item.control) ? "hint" : "gap";
      const c = api.control(item.control);
      return !c || unidentified(c.value) ? "gap" : c.choices.length || c.range || c.text_limit ? "edit" : "read";
    }
    if (item.custom || item.children || item.controls?.length || item.records || item.localNames) {
      const states = children(item).map(state);
      return ["edit","read","hint","gap"].find(s => states.includes(s)) || (item.camera ? "camera" : "gap");
    }
    return item.camera ? "camera" : "gap";
  }
  function display(item) {
    if (item.focusAreaLimit && children(item).length) return "›";
    if (item.custom) return "›";
    if (item.assignment) return assignment(item);
    if (item.shootMode)
      return dial.memory()
        ? dial.name(dial.code())
        : dial.code() === "flexible"
          ? dial.name("flexible")
          : dial.code();
    if (item.reading !== undefined) return (item.reading || "—") + (item.crossBody ? l(" · reference", " · 参考") : "");
    if (item.origin) return "›";
    if (item.control) return readSetting(item.control) || (state(item) === "hint" ? l("Reference", "参考") : "—");
    const first = item.controls?.find((k) => !k.startsWith("@") && readSetting(k) !== undefined);
    if (first) return readSetting(first) || "—";
    if (state(item) === "hint") return l("Reference", "参考");
    if (item.children || item.controls?.some((k) => k.startsWith("@"))) return "›";
    return item.camera ? l("Camera only", "机身操作") : l("Unmapped", "待解读");
  }
  function actionable(item) {
    const kids = children(item);
    return !item.control && kids.length === 1 && kids[0].control ? { ...kids[0], name: item.name } : item;
  }
  function openItem(item, returnArea, returnIndex) {
    const entry = item.customParent
      ? { name:item.parentName, custom:item.customParent, selectedSection:item.id, initialBank:item.bank }
      : actionable(item);
    stack.push({ ...entry, returnArea, returnIndex });
    focusArea = "entry";
    render(true);
  }
  function back() {
    const previous = stack.at(-1);
    if (stack.length) {
      stack.pop();
      focusArea = stack.length ? "entry" : "item";
    } else if ($("emu-search").value || $("emu-gaps").checked) {
      $("emu-search").value = "";
      $("emu-gaps").checked = false;
      focusArea = "group";
    } else focusArea = focusArea === "item" ? "group" : "tab";
    render(true, previous);
  }
  const groupCount = (id) => (id === "home" ? (mode === "still" ? 1 : 2) : groups(id).length);
  function row(item, i, kind = "item") {
    const s = state(item);
    return (
      '<button type="button" class="sony-row ' +
      s +
      '" data-area="' +
      kind +
      '" data-index="' +
      i +
      '"><span>' +
      esc(title(item.name)) +
      "</span><b>" +
      esc(settingValue(item.control, display(item))) +
      "</b></button>"
    );
  }
  function list(items, kind = "item") {
    menuRows = items;
    return items.map((e, i) => row(e, i, kind)).join("");
  }
  function editView(item) {
    const c = api.control(item.control);
    const old = readSetting(item.control);
    if (dial.memory()) {
      const match = old === undefined ? dial.memory().matches[item.control] : undefined;
      return (
        '<div class="sony-notice"><strong>' +
        tr(old ?? match ?? "—") +
        "</strong><p>" +
        (match !== undefined ? title(origins.memory) : old === undefined
          ? l("No decoded value for this memory.", "此记忆位的这项设置尚未解读。")
          : l("Read-only in memory preview.", "在记忆位预览中仅供查看。")) +
        "</p></div>"
      );
    }
    if (!c || state(item) !== "edit")
      return (
        '<div class="sony-notice"><strong>' +
        tr(old || "—") +
        "</strong><p>" +
        (state(item) === "gap"
          ? l("The stored value has not been identified.", "这项设置在此配置中的数值尚未解读。")
          : l("Read-only in this profile.", "此配置中的数值仅供查看。")) +
        "</p></div>"
      );
    if (c.text_limit || c.range) {
      const range = c.range,
        number = range ? parseInt(old, 10) : null;
      return (
        '<form class="sony-input" id="sony-edit-form"><label>' +
        esc(title(item.name)) +
        '<input name="value" ' +
        (range
          ? 'type="number" step="1" min="' +
            range.min +
            '" max="' +
            range.max +
            '" value="' +
            (Number.isFinite(number) ? number : range.min) +
            '" required'
          : 'type="text" maxlength="' + c.text_limit + '" value="' + esc(old) + '"') +
        "></label><small>" +
        (range
          ? esc(range.min + " – " + range.max + range.unit)
          : c.name === "Still photo filename prefix"
            ? l("3 characters: A–Z, 0–9, _.", "3 个字符，支持大写字母、数字、下划线。")
            : l("Up to 9 letters, numbers or symbols.", "最多 9 个英文字母、数字或符号。")) +
        '</small><button type="submit" class="sony-set">' +
        l("Set", "确定") +
        "</button></form>"
      );
    }
    actions = c.choices.every((v) => /^(Auto|ISO \d+)$/.test(v))
      ? [...c.choices].sort((a, b) => Number(a.split(" ")[1] || 0) - Number(b.split(" ")[1] || 0))
      : c.choices;
    return (
      '<div class="sony-list sony-choices">' +
      actions
        .map(
          (v, i) =>
            '<button type="button" class="sony-row" data-area="choice" data-index="' +
            i +
            '" aria-pressed="' +
            (v === old) +
            '"><span>' +
            tr(v) +
            "</span><b>" +
            (v === old ? "✓" : "") +
            "</b></button>"
        )
        .join("") +
      "</div>"
    );
  }
  const stillMain = [
    ["Shutter speed", "快门速度"],
    ["Aperture", "光圈"],
    ["Exposure Comp.", "曝光补偿", "Exposure compensation"],
    ["ISO", "ISO", "ISO sensitivity"],
    ["Recordable images", "可拍张数"],
    ["Image quality", "影像质量", "Still image file format"],
    ["Aspect Ratio", "纵横比", "Still photo aspect ratio"],
    ["Recording media", "摄像媒体"],
    ["Shoot Mode", "照相模式"],
    ["Drive Mode", "拍摄模式", "Drive mode"],
    ["Flash Mode", "闪光模式", "Flash mode"],
    ["Flash Comp.", "闪光补偿", "Flash compensation"],
    ["Wireless Flash", "无线闪光"],
    ["White Balance", "白平衡", "Preset white balance"],
    ["Focus Mode", "对焦模式", "Focus mode"],
    ["Focus Area", "对焦区域", "Focus area"]
  ];
  const movieMain = [
    [
      ["Rec Frame Rate", "录制帧率", "Recording frame rate"],
      ["Shutter speed", "快门速度"],
      ["Aperture", "光圈"],
      ["ISO", "ISO", "ISO sensitivity"],
      ["White Balance", "白平衡", "Preset white balance"],
      ["Picture Profile", "图片配置文件", "Picture profile"],
      ["File Format", "文件格式", "Movie file format"],
      ["Record Setting", "录制设置"],
      ["Gamma Disp. Assist", "伽玛显示辅助", "Gamma display assist"],
      ["Assist Type", "显示辅助类型", "Gamma display assist type"],
      ["Audio NR", "减少音频噪声", "Wind noise reduction"],
      ["Audio Rec Level", "录音音量"]
    ],
    [
      ["Proxy Recording", "Proxy录制"],
      ["Log Shooting", "Log拍摄"],
      ["APS-C/S35", "APS-C/S35", "APS-C/Super 35mm"],
      ["Recording media", "摄像媒体"],
      ["Recording time", "可录制时间"],
      ["File Settings", "文件设置"],
      ["Shoot Mode", "照相模式"],
      ["Shoe Audio Format", "热靴音频格式"],
      ["Shoe Audio Ch", "热靴音频声道"],
      ["32-bit Float", "32位浮点录音"],
      ["Focus Mode", "对焦模式", "Focus mode"],
      ["Focus Area", "对焦区域", "Focus area"],
      ["Subject Recognition", "被摄体识别", "Subject recognition in AF"],
      ["Recognition Target", "识别目标", "Recognition target"],
      ["SteadyShot", "防抖"]
    ]
  ];
  function exposureReading(tile) {
    const mr = dial.memory();
    if (mr) {
      const saved = mr.fields.find(([n]) => n === "Stored exposure" || n === "Saved exposure")?.[1] || "";
      return saved.split(" · ").find((v) => (tile === "Aperture" ? /^F\d/.test(v) : / s$/.test(v))) || "—";
    }
    const selected = dial.code();
    if (selected === "flexible") return "—";
    const manual = selected === "M" || (tile === "Aperture" ? selected === "A" : selected === "S");
    return manual ? "Manual" : "Auto";
  }
  function modeMenu() {
    if (!dial.viaMenu()) {
      return (
        '<div class="sony-notice"><strong>' +
        esc(dial.name(dial.code())) +
        "</strong><p>" +
        l("Turn the mode dial to ✱ to choose here.", "将模式转盘拨至 ✱，即可在此选择。") +
        "</p></div>"
      );
    }
    return (
      '<div class="sony-list sony-choices">' +
      dial
        .options()
        .map((code, i) => {
          const label = dial.name(code);
          const prefix = ["AUTO", "P", "A", "S", "M"].includes(code) ? code + " · " : "";
          return (
            '<button type="button" class="sony-row" data-area="shootmode" data-index="' +
            i +
            (dial.unavailable(code) ? '" disabled aria-pressed="' : '" aria-pressed="') +
            (code === dial.code()) +
            '"><span>' +
            esc(prefix + label + (dial.unavailable(code) ? " · " + dial.unavailable(code) : "")) +
            "</span><b>" +
            (code === dial.code() ? "✓" : "") +
            "</b></button>"
          );
        })
        .join("") +
      "</div>"
    );
  }
  function home() {
    const data = mode === "still" ? stillMain : movieMain[mainPage];
    menuRows = data.map(([en, zh, key], i) => {
      if (en === "Shoot Mode") return shootModeItem;
      if (en === "Aperture" || en === "Shutter speed") return { name: [en, zh], reading: exposureReading(en) };
      if (mode === "sq" && mainPage === 0 && i === 0) key = "S&Q recording frame rate for XAVC S HD";
      if (
        !key &&
        en === "Record Setting" &&
        readSetting("Movie file format") === "XAVC S HD" &&
        readSetting("Recording frame rate") === "60p"
      )
        key = "Record setting for XAVC S HD at 60p";
      return key
        ? setting(key, [en, zh])
        : { name: [en, zh], camera: ["Recordable images", "Recording time"].includes(en) };
    });
    return (
      '<div class="sony-main-grid">' +
      menuRows
        .map(
          (item, i) =>
            '<button type="button" data-area="item" data-index="' +
            i +
            '"><small>' +
            esc(title(item.name)) +
            "</small><strong>" +
            tr(item.control || item.shootMode || item.reading !== undefined ? display(item) : "—") +
            "</strong></button>"
        )
        .join("") +
      "</div>"
    );
  }
  function search() {
    const query = $("emu-search").value.trim().toLowerCase(),
      gaps = $("emu-gaps").checked;
    searchRows = [];
    for (const id of order.filter((k) => k !== "home")) {
      for (const [gi, g] of groups(id).entries()) {
        const visit = (item, path) => {
          const eligible = !gaps || ["gap","hint"].includes(state(item));
          const terms = [...item.name, ...g.name, ...(item.controls || []), item.alias || "", item.reading || "", display(item)];
          if (item.recordId !== undefined) terms.push("0x" + item.recordId.toString(16).padStart(4,"0"));
          const match = query && terms.some(t => String(t).toLowerCase().includes(query));
          if (eligible && (match || (!query && item.recordsToShow))) {
            searchRows.push({ item, id, gi, path: path.join(" / ") });
            return;
          }
          const nested = children(item);
          if (nested.length) {
            for (const sub of nested) visit(sub, [...path, title(item.name)]);
          } else if (!query && eligible) searchRows.push({ item, id, gi, path: path.join(" / ") });
        };
        for (const item of g.items) visit(item, [title(tabs[id].name), title(g.name)]);
      }
    }
    return (
      '<div class="sony-results">' +
      (searchRows
        .map(
          (hit, i) =>
            '<button type="button" class="sony-row" data-area="result" data-index="' +
            i +
            '"><span><small>' +
            esc(hit.path) +
            "</small>" +
            esc(title(hit.item.name)) +
            "</span><b>" +
            tr(display(hit.item)) +
            "</b></button>"
        )
        .join("") || '<p class="sony-notice">' + l("No matching menu items.", "没有匹配的菜单项目。") + "</p>") +
      "</div>"
    );
  }
  function focusAt(area, index) {
    const items = Array.from(host.querySelectorAll('[data-area="' + area + '"]'));
    const target = items[Math.max(0, Math.min(index, items.length - 1))];
    if (target) {
      target.focus({ preventScroll: true });
      target.scrollIntoView?.({ block: "nearest", inline: "nearest" });
    }
  }
  let lastScrollContext = {};
  function render(focus = false, returnTo = null) {
    dial.render();
    const prev = {};
    host.querySelectorAll("[data-scroll]").forEach((el) => {
      prev[el.dataset.scroll] = el.scrollTop;
    });
    const all = groups(tab);
    group = Math.max(0, Math.min(group, all.length - 1));
    const node = stack.at(-1),
      lookup = !!($("emu-search").value.trim() || $("emu-gaps").checked);
    const scrollContext = {
      groups: mode + "/" + tab,
      items: mode + "/" + tab + "/" + group,
      entry: JSON.stringify([mode, dial.code(), tab, group, stack.map(n => [n.name, n.selectedSection])])
    };
    const focused = document.activeElement;
    const keepFocus = !focus && host.contains(focused) && lastScrollContext.entry === scrollContext.entry;
    if (keepFocus && focused.matches(".sony-input input")) return;
    let heading = node ? title(node.name) : lookup ? l("Menu search", "查找菜单") : title(tabs[tab].name);
    let count =
      order.slice(0, order.indexOf(tab)).reduce((n, id) => n + groupCount(id), 0) +
      (tab === "home" ? mainPage : group) +
      1;
    const total = order.reduce((n, id) => n + groupCount(id), 0);
    const rail =
      '<nav class="sony-rail" aria-label="' +
      l("Camera menu tabs", "相机菜单选项卡") +
      '">' +
      order
        .map(
          (id, i) =>
            '<button type="button" style="--rail:' +
            colors[id] +
            '" data-area="tab" data-index="' +
            i +
            '" aria-label="' +
            esc(title(tabs[id].name)) +
            '" title="' +
            esc(title(tabs[id].name)) +
            '" aria-current="' +
            (id === tab) +
            '">' +
            svg(id) +
            "</button>"
        )
        .join("") +
      "</nav>";
    const inCustomization = stack.some(item => item.custom);
    let pageNumber = inCustomization ? "" : count + " / " + total;
    let content = "";
    if (node) {
      const kids = children(node);
      let customHtml;
      if (node.custom) {
        if (kids.length) {
          const panel = window.sonyCustomize.render(node, kids, { esc, title, l, assignment });
          customHtml = panel.html;
          pageNumber = panel.pageNumber || "";
          menuRows = panel.entries;
        } else {
          customHtml = '<div class="sony-notice">' +
            l("Switch to a regular shooting mode to view the global assignments.", "请切回普通拍摄模式查看全局分配。") + '</div>';
        }
      }
      content =
        (node.custom ? '<div class="sony-detail" data-scroll="entry">' : '<div class="sony-detail">') +
        (customHtml !== undefined ? customHtml : node.shootMode
          ? modeMenu()
          : node.control
            ? editView(node)
            : kids.length
              ? '<div class="sony-list" data-scroll="entry">' + list(kids, "entry") + "</div>"
              : '<div class="sony-notice">' +
                (node.reading !== undefined
                  ? "<strong>" + (node.assignment ? esc(assignment(node)) : tr(node.reading)) + "</strong>" +
                    (node.follows ? "<p>" + l("Follows ", "沿用") + esc(title(node.follows.name)) + "</p>" : "") +
                    (node.followShooting ? "<p>" + l("Uses this button’s still or movie assignment during playback.", "播放时沿用此键在照片或视频拍摄中的分配。") + "</p>" : "") +
                    (node.origin && node.origin !== "camera" ? "<p>" + esc(title(origins[node.origin])) +
                    (node.recordId === undefined ? "" : " · 0x" + node.recordId.toString(16).toUpperCase().padStart(4,"0")) + "</p>" : "") +
                    (node.measured === undefined ? "" : "<p>" + l("Measured setting: ","机身实测对应的设置值为 ") + tr(node.measured) + "</p>")
                  : node.memoryPreview
                    ? l("No shooting values have been decoded for this memory.", "此记忆位尚无已解读的拍摄参数。")
                    : node.note
                      ? esc(title(node.note))
                      : node.camera
                        ? l("This operation is performed on the camera.", "此操作需在机身上执行。")
                        : l(
                            "This menu item has no identified value in this profile.",
                            "这项菜单在此配置中的数值尚未解读。"
                          )) +
                "</div>") +
        "</div>";
    } else if (lookup) {
      content = search();
      heading += " · " + searchRows.length;
    } else if (tab === "home") {
      content = home();
      heading += " " + (mainPage + 1);
    } else {
      const g = all[group];
      content =
        '<div class="sony-groups" data-scroll="groups">' +
        all
          .map(
            (entry, i) =>
              '<button type="button" data-area="group" data-index="' +
              i +
              '" aria-current="' +
              (group === i) +
              '"><i>' +
              (i + 1) +
              "</i><span>" +
              esc(title(entry.name)) +
              "</span></button>"
          )
          .join("") +
        "</div>" +
        '<div class="sony-list" data-scroll="items">' +
        (g ? list(g.items) : "") +
        "</div>";
    }
    host.style.setProperty("--category", colors[tab]);
    host.innerHTML =
      '<div class="sony-header"><strong>' +
      esc(heading) +
      "</strong>" + (pageNumber ? "<span>" + pageNumber + "</span>" : "") +
      '</div><div class="sony-body">' +
      (inCustomization ? "" : rail) +
      content +
      "</div>" +
      '<div class="sony-footer"><span class="sony-mode">' +
      l(
        { still: "STILL", movie: "MOVIE", sq: "S&Q" }[mode],
        { still: "静止影像", movie: "动态影像", sq: "S&Q" }[mode]
      ) +
      " · " +
      esc(dial.code() === "flexible" ? dial.name("flexible") : dial.code()) +
      "</span>" +
      (tab === "home" && mode !== "still" && !node
        ? '<button type="button" data-cmd="page">◂ ' + l("Page", "翻页") + " ▸</button>"
        : "") +
      '<button type="button" data-cmd="back"><kbd>MENU</kbd> ' +
      l("Back", "返回") +
      "</button></div>";
    for (const el of host.querySelectorAll("[data-scroll]")) {
      const id = el.dataset.scroll;
      if (lastScrollContext[id] === scrollContext[id]) el.scrollTop = prev[id] || 0;
    }
    lastScrollContext = scrollContext;
    if (returnTo?.returnArea) {
      focusAt(returnTo.returnArea, returnTo.returnIndex);
    } else if (focus) {
      if (node?.shootMode && dial.viaMenu()) {
        host.querySelector('[data-area="shootmode"][aria-pressed="true"]')?.focus();
      } else if (node?.control) {
        const choice =
          host.querySelector('[data-area="choice"][aria-pressed="true"]') ||
          host.querySelector('.sony-input input,[data-area="choice"]');
        if (choice) choice.focus();
        else host.querySelector('[data-cmd="back"]').focus();
      } else if (node) {
        if (host.querySelector('[data-area="entry"]')) focusAt("entry", node.initialBank === "movie" ? 12 : 0);
        else host.querySelector('[data-cmd="back"]').focus();
      } else if (lookup) focusAt("result", 0);
      else if (focusArea === "tab") focusAt("tab", order.indexOf(tab));
      else if (focusArea === "group" && tab !== "home") focusAt("group", group);
      else focusAt("item", 0);
    } else if (keepFocus && focused.dataset.area) {
      host
        .querySelector('[data-area="' + focused.dataset.area + '"][data-index="' + focused.dataset.index + '"]')
        ?.focus({ preventScroll: true });
    }
  }
  function chooseTab(id) {
    tab = id;
    group = 0;
    stack = [];
    mainPage = 0;
    focusArea = "tab";
    $("emu-search").value = "";
    $("emu-gaps").checked = false;
    render(true);
  }
  function choose(v) {
    const selected = stack.at(-1);
    if (!selected?.control || dial.memory()) return;
    if (api.set(selected.control, v)) {
      stack.pop();
      render(true, selected);
    }
  }
  function selectKeyPage(index) {
    const node = stack.at(-1);
    const page = children(node)[index];
    if (!page) return;
    node.selectedSection = page.id;
    render();
    focusAt("keypage", index);
  }
  function highlightAssignment(e) {
    const cell = e.target.closest(".custom-fn-slot");
    if (cell) {
      const heading = cell.closest("section").querySelector(".custom-fn-current");
      for (const label of host.querySelectorAll(".custom-fn-current"))
        label.textContent = label === heading ? assignment(menuRows[Number(cell.dataset.index)]) : "";
      return;
    }
    const key = e.target.closest(".custom-key-row, .custom-key-spot");
    if (!key) return;
    for (const peer of host.querySelectorAll(".custom-key-row, .custom-key-spot")) {
      peer.classList.toggle("highlight", peer.dataset.index === key.dataset.index);
    }
  }
  host.addEventListener("focusin", highlightAssignment);
  host.addEventListener("pointerover", highlightAssignment);
  host.addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b || !host.contains(b)) return;
    const i = Number(b.dataset.index);
    switch (b.dataset.area) {
      case "tab":
        chooseTab(order[i]);
        break;
      case "group":
        group = i;
        stack = [];
        focusArea = "group";
        render(true);
        break;
      case "item":
      case "entry":
      case "keyspot":
        openItem(menuRows[i], b.dataset.area, i);
        break;
      case "keypage":
        selectKeyPage(i);
        break;
      case "choice":
        choose(actions[i]);
        break;
      case "shootmode": {
        if (!dial.selectMenu(dial.options()[i])) break;
        const previous = stack.pop();
        if (dial.memory()) {
          stack.push(previous, { ...memoryPanel(), returnArea: "shootmode", returnIndex: i });
          render(true);
        } else render(true, previous);
        break;
      }
      case "result": {
        const h = searchRows[i];
        tab = h.id;
        group = h.gi;
        openItem(h.item, "result", i);
        break;
      }
    }
    if (b.dataset.cmd === "back") back();
    if (b.dataset.cmd === "page") {
      mainPage = 1 - mainPage;
      render(true);
    }
  });
  host.addEventListener("submit", (e) => {
    if (e.target.id !== "sony-edit-form") return;
    e.preventDefault();
    const control = api.control(stack.at(-1)?.control);
    if (control) choose(e.target.elements.value.value + (control.range?.unit || ""));
  });
  host.addEventListener("keydown", (e) => {
    if (e.key === "Escape" || (e.key === "Backspace" && e.target.tagName !== "INPUT")) {
      e.preventDefault();
      back();
      return;
    }
    const key = e.target.closest("button");
    if (key?.matches(".custom-fn-slot") && ["ArrowLeft","ArrowRight","ArrowUp","ArrowDown","Home","End"].includes(e.key)) {
      e.preventDefault();
      const i = Number(key.dataset.index), col = i % 6;
      const start = i - col, last = menuRows.length - 1;
      const next = {
        ArrowLeft:Math.max(start,i-1), ArrowRight:Math.min(start+5,i+1),
        ArrowUp:i >= 6 ? i-6 : i, ArrowDown:i+6 <= last ? i+6 : i, Home:start, End:start+5
      };
      focusAt("entry", next[e.key]);
      return;
    }
    if (key?.dataset.area === "keypage" && ["ArrowLeft","ArrowRight","ArrowUp","ArrowDown","Home","End"].includes(e.key)) {
      e.preventDefault();
      const vertical = getComputedStyle(key.parentElement).flexDirection === "column";
      if (e.key === (vertical ? "ArrowRight" : "ArrowDown")) focusAt("entry", 0);
      else {
        const last = host.querySelectorAll('[data-area="keypage"]').length - 1, i = Number(key.dataset.index);
        const step = e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : 1;
        selectKeyPage(e.key === "Home" ? 0 : e.key === "End" ? last : Math.max(0, Math.min(last, i + step)));
      }
      return;
    }
    if (e.target.tagName === "INPUT" || !e.key.startsWith("Arrow")) return;
    const b = e.target.closest("button"),
      area = b?.dataset.area,
      i = Number(b?.dataset.index);
    if (!area) return;
    e.preventDefault();
    const n = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (n && area === "tab") {
      chooseTab(order[(i + n + order.length) % order.length]);
      return;
    }
    if (n && area === "group") {
      group = Math.max(0, Math.min(i + n, groups(tab).length - 1));
      focusArea = "group";
      render(true);
      return;
    }
    if (n) {
      focusAt(area, i + n);
      return;
    }
    if (e.key === "ArrowLeft") {
      if (stack.length) {
        back();
        return;
      }
      if (area === "item" && tab !== "home") {
        focusArea = "group";
        focusAt("group", group);
      } else focusAt("tab", order.indexOf(tab));
    } else if (area === "tab") {
      focusAt(tab === "home" ? "item" : "group", tab === "home" ? 0 : group);
    } else if (area === "group") {
      focusArea = "item";
      focusAt("item", 0);
    } else b.click();
  });
  $("emu-language").addEventListener("change", (e) => {
    language = e.target.value;
    stack = [];
    render();
    api.languageChanged();
  });
  $("emu-search").addEventListener("input", () => {
    stack = [];
    render();
  });
  $("emu-gaps").addEventListener("change", () => {
    stack = [];
    render();
  });
  document.querySelector(".emu-dial").addEventListener("click", (e) => {
    if (!e.target.dataset.mode) return;
    const choosing = stack.at(-1)?.shootMode;
    mode = e.target.dataset.mode;
    stack = [];
    group = 0;
    mainPage = 0;
    if (choosing && dial.viaMenu()) stack = [shootModeItem];
    else if (dial.memory()) stack = [memoryPanel()];
    render();
  });
  return {
    render,
    controlName,
    settingValue,
    reset() {
      stack = dial.memory() ? [memoryPanel()] : [];
      render();
    }
  };
};
