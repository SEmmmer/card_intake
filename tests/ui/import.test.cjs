const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { JSDOM } = require('jsdom');

const html = fs.readFileSync(path.join(__dirname, '../../ui/index.html'), 'utf8');
const plain = value => JSON.parse(JSON.stringify(value));
const settle = async () => { for (let i = 0; i < 5; i++) await new Promise(resolve => setImmediate(resolve)); };

// The real page with a mocked Tauri bridge. `options` changes the card report, the
// ledger, cameras, the saved unfinished import and Lightroom catalogs.
async function app(t, network = true, options = {}) {
  const dom = new JSDOM(html, { runScripts: 'outside-only', url: 'http://tauri.localhost/' });
  t.after(() => dom.window.close());
  const { window } = dom;
  const calls = [], timers = new Map();
  const removalTimeouts = [];
  const setTimeout = window.setTimeout.bind(window);
  window.setTimeout = (fn, ms) => {
    if (ms === 5000) { removalTimeouts.push(fn); return -removalTimeouts.length; }
    return setTimeout(fn, ms);
  };
  const fixture = {
    roots: [{ root: 'E:\\', has_sony_video: true }],
    ledger: { cards: [{ id: 'CARD-ID', volume_id: 'CARD-ID', registered: true, first_seen: '2026-11-06T12:00:00', last_seen: '2026-11-06T12:00:00', insertions: 1 }], cameras: [], imports: [] },
    request: null, channel: null, finish: null,
    pending: options.pending || null,
    catalogs: options.catalogs || [],
    cameras: options.cameras || { cameras: [a7r6()], shared: { path: null, synced: false, error: null, folders: 0 } },
    library: null,
    settings: plain(options.settings || { folded: [], not_mine_cards: [], not_mine_cameras: [] }),
    offline: plain(options.offline || { folder: 'C:\\Pictures\\Card Intake Offline', drives: [], candidates: [] }),
    nas: { root: '\\\\NAS\\photos', connected: true, network, free_bytes: 1e12, source: 'settings' }
  };
  window.setInterval = (fn, ms) => { timers.set(ms, fn); return ms; };
  const report = {
    root: 'E:\\', volume: { id: 'CARD-ID', name: 'Camera card', filesystem: 'exFAT', total_bytes: 240e9, free_bytes: 200e9 },
    drive: options.drive || { bus: 'USB', product: 'MRW-G3', card_serial: null },
    health: options.health || null,
    details: options.details || {},
    profiles: options.profiles || [],
    card_key: options.cardKey || 'CARD-ID',
    photos: 2, photo_bytes: 200, videos: 1, video_bytes: 100,
    camera: options.camera === undefined ? { model: 'ILCE-7RM6', serial: '03506694', shutter_count: 894 } : options.camera,
    scan_ms: 12, times: { exif: 2, sidecar: 1, file_time: 0 },
    groups: options.groups || [{ date: '2026-11-06', first: '2026-11-06T17:00:00', last: '2026-11-06T21:00:00', photos: 2, photo_bytes: 200, videos: 1, video_bytes: 100 }],
    destinations: options.destinations || [],
    offline_destinations: options.offlineDestinations || []
  };
  window.__TAURI__ = { core: {
    Channel: class { onmessage() {} },
    invoke: (command, args) => {
      calls.push({ command, args });
      if (Object.hasOwn(options.emulator || {},command)) return options.emulator[command](args);
      switch (command) {
        case 'current_profiles': return Promise.resolve(options.currentProfiles || []);
        case 'read_current_profile': return options.readProfile(args);
        case 'profile_write_targets': return Promise.resolve(plain(options.writeTargets || []));
        case 'save_card_profiles': return options.saveProfiles(args);
        case 'write_current_profile': return options.writeProfile(args);
        case 'compare_current_profiles': return options.compareProfiles(args);
        case 'confirm_profile_mapping': return options.confirmMapping(args.confirmation);
        case 'list_cards': return Promise.resolve(fixture.roots);
        case 'read_card':
          if (fixture.removedCard && fixture.removedCard.id === report.card_key) {
            fixture.ledger.cards.push({ ...fixture.removedCard, registered: false, insertions: 1, formats: 0, health: [] });
            fixture.removedCard = null;
          }
          return Promise.resolve(report);
        case 'get_ledger': return Promise.resolve(fixture.ledger);
        case 'nas_status': return Promise.resolve(fixture.nas);
        case 'cancel_import': return Promise.resolve();
        case 'get_pending_import': return Promise.resolve(fixture.pending);
        case 'get_lightroom_settings': return Promise.resolve({ settings: { executable: 'C:\\Adobe\\Lightroom.exe', template: 'C:\\Empty.lrcat', catalog_root: 'D:\\LrC Catalogs', presets: null }, plugin: PLUGIN, presets_installed: 0 });
        case 'save_lightroom_settings': return Promise.resolve({ settings: args.settings, plugin: PLUGIN, presets_installed: args.settings.presets ? 98 : 0 });
        case 'lightroom_catalogs': return Promise.resolve(fixture.catalogs);
        case 'delivery_states': return Promise.resolve(fixture.deliveries || options.deliveries || []);
        case 'plan_delivery': return new Promise((resolve, reject) => { fixture.plan = resolve; fixture.planError = reject; });
        case 'deliver': return new Promise((resolve, reject) => { fixture.deliver = resolve; fixture.deliverError = reject; });
        case 'get_delivery_settings': return Promise.resolve(options.delivery || { deliver_to: '', url: '', has_key: false, library_id: '', libraries: [] });
        case 'save_delivery_settings':
          fixture.deliverySaved = args.settings;
          return Promise.resolve({ deliver_to: args.settings.deliver_to, url: args.settings.url, has_key: true, library_id: 'lib1', libraries: [{ id: 'lib1', name: 'MyPhoto', assetCount: 42, importPaths: ['/photos/MyPhoto'] }] });
        case 'get_settings': return Promise.resolve(fixture.settings);
        case 'get_offline_copies': return Promise.resolve(plain(fixture.offline));
        case 'check_offline_folder': return Promise.resolve(options.offlineCheck || { path: args.path, ok: true, items: [{ status: 'pass', title: 'On this computer', detail: args.path }] });
        case 'save_offline_folder':
          if (!options.offlineCheck || options.offlineCheck.ok) fixture.offline.folder = args.path;
          return Promise.resolve(options.offlineCheck || { path: args.path, ok: true, items: [{ status: 'pass', title: 'Folder can be created', detail: args.path }] });
        case 'check_init_backup': return Promise.resolve(options.initCheck || { ok: true, items: [{ status: 'pass', title: 'Initialized: created .card-intake-demo', detail: 'Backup drive' }], drive: { uuid: 'demo', label: 'Trip' } });
        case 'forget_backup': fixture.offline.drives = fixture.offline.drives.filter(d => d.uuid !== args.uuid); return Promise.resolve();
        case 'eject_backup': fixture.offline.drives.forEach(d => { if (d.uuid === args.uuid) d.root = null; }); return Promise.resolve();
        case 'back_up_now':
        case 'send_to_nas':
          fixture.copyChannel = args.onProgress;
          return new Promise((resolve, reject) => { fixture.copyFinish = res => {
            if (res.sent) { const r = fixture.ledger.imports.find(r => r.started_at === args.importId); r.sent = res.sent; r.nas_root = fixture.nas.root; }
            resolve(res);
          }; fixture.copyError = reject; });
        case 'delete_laptop_copy':
          if (options.deleteError) return Promise.reject(options.deleteError);
          fixture.ledger.imports.find(r => r.started_at === args.importId).laptop_deleted = !options.deleted || options.deleted.complete;
          return Promise.resolve(options.deleted || { deleted: 2, kept: [], errors: [], complete: true });
        case 'mark_not_mine_card':
        case 'mark_not_mine_camera':
          if (options.markError) return Promise.reject(options.markError);
          if (command.endsWith('card')) (fixture.settings.not_mine_cards ||= []).push({ key: args.cardKey, capacity_bytes: 256e9, sd_class: 'SDXC' });
          else (fixture.settings.not_mine_cameras ||= []).push({ model: args.model, serial: args.serial, internal_serial: args.internalSerial });
          return Promise.resolve(plain(fixture.settings));
        case 'forget_not_mine_card':
          fixture.settings.not_mine_cards = (fixture.settings.not_mine_cards || []).filter(c => c.key !== args.cardKey);
          return Promise.resolve(plain(fixture.settings));
        case 'forget_not_mine_camera':
          fixture.settings.not_mine_cameras = (fixture.settings.not_mine_cameras || []).filter(c => !(c.model === args.model && (args.serial ? c.serial === args.serial : c.internal_serial === args.internalSerial)));
          return Promise.resolve(plain(fixture.settings));
        case 'save_folded': fixture.folded = args.folded; return Promise.resolve(null);
        case 'open_in_lightroom': return Promise.resolve(fixture.launch || { catalog: 'D:\\LrC Catalogs\\2026\\2026-11-06_Tokyo\\2026-11-06_Tokyo.lrcat', name: '2026-11-06_Tokyo', already_open: false });
        case 'finish_catalog': return Promise.resolve({ name: '2026-11-06_Tokyo', stored: '\\\\NAS\\photos\\2026\\2026-11-06_Tokyo\\_catalog' });
        case 'get_cameras': return Promise.resolve(fixture.cameras);
        case 'read_card_shutter': return options.holdShutter ? new Promise(resolve => { fixture.finishShutter = resolve; }) : Promise.resolve(fixture.cameras);
        case 'register_camera':
          if (options.registerError) return Promise.reject(options.registerError);
          if (options.camerasAfterRegister) fixture.cameras = options.camerasAfterRegister;
          else if (!fixture.cameras.cameras.some(c => c.model === args.model && c.serial === args.serial)) fixture.cameras.cameras.push({ ...a7r6(), model: args.model, serial: args.serial, internal_serial: args.internalSerial });
          return Promise.resolve(fixture.cameras);
        case 'register_card':
          if (options.registerError) return Promise.reject(options.registerError);
          fixture.ledger.cards.forEach(c => { if (c.id === args.cardKey) c.registered = true; });
          return Promise.resolve(plain(fixture.ledger));
        case 'merge_cards':
          if (options.mergeError) return Promise.reject(options.mergeError);
          Object.assign(fixture.ledger, options.ledgerAfterMerge);
          return Promise.resolve(plain(fixture.ledger));
        case 'remove_camera':
          if (options.removeCameraError) return Promise.reject(options.removeCameraError);
          fixture.cameras = options.camerasAfterRemove || {
            ...fixture.cameras,
            cameras: fixture.cameras.cameras.filter(c => !(c.model === args.model && (args.serial ? c.serial === args.serial : c.internal_serial === args.internalSerial)))
          };
          return Promise.resolve(fixture.cameras);
        case 'remove_card':
          if (options.removeCardError) return Promise.reject(options.removeCardError);
          fixture.removedCard = fixture.ledger.cards.find(c => c.id === args.cardKey);
          fixture.ledger.cards = fixture.ledger.cards.filter(c => c.id !== args.cardKey);
          return Promise.resolve(plain(fixture.ledger));
        case 'read_card_health':
          if (options.ledgerAfterHealth) Object.assign(fixture.ledger, options.ledgerAfterHealth);
          return Promise.resolve(options.healthAnswer);
        case 'cancel_library_scan': return Promise.resolve();
        case 'eject_card':
          if (options.ejectError) return Promise.reject(options.ejectError);
          fixture.roots = fixture.roots.filter(r => r.root !== args.root);
          return Promise.resolve();
        case 'scan_library':
          fixture.libraryChannel = args.onProgress;
          return new Promise(resolve => { fixture.library = resolve; });
        case 'start_import':
          fixture.request = args.request;
          fixture.requests = (fixture.requests || []).concat([args.request]);
          fixture.pending = { request: { ...args.request, nas_root: fixture.nas.root }, eject: args.request.eject };
          fixture.channel = args.onProgress;
          return new Promise(resolve => { fixture.finish = result => { fixture.ledger.imports.unshift(result); if (result.status === 'complete') fixture.pending = null; resolve(result); }; });
        case 'ftp_preview': return Promise.resolve(plain(options.ftpPreview || { root: null, preview: null, error: null }));
        case 'save_ftp_folder':
          fixture.settings.ftp_root = args.path || null;
          return Promise.resolve({ ok: true, root: args.path || null, detail: 'Saved.' });
        default: throw new Error('Unexpected command: ' + command);
      }
    }
  } };
  if (options.ledger) Object.assign(fixture.ledger, options.ledger);
  for (const file of ['sony-menu.js','sony-mode-dial.js','sony-customize.js','sony-screen.js','sony-emulator.js','profile-page.js']) {
    window.eval(fs.readFileSync(path.join(__dirname, '../../ui', file), 'utf8'));
  }
  window.eval(window.document.querySelector('script:not([src])').textContent);
  await settle();
  const $ = selector => window.document.querySelector(selector);
  const type = (selector, value) => { $(selector).value = value; $(selector).dispatchEvent(new window.Event('input')); };
  const last = command => plain(calls.filter(c => c.command === command).pop().args);
  return { window, fixture, calls, timers, removalTimeouts, $, type, last };
}

const PLUGIN = 'C:\\Users\\me\\AppData\\Roaming\\Adobe\\Lightroom\\Modules\\CardIntake.lrplugin';
const cardDay = date => ({ date, first: date + 'T17:00:00', last: date + 'T21:00:00', photos: 2, photo_bytes: 200, videos: 1, video_bytes: 100 });

function result(overrides = {}) {
  return {
    status: 'complete', root: 'E:\\', nas_root: '\\\\NAS\\photos', card_id: 'CARD-ID', card_key: 'CARD-ID',
    started_at: '2026-11-06T22:00:00', finished_at: '2026-11-06T22:01:00',
    total_files: 4, total_bytes: 310, copied_files: 4, skipped_files: 0, verified_files: 4,
    completed_bytes: 310, photos: 2, videos: 1, skipped_elsewhere: 0, found_in: [], camera: 'ILCE-7RM6',
    average_bytes_per_sec: 705e6, shoots: ['2026\\2026-11-06_Tokyo'], error: null, warnings: [], ejected: false,
    ...overrides
  };
}

// The NAS already has 2026-11-06_夜景 holding one of the card's photos and its clip.
const existing = [{
  date: '2026-11-06', suggested_title: '夜景',
  folders: [{ name: '2026-11-06_夜景', title: '夜景', photos: 1, videos: 1, bytes: 200 }],
  photos_on_nas: 1, videos_on_nas: 1, photo_bytes_on_nas: 100, video_bytes_on_nas: 100
}];

test('camera profiles show decoded fields, current and the verified NAS location after ejection', async t => {
  const profile = { source: 'SONY/SETTING/7RM6/CAMSET/BIRDS.DAT', kind: 'Sony camera settings',
    model: 'ILCE-7RM6', size: 12345, fields: [['MR1', 'Birds <flight>']] };
  const a = await app(t, true, { profiles: [profile] });
  assert.match(a.$('#camera-tag').textContent, /Shot on/);
  assert.match(a.$('.profile-list').textContent, /MR1 · Birds <flight>/);
  assert.equal(a.$('.profile-list flight'), null);
  a.$('#start').click();
  assert.equal(a.fixture.request.camera_serial, '03506694');
  const saved = { profile, current: 'C:/cache/profile/current/BIRDS.DAT',
    backup: { path: '2026/2026-11-06_Tokyo/profile/version/BIRDS.DAT', status: 'unchanged' } };
  a.fixture.finish(result({ profiles: [saved], ejected: true }));
  await settle();
  assert.match(a.$('#done .profile-list').textContent, /Already backed up on NAS/);
  assert.match(a.$('#history .profile-list').textContent, /current\/BIRDS.DAT/);
});

test('a profile-only shoot shows its model and can start an import', async t => {
  const a = await app(t, true, { camera: null, profiles: [{ source: 'NCSET010.BIN', kind: 'Nikon menu settings', model: 'Nikon Z 9', size: 3500 }],
    groups: [{...cardDay('2026-11-06'), photos: 0, photo_bytes: 0, videos: 0, video_bytes: 0}] });
  assert.equal(a.$('#camera-tag').textContent, 'From camera profile Nikon Z 9');
  assert.equal(a.$('#camera-tag button'), null);
  assert.equal(a.$('#start').disabled, false);
  assert.match(a.$('#summary').textContent, /camera profiles/);
  a.$('#start').click();
  assert.equal(a.fixture.request.shoots[0].date, '2026-11-06');
});

test('the card header lists distinct profile models safely and also handles unidentified settings', async t => {
  const profile = { source: 'CAMSET01.DAT', kind: 'Sony camera settings', size: 100, model: 'ILCE-7RM6' };
  const a = await app(t, true, { camera: null, profiles: [profile, profile, { ...profile, model: '<b>Nikon</b>' }] });
  assert.equal(a.$('#camera-tag').textContent, 'From camera profiles ILCE-7RM6, <b>Nikon</b>');
  assert.equal(a.$('#camera-tag b b'), null);
  const unknown = await app(t, true, { camera: null, profiles: [{ ...profile, model: null }] });
  assert.equal(unknown.$('#camera-tag').textContent, 'Camera settings on card');
});

test('the three pages switch without interrupting a running import', async t => {
  const a = await app(t);
  a.$('#start').click();
  const request = a.fixture.request;
  a.$('#tab-imports').click();
  assert.equal(a.$('#page-intake').hidden, true);
  assert.equal(a.$('#page-imports').hidden, false);
  assert.ok(a.$('#page-imports').contains(a.$('#history')));
  a.$('#tab-imports').dispatchEvent(new a.window.KeyboardEvent('keydown', {key:'ArrowRight',bubbles:true}));
  await settle();
  assert.equal(a.$('#tab-profiles').getAttribute('aria-selected'), 'true');
  assert.match(a.$('#profile-state').textContent, /No current profiles/);
  a.$('#tab-intake').click();
  a.fixture.finish(result());
  await settle();
  assert.equal(a.fixture.request, request);
  assert.match(a.$('#done').textContent, /Import complete/);
  assert.equal(a.$('#page-intake').hidden, false);
});

test('a single card can populate an empty profile library directly and retry without a NAS', async t => {
  const card = {root:'E:\\',id:'CARD-ID',serial:null,label:'SDXC'};
  const files = [], source = 'SONY/CAMSET/CAMSET01.DAT', directory = 'C:\\cache\\profile\\current';
  let finish;
  const a = await app(t,false,{
    currentProfiles:files, writeTargets:[card],
    saveProfiles:() => new Promise(resolve => { finish=resolve; }),
    readProfile:async () => ({profile:{source,size:10,kind:'Camera settings',fields:[]},card_source:source,
      path:directory+'\\'+source,digest:'current',raw_pages:1,section:0,sections:[],rows:[],highlights:[]})
  });
  const click = async id => { a.$(id).click(); await settle(); };
  await click('#tab-profiles');
  assert.equal(a.$('#profile-content').hidden,true);
  assert.equal(a.$('#profile-save').textContent,'将sd卡中的配置文件保存到电脑');
  assert.equal(a.$('#profile-source-picker').hidden,true);
  assert.equal(a.$('#profile-save').disabled,false);
  await click('#profile-save');
  assert.deepEqual(a.last('save_card_profiles'),{card:{root:card.root,id:card.id,serial:null},camera:'ILCE-7RM6',cameraSerial:'03506694'});
  assert.equal(a.$('#profile-save').disabled,true);
  await click('#profile-save');
  assert.equal(a.calls.filter(c=>c.command==='save_card_profiles').length,1);
  files.push({key:'another',size:20,modified:'2026-12-02'},{key:source,size:10,modified:'2026-12-01'});
  finish({directory,keys:[source],updated:1,error:null}); await settle();
  assert.equal(a.$('#profile-content').hidden,false);
  assert.equal(a.$('#profile-files').value,source);
  assert.deepEqual(a.last('read_current_profile'),{key:source,section:0});
  assert.match(a.$('#profile-save-status').textContent,/已保存 1 个配置文件/);
  assert.ok(a.$('#profile-save-status').textContent.includes(directory));
  await click('#profile-save');
  finish({directory,keys:[source],updated:0,error:null}); await settle();
  assert.match(a.$('#profile-save-status').textContent,/1 个配置与本地相同，已跳过/);
  assert.equal(a.calls.filter(c=>c.command==='read_current_profile').length,1);
  assert.ok(!a.calls.some(c=>['start_import','write_current_profile','write_edited_profile'].includes(c.command)));
});

test('saving profiles requires an independent source choice and handles empty, swapped and missing cards', async t => {
  const targets = [
    {root:'E:\\',id:'CARD-ID',serial:'replacement',label:'SD A'},
    {root:'F:\\',id:'other',serial:null,label:'SD B'}
  ];
  let failure = false;
  const a = await app(t,true,{writeTargets:targets,saveProfiles:async () => {
    if (failure) throw new Error('Card replaced');
    return {directory:'local',keys:[],updated:0,error:null};
  }});
  const click = async id => { a.$(id).click(); await settle(); };
  const select = (id,index) => {
    a.$(id).selectedIndex=index;
    a.$(id).dispatchEvent(new a.window.Event('change'));
  };
  await click('#tab-profiles');
  assert.equal(a.$('#profile-source-picker').hidden,false);
  assert.equal(a.$('#profile-save').disabled,true);
  select('#profile-target',2);
  assert.equal(a.$('#profile-save').disabled,true);
  select('#profile-source',1);
  assert.equal(a.$('#profile-target').selectedIndex,2);
  await click('#profile-save');
  assert.deepEqual(a.last('save_card_profiles'),{card:{root:'E:\\',id:'CARD-ID',serial:'replacement'},camera:null,cameraSerial:null});
  assert.match(a.$('#profile-save-status').textContent,/未找到/);
  select('#profile-source',2);
  failure=true;
  await click('#profile-save');
  assert.equal(a.last('save_card_profiles').card.id,'other');
  assert.match(a.$('#profile-save-status').textContent,/保存配置失败.*Card replaced/);
  targets.length=0;
  a.timers.get(2000)(); await settle();
  assert.equal(a.$('#profile-save').disabled,true);
  targets.push({root:'F:\\',id:'new',serial:null,label:'SD C'});
  a.timers.get(2000)(); await settle();
  assert.match(a.$('#profile-save-status').textContent,/SD C/);
  assert.equal(a.$('#profile-save').disabled,false);
});

test('profile restore binds the card, original path and version, and confirms a different file separately', async t => {
  const source = 'PRIVATE\\SONY\\CAMSET\\CAMSET01.DAT';
  const file = {key:'SONY/CAMSET/CAMSET01.DAT',size:100,modified:'2026-12-01'};
  const targets = [];
  const card = {root:'E:\\',id:'after-format',serial:'camera-card-1',label:'CFexpress'};
  const other = {root:'F:\\',id:'other',serial:null,label:'SD'};
  const existing = {bytes:8,xxh64:'1111222233334444'};
  const check = {bytes:100,xxh64:'abcde01234567890'};
  let response = {status:'conflict',path:card.root + source,existing};
  const a = await app(t,true,{
    currentProfiles:[file], writeTargets:targets,
    readProfile:async () => ({profile:{source,size:file.size,kind:'Camera settings',fields:[]},card_source:source,digest:'current',
      raw_pages:1,section:0,sections:[],rows:[],highlights:[]}),
    writeProfile:async () => { if (response instanceof Error) throw response; return response; }
  });
  const poll = async () => { a.timers.get(2000)(); await settle(); };
  const click = async id => { a.$(id).click(); await settle(); };
  const writes = () => a.calls.filter(c => c.command === 'write_current_profile').length;
  await click('#tab-profiles');
  assert.equal(a.$('#profile-write').disabled,true);
  assert.match(a.$('#profile-write-status').textContent,/Insert a camera card/);
  targets.push(card,other); await poll();
  assert.equal(a.$('#profile-write').disabled,true);
  assert.equal(a.$('#profile-target').value,'');
  a.$('#profile-target').selectedIndex=1;
  a.$('#profile-target').dispatchEvent(new a.window.Event('change'));
  assert.equal(a.$('#profile-destination').textContent,card.root + source);
  assert.equal(writes(),0);
  await click('#profile-write');
  const request = {target:{root:card.root,id:card.id,serial:card.serial},selection:{key:file.key,digest:'current',source,replace:null}};
  assert.deepEqual(a.last('write_current_profile'),request);
  assert.equal(a.$('#profile-conflict').hidden,false);
  await click('#profile-keep'); assert.equal(writes(),1);
  assert.equal(a.$('#profile-conflict').hidden,true);
  await click('#profile-write');
  response = {status:'written',path:card.root + source,check};
  await click('#profile-replace');
  assert.deepEqual(a.last('write_current_profile').selection.replace,existing);
  assert.match(a.$('#profile-write-status').textContent,/Written.*Verified 100 bytes.*abcde01234567890/);
  response.status='identical'; await click('#profile-write');
  assert.match(a.$('#profile-write-status').textContent,/Already identical/);
  response = {status:'conflict',path:card.root + source,existing}; await click('#profile-write');
  targets.splice(0,2,{...card,id:'swapped'}); await poll();
  assert.equal(a.$('#profile-conflict').hidden,true);
  assert.equal(a.$('#profile-write').disabled,false);
  response = new Error('Card disconnected'); await click('#profile-write');
  assert.equal(a.last('write_current_profile').target.id,'swapped');
  assert.equal(a.last('write_current_profile').selection.replace,null);
  assert.match(a.$('#profile-write-status').textContent,/Card disconnected/);
});

test('profiles open the latest cached slot, page and filter entries, compare and save a checked mapping', async t => {
  const slots = [{key:'new',modified:'2026-12-01',size:100},{key:'old',modified:'2026-11-30',size:90}];
  const usbTest = 'USB test in still-photo A mode · ILCE-7RM6 firmware 1.01 · 2026-12-01 · PTP 0xD287';
  let saved;
  const a = await app(t,true,{
    currentProfiles:slots,
    readProfile:async ({key,section}) => ({
      profile:{source:'CAMSET01.DAT',size:100,kind:'Sony settings',model:'Test',fields:[['CAMSET header version','1.00']]},
      path:'current/' + key,mapping_path:'profile/mapping.json',digest:'current-digest',layout:'known-layout',raw_pages:0,section,
      sections:[{name:'Global',count:33},{name:'Memory 1',count:1}],total:34,
      highlights:[{status:'confirmed',fields:[['ISO sensitivity','Auto']],source:usbTest}],
      rows:Array.from({length:section ? 1 : 33},(_,i)=>({id:'0x' + (1000+i).toString(16),offset:100+i,raw:'01',size:1,count:1,preview:'1',
        fields:saved && i===32 ? [[saved.name,saved.value]] : i===0 ? [['Color temperature','5000 K']] : i===1 ? [['ISO sensitivity','Auto']] : [],
        source:saved && i===32 ? 'Local mapping' : i===1 ? usbTest : '',
        status:saved && i===32 ? 'confirmed' : i===0 ? 'inferred' : i===1 ? 'confirmed' : 'unknown'}))
    }),
    confirmMapping:async confirmation=>{saved=confirmation;},
    compareProfiles:async ()=>({counts:[1,0],previous:{132:'00'}})
  });
  a.$('#tab-profiles').click(); await settle();
  assert.deepEqual(a.last('read_current_profile'),{key:'new',section:0});
  assert.equal(a.$('#profile-overview .prof-highlight').textContent,'ISO sensitivityAuto');
  assert.equal(a.$('#profile-raw-count').hidden,true);
  const statusFilter=a.$('#profile-status');
  statusFilter.value='known'; statusFilter.dispatchEvent(new a.window.Event('change'));
  const measured=a.$('.prof-row');
  assert.equal(measured.querySelector('summary').textContent,'ISO sensitivityAuto');
  measured.open=true; measured.dispatchEvent(new a.window.Event('toggle'));
  const technical=Array.from(measured.querySelectorAll('details')).find(el=>el.querySelector('summary').textContent==='Technical details');
  assert.equal(technical.open,false);
  assert.ok(technical.textContent.includes('Confirmed on camera · ' + usbTest));
  assert.ok(technical.textContent.includes('0x3e9'));
  statusFilter.value='inferred'; statusFilter.dispatchEvent(new a.window.Event('change'));
  assert.equal(a.window.document.querySelectorAll('.prof-row').length,1);
  assert.equal(statusFilter.selectedOptions[0].textContent,'Inferred from scale (1)');
  assert.equal(a.$('.prof-row summary').textContent,'Color temperature5000 K');
  statusFilter.value='all'; statusFilter.dispatchEvent(new a.window.Event('change'));
  assert.equal(a.window.document.querySelectorAll('.prof-row').length,30);
  a.$('#profile-next').click(); assert.equal(a.window.document.querySelectorAll('.prof-row').length,3);
  a.$('#profile-compare').value='old';
  a.$('#profile-compare').dispatchEvent(new a.window.Event('change')); await settle();
  assert.match(a.$('#profile-compare-note').textContent,/1 record differs across all sections/);
  assert.equal(a.window.document.querySelectorAll('.prof-row').length,1);
  const row=a.$('.prof-row'); row.open=true; row.dispatchEvent(new a.window.Event('toggle'));
  assert.match(row.textContent,/Previous raw bytes00/);
  const form=row.querySelector('form');
  form.elements.setting.value='My <setting>'; form.elements.observed.value='On';
  form.dispatchEvent(new a.window.Event('submit',{bubbles:true,cancelable:true})); await settle();
  assert.deepEqual(plain(saved),{key:'new',digest:'current-digest',section:0,offset:132,name:'My <setting>',value:'On'});
  assert.equal(a.$('.prof-row summary').textContent,'My <setting>On');
  assert.equal(a.$('#profile-rows setting'),null);
  a.type('#profile-search','no such menu'); assert.match(a.$('#profile-rows').textContent,/No entries match/);
  a.$('#profile-section').value='1';a.$('#profile-section').dispatchEvent(new a.window.Event('change'));await settle();
  assert.deepEqual(a.last('read_current_profile'),{key:'new',section:1});
  assert.match(a.$('#profile-overview').textContent,/Global settingsISO sensitivityAuto/);
  const global = a.$('#profile-overview details');
  assert.equal(global.querySelector('summary').textContent,'Global settings');
  assert.equal(global.open,false);
});

test('Sony emulator preserves drafts, reviews linked changes and requires a fresh double-click for a saved card copy', async t => {
  const choices=['JPEG','HEIF (4:2:2)'], cards=[{root:'E:\\',id:'card',serial:'one',label:'Sony SD'}];
  const original={key:'model/SONY/CAMSET/CAMSET01.DAT',digest:'camera',version:null}; let saved, preparations=0;
  const controls=(version)=>[{name:'JPEG/HEIF switch',choices,value:version?choices[1]:choices[0]},
    {name:'Still image file format',choices:['JPEG','HEIF'],value:version?'HEIF':'JPEG'}];
  const changed=[{name:'JPEG/HEIF switch',before:'JPEG',after:choices[1]},{name:'Still image file format',before:'JPEG',after:'HEIF'}];
  const a=await app(t,true,{writeTargets:cards,currentProfiles:[{key:original.key,size:100,modified:'today'}],
    readProfile:async()=>({profile:{source:'CAMSET01.DAT',size:100,kind:'Sony camera settings',model:'ILCE-7RM6',fields:[]},
      digest:original.digest,raw_pages:0,section:0,total:0,sections:[{name:'Global',count:0}],rows:[],highlights:[]}),
    emulator:{
      open_profile_emulator:async({base})=>({controls:controls(base.version),versions:saved?[saved]:[],memories:[],picture_profiles:[]}),
      preview_profile_edits:async({edits})=>{assert.deepEqual(plain(edits),[{name:'JPEG/HEIF switch',value:choices[1]}]);return changed;},
      save_profile_edits:async({base,id,label})=>{assert.deepEqual(plain(base),original);return saved={key:base.key,id,digest:'edit',changes:changed,label};},
      prepare_edited_profile_write:async({base})=>{assert.equal(base.version,saved.id);return {token:'ticket'+(++preparations),path:'E:\\SONY\\CAMSET\\CAMSET02.DAT'};},
      write_edited_profile:async({token})=>{assert.equal(token,'ticket'+preparations);return {status:'written',path:'E:\\SONY\\CAMSET\\CAMSET02.DAT'};}
    }});
  const click=async sel=>{a.$(sel).click();await settle();};
  const button=(area,text)=>Array.from(a.window.document.querySelectorAll('#emu-screen [data-area="'+area+'"]')).find(b=>b.textContent.includes(text));
  await click('#tab-profiles');await click('#emulator-tab');
  assert.equal(a.$('#profile-details-panel').hidden,true);
  assert.equal(a.window.document.querySelectorAll('.sony-rail button').length,8);
  a.$('#emu-gaps').click();assert.ok(button('result','高ISO降噪'));
  assert.equal(button('result','拍摄 / 影像质量/记录JPEG/HEIF切换'),undefined);a.$('#emu-gaps').click();
  a.$('[data-mode="movie"]').click();assert.equal(button('item','JPEG/HEIF切换'),undefined);
  a.$('[data-mode="still"]').click();button('item','JPEG/HEIF切换').click();
  button('choice','HEIF (4:2:2)').click();await settle();
  await click('#profile-details-tab');await click('#emulator-tab');await click('#emu-diff-tab');
  assert.equal(a.$('#emu-count').textContent,'2');assert.equal(a.$('#emu-diff ins').textContent,choices[1]);
  assert.match(a.$('#emu-diff').textContent,/文件格式JPEGHEIFLinked/);
  await click('#emu-diff [data-undo]');assert.equal(a.$('#emu-count').textContent,'0');assert.equal(a.$('#emu-save').disabled,true);
  await click('#emu-menu-tab');button('item','JPEG/HEIF切换').click();button('choice','HEIF (4:2:2)').click();await settle();await click('#emu-diff-tab');
  a.type('#emu-label','Night');await click('#emu-save');
  assert.equal(a.$('#emu-version').value,saved.id);assert.equal(a.$('#emu-version').options.length,2);
  assert.equal(a.$('#emu-write-box').hidden,false);assert.equal(a.$('#emu-write-confirm').hidden,true);
  await click('#emu-prepare');assert.match(a.$('#emu-write-path').textContent,/CAMSET02/);
  const pointer=type=>a.$('#emu-write').dispatchEvent(new a.window.MouseEvent(type,{detail:type==='dblclick'?2:1,bubbles:true}));
  pointer('click');assert.equal(a.calls.filter(c=>c.command==='write_edited_profile').length,0);
  await click('#emu-menu-tab');await click('#emu-diff-tab');pointer('dblclick');assert.equal(a.calls.filter(c=>c.command==='write_edited_profile').length,0);
  await click('#emu-prepare');pointer('click');pointer('dblclick');pointer('dblclick');await settle();
  assert.equal(a.calls.filter(c=>c.command==='write_edited_profile').length,1);
  assert.equal(a.calls.filter(c=>c.command==='write_current_profile').length,0);
  assert.match(a.$('#emu-write-status').textContent,/Verified on card/);
  await click('#emu-prepare');await click('#emu-write');
  assert.equal(a.calls.filter(c=>c.command==='write_edited_profile').length,1);
  await click('#emu-write');assert.equal(a.calls.filter(c=>c.command==='write_edited_profile').length,2);
});

test('the emulator catalog and saved edits can be opened without a current camera original', async t => {
  const version={id:'independent-copy',key:'body/SONY/CAMSET/CAMSET01.DAT',label:'Indoor',digest:'edit',
    changes:[{name:'Grid line display',before:'Off',after:'On'}]};
  const a=await app(t,true,{currentProfiles:[],emulator:{saved_profile_edits:async()=>[version],
    open_profile_emulator:async({base})=>{
      assert.equal(base.version,version.id);
      return {controls:[],versions:[version],memories:[],picture_profiles:[]};
    }}});
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  assert.equal(a.$('#emu-version').value,version.id);
  assert.equal(a.window.document.querySelectorAll('.sony-rail button').length,8);
  a.$('#emu-diff-tab').click();await settle();
  assert.match(a.$('#emu-diff').textContent,/关开/);
  assert.equal(a.$('#emu-save-box').hidden,true);
});

test('the menu keeps references and conflicting annotations read-only and scoped to the selected memory', async t => {
  const base={id:'saved',key:'body',digest:'sample',label:'Test',changes:[]};
  const controls=[{name:'Flash compensation',value:'0 EV',choices:['0 EV','+3 EV']}];
  const readings=[
    {id:0x0359,origin:'conflict',fields:[['Flash Compensation','-2.7 EV']]},
    {id:0x0359,origin:'camera',fields:[['Exposure step','0.3 EV']]},
    {id:0x04a3,origin:'reference',fields:[['USB Connection Mode','PC Remote']]},
    {id:0x045a,origin:'same_model',fields:[['Fn Menu (Still): Upper 1','Creative Look'],['Fn Menu (Still): Upper 2','Metering Mode (α1 II reference)']]},
    {id:0x0416,origin:'reference',fields:[['Bluetooth Function','On']]}
  ];
  const memories=[
    {name:'Still MR1',fields:[['Saved exposure','F4']],matches:{'Drive mode':'Single'},menu_readings:[
      {id:0x1462,origin:'reference',fields:[['Custom 1 box position: Y','297']]},
      {id:0x1010,origin:'same_model',fields:[['Test custom base','FL'],['Test unknown base','250']],field_statuses:['reference','unknown']}
    ]},
    {name:'Still MR2',fields:[['Saved exposure','F8']],matches:{},menu_readings:[
      {id:0x1462,origin:'reference',fields:[['Custom 1 box position: Y','373']]}
    ]}
  ];
  const a=await app(t,true,{emulator:{saved_profile_edits:async()=>[base],
    open_profile_emulator:async()=>({versions:[base],controls,readings,memories,picture_details:{PP1:[['Manual knee point','95%']]},
      picture_reference_details:{PP1:[['Black level','0']]}})}});
  const result=q=>{a.type('#emu-search',q);return a.$('#emu-screen [data-area="result"]');};
  const detail=()=>a.$('.sony-detail').textContent;
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  result('-2.7 EV').click();
  assert.match(detail(),/-2.7 EV.*有冲突.*0x0359.*0 EV/);
  assert.equal(a.$('[data-area="choice"]'),null);
  result('0.3 EV').click();assert.match(detail(),/0.3 EV/);
  result('0x04a3').click();assert.match(detail(),/PC Remote.*α1 II 参考/);
  result('0x0416').click();assert.match(detail(),/α1 II 参考.*0x0416/);
  result('照片 Fn · 上排 2').click();assert.match(detail(),/测光模式.*α1 II 参考.*0x045A/);
  result('手动膝点').click();assert.match(detail(),/95%/);
  result('黑电平').click();assert.match(detail(),/α1 II 参考/);
  a.$('[data-detent="1"]').click();
  assert.equal(result('0x0416'),null);
  assert.equal(result('0x04a3'),null);
  result('与全局编码吻合').click();assert.match(detail(),/拍摄模式/);
  result('0x1462').click();assert.match(detail(),/297/);
  result('Test custom base').click();assert.match(detail(),/α1 II 参考/);
  result('Test unknown base').click();assert.match(detail(),/待解读/);
  assert.equal(a.$('[data-area="choice"]'),null);
  a.$('[data-detent="2"]').click();
  result('0x1462').click();assert.match(detail(),/373/);
  assert.equal(result('Test custom base'),null);
  a.$('[data-detent="A"]').click();assert.equal(result('0x1462'),null);
  assert.equal(a.$('#emu-count').textContent,'0');
  assert.ok(!a.calls.some(c=>['preview_profile_edits','save_profile_edits','write_current_profile','write_edited_profile'].includes(c.command)));
});

test('focus limits use the selected memory and omit tracking on movie and S&Q pages', async t => {
  const base={id:'saved',key:'camera',digest:'focus',label:'Focus limits',changes:[]};
  const options=[
    [0x01b6,'Wide'],[0x01b8,'Zone'],[0x01ba,'Center Fix'],[0x01c2,'Expand Spot'],
    [0x01c8,'Tracking: Center Fix'],[0x13d8,'Spot: XS'],[0x13da,'Spot: XL'],
    [0x13e2,'Tracking: Spot XS']
  ];
  const page=checked=>options.map(([id,name])=>({id,origin:id===0x13e2?'reference':'camera',
    fields:[['Focus Area Limit: '+name,checked.includes(id)?'Allowed (ticked)':'Excluded']]}));
  const memories=[
    {name:'Still MR1',fields:[['Focus area','Tracking: Center Fix (inferred)']],focus_area_limits:page([0x01b6,0x13d8,0x01c8])},
    {name:'Still MR2',fields:[],focus_area_limits:page([0x01b6,0x01b8,0x13da,0x13d8])},
    {name:'Movie MR1',fields:[['Focus area','Expand Spot (inferred)']],focus_area_limits:page([0x01b6,0x01b8,0x01c2,0x01c8])}
  ];
  const a=await app(t,true,{emulator:{saved_profile_edits:async()=>[base],
    open_profile_emulator:async()=>({versions:[base],controls:[],memories,readings:page([0x01b6,0x01b8,0x01ba,0x13d8])})}});
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  function checkPage(medium,stop,expected,size) {
    a.$('[data-mode="'+medium+'"]').click();
    a.$('[data-detent="'+stop+'"]').click();
    if (stop==='1') assert.match(a.$('.sony-detail').textContent,
      medium==='still'?/跟踪：中间固定（推定）/:/扩展点（推定）/);
    a.type('#emu-search','对焦区域限制');
    a.$('#emu-screen [data-area=result]').click();
    const rows=Array.from(a.window.document.querySelectorAll('#emu-screen [data-area=entry]'));
    assert.equal(rows.length,size);
    assert.deepEqual(rows.filter(r=>r.querySelector('b').textContent==='已勾选')
      .map(r=>r.querySelector('span').textContent),expected);
    if (medium!=='still') assert.ok(rows.every(r=>!r.textContent.includes('跟踪')));
  }
  checkPage('still','A',['广域','区','中间固定','点 XS'],8);
  checkPage('still','1',['广域','点 XS','跟踪：中间固定'],8);
  checkPage('still','2',['广域','区','点 XL','点 XS'],8);
  checkPage('movie','1',['广域','区','扩展点'],6);
  checkPage('movie','2',[],0);
  checkPage('sq','A',['广域','区','中间固定','点 XS'],6);
  assert.equal(a.$('#emu-count').textContent,'0');
});

test('menu actions are camera-only, the video system is read and bounded candidates wait for confirmation', async t => {
  const base={id:'saved',key:'camera',digest:'gaps',label:'Gaps',changes:[]};
  const tick=(id,name,value)=>({id,origin:'unverified',field_statuses:['candidate'],fields:[['Drive Mode Limit: '+name,value]]});
  const a=await app(t,true,{emulator:{saved_profile_edits:async()=>[base],
    open_profile_emulator:async()=>({versions:[base],memories:[],
      controls:[{name:'Video system',value:'PAL',choices:[],range:null,text_limit:null}],
      readings:[tick(0x148D,'Single Shooting','Allowed (ticked)'),tick(0x149B,'Cont. Bracket','Excluded')]})}});
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  const results=()=>Array.from(a.window.document.querySelectorAll('#emu-screen [data-area=result]'));
  const shown=(query,name)=>{
    a.type('#emu-search',query);
    return results().find(r=>r.querySelector('span').textContent.endsWith(name)).querySelector('b').textContent;
  };
  assert.equal(shown('NTSC/PAL Selector','NTSC/PAL选择器'),'PAL');
  for (const [query,name] of [['Sort Item','排序项目'],['Delete All','全部删除'],['SSID/PW Reset','SSID/密码复位'],
    ['Reset Network Set.','复位网络设置'],['Disp Specified Time Img.','显示指定时日的影像']])
    assert.equal(shown(query,name),'机身操作');
  assert.equal(shown('Drive Mode Limit','拍摄模式限制'),'参考');
  a.type('#emu-search','');a.$('#emu-gaps').click();
  const gaps=results().map(r=>r.querySelector('span').textContent);
  assert.ok(gaps.some(text=>text.includes('拍摄模式限制')&&text.endsWith('待核实')));
  assert.ok(gaps.some(text=>text.endsWith('自动更新')));
  assert.ok(!gaps.some(text=>/排序项目|复位网络设置|NTSC\/PAL选择器/.test(text)));
  assert.equal(a.$('#emu-count').textContent,'0');
});

test('custom assignments keep their body positions, Fn cell addresses and shooting banks', async t => {
  const base={id:'keys',key:'body',digest:'fixture',label:'Studio',changes:[]};
  const reading=(id,n,v,origin='reference')=>({id,origin,fields:[[n,v]]});
  const readings=[
    {id:0x045A,origin:'unverified',field_statuses:['reference','confirmed','confirmed','confirmed'],fields:[
      ['Fn Menu (Still): Lower 2','Not set'],['Fn Menu (Still): Upper 1','Creative Look'],
      ['Fn Menu (Still): Upper 5','Image Quality Settings'],['Fn Menu (Still): Lower 6','Rec. Media Settings']
    ]},
    {id:0x0466,origin:'reference',fields:[['Fn Menu (Movie): Upper 3 · element 3','SteadyShot'],
      ['Fn Menu (Movie): Upper 1 · element 1','Follow Fnct Menu'],['Fn Menu (Movie): Upper 2 · element 2','Follow Fnct Menu']]},
    {id:0x13C3,origin:'camera',fields:[['Fn Menu (Playback): Lower 6','Image Index'],
      ['Fn Menu (Playback): Lower 1','FTP Trans. (This Img.)'],['Fn Menu (Playback): Lower 3','Play Set of Multi Media']]},
    reading(0x0433,'Custom Key (Still): MOVIE Button','ISO'),
    reading(0x044D,'Custom Key (Movie): MOVIE Button','Follow Custom'),
    reading(0x0456,'Custom Key (Playback): AEL Button','Image Index','camera'),
    reading(0x1334,'Custom Key (Playback): AF-ON Button','Enlarge Image','camera'),
    reading(0x0457,'Custom Key (Playback): MOVIE Button','Enlarge Image','camera'),
    reading(0x0450,'Custom Key (Playback): Custom Button 2','Follow Custom','camera'),
    reading(0x1A39,'Custom Key (Still): Illumination Button','Illumination On','camera'),
    reading(0x1A3A,'Custom Key (Movie): Illumination Button','Follow Custom','same_model'),
    reading(0x1A3B,'Custom Key (Playback): Illumination Button','Follow Custom','camera'),
    reading(0x044F,'Custom Key (Playback): Custom Button 1','Rating','camera'),
    reading(0x0451,'Custom Key (Playback): Custom Button 3','Protect','camera'),
    reading(0x0459,'Custom Key (Playback): Fn Button','Function Menu','camera'),
    reading(0x0452,'Custom Key (Playback): Custom Button 4','Delete','camera'),
    reading(0x0431,'Custom Key (Still): AEL Button','Recall Custom hold 1'),
    reading(0x041C,'Front dial (M mode)','Aperture'),reading(0x041D,'Front dial (other modes)','ISO'),
    reading(0x0428,'Custom Key (Still): Custom Button 5','Not set'),
    reading(0x0442,'Custom Key (Movie): Custom Button 5','Not set'),
    reading(0x0453,'Custom Key (Playback): Custom Button 5','Not set')
  ];
  const a=await app(t,true,{emulator:{saved_profile_edits:async()=>[base],
    open_profile_emulator:async()=>({versions:[base],controls:[],readings,memories:[]})}});
  const $=a.$, host=()=>$('#emu-screen');
  const all=selector=>Array.from(host().querySelectorAll(selector));
  const button=(area,txt)=>all('[data-area="'+area+'"]').find(x=>x.textContent.includes(txt));
  const press=(el,key)=>el.dispatchEvent(new a.window.KeyboardEvent('keydown',{key,bubbles:true,cancelable:true}));
  const back=()=>host().querySelector('[data-cmd=back]').click();
  const search=(q)=>{a.type('#emu-search',q);return all('[data-area=result]');};
  const entries=()=>all('[data-area=entry]');
  $('#tab-profiles').click();await settle();$('#emulator-tab').click();await settle();
  $('[data-area=tab][aria-label="设置"]').click();
  button('group','操作自定义').click();button('item','Fn菜单设置 · 拍摄').click();
  assert.deepEqual(all('.custom-fn-grid').map(grid=>grid.children.length),[12,12]);
  const headings=()=>all('.custom-fn-current').map(h=>h.textContent);
  assert.deepEqual(headings(),['创意外观','']);
  assert.match(entries()[0].textContent,/创意外观/);
  assert.match(entries()[1].textContent,/待解读/);
  assert.match(entries()[7].textContent,/参考.*未设定/);
  assert.match(entries()[4].textContent,/影像质量设置/);
  assert.match(entries()[11].textContent,/摄像媒体设置/);
  assert.match(entries()[12].textContent,/沿用照片.*创意外观/);
  assert.match(entries()[13].textContent,/遵照照片功能菜单/);
  assert.match(entries()[14].textContent,/防抖/);
  entries()[1].focus();press(entries()[1],'ArrowDown');
  assert.equal(a.window.document.activeElement,entries()[7]);
  press(entries()[7],'ArrowDown');assert.equal(a.window.document.activeElement,entries()[13]);
  press(entries()[13],'ArrowRight');assert.equal(a.window.document.activeElement,entries()[14]);
  assert.deepEqual(headings(),['','防抖']);
  entries()[14].click();assert.match($('.sony-detail').textContent,/防抖.*0x0466/);
  back();assert.equal(a.window.document.activeElement,entries()[14]);
  back();button('item','Fn菜单设置 · 播放').click();assert.equal(entries().length,12);
  assert.match(entries()[6].textContent,/FTP传输（这个影像）/);
  assert.match(entries()[8].textContent,/多个媒体卡播放设置/);
  assert.match(entries()[11].textContent,/影像索引/);back();
  button('item','自定键/转盘设置 · 静止影像').click();
  assert.equal(button('keypage','后侧1').getAttribute('aria-pressed'),'true');
  assert.ok(button('entry','AEL按钮'));assert.equal(all('.custom-key-spot').length,5);
  all('.custom-key-spot')[0].click();assert.match($('.sony-detail').textContent,/0x0431/);back();
  assert.equal(a.window.document.activeElement,all('.custom-key-spot')[0]);
  button('keypage','上侧').click();assert.match(button('entry','MOVIE').textContent,/ISO/);
  assert.equal(button('entry','照明按钮').querySelector('strong').textContent,'照明开');
  assert.doesNotMatch(button('entry','照明按钮').textContent,/沿用照片/);
  assert.equal(all('.custom-key-row').some(b=>b.textContent.includes('C5')),false);
  assert.doesNotMatch($('.sony-detail').textContent,/C5|未归位的参考记录/);
  back();button('item','自定键/转盘设置 · 动态影像').click();button('keypage','上侧').click();
  assert.match(button('entry','MOVIE').textContent,/沿用照片.*ISO/);
  assert.match(button('entry','照明按钮').textContent,/沿用照片.*照明开/);
  button('entry','照明按钮').click();
  assert.equal($('.sony-notice strong').textContent,'照明开');
  assert.match($('.sony-notice').textContent,/沿用照片 · 照明按钮/);
  back();back();
  button('item','自定义键设置 · 播放').click();
  assert.ok(button('entry','Fn按钮'));assert.equal(button('keypage','镜头'),undefined);
  assert.deepEqual(all('.custom-key-row').map(row=>row.querySelector('strong').textContent),
    ['影像索引','放大','分级','保护','功能菜单','删除']);
  assert.deepEqual(all('.custom-key-spot').map(spot=>spot.getAttribute('aria-label')),
    ['AEL按钮','AF-ON按钮','C1 自定义按钮','C3 自定义按钮','Fn按钮功能','C4 自定义按钮']);
  all('.custom-key-spot')[1].click();
  assert.equal($('.sony-notice strong').textContent,'放大');
  assert.doesNotMatch($('.sony-notice').textContent,/参考|0x/);
  back();button('keypage','上侧').click();
  assert.deepEqual(all('.custom-key-row').map(row=>row.querySelector('strong').textContent),
    ['放大','遵循自定义','遵循自定义']);
  assert.deepEqual(all('.custom-key-spot').map(spot=>spot.getAttribute('aria-label')),
    ['MOVIE按钮','C2 自定义按钮','照明按钮']);
  all('.custom-key-spot')[2].click();assert.match($('.sony-notice').textContent,/遵循自定义.*照片或视频/);
  back();
  back();button('group','转盘自定义').click();button('item','自定键/转盘设置 · 静止影像').click();
  assert.equal(button('keypage','转盘/拨轮').getAttribute('aria-pressed'),'true');
  button('entry','前转盘').click();assert.ok(button('entry','M 模式'));assert.ok(button('entry','其他模式'));
  back();assert.equal(button('keypage','转盘/拨轮').getAttribute('aria-pressed'),'true');
  assert.equal(search('0x0433').some(b=>b.textContent.includes('动态影像')),false);
  for(const [id,page,key] of [['0x0457','上侧','MOVIE按钮'],['0x1334','后侧','AF-ON按钮'],
    ['0x0450','上侧','C2 自定义按钮'],['0x1A3B','上侧','照明按钮']]){
    const hits=search(id);
    assert.equal(hits.length,1,id);
    assert.ok(hits[0].textContent.includes(page) && hits[0].textContent.includes(key),id);
  }
  for(const q of ['C5','Custom Button 5','0x0428','0x0442','0x0453']) assert.equal(search(q).length,0,q);
  $('#emu-gaps').click();
  assert.equal(search('AF-ON按钮').some(row=>row.textContent.includes('自定义键设置 · 播放')),false);
  assert.equal(search('照片 Fn · 上排 1').length,0);
  assert.ok(search('照片 Fn · 下排 2').length);
  $('#emu-gaps').click();
  $('[data-detent="1"]').click();assert.equal(search('0x0433').length,0);
  assert.equal($('#emu-count').textContent,'0');
  assert.ok(!a.calls.some(c=>['preview_profile_edits','save_profile_edits','write_edited_profile'].includes(c.command)));
});

test('Creative Look edits reach the selected look and registered shooting memories stay in their own mode', async t => {
  const choices=['ST (Standard)','PT (Portrait)'];
  const set=(name,value)=>({name,value,choices:[],range:{min:-9,max:9,unit:''}});
  const controls=[{name:'Creative Look',value:choices[0],choices},set('ST · Contrast','0'),set('PT · Contrast','4')];
  const version={id:'version',key:'model/SONY/CAMSET/CAMSET01.DAT',label:'Daylight',digest:'edit',changes:[]};
  const memories=['Still MR1 · General','Movie MR1 · Video'].map(name=>({name,fields:[['Saved exposure','F4']]}));
  const a=await app(t,true,{currentProfiles:[],emulator:{
    saved_profile_edits:async()=>[version],open_profile_emulator:async()=>({controls,versions:[version],memories,picture_profiles:[]}),
    preview_profile_edits:async({edits})=>edits.map(e=>({name:e.name,before:'0',after:e.value}))
  }});
  const find=(area,label)=>Array.from(a.window.document.querySelectorAll('#emu-screen [data-area="'+area+'"]')).find(b=>b.textContent.includes(label));
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  a.type('#emu-search','创意外观');find('result','创意外观').click();
  find('entry','ST · 对比度').click();a.$('#sony-edit-form input').value='2';a.$('#sony-edit-form').dispatchEvent(new a.window.Event('submit',{bubbles:true,cancelable:true}));await settle();
  assert.deepEqual(plain(a.last('preview_profile_edits').edits),[{name:'ST · Contrast',value:'2'}]);
  a.type('#emu-search','拍摄设置存储');find('result','拍摄设置存储').click();
  assert.ok(find('entry','General'));assert.equal(find('entry','Video'),undefined);
  a.$('[data-mode="movie"]').click();find('result','拍摄设置存储').click();
  assert.ok(find('entry','Video'));assert.equal(find('entry','General'),undefined);
});

test('the body dial recalls the selected medium and Shoot Mode reads each MR without editing the global profile', async t => {
  const base={key:'body/CAMSET01.DAT',id:'saved',digest:'copy',label:'Studio',changes:[]};
  const controls=[
    {name:'Still photo aspect ratio',value:'3:2',choices:['3:2','4:3']},
    {name:'ISO sensitivity',value:'ISO 100',choices:['ISO 100','ISO 400']},
    {name:'Movie file format',value:'XAVC S HD',choices:['XAVC S HD','XAVC HS 4K']}
  ];
  const memories=[
    {name:'Still MR10 · Archive',fields:[['ISO sensitivity','ISO 800']]},
    {name:'Still MR1 · Portrait',fields:[['Saved exposure','F2.8 · 1/250 s'],['ISO sensitivity','ISO 400']]},
    {name:'Movie MR1 · Event',fields:[['Recording frame rate','60p']]},
    {name:'Movie MR3 · Action',fields:[['Recording frame rate','120p']],
      focus_area_limits:[{id:0x13da,origin:'unverified',fields:[['Focus Area Limit: Spot: XL','Excluded']]}]},
    {name:'Movie MR5 · 1080p60',fields:[],observation:{registered:true,selectable:false}},
    {name:'Movie MR6',fields:[],observation:{registered:false}}
  ];
  const a=await app(t,true,{currentProfiles:[],emulator:{saved_profile_edits:async()=>[base],
    open_profile_emulator:async()=>({versions:[base],controls,memories,picture_profiles:[]}),
    preview_profile_edits:async()=>[{name:'Still photo aspect ratio',before:'3:2',after:'4:3'}]
  }});
  const byText=(area,txt)=>Array.from(a.window.document.querySelectorAll('#emu-screen [data-area="'+area+'"]')).find(b=>b.textContent.includes(txt));
  const turn=stop=>a.$('[data-detent="'+stop+'"]').click();
  const medium=kind=>a.$('[data-mode="'+kind+'"]').click();
  const home=()=>a.$('.sony-rail [data-index="1"]').click();
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  assert.deepEqual(Array.from(a.window.document.querySelectorAll('#emu-mode-wheel [role=radio]'),b=>b.dataset.detent),['AUTO','P','A','S','M','1','2','menu']);
  assert.equal(a.$('#emu-mode-wheel [aria-checked=true]').dataset.detent,'A');
  byText('item','纵横比').click();byText('choice','4:3').click();await settle();
  home();assert.match(byText('item','光圈').textContent,/手动/);assert.match(byText('item','快门速度').textContent,/自动/);
  turn('S');assert.match(byText('item','光圈').textContent,/自动/);assert.match(byText('item','快门速度').textContent,/手动/);
  turn('1');assert.equal(a.$('#emu-dial-setting').textContent,'MR1 · Portrait');
  assert.match(a.$('.sony-detail').textContent,/ISO 400/);home();
  assert.match(byText('item','快门速度').textContent,/1\/250 s/);assert.match(byText('item','光圈').textContent,/F2\.8/);
  assert.match(byText('item','纵横比').textContent,/—/);
  byText('item','ISO').click();assert.equal(a.$('#emu-screen [data-area=choice]'),null);assert.match(a.$('.sony-notice').textContent,/ISO 400/);
  medium('movie');assert.equal(a.$('#emu-dial-setting').textContent,'MR1 · Event');assert.match(a.$('.sony-detail').textContent,/60p/);
  medium('sq');assert.equal(a.$('#emu-dial-setting').textContent,'MR1');assert.match(a.$('.sony-notice').textContent,/尚无/);
  medium('movie');turn('menu');assert.equal(a.window.document.querySelectorAll('[data-area=shootmode]').length,16);
  assert.equal(byText('shootmode','MR5 · 1080p60 · 已禁用选择').disabled,true);
  assert.equal(byText('shootmode','MR6 · 未注册').disabled,true);
  byText('shootmode','MR3 · Action').click();assert.match(a.$('.sony-detail').textContent,/120p/);
  a.$('#emu-screen [data-cmd=back]').click();assert.match(a.$('[data-area=shootmode][aria-pressed=true]').textContent,/MR3/);
  medium('still');byText('shootmode','MR10 · Archive').click();assert.match(a.$('.sony-detail').textContent,/ISO 800/);
  medium('movie');assert.equal(a.$('#emu-dial-setting').textContent,'MR3 · Action');
  turn('2');assert.equal(a.$('#emu-dial-setting').textContent,'MR2');
  medium('still');turn('P');home();assert.match(byText('item','纵横比').textContent,/4:3/);
  byText('item','照相模式').click();assert.match(a.$('.sony-notice').textContent,/✱/);
  turn('menu');a.$('#emu-screen [data-cmd=back]').click();
  a.type('#emu-search','Shoot Mode');byText('result','照相模式').click();assert.ok(byText('shootmode','MR10'));
  a.$('#emu-diff-tab').click();
  assert.equal(a.$('#emu-count').textContent,'1');assert.match(a.$('#emu-diff').textContent,/纵横比3:24:3/);
  assert.equal(a.calls.filter(c=>c.command==='preview_profile_edits').length,1);
  assert.ok(!a.calls.some(c=>['save_profile_edits','write_edited_profile','write_current_profile'].includes(c.command)));
});

test('the upper dial wraps by keyboard, snaps angular drags, ignores their trailing click and cancels cleanly', async t=>{
  const a=await app(t,true,{emulator:{saved_profile_edits:async()=>[]}});
  a.$('#tab-profiles').click();await settle();a.$('#emulator-tab').click();await settle();
  const wheel=a.$('#emu-mode-wheel');
  const active=()=>wheel.querySelector('[aria-checked=true]');
  const press=key=>active().dispatchEvent(new a.window.KeyboardEvent('keydown',{key,bubbles:true,cancelable:true}));
  assert.equal(active().dataset.detent,'A');press('Home');assert.equal(active().dataset.detent,'AUTO');
  press('ArrowLeft');assert.equal(active().dataset.detent,'menu');press('ArrowRight');assert.equal(active().dataset.detent,'AUTO');
  assert.equal(a.window.document.activeElement,active());press('ArrowRight');press('ArrowRight');
  wheel.getBoundingClientRect=()=>({left:0,top:0,width:100,height:100});
  const pointer=(type,x,y)=>{const e=new a.window.MouseEvent(type,{bubbles:true,button:0,clientX:x,clientY:y});
    Object.defineProperty(e,'pointerId',{value:1});wheel.dispatchEvent(e);};
  pointer('pointerdown',100,50);pointer('pointermove',50,100);pointer('pointerup',50,100);
  assert.equal(active().dataset.detent,'AUTO');
  a.$('[data-detent=S]').dispatchEvent(new a.window.MouseEvent('click',{bubbles:true,detail:1}));
  assert.equal(active().dataset.detent,'AUTO');
  pointer('pointerdown',100,50);pointer('pointermove',50,0);pointer('pointercancel',50,0);
  assert.equal(active().dataset.detent,'AUTO');assert.ok(!wheel.classList.contains('is-turning'));
  pointer('pointerdown',50,50);assert.ok(wheel.classList.contains('is-pressed'));
  pointer('pointermove',100,50);pointer('pointermove',50,100);pointer('pointerup',50,100);
  assert.equal(active().dataset.detent,'2');assert.ok(!wheel.classList.contains('is-pressed'));
  a.$('[data-detent=M]').click();assert.equal(active().dataset.detent,'M');
  a.$('#emu-language').value='en';a.$('#emu-language').dispatchEvent(new a.window.Event('change'));
  assert.match(a.$('#emu-dial-setting').textContent,/Manual Exposure/);
  assert.equal(a.$('#emu-count').textContent,'0');
});

test('memory differences show each value with its sections and keep the global view independent', async t => {
  const names = ['Global settings', 'Still MR1 · Birds', 'Movie MR1 · Event', 'Memory section 3'];
  const a = await app(t,true,{
    currentProfiles:[{key:'body',modified:'2026-12-01',size:100}],
    readProfile:async ({section}) => ({
      profile:{source:'CAMSET01.DAT',size:100,kind:'Sony settings',fields:[]}, digest:'test',raw_pages:0,section,total:14,
      sections:names.map((name,index) => ({name,count:index ? 4 : 2})), highlights:[],
      memory_summary:{sections:3,records:4,varying:1},
      memory_highlights:section ? [{status:'profile_inference',fields:[['Saved exposure','F8']],source:'Test profile'}] : [],
      rows:[{id:'0x20',offset:20,size:1,count:1,raw:'00',preview:'0',status:'unknown',fields:[],source:''},
        {id:'0x21',offset:21,size:1,count:1,raw:'01',preview:'1',status:'reference',fields:[['Mode','On']],source:'Test reference',reference_id:'0x17',
          memory_values:section ? [{sections:[1],raw:'01'},{sections:[2],raw:'00'},{sections:[3],raw:'Absent'}] : null},
        ...(section ? [22,23].map(offset => ({id:'0x'+offset,offset,size:1,count:1,raw:'00',preview:'0',
          status:'global_match',fields:[['Drive mode','Single']],source:'Complete memory tuple'})) : [])]
    })
  });
  const change = el => el.dispatchEvent(new a.window.Event('change'));
  a.$('#tab-profiles').click(); await settle();
  assert.match(a.$('#profile-memory-summary').textContent,/4 distinct records across 3 memory sections. 1 differs/);
  a.$('#profile-vary').click(); await settle();
  assert.deepEqual(a.last('read_current_profile'),{key:'body',section:1});
  assert.match(a.$('#profile-overview').textContent,/Still MR1 · BirdsSaved exposureF8/);
  assert.match(a.$('#profile-overview').textContent,/Settings matching global encodings \(1\)Drive modeSingle/);
  assert.deepEqual(Array.from(a.window.document.querySelectorAll('#profile-overview .prof-highlight'), el=>el.textContent),['Saved exposureF8','Drive modeSingle']);
  assert.equal(a.window.document.querySelectorAll('.prof-row').length,1);
  const row=a.$('.prof-row'); row.open=true; row.dispatchEvent(new a.window.Event('toggle'));
  assert.match(row.textContent,/α1 II record 0x17/);
  assert.match(row.textContent,/Still MR1 · Birds01Movie MR1 · Event00Memory section 3Absent/);
  assert.ok(row.querySelector('form'));
  a.$('#profile-section').value='0'; change(a.$('#profile-section')); await settle();
  assert.equal(a.$('#profile-vary').checked,false);
  assert.doesNotMatch(a.$('#profile-overview').textContent,/Saved exposure/);
  assert.doesNotMatch(a.$('#profile-overview').textContent,/Settings matching global encodings/);
  assert.equal(a.window.document.querySelectorAll('.prof-row').length,2);
});

test('Deliver has its own button beside Finish/Reopen and works with open and uncreated catalogs', async t => {
  for (const state of ['open','local','nas','none']) {
    const r = result();
    const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0], name: '2026-11-06_Tokyo', trip: false, state }] });
    const cell = a.$('#history .cat-cell');
    assert.equal(cell.querySelectorAll('[data-deliver]').length, 1);
    assert.equal(cell.querySelector('[data-deliver]').disabled, false);
    assert.ok(cell.querySelector('[data-deliver]').classList.contains('go'));
    if (state === 'local') assert.equal(cell.querySelector('[data-hfinish]').textContent, 'Finish');
    if (state === 'nas') assert.equal(cell.querySelector('[data-hopen]').textContent, 'Reopen');
  }
});

// What plan_delivery returns for one shoot: seven new PixCake JPEGs, six Lightroom twins skipped.
function plannedShoot(overrides = {}) {
  return {
    shoot: '\\\\NAS\\photos\\2026\\2026-11-06_夜景', target: '\\\\NAS\\Picture\\MyPhoto\\2026-11-06_夜景', target_exists: false, plan_only: true,
    new: 7, existing: 0, delivered: 0,
    photos: Array.from({ length: 7 }, (_, i) => ({ name: `EM_${i}.jpg`, source: `final\\EM_${i}_(2).jpg`, kind: 'pixcake', stars: 5, stars_from: 'catalog', action: 'new', thumbnail: 'data:image/jpeg;base64,/9j/AAAA' })),
    skipped: Array.from({ length: 6 }, (_, i) => ({ source: `topix\\EM_${i}.jpg`, reason: 'replaced by PixCake' })),
    warnings: [], errors: [], ...overrides
  };
}
const delivered = s => ({ ...s, plan_only: false, delivered: s.new,
  photos: s.photos.map(p => ({ ...p, thumbnail: undefined, action: p.action === 'new' ? 'delivered' : p.action })) });

test('Deliver first shows the new photos with thumbnails, and copies only what was confirmed', async t => {
  const r = result({ shoots: ['2026\\2026-11-06_夜景', '2026\\2026-11-07_Tokyo'] });
  const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0, 1], name: '2026-11-06_Japan', trip: true, state: 'open' }] });
  assert.equal(a.window.document.querySelectorAll('[data-deliver]').length, 1);
  a.$('[data-deliver]').click();
  assert.deepEqual(a.last('plan_delivery'), { importId: r.started_at, shoot: 0 });
  assert.equal(a.$('[data-deliver]').disabled, true);
  assert.equal(a.$('[data-deliver]').textContent, 'Delivering…');
  assert.equal(a.$('#start').disabled, true);
  const tokyo = plannedShoot({
    shoot: '\\\\NAS\\photos\\2026\\2026-11-07_Tokyo', target: '\\\\NAS\\Picture\\MyPhoto\\2026-11-07_Tokyo', target_exists: true, new: 1, existing: 2, skipped: [],
    photos: [
      { name: 'DSC1.jpg', source: 'DSC1.jpg', kind: 'lightroom', stars: 3, stars_from: 'catalog', action: 'exists' },
      { name: 'DSC2.jpg', source: 'out\\DSC2.jpg', kind: 'lightroom', stars: 0, stars_from: 'none', action: 'new' },
      { name: 'DSC3.jpg', source: 'DSC3.jpg', kind: 'lightroom', stars: 4, stars_from: 'catalog', action: 'exists' }
    ]
  });
  a.fixture.plan({ shoots: [plannedShoot(), tokyo], errors: [] }); await settle();
  assert.equal(a.$('#deliver-dialog').hidden, false);
  assert.equal(a.$('#deliver-title').textContent, 'Deliver 8 photos?');
  assert.equal(a.$('#deliver-confirm').textContent, 'Deliver 8 photos');
  const body = a.$('#deliver-body');
  assert.equal(body.querySelectorAll('.thumb').length, 8);
  assert.equal(body.querySelectorAll('.thumb img').length, 7);
  assert.equal(body.querySelector('.thumb img').getAttribute('src'), 'data:image/jpeg;base64,/9j/AAAA');
  assert.match(body.textContent, /To \\\\NAS\\Picture\\MyPhoto\\2026-11-06_夜景 · a new folder/);
  assert.match(body.textContent, /2026-11-07_Tokyo · adds to the folder that’s already there/);
  assert.match(body.textContent, /Skipped: 6 Lightroom JPEGs replaced by PixCake\./);
  assert.match(body.textContent, /Skipped: 2 photos are already there and will be left alone\./);
  assert.match(body.textContent, /EM_0\.jpg★★★★★ · PixCake/);
  assert.match(body.textContent, /DSC2\.jpgNo stars · Lightroom/);
  assert.equal(a.calls.some(c => c.command === 'deliver'), false, 'nothing is copied before confirming');

  a.$('#deliver-confirm').click();
  assert.equal(a.$('#deliver-dialog').hidden, true);
  const sent = a.last('deliver');
  assert.equal(sent.importId, r.started_at);
  assert.deepEqual(sent.confirmed.map(s => s.photos.length), [7, 1]);
  assert.deepEqual(sent.confirmed[1], { shoot: tokyo.shoot, photos: [{ name: 'DSC2.jpg', source: 'out\\DSC2.jpg' }] });
  assert.equal(a.$('[data-deliver]').textContent, 'Delivering…');
  a.fixture.deliveries = [{ import_id: r.started_at, shoot: 0, count: 8, last_delivered: new Date().toISOString() }];
  a.fixture.deliver({ shoots: [delivered(plannedShoot()), delivered(tokyo)], rescanning: true, warnings: [], errors: [] }); await settle();
  assert.match(a.$('#toast').textContent, /^Delivered 8 photos to 2 folders: 7 from PixCake, 1 from Lightroom\. Immich is rescanning\.$/);
  assert.match(a.$('#history').textContent, /Delivered 8 · today/);
  assert.equal(a.$('[data-deliver]').disabled, false); assert.equal(a.$('#start').disabled, false);
  assert.match(a.$('#delivery-details').textContent, /EM_0\.jpg ← final\\EM_0_\(2\)\.jpg · PixCake · 5 stars \(catalog\) · delivered/);
  assert.match(a.$('#delivery-details').textContent, /DSC1\.jpg ← DSC1\.jpg · Lightroom · 3 stars \(catalog\) · already there, left alone/);
  assert.equal(a.calls.filter(c => c.command === 'finish_catalog').length, 0);
});

test('pressing Deliver again with nothing new says so and copies nothing', async t => {
  const r = result({ shoots: ['2026\\2026-11-06_夜景'] });
  const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0], name: '2026-11-06_夜景', trip: false, state: 'nas' }] });
  a.$('[data-deliver]').click();
  const again = plannedShoot({ target_exists: true, new: 0, existing: 7 });
  again.photos = again.photos.map(p => ({ ...p, action: 'exists', thumbnail: undefined }));
  a.fixture.plan({ shoots: [again], errors: [] }); await settle();
  assert.equal(a.$('#deliver-dialog').hidden, true);
  assert.equal(a.$('#toast').textContent, 'Nothing new to deliver: all 7 photos are already in MyPhoto\\2026-11-06_夜景. Nothing was changed.');
  assert.equal(a.calls.some(c => c.command === 'deliver'), false);
  assert.equal(a.$('[data-deliver]').disabled, false);

  a.$('[data-deliver]').click();
  a.fixture.plan({ shoots: [plannedShoot({ new: 0, photos: [], skipped: [{ source: 'DSC00001.JPG', reason: 'camera JPEG' }] })], errors: [] }); await settle();
  assert.match(a.$('#toast').textContent, /^No finished JPEGs to deliver in 2026-11-06_夜景\. Export them from Lightroom or PixCake/);
  assert.equal(a.calls.some(c => c.command === 'deliver'), false);
});

test('a repeat delivery previews and confirms a PixCake replacement under the original name', async t => {
  const r = result();
  const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0], name: 'Tokyo', trip: false, state: 'nas' }] });
  const photo = { name: 'A.jpg', source: 'final\\A_(2).jpg', kind: 'pixcake', stars: 5, stars_from: 'catalog',
    action: 'replace', previous_copy: { size: 32768, hash: 'fedcba9876543210' }, thumbnail: 'data:image/jpeg;base64,/9j/AAAA' };
  const shoot = plannedShoot({ target_exists: true, new: 0, replacements: 1, photos: [photo], skipped: [] });
  a.$('[data-deliver]').click();
  a.fixture.plan({ shoots: [shoot], errors: [] }); await settle();
  assert.equal(a.$('#deliver-title').textContent, 'Deliver 1 photo?');
  assert.match(a.$('#deliver-body .dest').textContent, /source exports stay in the shoot folder/);
  assert.match(a.$('#deliver-body .thumb').textContent, /A\.jpg.*PixCake · Replaces delivered Lightroom copy/);
  assert.equal(a.calls.some(c => c.command === 'deliver'), false);
  a.$('#deliver-confirm').click();
  assert.deepEqual(a.last('deliver').confirmed, [{ shoot: shoot.shoot, photos: [
    { name: 'A.jpg', source: photo.source, previous_copy: photo.previous_copy }
  ] }]);
  a.fixture.deliver({ shoots: [{ ...shoot, delivered: 1, photos: [{ ...photo, action: 'delivered' }] }],
    rescanning: true, warnings: [], errors: [] }); await settle();
  assert.match(a.$('#toast').textContent, /Replaced 1 Lightroom copy\. Immich is rescanning/);
  assert.match(a.$('#delivery-details').textContent, /replaced delivered Lightroom copy/);
});

test('Cancel or Escape closes the confirmation without copying anything', async t => {
  const r = result();
  const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0], name: 'Tokyo', trip: false, state: 'none' }] });
  a.$('[data-deliver]').click(); a.fixture.plan({ shoots: [plannedShoot()], errors: [] }); await settle();
  assert.equal(a.$('#deliver-dialog').hidden, false);
  a.$('#deliver-cancel').click();
  assert.equal(a.$('#deliver-dialog').hidden, true);
  assert.equal(a.$('[data-deliver]').disabled, false); assert.equal(a.$('#start').disabled, false);
  a.$('[data-deliver]').click(); a.fixture.plan({ shoots: [plannedShoot()], errors: [] }); await settle();
  a.window.document.dispatchEvent(new a.window.KeyboardEvent('keydown', { key: 'Escape' }));
  assert.equal(a.$('#deliver-dialog').hidden, true);
  assert.equal(a.calls.some(c => c.command === 'deliver'), false);
});

test('Deliver errors restore the button, open the setup when needed, and an import disables delivery', async t => {
  const r = result();
  const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0], name: 'Tokyo', trip: false, state: 'none' }] });
  a.$('[data-deliver]').click();
  a.fixture.planError('Set the finished photos folder (e.g. \\\\NAS\\Picture\\MyPhoto) under Deliver first.'); await settle();
  assert.equal(a.$('#deliver-setup').open, true);
  assert.match(a.$('#toast').textContent, /finished photos folder/);
  assert.equal(a.$('[data-deliver]').disabled, false);
  a.$('[data-deliver]').click(); a.fixture.plan({ shoots: [plannedShoot()], errors: [] }); await settle();
  a.$('#deliver-confirm').click();
  a.fixture.deliverError('The photos to deliver changed since you checked them. Press Deliver again to see the new list.'); await settle();
  assert.equal(a.$('[data-deliver]').disabled, false); assert.match(a.$('#toast').textContent, /changed since you checked/);
  a.$('#start').click(); assert.equal(a.$('[data-deliver]').disabled, true);
});

test('Deliver settings keep the finished photos folder and Immich library, and never show the key', async t => {
  const a = await app(t);
  assert.equal(a.$('#immich-patterns'), null, 'no exclusion patterns any more');
  a.type('#deliver-to', '\\\\NAS\\Picture\\MyPhoto'); a.type('#immich-url', 'http://nas:2283'); a.type('#immich-key', 'test-secret');
  assert.equal(a.$('#immich-key').type, 'password');
  a.$('#deliver-save').click(); await settle();
  assert.deepEqual(a.last('save_delivery_settings').settings, { deliver_to: '\\\\NAS\\Picture\\MyPhoto', url: 'http://nas:2283', api_key: 'test-secret', library_id: '' });
  assert.equal(a.$('#immich-key').value, ''); assert.match(a.$('#immich-key').placeholder, /Saved key/);
  assert.equal(a.window.document.body.textContent.includes('test-secret'), false);
  assert.equal(a.$('#immich-library').value, 'lib1');
  assert.match(a.$('#immich-library').selectedOptions[0].textContent, /MyPhoto · \/photos\/MyPhoto/);
  assert.equal(a.$('#deliver-note').textContent, 'Ready · Immich');
  assert.equal(a.$('#deliver-to').value, '\\\\NAS\\Picture\\MyPhoto');
  a.$('#deliver-save').click(); await settle();
  assert.equal(a.last('save_delivery_settings').settings.api_key, '');
});

test('a shoot folder gone from the NAS says so, while the import\'s other shoot still opens', async t => {
  const r = result({ shoots: ['2026\\2026-11-03', '2026\\2026-11-06_夜景'] });
  const note = '2026\\2026-11-03 isn\'t on the NAS any more. It may have been renamed or deleted.';
  const a = await app(t, true, { ledger: { imports: [r] }, catalogs: [
    { import_id: r.started_at, shoots: [0], name: '2026-11-03', trip: false, state: 'missing', note },
    { import_id: r.started_at, shoots: [1], name: '2026-11-06_夜景', trip: false, state: 'none' }
  ] });
  const cells = a.window.document.querySelectorAll('#history .cat-cell');
  assert.equal(cells[0].textContent, '2026-11-03Folder missing');
  assert.equal(cells[0].querySelector('.chip.warn').title, note);
  assert.equal(cells[0].querySelectorAll('button').length, 0);
  cells[1].querySelector('[data-hopen]').click();
  await settle();
  assert.deepEqual(a.last('open_in_lightroom'), { importId: r.started_at, shoot: 1, trip: null });
});

test('imports that fill the same single catalog share one row with their totals', async t => {
  const second = result({ started_at: '2026-11-07T18:44:17', finished_at: '2026-11-07T18:45:21', shoots: ['2026\\2026-11-07_test'],
    photos: 215, videos: 0, total_files: 215, verified_files: 215, total_bytes: 15e9, completed_bytes: 15e9, average_bytes_per_sec: 300e6 });
  const first = result({ started_at: '2026-11-07T15:49:01', finished_at: '2026-11-07T15:49:11', shoots: ['2026\\2026-11-07_test'],
    photos: 27, videos: 0, total_files: 27, verified_files: 27, total_bytes: 2e9, completed_bytes: 2e9, average_bytes_per_sec: 200e6 });
  const both = result({ started_at: '2026-11-07T01:47:34', finished_at: '2026-11-07T01:48:31', shoots: ['2026\\2026-11-03_video-test', '2026\\2026-11-06_夜景'] });
  const a = await app(t, true, { ledger: { imports: [second, first, both] }, catalogs: [
    { import_id: second.started_at, shoots: [0], name: '2026-11-07_test', trip: false, state: 'local' },
    { import_id: first.started_at, shoots: [0], name: '2026-11-07_test', trip: false, state: 'local' },
    { import_id: both.started_at, shoots: [0], name: '2026-11-03_video-test', trip: false, state: 'none' },
    { import_id: both.started_at, shoots: [1], name: '2026-11-06_夜景', trip: false, state: 'none' }
  ] });
  await settle();
  const rows = a.window.document.querySelectorAll('#history tbody tr');
  assert.equal(rows.length, 2);
  const cells = rows[0].querySelectorAll('td');
  assert.match(cells[0].textContent, /2 imports/);
  assert.match(cells[0].querySelector('.chip.merged').title, /215 photos[\s\S]*27 photos/);
  assert.equal(cells[3].textContent, '242');
  assert.equal(cells[4].textContent, '17.0 GB');
  assert.equal(cells[5].textContent, '283 MB/s');
  assert.equal(cells[7].textContent, '2026-11-07_test');
  assert.equal(rows[0].querySelectorAll('[data-deliver]').length, 1);
  assert.equal(rows[0].querySelectorAll('[data-hfinish]').length, 1);
  rows[0].querySelector('[data-deliver]').click();
  assert.deepEqual(a.last('plan_delivery'), { importId: second.started_at, shoot: 0 });
  // The import holding two shoots keeps its own row.
  assert.equal(rows[1].querySelectorAll('[data-deliver]').length, 2);
  assert.doesNotMatch(rows[1].textContent, /imports/);
});

test('each camera and card folds to its name, and the app remembers it', async t => {
  const a = await app(t, true, {
    settings: { folded: ['card:OTHER'] },
    cameras: { shared, cameras: [a7r6()], new_cameras: [] },
    ledger: { cards: [{ id: 'OTHER', name: 'Other card', last_seen: '2026-11-07T12:00:00' }] }
  });
  await settle();
  const card = () => a.$('#cards .item');
  const camera = () => a.$('#cameras article.item');
  assert.ok(card().classList.contains('folded'));
  assert.equal(card().querySelector('.facts'), null);
  assert.match(card().textContent, /Other card/);
  assert.equal(card().querySelector('[data-fold]').getAttribute('aria-expanded'), 'false');
  assert.ok(!camera().classList.contains('folded'));
  assert.match(camera().textContent, /Shutter count894/);
  camera().querySelector('[data-fold]').click();
  assert.ok(camera().classList.contains('folded'));
  assert.doesNotMatch(camera().textContent, /Shutter count/);
  assert.match(camera().textContent, /ILCE-7RM6/);
  assert.deepEqual(a.last('save_folded').folded.sort(), ['camera:03506694', 'card:OTHER']);
  card().querySelector('[data-fold]').click();
  assert.ok(!card().classList.contains('folded'));
  assert.ok(card().querySelector('.facts'));
  assert.deepEqual(a.last('save_folded').folded, ['camera:03506694']);
});

test('through this computer, the card bar shows the full-speed read and a second bar the NAS behind it', async t => {
  const a = await app(t);
  a.$('#start').click();
  assert.equal(a.$('#nas-progress').hidden, true);
  const nas = { completed_files: 300, total_files: 1290, processed_bytes: 40e9, total_bytes: 168e9, bytes_per_sec: 950e6, eta_secs: 135 };
  a.fixture.channel.onmessage({ phase: 'copying', current_file: '2026\\2026-11-06_Tokyo\\DSC03518.ARW', completed_files: 600, total_files: 1290, skipped_files: 0, processed_bytes: 80e9, total_bytes: 168e9, bytes_per_sec: 1600e6, eta_secs: 55, nas });
  assert.equal(a.$('#phase').textContent, 'Reading the card into this computer');
  assert.equal(a.$('#pct').textContent, '47%');
  assert.equal(a.$('#nas-progress').hidden, false);
  assert.equal(a.$('#nas-pct').textContent, '23%');
  assert.equal(a.$('#nas-pline').textContent, '300 of 1,290 files · 40.0 GB of 168.0 GB · 950 MB/s · about 2 min 15 s left');
  // The card is read: only the NAS has a speed and time left.
  a.fixture.channel.onmessage({ phase: 'sending', current_file: '2026\\2026-11-06_Tokyo\\DSC04000.ARW', completed_files: 1290, total_files: 1290, skipped_files: 0, processed_bytes: 168e9, total_bytes: 168e9, bytes_per_sec: 0, eta_secs: 0, nas: { ...nas, completed_files: 1000, processed_bytes: 130e9, eta_secs: 40 } });
  assert.equal(a.$('#phase').textContent, 'Card read and checked on this computer · the NAS is catching up');
  assert.equal(a.$('#pline').textContent, 'DSC04000.ARW · 1,290 of 1,290 files');
  assert.equal(a.$('#nas-pct').textContent, '77%');
});

test('card done unlocks eject and Lightroom during upload; armed Lightroom opens once and Stop offers Send', async t => {
  const a = await app(t);
  a.type('#name-0', 'Tokyo');
  a.$('#start').click();
  a.$('#arm').click();
  assert.equal(a.$('#eject').disabled, true);
  const snapshot = result({ offline: true, nas_root: 'C:\\Pictures\\Card Intake Offline', offline_root: 'C:\\Pictures\\Card Intake Offline', local_complete: true, uploading: true, upload_to: '\\\\NAS\\photos' });
  const progress = { phase: 'card_done', card_done: snapshot, completed_files: 4, total_files: 4, processed_bytes: 310, total_bytes: 310,
    nas: { completed_files: 1, total_files: 3, processed_bytes: 100, total_bytes: 300, bytes_per_sec: 80e6, eta_secs: 3 } };
  a.fixture.channel.onmessage(progress);
  await settle();
  assert.match(a.$('#card-done').textContent, /read and checked on this computer.*eject and remove.*NAS is catching up.*Lightroom fills in/);
  assert.equal(a.$('#eject').disabled, false);
  assert.deepEqual(a.last('open_in_lightroom'), { importId: snapshot.started_at, shoot: 0, trip: null });
  a.fixture.channel.onmessage({ ...progress, phase: 'sending' });
  await settle();
  assert.equal(a.calls.filter(c => c.command === 'open_in_lightroom').length, 1);
  assert.equal(a.$('#actions').hidden, true);
  a.$('#eject').click();
  await settle();
  assert.match(a.$('#card-done').textContent, /card has been ejected/);
  assert.equal(a.$('#progress').hidden, false);
  a.$('#stop').click();
  assert.match(a.$('#stopped').textContent, /photos are safe on this computer; Send to NAS/);
  a.fixture.finish({ ...snapshot, uploading: false, ejected: true, status: 'cancelled', error: 'Upload stopped.' });
  await settle();
  assert.match(a.$('#progress').textContent, /photos are safe on this computer.*Send to NAS/);
  assert.equal(a.$('#actions').hidden, true);
  assert.doesNotMatch(a.$('#progress').textContent, /not ejected|Resume/);
});

test('card done enables Eject while the earlier shutter command finishes saving its history', async t => {
  const a = await app(t, true, { holdShutter: true });
  assert.equal(a.$('#eject').disabled, true);
  a.$('#start').click();
  a.fixture.channel.onmessage({ phase: 'card_done', card_done: result({ offline: true, local_complete: true, upload_to: '\\\\NAS\\photos' }) });
  assert.equal(a.$('#eject').disabled, false);
  a.fixture.finishShutter(a.fixture.cameras);
  await settle();
  assert.equal(a.$('#eject').disabled, false);
});

test('card done shows shoot and trip buttons with NAS paths, and the done screen has one timing line', async t => {
  const a = await app(t, true, { groups: [cardDay('2026-11-06'), cardDay('2026-11-07')] });
  a.$('#start').click();
  const snapshot = result({ offline: true, local_complete: true, ejected: true, upload_to: '\\\\NAS\\photos', shoots: ['2026\\2026-11-06_Tokyo', '2026\\2026-11-07_Tokyo'] });
  a.fixture.channel.onmessage({ phase: 'card_done', card_done: snapshot, total_bytes: 310, processed_bytes: 310, total_files: 4, completed_files: 4 });
  assert.equal(a.window.document.querySelectorAll('[data-upload-open]').length, 2);
  assert.match(a.$('#card-done code').textContent, /^\\\\NAS\\photos/);
  assert.ok(a.$('#upload-trip'));
  a.type('#upload-trip-name', 'Japan'); a.$('#upload-trip').click();
  await settle();
  assert.equal(a.last('open_in_lightroom').trip, 'Japan');
  a.fixture.finish(result({ timings: { card_seconds: 2, card_bytes: 1624e6, upload_seconds: 4, uploaded_bytes: 960e6, writing_seconds: 25, flushing_seconds: 41, reading_back_seconds: 20, publishing_seconds: 4, nas_sidecar_seconds: 10 } }));
  await settle();
  assert.equal(a.$('#import-timings').textContent, 'Card 812 MB/s · NAS 240 MB/s · waiting on NAS flush 41%');
  assert.equal(a.window.document.querySelectorAll('#import-timings').length, 1);
  assert.doesNotMatch(a.$('#done').textContent, /format/i);
});

test('a second card waits on screen until the first upload ends, then is picked up', async t => {
  const a = await app(t);
  a.$('#start').click();
  a.fixture.channel.onmessage({ phase: 'card_done', card_done: result({ local_complete: true, offline: true, upload_to: '\\\\NAS\\photos', ejected: true }) });
  a.fixture.roots = [{ root: 'F:\\', has_sony_video: false }];
  const reads = a.calls.filter(c => c.command === 'read_card').length;
  a.timers.get(2000)(); await settle();
  assert.equal(a.calls.filter(c => c.command === 'read_card').length, reads);
  assert.ok(a.$('#card-done'));
  a.fixture.finish(result({ ejected: true })); await settle();
  assert.equal(a.last('read_card').root, 'F:\\');
});

test('a replacement card at the same drive letter is picked up after uploading', async t => {
  const a = await app(t);
  a.$('#start').click();
  a.fixture.channel.onmessage({ phase: 'card_done', card_done: result({ local_complete: true, offline: true, upload_to: '\\\\NAS\\photos', ejected: true }) });
  a.fixture.roots = [{ root: 'E:\\', id: 'REPLACEMENT-CARD', has_sony_video: false }];
  const reads = a.calls.filter(c => c.command === 'read_card').length;
  a.timers.get(2000)(); await settle();
  assert.equal(a.calls.filter(c => c.command === 'read_card').length, reads);
  a.fixture.finish(result({ ejected: true })); await settle();
  assert.equal(a.calls.filter(c => c.command === 'read_card').length, reads + 1);
});

test('a card swapped in at the same drive letter is read again before anything is imported', async t => {
  const a = await app(t);
  const reads = () => a.calls.filter(c => c.command === 'read_card').length;
  const before = reads();
  // The card on screen, by the ID in its own boot sector: nothing to do.
  a.fixture.roots = [{ root: 'E:\\', id: 'CARD-ID', has_sony_video: true }];
  a.timers.get(2000)(); await settle();
  assert.equal(reads(), before);
  // Another card at E:, though Windows may still show the first one's folders.
  a.fixture.roots = [{ root: 'E:\\', id: '72A5-5856', has_sony_video: true }];
  a.timers.get(2000)(); await settle();
  assert.equal(reads(), before + 1);
  assert.equal(a.last('read_card').root, 'E:\\');
});

test('an uploading recovery entry after restart behaves as an ordinary offline import', async t => {
  const recovery = result({ offline: true, local_complete: true, uploading: true, nas_root: 'C:\\Pictures\\Card Intake Offline', upload_to: '\\\\NAS\\photos' });
  const a = await app(t, true, { ledger: { cards: [], cameras: [], imports: [recovery] } });
  assert.ok(a.$('[data-send]'));
  assert.equal(a.$('[data-send]').disabled, false);
  assert.doesNotMatch(a.$('#history').textContent, /Uploading to NAS/);
});

test('Stop upload is disabled once the NAS has everything and local cleanup is finishing', async t => {
  const a = await app(t);
  a.$('#start').click();
  a.fixture.channel.onmessage({ phase: 'card_done', card_done: result({ local_complete: true, offline: true, upload_to: '\\\\NAS\\photos' }),
    nas: { completed_files: 3, total_files: 3, processed_bytes: 300, total_bytes: 300 } });
  assert.equal(a.$('#stop').disabled, true);
  assert.equal(a.$('#stop').textContent, 'Finishing…');
  assert.equal(a.$('#phase').textContent, 'NAS files checked · finishing import');
});

test('photos already in the camera FTP folder stay on the card, and Merge needs Skip', async t => {
  const FTP = '\\\\NAS\\FTP';
  const ftpPreview = { root: FTP, preview: { root: FTP, photos: 3, dates: [{ date: '2026-11-06', on_card: 1, on_card_bytes: 100, ftp_only: 2, ftp_only_bytes: 200 }] }, error: null };
  const a = await app(t, true, { settings: { folded: [], not_mine_cards: [], not_mine_cameras: [], ftp_root: FTP }, ftpPreview });
  await settle();
  assert.equal(a.$('#ftp-path').value, FTP);
  assert.deepEqual(a.last('ftp_preview'), { root: 'E:\\' });
  assert.equal(a.$('#opt-ftp-skip').checked, true);
  assert.equal(a.$('#opt-ftp-merge').checked, false);
  assert.equal(a.$('#opt-ftp-merge').disabled, false);
  assert.match(a.$('#summary').textContent, /^1 photo \+ 1 clip/);
  assert.match(a.$('#estimate').textContent, /1 photo stays on the card: the FTP folder has it\./);
  // Without Skip, Merge can't be chosen and the card's photo is copied.
  a.$('#opt-ftp-skip').click();
  assert.equal(a.$('#opt-ftp-merge').disabled, true);
  assert.match(a.$('#summary').textContent, /^2 photos \+ 1 clip/);
  a.$('#opt-ftp-skip').click();
  a.$('#opt-ftp-merge').click();
  assert.match(a.$('#estimate').textContent, /Then 3 photos move from the FTP folder into the shoots\./);
  a.$('#start').click();
  assert.equal(a.fixture.request.ftp_skip, true);
  assert.equal(a.fixture.request.ftp_merge, true);
  assert.equal(a.$('#opt-ftp-merge').disabled, true);
  a.fixture.channel.onmessage({ phase: 'ftp_merging', current_file: 'EM_04446.ARW', completed_files: 1, total_files: 3, skipped_files: 0, processed_bytes: 0, total_bytes: 0 });
  assert.equal(a.$('#phase').textContent, 'Moving photos from the FTP folder into the shoots');
  assert.equal(a.$('#pline').textContent, 'EM_04446.ARW · 1 of 3 files');
  a.fixture.finish(result({ ftp: { root: FTP, skipped: 1, moved: 3, already_there: 0, duplicates_removed: 1, left: 0 } }));
  await settle();
  assert.match(a.$('#done').textContent, /FTP folder \\\\NAS\\FTP: 1 photo was already there and stayed on the card, 3 photos were moved into the shoots and 1 duplicate copy was deleted\./);
});

test('the FTP options stay hidden for a trip import and for shoots FTP has nothing of', async t => {
  const FTP = '\\\\NAS\\FTP';
  const ftpPreview = { root: FTP, preview: { root: FTP, photos: 0, dates: [{ date: '2026-11-06', on_card: 0, on_card_bytes: 0, ftp_only: 0, ftp_only_bytes: 0 }] }, error: null };
  const a = await app(t, true, { settings: { folded: [], not_mine_cards: [], not_mine_cameras: [], ftp_root: FTP }, ftpPreview });
  await settle();
  assert.equal(a.$('#opt-ftp-merge'), null);
  assert.match(a.$('#ftp-opts').textContent, /Nothing from the selected shoots is in/);
  a.$('#start').click();
  assert.equal('ftp_skip' in a.fixture.request, false);
  const b = await app(t, false, { settings: { folded: [], not_mine_cards: [], not_mine_cameras: [], ftp_root: FTP }, ftpPreview });
  await settle();
  assert.equal(b.$('#ftp-opts').textContent, '');
  b.type('#ftp-path', '');
  b.$('#ftp-save').click(); await settle();
  assert.deepEqual(b.last('save_ftp_folder'), { path: '' });
  assert.equal(b.$('#ftp-status').textContent, 'Saved.');
});

test('the done screen retains the early catalog path when photos resolve to an earlier NAS folder', async t => {
  const a = await app(t);
  a.$('#start').click();
  const catalog = 'D:\\LrC Catalogs\\2026\\2026-11-06_Tokyo\\2026-11-06_Tokyo.lrcat';
  a.fixture.finish(result({ shoots: ['2026\\2026-11-06_Earlier'], lightroom_catalogs: [catalog] }));
  await settle();
  assert.match(a.$('#done-path-0').textContent, /2026-11-06_Earlier$/);
  assert.equal(a.$('#done .dl-cat').textContent, 'Catalog: ' + catalog);
  a.$('[data-open="0"]').click(); await settle();
  assert.equal(a.last('open_in_lightroom').shoot, 0);
});

test('imports like the prototype: progress in the desk with the form locked, then the done panel and history row', async t => {
  const a = await app(t);
  assert.equal(a.$('#start').textContent, 'Import to NAS');
  a.type('#name-0', 'Tokyo');
  assert.match(a.$('#path-0').textContent, /2026-11-06_Tokyo/);
  a.$('#start').click();
  assert.deepEqual(plain(a.fixture.request), {
    root: 'E:\\', expected_card_id: 'CARD-ID', shoots: [{ date: '2026-11-06', name: 'Tokyo' }],
    include_videos: true, verify: true, eject: false, camera: 'ILCE-7RM6', offline: false, also_backup: false, backup_uuids: null, resume: false
  });
  // The card stays on screen; the form is locked and the action bar gives way to progress.
  assert.match(a.$('#desk').textContent, /Shoots on this card/);
  assert.equal(a.$('#name-0').disabled, true);
  assert.equal(a.$('#opt-verify').disabled, true);
  assert.equal(a.$('#actions').hidden, true);
  assert.equal(a.$('#progress').hidden, false);
  assert.equal(a.$('#nas-save').disabled, true);
  a.fixture.channel.onmessage({ phase: 'copying', current_file: '2026\\2026-11-06_Tokyo\\DSC03518.ARW', completed_files: 12, total_files: 1290, skipped_files: 0, processed_bytes: 5e9, total_bytes: 168e9, bytes_per_sec: 680e6, eta_secs: 247 });
  assert.equal(a.$('#phase').textContent, 'Copying to NAS');
  assert.equal(a.$('#pct').textContent, '2%');
  assert.equal(a.$('#pline').textContent, 'DSC03518.ARW · 12 of 1,290 files · 680 MB/s · about 4 min 07 s left');
  a.fixture.channel.onmessage({ phase: 'file_complete', current_file: '2026\\2026-11-06_Tokyo\\DSC03518.ARW', completed_files: 13, total_files: 1290, skipped_files: 0, processed_bytes: 6e9, total_bytes: 168e9, bytes_per_sec: null, eta_secs: null });
  assert.equal(a.$('#phase').textContent, 'Copying to NAS');
  // Card polling pauses during the import.
  const polls = a.calls.filter(c => c.command === 'list_cards').length;
  a.timers.get(2000)();
  assert.equal(a.calls.filter(c => c.command === 'list_cards').length, polls);

  a.fixture.channel.onmessage({ phase: 'rating', completed_files: 4, total_files: 4, processed_bytes: 310, total_bytes: 310 });
  assert.equal(a.$('#phase').textContent, 'Writing initial raw ratings');
  a.fixture.finish(result({ ratings: { rated: 2, locked: 1, camera: 0, computed: 1, kept: 1 } }));
  await settle();
  const done = a.$('#done');
  assert.equal(done.hidden, false);
  assert.match(done.textContent, /Import complete/);
  assert.match(done.textContent, /Rated 2 raws: 1 locked in camera, 0 camera ratings, 1 computed\. Kept 1 existing rating\./);
  assert.match(done.textContent, /All 2 photos and 1 clip are on the NAS and match the card\./);
  assert.equal(a.$('#done-path-0').textContent, '\\\\NAS\\photos\\2026\\2026-11-06_Tokyo');
  assert.match(done.textContent, /Catalog: D:\\LrC Catalogs\\2026\\2026-11-06_Tokyo\\2026-11-06_Tokyo\.lrcat/);
  assert.ok(done.querySelector('[data-open="0"]'));
  assert.equal(a.$('#open-trip'), null);
  assert.equal(a.$('#actions').hidden, true);
  assert.equal(a.$('#nas-save').disabled, false);
  const row = a.$('#history tbody tr');
  assert.equal(row.className, 'fresh');
  const cells = [...row.querySelectorAll('td')].map(td => td.textContent);
  // The mock ledger has no card records, so the Card column has nothing to name.
  assert.deepEqual(cells.slice(1, 8), ['Card', 'ILCE-7RM6', '2 + 1 clips', '0.0 GB', '705 MB/s', 'Verified', '2026-11-06_Tokyo']);
  // The result stays when the card is removed.
  a.fixture.roots = [];
  a.timers.get(2000)();
  await settle();
  assert.match(a.$('#done').textContent, /Import complete/);
  a.$('#again').click();
  await settle();
  assert.match(a.$('#desk').textContent, /Insert a camera card/);
});

test('Eject ejects the card on screen, checking it is still the same card', async t => {
  const a = await app(t);
  const eject = a.$('#eject');
  assert.equal(eject.textContent, 'Eject');
  assert.equal(eject.disabled, false);
  eject.click();
  assert.equal(eject.textContent, 'Ejecting…');
  assert.equal(eject.disabled, true);
  await settle();
  assert.deepEqual(a.last('eject_card'), { root: 'E:\\', expectedId: 'CARD-ID' });
  assert.equal(a.$('#toast').textContent, 'Ejected drive E:. You can take the card out.');
  assert.match(a.$('#desk').textContent, /Insert a camera card/);
});

test('Eject waits for an import; afterwards the done panel stays and says the card is ejected', async t => {
  const a = await app(t);
  a.$('#start').click();
  assert.equal(a.$('#eject').disabled, true);
  a.fixture.finish(result());
  await settle();
  assert.equal(a.$('#eject').disabled, false);
  a.$('#eject').click();
  await settle();
  assert.match(a.$('#done').textContent, /Import complete.*The card has been ejected\./);
  assert.equal(a.$('#eject').textContent, 'Ejected');
  assert.equal(a.$('#eject').disabled, true);
  // An import that ejected the card itself shows it the same way.
  const b = await app(t);
  b.$('#opt-eject').click();
  b.$('#start').click();
  b.fixture.finish(result({ ejected: true }));
  await settle();
  assert.equal(b.$('#eject').textContent, 'Ejected');
});

test('a failed eject says why, keeps the card on screen and can be tried again', async t => {
  const a = await app(t, true, { ejectError: "Windows couldn't safely eject the card (Access is denied). Close other apps using it and eject it in Explorer." });
  a.$('#eject').click();
  await settle();
  assert.match(a.$('#toast').textContent, /Close other apps using it/);
  assert.equal(a.$('#eject').textContent, 'Eject');
  assert.equal(a.$('#eject').disabled, false);
  assert.match(a.$('#desk').textContent, /Shoots on this card/);
});

test('a date with a folder on the NAS keeps its title; another title skips what that folder already holds', async t => {
  const a = await app(t, true, { destinations: existing });
  assert.equal(a.$('#name-0').value, '夜景');
  assert.match(a.$('#path-0').textContent, /2026-11-06_夜景/);
  assert.equal(a.$('#note-0').textContent, 'Existing folder · 2 of 3 already there, checked and skipped');
  // Card summary: what's new and what's already on the NAS.
  const stats = [...a.window.document.querySelectorAll('.stat')].map(s => s.textContent);
  assert.deepEqual(stats.slice(0, 3), ['1new photos', '0new video clips', '2already on NAS, skipped']);
  assert.match(a.$('.legend').textContent, /Already on NAS 0\.0 GB/);
  assert.match(a.$('#summary').textContent, /^1 photo · 0\.0 GB → 1 folder$/);
  assert.match(a.$('#estimate').textContent, /2 files are already on the NAS: compared with the card, then skipped\./);

  a.type('#name-0', 'Night walk');
  assert.match(a.$('#path-0').textContent, /2026-11-06_Night-walk/);
  assert.equal(a.$('#note-0').textContent, 'New folder · 2 already in 2026-11-06_夜景 are checked and skipped, not copied again');
  a.type('#name-0', '');
  assert.match(a.$('#path-0').textContent, /2026\\2026-11-06\\$/);
  assert.match(a.$('#note-0').textContent, /^New folder/);

  a.type('#name-0', 'Night walk');
  a.$('#start').click();
  assert.equal(a.fixture.request.shoots[0].name, 'Night walk');
  a.fixture.finish(result({
    copied_files: 1, skipped_files: 3, skipped_elsewhere: 3, found_in: ['2026\\2026-11-06_夜景'],
    shoots: ['2026\\2026-11-06_Night-walk', '2026\\2026-11-06_夜景']
  }));
  await settle();
  assert.match(a.$('#done').textContent, /3 files were already in 2026-11-06_夜景 and weren't copied again\./);
  assert.match(a.$('.done-all').textContent, /Open as a trip.*One catalog for all 2 shoots/);
  assert.equal(a.$('#trip-name').value, '');
});

test('stop shows how far it got and Resume import repeats the same selection', async t => {
  const a = await app(t);
  a.type('#name-0', 'Keep this name');
  a.$('#start').click();
  a.$('#stop').click();
  assert.ok(a.calls.some(c => c.command === 'cancel_import'));
  assert.equal(a.$('#stop').disabled, true);
  assert.match(a.$('#stopped').textContent, /Stopping/);
  a.fixture.finish(result({ status: 'cancelled', total_files: 1290, copied_files: 120, skipped_files: 0, verified_files: 120, error: 'Import stopped.' }));
  await settle();
  assert.match(a.$('#progress').textContent, /Stopped after 120 of 1,290 files\. Files already copied stay on the NAS; resuming checks and skips them\./);
  assert.equal(a.$('#done').hidden, true);
  assert.equal(a.$('#actions').hidden, false);
  assert.equal(a.$('#start').textContent, 'Resume import');
  assert.equal(a.$('#name-0').disabled, true);
  a.$('#start').click();
  assert.equal(a.fixture.requests.length, 2);
  assert.deepEqual(plain(a.fixture.requests[1]), plain(a.fixture.requests[0]));
  assert.match(a.$('#history').textContent, /Stopped/);
});

test('an import left unfinished is offered again for the same card after a restart', async t => {
  const pending = { request: { root: 'E:\\', nas_root: '\\\\NAS\\photos', expected_card_id: 'CARD-ID', shoots: [{ date: '2026-11-06', name: 'Saved name' }], include_videos: false, verify: true, workers: 0 }, eject: true };
  const a = await app(t, true, { pending, ledger: { imports: [result({ status: 'cancelled', total_files: 10, copied_files: 4, verified_files: 4 })] } });
  await settle();
  assert.equal(a.$('#name-0').value, 'Saved name');
  assert.equal(a.$('#opt-video').checked, false);
  assert.equal(a.$('#opt-eject').checked, true);
  assert.equal(a.$('#start').textContent, 'Resume import');
  assert.match(a.$('#progress').textContent, /Stopped after 4 of 10 files/);
  a.$('#start').click();
  assert.equal(a.fixture.request.shoots[0].name, 'Saved name');
  assert.equal(a.fixture.request.include_videos, false);

  const other = await app(t, true, { pending: { ...pending, request: { ...pending.request, expected_card_id: 'OTHER' } } });
  await settle();
  assert.equal(other.$('#name-0').value, '');
  assert.equal(other.$('#start').textContent, 'Import to NAS');
  assert.equal(other.$('#progress').hidden, true);
});

test('unverified copying disables ejection and never claims verification', async t => {
  const a = await app(t);
  a.$('#opt-eject').click();
  a.$('#opt-verify').click();
  a.$('#opt-video').click();
  assert.equal(a.$('#opt-eject').checked, false);
  assert.equal(a.$('#opt-eject').disabled, true);
  assert.match(a.$('#estimate').textContent, /won't be read back/);
  a.$('#start').click();
  assert.equal(a.fixture.request.verify, false);
  assert.equal(a.fixture.request.include_videos, false);
  assert.equal(a.fixture.request.eject, false);
  a.fixture.finish(result({ total_files: 2, copied_files: 2, verified_files: 0, videos: 0 }));
  await settle();
  assert.match(a.$('#done').textContent, /weren't checked against the card, so keep the card/);
  assert.match(a.$('#history').textContent, /2 files not checked/);
});

test('local or unknown NAS destinations select offline copying; unsaved NAS edits block NAS imports', async t => {
  for (const network of [false, null]) {
    const a = await app(t, network);
    assert.equal(a.$('#opt-offline').checked, true);
    assert.equal(a.$('#opt-offline').disabled, true);
    assert.equal(a.$('#start').disabled, false);
    assert.equal(a.$('#start').textContent, 'Import to this computer');
  }
  const a = await app(t);
  a.type('#nas-path', 'Z:\\different');
  assert.equal(a.$('#start').disabled, true);
  assert.match(a.$('#estimate').textContent, /Save the NAS path/);
});

test('failed imports and warnings stay visible as plain text', async t => {
  const a = await app(t);
  a.$('#start').click();
  a.fixture.finish(result({ status: 'failed', copied_files: 1, verified_files: 1, error: '<img src=x onerror=alert(1)> conflict', warnings: ['Card is busy. Eject in Explorer.'] }));
  await settle();
  assert.match(a.$('#progress').textContent, /Stopped by an error after 1 of 4 files/);
  assert.match(a.$('#progress').textContent, /conflict/);
  assert.match(a.$('#progress').textContent, /Card is busy/);
  assert.equal(a.$('#desk img'), null);
  assert.match(a.$('#history').textContent, /Failed/);
  assert.equal(a.$('#start').textContent, 'Resume import');
});

const nvmeHealth = { serial: 'BF7F0763030400117918', model: 'CEA-G240T', passed: true, critical_warning: 0, percentage_used: 2, available_spare: 100,
  data_written_bytes: 4.6e12, data_read_bytes: 9.3e12, power_cycles: 386, media_errors: 0 };

test('an NVMe card shows its health on insertion and is listed by serial with the In reader tag', async t => {
  const a = await app(t, true, {
    drive: { bus: 'NVMe', product: 'CEA-G240T', card_serial: 'BF7F0763030400117918' },
    health: { ...nvmeHealth, host_write_commands: 1042602, host_read_commands: 2316330 }, cardKey: 'sn:BF7F0763030400117918',
    // What Windows reveals about a healthy card on the NVMe bus: nothing worth a row.
    details: { write_protected: false, capacity_bytes: 240057409536, partition_table: 'MBR', partition_offset_bytes: 33554432, partition_type: '07',
      file_system: { name: 'exFAT', revision: '1.00', cluster_bytes: 262144, dirty: false, media_failure: false } },
    ledger: { cards: [
      { id: 'sn:BF7F0763030400117918', volume_id: 'CARD-ID', name: null, model: 'CEA-G240T', bus: 'NVMe', formats: 3, capacity_bytes: 240e9, filesystem: 'exFAT',
        first_seen: '2026-10-01T10:00:00', last_seen: '2026-11-07T10:00:00', insertions: 9, hardware_serial: 'BF7F0763030400117918', health: [{ at: '2026-11-07T10:00:00', health: nvmeHealth }] },
      { id: 'SD-VOL', volume_id: null, name: null, model: null, bus: 'USB', formats: 0, capacity_bytes: 128e9, filesystem: 'exFAT',
        first_seen: '2026-09-01T10:00:00', last_seen: '2026-10-19T10:00:00', insertions: 4, hardware_serial: null, health: [] }
    ], imports: [
      result({ card_id: 'SD-VOL', card_key: 'SD-VOL', completed_bytes: 14.9e9 }),
      result({ card_key: 'sn:BF7F0763030400117918', finished_at: '2026-10-12T10:00:00' })
    ] }
  });
  assert.match(a.$('#health-title').innerHTML, /Healthy/);
  assert.match(a.$('#health-body').textContent, /Read from the card when it was inserted/);
  assert.equal(a.$('#health-read').textContent, 'Read again');
  assert.doesNotMatch(a.$('#health-body').textContent, /commands/i);
  assert.equal(a.$('#card-details'), null);
  assert.match(a.$('.eyebrow').textContent, /Inserted card · drive E: · NVMe drive · recognized by its serial number/);
  assert.equal(a.$('#card-name').textContent, 'CEA-G240T');
  assert.match(a.$('.card-title .chip').textContent, /CFexpress Type A · 240 GB · exFAT/);
  assert.match(a.$('.card-meta').textContent, /Last imported Oct 12 · 1 import by this app/);
  const [cf, sd] = a.window.document.querySelectorAll('#cards .item');
  assert.match(cf.textContent, /CEA-G240T/);
  assert.match(cf.querySelector('.chips').textContent, /In reader/);
  assert.match(cf.textContent, /CFexpress Type A/);
  assert.match(cf.textContent, /Written4\.60 TB/);
  assert.doesNotMatch(a.$('#cards').textContent, /In the reader now|health log|imported by this app|own counts|report wear/);
  assert.equal(sd.querySelector('.chip.live'), null);
  assert.match(sd.textContent, /No wear data/);
  assert.match(sd.textContent, /Imports1/);
  assert.match(sd.textContent, /Imported14\.9 GB/);
});

const day = (date, min, max, first, last) => ({ date, min, max, first_shot: date + 'T' + first, last_shot: date + 'T' + last, firmware: '1.01' });

const z9Health = { serial: '602123456789', model: 'CEB-G256T', passed: true, critical_warning: 0, percentage_used: 1, available_spare: 100,
  data_written_bytes: 1.2e12, data_read_bytes: 3.4e12, power_cycles: 91, media_errors: 0 };

test('a Nikon Z 9 card reads as an NVMe drive: its own model, serial and health', async t => {
  const a = await app(t, true, {
    // A CFexpress Type B card from a Z 9, in a reader that shows the card itself.
    drive: { bus: 'NVMe', product: 'CEB-G256T', card_serial: '602123456789' },
    health: z9Health, cardKey: 'sn:602123456789',
    camera: { model: 'NIKON Z 9', serial: '3005326', shutter_count: 48213 },
    ledger: { cards: [
      { id: 'sn:602123456789', volume_id: 'CARD-ID', name: null, model: 'CEB-G256T', bus: 'NVMe', formats: 0, capacity_bytes: 240e9, filesystem: 'exFAT',
        first_seen: '2026-11-07T09:20:00', last_seen: '2026-11-07T09:20:00', insertions: 1, hardware_serial: '602123456789', health: [] }
    ] }
  });
  // The card is named and recognised by its own serial number, not the reader's.
  assert.equal(a.$('#card-name').textContent, 'CEB-G256T');
  assert.match(a.$('.eyebrow').textContent, /NVMe drive · recognized by its serial number/);
  assert.match(a.$('.card-title .chip').textContent, /CFexpress Type B · 240 GB · exFAT/);
  assert.match(a.$('.camera-tag').textContent, /NIKON Z 9/);
  assert.match(a.$('.camera-tag').textContent, /SN 3005326/);
  // Its health log is read on insertion, like any card the reader shows as NVMe.
  assert.match(a.$('#health-title').innerHTML, /Healthy/);
  assert.match(a.$('#health-body').textContent, /Read from the card when it was inserted/);
  const [card] = a.window.document.querySelectorAll('#cards .item');
  assert.match(card.textContent, /CEB-G256T/);
  assert.match(card.textContent, /CFexpress Type B/);
  assert.match(card.querySelector('.chips').textContent, /In reader/);
});

const bridgedHealth = { serial: 'P640GA20223532F1100', model: 'CHIPFANCIER CFE Platinum', firmware: 'ELFM20.2', passed: true,
  critical_warning: 0, percentage_used: 0, available_spare: 100, data_written_bytes: 7.35e12, data_read_bytes: 5.88e12,
  power_cycles: 1250, media_errors: 0, bridge: 'JMicron JMS583', device_type: null };

test('a Type B card behind a JMicron USB bridge is read after asking for admin rights, then known by its serial', async t => {
  const card = (id, overrides) => ({ id, volume_id: 'CARD-ID', name: null, model: null, bus: 'USB', formats: 0, capacity_bytes: 650e9,
    filesystem: 'exFAT', first_seen: '2026-11-07T09:20:00', last_seen: '2026-11-07T09:20:00', insertions: 1, hardware_serial: null, health: [], ...overrides });
  const known = { model: 'CHIPFANCIER CFE Platinum', hardware_serial: 'P640GA20223532F1100', first_seen: '2026-10-01T10:00:00' };
  const a = await app(t, true, {
    // Without admin rights the bridge can't say which card it is.
    drive: { bus: 'USB', product: 'CHIPFANCIER', card_serial: null, usb_id: '152D:0583', bridge: 'JMicron JMS583' },
    camera: { model: 'NIKON Z 9', serial: '3005326', shutter_count: 48213 },
    ledger: { cards: [
      // The card as inserted, new since it was formatted in the camera...
      card('CARD-ID'),
      // ...and the same card, read before.
      card('sn:P640GA20223532F1100', { ...known, volume_id: 'OLD-ID', last_seen: '2026-10-01T10:00:00',
        health: [{ at: '2026-10-01T10:00:00', health: bridgedHealth }] })
    ] },
    // The reading folds the inserted card into the card's own record.
    healthAnswer: { kind: 'read', health: bridgedHealth, card_key: 'sn:P640GA20223532F1100' },
    ledgerAfterHealth: { cards: [card('sn:P640GA20223532F1100', { ...known, formats: 1, insertions: 2,
      health: [{ at: '2026-10-01T10:00:00', health: bridgedHealth }, { at: '2026-11-07T09:21:00', health: bridgedHealth }] })] }
  });
  assert.match(a.$('.eyebrow').textContent,
    /Inserted card · drive E: · USB reader with a JMicron JMS583 bridge · recognized by its volume ID, which formatting changes/);
  // The bridge is USB-to-NVMe, so the card is a CFexpress card; the reader's name isn't the card's model.
  assert.match(a.$('.card-title .chip').textContent, /^CFexpress · 240 GB · exFAT/);
  assert.equal(a.$('#health-read').textContent, 'Read card health');

  a.$('#health-read').click();
  assert.match(a.$('#health-body').textContent, /choose Yes when asked for admin rights/);
  await settle();
  assert.equal(a.last('read_card_health').root, 'E:\\');
  assert.match(a.$('#health-title').innerHTML, /Healthy/);
  assert.match(a.$('#health-body').textContent, /Read just now through the reader’s JMicron JMS583 bridge\./);
  assert.match(a.$('#health-body').textContent, /Card serialP640GA20223532F1100/);
  assert.match(a.$('#health-body').textContent, /Card modelCHIPFANCIER CFE Platinum/);
  assert.match(a.$('#health-body').textContent, /FirmwareELFM20\.2/);
  // One card, in the reader, typed by its health log.
  const items = a.window.document.querySelectorAll('#cards .item');
  assert.equal(items.length, 1);
  assert.match(items[0].textContent, /CHIPFANCIER CFE Platinum/);
  assert.match(items[0].textContent, /SN P640GA20223532F1100/);
  assert.match(items[0].querySelector('.item-sub').textContent, /^CFexpress · 650 GB · exFAT/);
  assert.match(items[0].querySelector('.chips').textContent, /In reader/);
});

// The DJI Osmo Pocket 3's 256 GB card in a two-slot Genesys Logic USB reader.
const sdDetails = {
  reader: { name: 'USB Storage', usb_id: '05E3:0764', usb_version: '3.20', protocol: 'BOT', link: 'USB 5 Gbps', link_capable: 'USB 5 Gbps' },
  slot: 2, slots: 2, removable: true, write_protected: false, capacity_bytes: 255869321216, sector_bytes: 512, sd_class: 'SDXC',
  partition_table: 'MBR', disk_signature: '00000000', partition_offset_bytes: 32768, partition_type: '07',
  file_system: { name: 'exFAT', cluster_bytes: 131072, revision: '1.00', dirty: false, media_failure: false, percent_in_use: 81, data_offset_bytes: 7995392 }
};

test('an SD card in a USB reader shows what it reveals, and no health button', async t => {
  const a = await app(t, true, {
    drive: { bus: 'USB', product: 'MassStorageClass', card_serial: null, usb_id: '05E3:0764', bridge: null },
    details: sdDetails,
    camera: { model: 'PP-101', serial: '5WCQNBL6BB1A22', shutter_count: null },
    ledger: { cards: [
      { id: 'CARD-ID', volume_id: 'CARD-ID', name: null, model: null, bus: 'USB', sd_class: 'SDXC', formats: 0, capacity_bytes: 256e9, filesystem: 'exFAT',
        first_seen: '2026-11-07T04:52:00', last_seen: '2026-11-07T04:52:00', insertions: 1, hardware_serial: null, health: [] }
    ] }
  });
  assert.match(a.$('.card-title .chip').textContent, /^SDXC · 240 GB · exFAT/);
  // No health log to read, and no admin prompt to go with it.
  assert.equal(a.$('#health-read').hidden, true);
  assert.match(a.$('#health-body').textContent, /SD cards keep no health log of their own/);
  const details = a.$('#card-details').textContent;
  assert.match(details, /ReaderUSB Storage \(05E3:0764\)/);
  assert.match(details, /ConnectionUSB 5 Gbps · bulk-only/);
  assert.match(details, /Slot2 of 2/);
  assert.match(details, /SD classSDXC \(32 GB–2 TB\)/);
  // Size, lock switch, partition and file system facts aren't shown.
  assert.doesNotMatch(details, /Exact size|Lock switch|Write-protected|Partition|File system|Closed cleanly|Bad sectors/);
  assert.match(details, /known by its volume ID, which formatting changes/);
  assert.equal(a.window.document.querySelectorAll('#card-details .health-note.warn').length, 0);
  // The card list names it by its class too.
  assert.match(a.$('#cards .item .item-sub').textContent, /^SDXC · 256 GB · exFAT/);
});

test('card details warn about an unclean file system, a locked card and a slow port', async t => {
  const a = await app(t, true, {
    details: { ...sdDetails, write_protected: true,
      reader: { ...sdDetails.reader, link: 'USB 2.0 (480 Mbps)' },
      file_system: { ...sdDetails.file_system, dirty: true, media_failure: true } }
  });
  const details = a.$('#card-details').textContent;
  assert.match(details, /wasn’t closed cleanly/);
  assert.match(details, /sectors it couldn’t read or write/);
  assert.match(details, /The lock switch is on/);
  assert.match(details, /can run at USB 5 Gbps but is connected at USB 2\.0 \(480 Mbps\)/);
});

test('a Z 9 counts its electronic shutter, and the desk says so', async t => {
  const a = await app(t, true, {
    drive: { bus: 'NVMe', product: 'CEB-G256T', card_serial: '602123456789' },
    health: z9Health, cardKey: 'sn:602123456789',
    camera: { model: 'NIKON Z 9', serial: '3005326', shutter_count: 48213 },
    cameras: { shared: { path: '\\\\NAS\\photos\\.card-intake\\shutter-counts.json', synced: true, error: null, folders: 1 },
      cameras: [
        // ShutterCount from a Z 9 NEF: the electronic count, with MechanicalShutterCount 0.
        { model: 'NIKON Z 9', name: 'Z 9', serial: '3005326', firmware: '05.30', rated_shutter: null, rating_source: null,
          has_mechanical_shutter: false, shutter_reference: null, count: 48213, electronic_count: null,
          last_shot: '2026-11-07T09:15:22', days: [day('2026-11-07', 48100, 48213, '08:40:00', '09:15:22')] }
      ] }
  });
  await settle();
  const [item] = a.window.document.querySelectorAll('#cameras .item');
  assert.match(item.textContent, /Electronic shutter count48,213/);
  assert.match(item.textContent, /NIKON Z 9/);
  assert.match(item.textContent, /Firmware 05\.30/);
  // Nothing claims a mechanical count or a mechanical life for a body with neither.
  assert.doesNotMatch(item.textContent, /Mechanical|rated life/);
});

test('a card whose shutter count could not be read explains it beside other cameras', async t => {
  const a = await app(t, true, {
    camera: { model: 'ILCE-1', serial: '5021734', shutter_count: null,
      shutter_note: 'Needs ExifTool for Windows. Put exiftool.exe on PATH or set CARD_INTAKE_EXIFTOOL, then restart the app.' },
    cameras: { shared: { path: '\\\\NAS\\photos\\.card-intake\\shutter-counts.json', synced: true, error: null, folders: 1 },
      cameras: [
        { model: 'ILCE-7RM6', name: 'α7R VI', serial: '03506694', firmware: '1.01', rated_shutter: null, rating_source: null, shutter_reference: 500000, count: 894, electronic_count: null,
          last_shot: '2026-11-06T20:51:07', days: [day('2026-11-06', 699, 894, '17:21:17', '20:51:07')] }
      ] }
  });
  await settle();
  assert.match(a.$('#cameras').textContent, /ILCE-7RM6/);
  assert.match(a.$('#cameras').textContent, /Needs ExifTool for Windows/);
});

test('a Nikon Zf shows its mechanical count against Nikon’s rating, and its electronic count beside it', async t => {
  const a = await app(t, true, { cameras: {
    shared: { path: '\\\\NAS\\photos\\.card-intake\\shutter.sqlite', synced: true, error: null, folders: 3 },
    cameras: [
      // From the shared history after re-reading the Zf's folders.
      { model: 'NIKON Z f', name: 'Zf', serial: '8043077', firmware: '03.01', rated_shutter: 200000,
        rating_source: 'Nikon: mechanical shutter tested to 200,000 cycles (Z f product page, Nikon USA)',
        has_mechanical_shutter: true, shutter_reference: null, count: 28948, electronic_count: 34004,
        last_shot: '2026-10-29T18:40:00', days: [day('2026-10-01', 25829, 27310, '09:00:00', '18:00:00'), day('2026-10-29', 28900, 28948, '17:00:00', '18:40:00')] }
    ] } });
  await settle();
  // The inserted card's α7R VI isn't in My Cameras here, so it's listed first as new.
  const [zf] = a.window.document.querySelectorAll('#cameras .item:not(.new)');
  assert.match(zf.querySelector('.item-name').textContent, /NIKON Z f Zf/);
  assert.match(zf.textContent, /Shutter count28,948/);
  assert.match(zf.querySelector('.electronic').textContent, /Electronic34,004/);
  assert.match(zf.textContent, /14\.5% of 200,000 rated life/);
  assert.match(zf.querySelector('.life-note').title, /^Nikon: mechanical shutter tested to 200,000 cycles/);
});

test('cameras show the shutter count graph like the prototype', async t => {
  const a = await app(t, true, { cameras: {
    shared: { path: '\\\\NAS\\photos\\.card-intake\\shutter-counts.json', synced: true, error: null, folders: 5 },
    cameras: [
      { model: 'ILCE-1', name: 'α1', serial: '5021734', firmware: '2.01', rated_shutter: 500000, rating_source: 'Sony', shutter_reference: null, count: 148213, electronic_count: null,
        last_shot: '2026-11-04T17:05:00', days: [day('2026-10-26', 136480, 146872, '08:00:00', '18:00:00'), day('2026-11-04', 146900, 148213, '16:20:00', '17:05:00')] },
      { model: 'ILCE-7RM6', name: 'α7R VI', serial: '03506694', firmware: '1.01', rated_shutter: null, rating_source: null, shutter_reference: 500000, count: 894, electronic_count: null,
        last_shot: '2026-11-06T20:51:07', days: [day('2026-10-30', 2, 30, '17:54:04', '23:03:22'), day('2026-11-06', 699, 894, '17:21:17', '20:51:07')] }
    ] } });
  await settle();
  const [a1, a7r6] = a.window.document.querySelectorAll('#cameras .item');
  assert.match(a1.textContent, /Shutter count148,213/);
  assert.match(a1.textContent, /\+1,341 since Oct 26/);
  assert.match(a1.textContent, /29\.6% of 500,000 rated life/);
  assert.doesNotMatch(a.$('#cameras').textContent, /set by you|Electronic|Not reported|Mechanical/);
  assert.ok(a1.querySelector('svg.spark'));
  assert.ok(a7r6.querySelector('.life'));
  assert.match(a7r6.textContent, /0\.2% of 500,000 expected life/);
  assert.match(a7r6.querySelector('.spark-labels').textContent, /Oct 30 · 2.*Nov 6 · 894/);
  assert.equal(a.$('#cams-note').textContent, 'Shared through the NAS');
});

const a7r6 = (overrides = {}) => ({ model: 'ILCE-7RM6', name: 'α7R VI', serial: '03506694', internal_serial: '73 255 0 0 25 9', firmware: '1.01',
  rated_shutter: null, rating_source: null, has_mechanical_shutter: true, shutter_reference: 500000, count: 894, electronic_count: null,
  last_shot: '2026-11-06T20:51:07', days: [day('2026-11-06', 699, 894, '17:21:17', '20:51:07')], ...overrides });
const shared = { path: '\\\\NAS\\photos\\.card-intake\\shutter.sqlite', synced: true, error: null, folders: 1 };

test('a camera not in My Cameras shows as New Camera, and registering it keeps what was read', async t => {
  // The store's demo α7R VI: no serial number in its photos, only Sony's internal one.
  const demo = a7r6({ name: 'α7R VI', serial: null, internal_serial: '63 255 0 0 42 9', count: 3561,
    last_shot: '2026-06-10T23:18:09', days: [day('2026-06-10', 3480, 3561, '23:04:19', '23:18:09')] });
  const a = await app(t, true, {
    camera: { model: 'ILCE-7RM6', serial: null, internal_serial: '63 255 0 0 42 9', shutter_count: 3561 },
    cameras: { shared, cameras: [a7r6()], new_cameras: [demo] },
    camerasAfterRegister: { shared, cameras: [a7r6(), demo], new_cameras: [] }
  });
  await settle();
  assert.equal(a.$('#cams-h').textContent, 'My Cameras');
  assert.equal(a.$('#cards-h').textContent, 'My Cards');
  // On the desk, under the camera.
  assert.match(a.$('#camera-tag').textContent, /New Camera/);
  assert.equal(a.$('#desk-register-camera').textContent, 'Register to My Cameras');
  // In the list: first, with its serial line and the button below it.
  const [fresh, mine] = a.window.document.querySelectorAll('#cameras .item');
  assert.ok(fresh.classList.contains('new'));
  assert.match(fresh.querySelector('.chip.new').textContent, /New Camera/);
  assert.equal(fresh.querySelector('.item-id').textContent, 'No SN in its photos');
  assert.equal(fresh.querySelector('.item-id').nextElementSibling.querySelector('button').textContent, 'Register to My Cameras');
  assert.match(fresh.textContent, /Shutter count3,561/);
  assert.match(fresh.textContent, /not saved until it’s registered/);
  assert.ok(!mine.classList.contains('new'));
  assert.equal(fresh.querySelector('[data-remove-camera]'), null);
  assert.equal(mine.querySelector('[data-remove-camera]').textContent, 'Remove');
  assert.match(mine.textContent, /SN 03506694/);

  fresh.querySelector('[data-register-camera]').click();
  await settle();
  assert.deepEqual(a.last('register_camera'), { model: 'ILCE-7RM6', serial: null, internalSerial: '63 255 0 0 42 9' });
  assert.equal(a.window.document.querySelectorAll('#cameras .item.new').length, 0);
  assert.equal(a.window.document.querySelectorAll('#cameras .item').length, 2);
  assert.doesNotMatch(a.$('#camera-tag').textContent, /New Camera/);
  assert.equal(a.$('#desk-register-camera'), null);
});

test('a registered camera without a count yet says so instead of showing zero', async t => {
  const pocket = { model: 'PP-101', name: 'Osmo Pocket 3', serial: '5WCQNBL6BB1A22', internal_serial: null, firmware: null,
    rated_shutter: null, rating_source: null, has_mechanical_shutter: false, shutter_reference: null, count: null, electronic_count: null,
    last_shot: null, days: [] };
  const a = await app(t, true, {
    camera: { model: 'PP-101', serial: '5WCQNBL6BB1A22', shutter_count: null,
      shutter_note: 'The Osmo Pocket 3 has no mechanical shutter: its count is the electronic shutter’s, and ExifTool found none in this card’s photos.' },
    cameras: { shared, cameras: [pocket], new_cameras: [] }
  });
  await settle();
  const [item] = a.window.document.querySelectorAll('#cameras .item');
  assert.ok(!item.classList.contains('new'));
  assert.match(item.textContent, /ExifTool found none in this card’s photos/);
  assert.doesNotMatch(item.textContent, /Shutter count0|NaN/);
  assert.doesNotMatch(a.$('#camera-tag').textContent, /New Camera/);
});

test('a card not in My Cards shows as New Card; registering it lists it with the others', async t => {
  const card = (id, overrides) => ({ id, volume_id: id, name: null, model: null, bus: 'USB', sd_class: 'SDXC', formats: 0, capacity_bytes: 256e9,
    filesystem: 'exFAT', first_seen: '2026-11-07T05:33:46', last_seen: '2026-11-07T05:34:27', insertions: 1, hardware_serial: null, health: [], ...overrides });
  const a = await app(t, true, {
    cameras: { shared, cameras: [a7r6()], new_cameras: [] },
    ledger: { cards: [card('CARD-ID', { registered: false }), card('0B35-ECD9', { last_seen: '2026-11-07T04:52:00' })] }
  });
  await settle();
  const [fresh, mine] = a.window.document.querySelectorAll('#cards .item');
  assert.match(fresh.querySelector('.chips').textContent, /New Card/);
  assert.match(fresh.querySelector('.chips').textContent, /In reader/);
  assert.equal(fresh.querySelector('.item-head').nextElementSibling.querySelector('button').textContent, 'Register to My Cards');
  assert.doesNotMatch(mine.textContent, /New Card/);
  assert.equal(fresh.querySelector('[data-remove-card]'), null);
  assert.equal(mine.querySelector('[data-remove-card]').textContent, 'Remove');
  assert.match(a.$('#card-meta').textContent, /New Card/);
  // The inserted camera is registered, so the desk offers only the card.
  assert.equal(a.$('#desk-register-camera'), null);

  a.$('#desk-register-card').click();
  await settle();
  assert.deepEqual(a.last('register_card'), { cardKey: 'CARD-ID' });
  assert.equal(a.window.document.querySelectorAll('#cards .item.new').length, 0);
  assert.equal(a.window.document.querySelectorAll('#cards .item').length, 2);
  assert.doesNotMatch(a.$('#card-meta').textContent, /New Card/);
  assert.match(a.$('#card-meta').textContent, /^First seen .* · not imported by this app yet$/);
});

test('reading every NAS photo shows progress and can be stopped', async t => {
  const a = await app(t, true, { cameras: { cameras: [], shared: { path: '\\\\NAS\\photos\\.card-intake\\shutter-counts.json', synced: true, error: null, folders: 0 } } });
  await settle();
  assert.equal(a.$('#lib-scan').disabled, false);
  a.$('#lib-scan').click();
  assert.equal(a.$('#lib-scan').disabled, true);
  a.fixture.libraryChannel.onmessage({ phase: 'reading', progress: { folders_done: 1, folders_total: 4, photos_done: 120, photos_total: 287, current: '2026/2026-11-06_夜景' } });
  assert.match(a.$('#cameras').textContent, /120 of 287 photos · 2026\/2026-11-06_夜景/);
  a.$('#lib-stop').click();
  assert.ok(a.calls.some(c => c.command === 'cancel_library_scan'));
  a.fixture.library({ folders_read: 1, folders_unchanged: 2, photos_read: 120, shutter_counts: 120, failed: [], failed_count: 0, cancelled: true, cameras: a.fixture.cameras });
  await settle();
  assert.match(a.$('#toast').textContent, /Stopped\. Read 120 photos in 1 folder\. 2 folders were already read\./);
  assert.equal(a.$('#lib-scan').disabled, false);
});

test('removing a camera needs two clicks and makes an inserted body new with no old history', async t => {
  const a = await app(t, true, {
    cameras: { shared, cameras: [a7r6()], new_cameras: [] },
    camerasAfterRegister: { shared, cameras: [a7r6({ count: null, days: [], last_shot: null })], new_cameras: [] }
  });
  a.window.confirm = () => { throw new Error('Native confirmation must not be used'); };
  const b = a.$('[data-remove-camera]');
  assert.equal(b.textContent, 'Remove');
  b.click();
  await settle();
  assert.equal(b.textContent, 'Remove? Click again');
  assert.equal(a.calls.filter(c => c.command === 'remove_camera').length, 0);
  b.click(); b.click();
  await settle();
  assert.equal(a.calls.filter(c => c.command === 'remove_camera').length, 1);
  assert.deepEqual(a.last('remove_camera'), { model: 'ILCE-7RM6', serial: '03506694', internalSerial: '73 255 0 0 25 9' });
  assert.equal(a.$('[data-remove-camera]'), null);
  assert.match(a.$('#camera-tag').textContent, /New Camera/);
  const fresh = a.$('#cameras .item.new');
  assert.ok(fresh.querySelector('[data-register-camera]'));
  assert.equal(fresh.querySelector('svg'), null);
  assert.doesNotMatch(fresh.textContent, /894/);
  fresh.querySelector('[data-register-camera]').click();
  await settle();
  assert.ok(a.$('[data-remove-camera]'));
  assert.equal(a.$('#cameras .item.new'), null);
});

test('removing a card preserves import history and sees a card still in the reader as new', async t => {
  const card = { id: 'CARD-ID', name: 'My SD', last_seen: '2026-11-07T12:00:00', first_seen: '2026-10-01T12:00:00', insertions: 9, registered: true };
  const imported = result();
  const a = await app(t, true, { ledger: { cards: [card], imports: [imported] } });
  const b = a.$('[data-remove-card]');
  b.click();
  await settle();
  assert.equal(b.textContent, 'Remove? Click again');
  assert.equal(a.calls.filter(c => c.command === 'remove_card').length, 0);
  b.click();
  await settle();
  assert.deepEqual(a.last('remove_card'), { cardKey: 'CARD-ID' });
  assert.equal(a.$('[data-remove-card]'), null);
  assert.match(a.$('#cards .item.new').textContent, /New Card/);
  assert.match(a.$('#card-meta').textContent, /New Card/);
  assert.equal(a.fixture.ledger.cards[0].insertions, 1);
  assert.deepEqual(a.fixture.ledger.imports, [imported]);
  assert.match(a.$('#history').textContent, /Tokyo/);
  a.$('[data-register-card]').click();
  await settle();
  assert.ok(a.$('[data-remove-card]'));
});

test('removal confirmation expires and errors allow a confirmed retry', async t => {
  const a = await app(t, true, {
    cameras: { shared, cameras: [a7r6()], new_cameras: [] },
    ledger: { cards: [{ id: 'OTHER', name: 'Other card', last_seen: '2026-11-07T12:00:00' }] },
    removeCameraError: 'Could not save the camera removal', removeCardError: 'Could not save the card removal'
  });
  const camera = a.$('[data-remove-camera]'), card = a.$('[data-remove-card]');
  camera.click();
  a.removalTimeouts.pop()();
  assert.equal(camera.textContent, 'Remove');
  camera.click();
  assert.equal(a.calls.filter(c => c.command === 'remove_camera').length, 0);
  camera.click();
  await settle();
  assert.equal(camera.disabled, false);
  assert.equal(camera.textContent, 'Remove');
  assert.match(a.$('#toast').textContent, /Could not save the camera removal/);
  card.click(); card.click();
  await settle();
  assert.equal(card.disabled, false);
  assert.equal(card.textContent, 'Remove');
  assert.match(a.$('#toast').textContent, /Could not save the card removal/);
  assert.ok(a.$('[data-remove-camera]'));
  assert.ok(a.$('[data-remove-card]'));
});

test('a single-photo preview cannot override the checked shutter history', async t => {
  const a = await app(t, true, {
    cameras: { shared, cameras: [a7r6()], new_cameras: [] },
    camera: { model: 'ILCE-7RM6', serial: '03506694', shutter_count: 4194304 }
  });
  assert.match(a.$('#cameras .item').textContent, /Shutter count894/);
  assert.doesNotMatch(a.$('#cameras .item').textContent, /4,194,304/);
});

test('without a connected share the shutter history stays on this computer', async t => {
  const a = await app(t);
  await settle();
  assert.match(a.$('#cams-note').textContent, /This computer only/);
  assert.equal(a.$('#lib-scan').disabled, true);
});

test('Lightroom: open a shoot or a trip from the done panel; Open, Reopen and Finish from the history', async t => {
  const a = await app(t, true, {
    catalogs: [
      { import_id: '2026-10-12T10:00:00', shoots: [0], name: '2026-11-06_Tokyo', trip: false, state: 'local' },
      { import_id: '2026-10-01T10:00:00', shoots: [0, 1], name: '2026-10-01_Fall', trip: true, state: 'nas' },
      { import_id: '2026-09-20T10:00:00', shoots: [0], name: '2026-09-20_A', trip: false, state: 'open' }
    ],
    ledger: { imports: [
      result({ started_at: '2026-10-12T10:00:00', finished_at: '2026-10-12T10:05:00' }),
      result({ started_at: '2026-10-01T10:00:00', finished_at: '2026-10-01T10:05:00', shoots: ['2026\\2026-10-01_A', '2026\\2026-10-02_B'] }),
      result({ started_at: '2026-09-20T10:00:00', finished_at: '2026-09-20T10:05:00', shoots: ['2026\\2026-09-20_A'] }),
      result({ started_at: '2026-09-01T10:00:00', status: 'cancelled' })
    ] }
  });
  await settle();
  const rows = a.window.document.querySelectorAll('#history tbody tr');
  const catalog = row => row.lastElementChild.textContent;
  assert.equal(catalog(rows[0]), 'On this PCOpenFinishDeliver');
  assert.equal(catalog(rows[1]), 'Trip 2026-10-01_FallFinished · on NASReopenDeliver');
  assert.equal(catalog(rows[2]), 'Open in LightroomDeliver');
  assert.equal(catalog(rows[3]), '—');
  rows[1].querySelector('[data-hopen]').click();
  await settle();
  assert.deepEqual(a.last('open_in_lightroom'), { importId: '2026-10-01T10:00:00', shoot: 0, trip: null });
  a.window.document.querySelector('#history [data-hfinish]').click();
  await settle();
  assert.deepEqual(a.last('finish_catalog'), { importId: '2026-10-12T10:00:00', shoot: 0 });
  assert.match(a.$('#toast').textContent, /2026-11-06_Tokyo is stored on the NAS in .*_catalog\. The copy on this computer was removed/);

  // The done panel: each shoot opens its own catalog, or all of them open as a trip.
  a.$('#start').click();
  a.fixture.finish(result({ shoots: ['2026\\2026-11-06_Tokyo', '2026\\2026-11-07_Tokyo'] }));
  await settle();
  assert.match(a.$('#done').textContent, /Catalog: D:\\LrC Catalogs\\2026\\2026-11-07_Tokyo\\2026-11-07_Tokyo\.lrcat/);
  a.$('[data-open="1"]').click();
  await settle();
  assert.deepEqual(a.last('open_in_lightroom'), { importId: '2026-11-06T22:00:00', shoot: 1, trip: null });
  assert.match(a.$('#toast').textContent, /Opening 2026-11-06_Tokyo in Lightroom Classic\. The Card Intake plug-in adds new photos/);
  assert.equal(a.$('#trip-name').value, 'Tokyo');
  a.type('#trip-name', '');
  a.$('#open-trip').click();
  assert.equal(a.$('#toast').textContent, 'Name the trip first.');
  a.type('#trip-name', 'Japan');
  a.$('#open-trip').click();
  await settle();
  assert.deepEqual(a.last('open_in_lightroom'), { importId: '2026-11-06T22:00:00', shoot: null, trip: 'Japan' });
  // Once the trip exists, the done panel says so.
  a.fixture.catalogs = [{ import_id: '2026-11-06T22:00:00', shoots: [0, 1], name: '2026-11-06_Japan', trip: true, state: 'open' }];
  a.fixture.launch = { catalog: 'x', name: '2026-11-06_Japan', already_open: true };
  a.$('[data-open="0"]').click();
  await settle();
  assert.equal(a.$('#toast').textContent, '2026-11-06_Japan is already open in Lightroom. Card Intake asked it to add the new photos.');
  assert.match(a.$('#done').textContent, /Trip catalog: 2026-11-06_Japan/);
  assert.equal(a.$('#trip-name').value, 'Japan');
});

test('Open in Lightroom can be pressed during the import and opens when the card is read and checked', async t => {
  const a = await app(t);
  a.type('#name-0', 'Tokyo');
  a.$('#start').click();
  assert.equal(a.$('#arm-what'), null);
  a.$('#arm').click();
  assert.equal(a.$('#lr-arm').textContent, 'Lightroom opens 2026-11-06_Tokyo when the card is read and checked.Don’t open');
  assert.equal(a.calls.filter(c => c.command === 'open_in_lightroom').length, 0);
  a.fixture.finish(result());
  await settle();
  assert.deepEqual(a.last('open_in_lightroom'), { importId: '2026-11-06T22:00:00', shoot: 0, trip: null });

  // Several shoots: open the first, or all of them as a trip. A stopped import opens nothing.
  const b = await app(t, true, { groups: [cardDay('2026-11-06'), cardDay('2026-11-07')] });
  b.$('#start').click();
  assert.equal(b.$('#arm-what').textContent, '2026-11-06All as a trip');
  b.$('#arm-what').value = 'trip';
  b.$('#arm-what').dispatchEvent(new b.window.Event('change'));
  assert.equal(b.$('#arm-trip').hidden, false);
  b.$('#arm').click();
  assert.equal(b.$('#toast').textContent, 'Name the trip first.');
  b.type('#arm-trip', 'Japan');
  b.$('#arm').click();
  assert.match(b.$('#lr-arm').textContent, /^Lightroom opens the trip Japan when the card is read and checked\./);
  b.fixture.finish(result({ status: 'cancelled', shoots: [] }));
  await settle();
  assert.equal(b.calls.filter(c => c.command === 'open_in_lightroom').length, 0);
  assert.equal(b.$('#toast').textContent, "Lightroom wasn't opened: the import didn't finish.");
  b.$('#start').click();
  assert.equal(b.$('#arm').textContent, 'Open in Lightroom when done');
  b.$('#arm-what').value = 'trip';
  b.$('#arm-what').dispatchEvent(new b.window.Event('change'));
  b.type('#arm-trip', 'Japan');
  b.$('#arm').click();
  b.fixture.finish(result({ shoots: ['2026\\2026-11-06', '2026\\2026-11-07'] }));
  await settle();
  assert.deepEqual(b.last('open_in_lightroom'), { importId: '2026-11-06T22:00:00', shoot: null, trip: 'Japan' });
});

test('Lightroom setup installs the plug-in and a presets folder for every catalog', async t => {
  const a = await app(t);
  assert.match(a.$('#lr-plugin').textContent, /^The Card Intake plug-in is installed in Lightroom\. Restart Lightroom once/);
  assert.equal(a.$('#lr-note').textContent, 'Ready');
  a.$('#lr-presets').value = 'C:\\Profiles';
  a.$('#lr-save').click();
  await settle();
  assert.deepEqual(a.last('save_lightroom_settings').settings, {
    executable: 'C:\\Adobe\\Lightroom.exe', template: 'C:\\Empty.lrcat', catalog_root: 'D:\\LrC Catalogs', presets: 'C:\\Profiles'
  });
  assert.match(a.$('#lr-plugin').textContent, /98 presets and profiles are installed for every catalog\.$/);
  assert.equal(a.$('#lr-status').textContent, 'Saved.');
});

const borrowedCard = { id: 'CARD-ID', volume_id: 'CARD-ID', registered: false, first_seen: '2026-11-06T12:00:00', last_seen: '2026-11-06T12:00:00', insertions: 1 };
const borrowedCamera = { model: 'ILCE-7M4', serial: '0451234', internal_serial: '1 2 3' };
const drive = { uuid: '581ae938-40dc-4cea-a35a-67e7e04fd40f', label: 'Trip backup', root: 'H:\\', free_bytes: 1e12, total_bytes: 2e12, filesystem: 'exFAT' };
const offlineCopies = drives => ({ folder: 'C:\\Pictures\\Card Intake Offline', drives, candidates: [{ root: 'H:\\', label: 'Trip backup' }] });
const ownedChoices = { not_mine_cards: [{ key: 'CARD-ID', capacity_bytes: 256e9, sd_class: 'SDXC' }], not_mine_cameras: [borrowedCamera] };

function choose(a, row, value) { a.$(`input[name="owner-${row}"][value="${value}"]`).click(); }

test('a reformatted SD card offers the camera and size as reasons; only the selected record is used', async t => {
  const fresh = { ...borrowedCard, sd_class: 'SDXC', capacity_bytes: 256e9 };
  const saved = { ...fresh, id: 'OLD', volume_id: 'OLD', registered: true };
  const other = { ...saved, id: 'OTHER', volume_id: 'OTHER' };
  const ledger = { cards: [fresh, saved, other], imports: [result({ card_key: 'OTHER', card_id: 'OTHER' })],
    card_matches: { 'CARD-ID': [
      { card_key: 'OLD', shared_cameras: ['PP-101'], same_capacity: true },
      { card_key: 'OTHER', shared_cameras: [], same_capacity: true }
    ] } };
  const a = await app(t, true, { ledger, ledgerAfterMerge: { cards: [saved, { ...other, volume_id: 'CARD-ID' }], card_matches: {} } });
  assert.match(a.$('#card-meta .card-match').textContent, /Possible match.*OLD.*Same camera model \(PP-101\).*same capacity/);
  assert.match(a.$('#cards .new').textContent, /Possible match.*PP-101/);
  a.$('#start').click();
  assert.equal(a.$('#ownership-import').disabled, true);
  assert.equal(a.$('#ownership-body input:checked'), null);
  assert.equal(a.$('#ownership-body [data-target="OLD"]').closest('label').textContent.includes('PP-101'), true);
  a.$('#ownership-body [data-target="OTHER"]').click();
  a.$('#ownership-import').click(); await settle();
  assert.deepEqual(a.last('merge_cards'), { sourceKey: 'CARD-ID', targetKey: 'OTHER' });
  assert.equal(a.calls.some(c => c.command === 'register_card'), false);
  assert.equal(a.fixture.request.expected_card_id, 'CARD-ID');
  assert.match(a.$('#card-meta').textContent, /1 import by this app/);
});

test('a failed merge keeps the new card and the import dialog open', async t => {
  const saved = { ...borrowedCard, id: 'OLD', volume_id: 'OLD', registered: true };
  const a = await app(t, true, { mergeError: 'Could not save the merge', ledger: { cards: [borrowedCard, saved],
    card_matches: { 'CARD-ID': [{ card_key: 'OLD', shared_cameras: ['PP-101'], same_capacity: false }] } } });
  a.$('#start').click(); choose(a, 0, 'merge'); a.$('#ownership-import').click(); await settle();
  assert.match(a.$('#ownership-error').textContent, /Could not save the merge/);
  assert.equal(a.fixture.request, null);
  assert.equal(a.fixture.ledger.cards.length, 2);
});

test('Before importing shows only applicable rows, requires every choice, and Cancel does nothing', async t => {
  const a = await app(t, true, { ledger: { cards: [borrowedCard] }, camera: borrowedCamera });
  a.$('#start').click();
  assert.equal(a.$('#ownership-dialog').hidden, false);
  assert.equal(a.$('#ownership-body').querySelectorAll('fieldset').length, 2);
  assert.match(a.$('#ownership-body').textContent, /This card isn't in My Cards.*CARD-ID.*This camera isn't in My Cameras.*0451234/);
  assert.equal(a.$('#ownership-import').disabled, true);
  choose(a, 0, 'register'); assert.equal(a.$('#ownership-import').disabled, true);
  choose(a, 1, 'not-mine'); assert.equal(a.$('#ownership-import').disabled, false);
  a.$('#ownership-cancel').click(); await settle();
  assert.equal(a.$('#ownership-dialog').hidden, true);
  assert.equal(a.calls.some(c => ['register_card', 'mark_not_mine_camera', 'start_import'].includes(c.command)), false);
  a.$('#start').click(); assert.equal(a.$('#ownership-import').disabled, true, 'choices are never preselected');
  a.window.document.dispatchEvent(new a.window.KeyboardEvent('keydown', { key: 'Escape' }));
  assert.equal(a.$('#ownership-dialog').hidden, true);
});

test('Before importing applies Register and Not mine in order before starting, and suppresses future prompts', async t => {
  const a = await app(t, true, { ledger: { cards: [plain(borrowedCard)] }, camera: borrowedCamera });
  a.$('#start').click(); choose(a, 0, 'register'); choose(a, 1, 'not-mine'); a.$('#ownership-import').click(); await settle();
  const commands = a.calls.filter(c => ['register_card', 'mark_not_mine_camera', 'start_import'].includes(c.command));
  assert.deepEqual(commands.map(c => c.command), ['register_card', 'mark_not_mine_camera', 'start_import']);
  assert.deepEqual(plain(commands[1].args), { model: borrowedCamera.model, serial: borrowedCamera.serial, internalSerial: borrowedCamera.internal_serial });
  assert.match(a.$('#camera-tag').textContent, /Not mine/); assert.equal(a.$('#desk-register-camera'), null);
  a.fixture.finish(result({ status: 'cancelled' })); await settle();
  a.$('#start').click(); await settle();
  assert.equal(a.$('#ownership-dialog').hidden, true); assert.equal(a.fixture.requests.length, 2);
});

test('Before importing Register camera and Not mine card work, and a failing choice never starts an import', async t => {
  const a = await app(t, true, { ledger: { cards: [plain(borrowedCard)] }, camera: borrowedCamera });
  a.$('#start').click(); choose(a, 0, 'not-mine'); choose(a, 1, 'register'); a.$('#ownership-import').click(); await settle();
  assert.equal(a.last('mark_not_mine_card').cardKey, 'CARD-ID'); assert.equal(a.last('register_camera').model, 'ILCE-7M4'); assert.ok(a.fixture.request);
  const b = await app(t, true, { ledger: { cards: [plain(borrowedCard)] }, markError: 'Could not save Not mine' });
  b.$('#start').click(); assert.equal(b.$('#ownership-body').querySelectorAll('fieldset').length, 1);
  choose(b, 0, 'not-mine'); b.$('#ownership-import').click(); await settle();
  assert.match(b.$('#ownership-error').textContent, /Could not save/); assert.equal(b.fixture.request, null);
  const c = await app(t, true, { camera: borrowedCamera, registerError: 'Registration failed' });
  c.$('#start').click(); choose(c, 0, 'register'); c.$('#ownership-import').click(); await settle();
  assert.match(c.$('#ownership-error').textContent, /Registration failed/); assert.equal(c.fixture.request, null);
});

test('Not mine chips replace New chips and Register; folded lists remember their state and offer Forget', async t => {
  const a = await app(t, true, { ledger: { cards: [plain(borrowedCard)] }, camera: borrowedCamera, settings: ownedChoices });
  assert.match(a.$('#card-meta').textContent, /Not mine/); assert.match(a.$('#camera-tag').textContent, /Not mine/);
  assert.equal(a.$('#desk-register-card'), null); assert.equal(a.$('#desk-register-camera'), null);
  assert.equal(a.$('#cards .item.new'), null); assert.equal(a.$('#cameras .item.new'), null);
  assert.equal(a.$('[data-nm-forget]'), null);
  a.$('[data-fold="not-mine:cards"]').click();
  assert.ok(a.fixture.folded.includes('open:not-mine:cards'));
  assert.match(a.$('#cards .not-mine-list').textContent, /Not mine \(1\).*256 GB.*Register.*Forget/);
  a.$('#cards [data-nm-forget]').click(); await settle();
  assert.equal(a.last('forget_not_mine_card').cardKey, 'CARD-ID'); assert.match(a.$('#card-meta').textContent, /New Card/);
  a.$('[data-fold="not-mine:cameras"]').click(); a.$('#cameras [data-nm-forget]').click(); await settle();
  assert.equal(a.last('forget_not_mine_camera').model, 'ILCE-7M4'); assert.match(a.$('#camera-tag').textContent, /New Camera/);
});

test('Register in Not mine removes the choice and uses existing registration, or asks to insert an absent card', async t => {
  const a = await app(t, true, { ledger: { cards: [plain(borrowedCard)] }, camera: borrowedCamera, settings: { ...ownedChoices, folded: ['open:not-mine:cards', 'open:not-mine:cameras'] } });
  a.$('#cards [data-nm-register]').click(); await settle();
  assert.equal(a.last('register_card').cardKey, 'CARD-ID'); assert.equal(a.fixture.settings.not_mine_cards.length, 0);
  a.$('#cameras [data-nm-register]').click(); await settle(); assert.equal(a.last('register_camera').model, 'ILCE-7M4');
  const b = await app(t, true, { settings: { not_mine_cards: [{ key: 'absent' }], folded: ['open:not-mine:cards'] } });
  b.$('#cards [data-nm-register]').click(); await settle(); assert.match(b.$('#toast').textContent, /Insert the card to register it\./);
  assert.equal(b.calls.some(c => c.command === 'register_card'), false);
});

test('offline auto-ticks, uses local folder lookups without rereading, and stays ticked when NAS returns', async t => {
  const a = await app(t, false, { offlineDestinations: existing });
  assert.equal(a.$('#opt-offline').checked, true); assert.equal(a.$('#opt-offline').disabled, true);
  assert.equal(a.$('#start').textContent, 'Import to this computer'); assert.equal(a.$('#name-0').value, '夜景');
  assert.match(a.$('#path-0').textContent, /^C:\\Pictures\\Card Intake Offline/); assert.match(a.$('#note-0').textContent, /Existing folder/);
  assert.match(a.$('.stats').textContent, /already on this computer/);
  a.fixture.nas.network = true; a.timers.get(15000)(); await settle();
  assert.equal(a.$('#opt-offline').checked, true); assert.equal(a.$('#opt-offline').disabled, false);
  const reads = a.calls.filter(c => c.command === 'read_card').length;
  a.$('#opt-offline').click(); assert.equal(a.$('#start').textContent, 'Import to NAS');
  assert.match(a.$('#path-0').textContent, /^\\\\NAS\\photos/);
  a.$('#opt-offline').click(); assert.equal(a.calls.filter(c => c.command === 'read_card').length, reads);
  a.$('#start').click(); assert.equal(a.fixture.request.offline, true);
  assert.equal(a.$('#arm'), null);
  a.fixture.finish(result({ offline: true, local_complete: true, nas_root: a.fixture.offline.folder })); await settle();
  assert.equal(a.$('#done [data-open]'), null); assert.match(a.$('#done').textContent, /Send to NAS/);
});

test('Also copy requires offline, verification and a connected remembered drive; verification off unticks it', async t => {
  const a = await app(t, true, { offline: offlineCopies([drive]) });
  assert.equal(a.$('#opt-backup').disabled, true); a.$('#opt-offline').click(); assert.equal(a.$('#opt-backup').disabled, false);
  a.$('#opt-backup').click(); assert.equal(a.$('#opt-backup').checked, true);
  a.$('#opt-verify').click(); assert.equal(a.$('#opt-backup').checked, false); assert.equal(a.$('#opt-backup').disabled, true);
  a.$('#opt-verify').click(); a.$('#opt-backup').click(); a.$('#start').click(); assert.equal(a.fixture.request.also_backup, true);
  const b = await app(t, false); assert.equal(b.$('#opt-backup').disabled, true); assert.match(b.$('#opt-backup').parentElement.textContent, /Connect a remembered backup drive/);
});

test('offline Resume keeps the saved backup choices and destination mode', async t => {
  const pending = { request: { root: 'E:\\', nas_root: 'C:\\old-offline', expected_card_id: 'CARD-ID', shoots: [{ date: '2026-11-06', name: 'Trip' }], verify: true, include_videos: false, offline: true, backup_drives: [drive] }, eject: true };
  const a = await app(t, true, { pending, offline: offlineCopies([drive]) });
  assert.equal(a.$('#start').textContent, 'Resume import'); assert.equal(a.$('#opt-offline').checked, true); assert.equal(a.$('#opt-backup').checked, true);
  assert.match(a.$('#path-0').textContent, /^C:\\old-offline/);
  a.$('#start').click(); assert.equal(a.fixture.request.resume, true); assert.deepEqual(plain(a.fixture.request.backup_uuids), [drive.uuid]);
});

test('Offline copies panel shows Check / Init Pass Warn Fail messages including hard space errors', async t => {
  for (const check of [
    { ok: true, items: [{ status: 'pass', title: 'Initialized: created .card-intake-uuid', detail: '64 MB came back identical.' }, { status: 'warn', title: 'FAT32', detail: "Files over 4 GB, such as long clips, can't go on this drive" }] },
    { ok: false, items: [{ status: 'fail', title: 'Not enough space', detail: 'Not enough space on the backup drive: 200 bytes needed, 100 available.' }] }
  ]) {
    const a = await app(t, true, { initCheck: check, offline: offlineCopies([drive]) });
    assert.match(a.$('#backup-drives').textContent, /Trip backup.*581ae938.*H:.*free of.*exFAT.*Back up now.*Eject.*Forget/);
    a.$('#backup-picker').value = 'H:\\'; a.$('#backup-picker').dispatchEvent(new a.window.Event('change'));
    a.$('#backup-init').click(); await settle(); assert.equal(a.last('check_init_backup').path, 'H:\\');
    assert.match(a.$('#backup-results').textContent, check.ok ? /Initialized.*FAT32.*Files over 4 GB/ : /Not enough space.*200 bytes needed, 100 available/);
  }
  const b = await app(t); b.type('#offline-path', '\\\\NAS\\bad'); b.$('#offline-check').click(); await settle();
  assert.equal(b.last('check_offline_folder').path, '\\\\NAS\\bad'); b.type('#offline-path', 'C:\\Trips'); b.$('#offline-save').click(); await settle(); assert.equal(b.fixture.offline.folder, 'C:\\Trips');
});

test('Back up progress offers Stop and pressing again resumes; drive actions use their UUID', async t => {
  const a = await app(t, true, { offline: offlineCopies([drive]) });
  a.$('[data-backup]').click(); assert.equal(a.last('back_up_now').uuid, drive.uuid); assert.equal(a.$('#start').disabled, true);
  a.fixture.copyChannel.onmessage({ current_file: 'Trip backup/a.ARW', completed_files: 1, skipped_files: 0, total_files: 2, processed_bytes: 100, total_bytes: 200, bytes_per_sec: 1e8, eta_secs: 2 });
  // Progress shows under the drives, where Back up was pressed.
  assert.equal(a.$('#backup-job').hidden, false); assert.equal(a.$('#send-job').hidden, true);
  assert.match(a.$('#backup-job').textContent, /Backing up to Trip backup.*1 of 2 files.*100 MB\/s.*left.*a\.ARW/);
  assert.equal(a.$('#backup-job [data-copy-bar]').style.width, '50%');
  a.$('#backup-job [data-copy-stop]').click(); assert.ok(a.calls.some(c => c.command === 'cancel_import'));
  a.fixture.copyFinish({ status: 'cancelled', error: 'Stopped. Press again to resume.', counts: { verified: 1 } }); await settle();
  a.$('[data-backup]').click(); assert.equal(a.calls.filter(c => c.command === 'back_up_now').length, 2);
  a.fixture.copyFinish({ status: 'complete', error: null, counts: { verified: 2 } }); await settle();
  a.$('[data-backup-eject]').click(); await settle(); assert.equal(a.last('eject_backup').uuid, drive.uuid); assert.match(a.$('#backup-drives').textContent, /Not connected/);
  a.$('[data-backup-forget]').click(); await settle(); assert.equal(a.last('forget_backup').uuid, drive.uuid);
});

test('the drive picker lists a USB drive plugged in later, without redrawing the desk', async t => {
  const a = await app(t, true, { offline: { ...offlineCopies([]), candidates: [] } });
  assert.match(a.$('#backup-picker').textContent, /No other drive connected/);
  const name = a.$('#name-0');
  a.fixture.offline.candidates = [{ root: 'K:\\', label: 'Samsung T9' }, { root: 'H:\\', label: 'Trip backup' }];
  a.timers.get(3000)(); await settle();
  assert.match(a.$('#backup-picker').textContent, /Samsung T9 · K:\\.*Trip backup · H:\\/);
  assert.equal(a.$('#name-0'), name, 'the shoot name field is the same element');
  // A choice survives the next refresh, and nothing is redrawn when nothing changed.
  a.$('#backup-picker').value = 'K:\\';
  a.fixture.offline.candidates = [{ root: 'K:\\', label: 'Samsung T9' }];
  a.timers.get(3000)(); await settle();
  assert.equal(a.$('#backup-picker').value, 'K:\\');
  const options = a.$('#backup-picker').innerHTML;
  a.timers.get(3000)(); await settle();
  assert.equal(a.$('#backup-picker').innerHTML, options);
});

test('Send to NAS waits for a confirmed share, reports source and sidecars, then enables normal NAS actions', async t => {
  const r = result({ offline: true, local_complete: true, nas_root: 'C:\\Pictures\\Offline' });
  const a = await app(t, false, { ledger: { imports: [r] }, catalogs: [{ import_id: r.started_at, shoots: [0], name: '2026-11-06_Tokyo', trip: false, state: 'none' }] });
  assert.equal(a.$('[data-send]').disabled, true); assert.equal(a.$('[data-hopen]'), null); assert.equal(a.$('[data-deliver]'), null);
  a.fixture.nas.network = true; a.timers.get(15000)(); await settle(); a.$('[data-send]').click();
  assert.equal(a.last('send_to_nas').importId, r.started_at); assert.equal(a.$('#start').disabled, true);
  a.fixture.copyFinish({ status: 'complete', counts: { verified: 4 }, sent: { sources: [{ source: 'Trip backup (uuid)' }], kept_sidecars: ['a.xmp'] } }); await settle();
  assert.match(a.$('#send-job').textContent, /Sending to NAS.*Verified 4 files.*Trip backup.*Kept the NAS's sidecars: a.xmp/);
  assert.ok(a.$('[data-hopen]')); assert.ok(a.$('[data-deliver]')); assert.ok(a.$('[data-delete-laptop]'));
});

test('Send Stop and retry keep the row offline; Delete laptop copy needs a second click within five seconds', async t => {
  const r = result({ offline: true, local_complete: true });
  const a = await app(t, true, { ledger: { imports: [r] } });
  a.$('[data-send]').click(); a.$('#send-job [data-copy-stop]').click(); a.fixture.copyFinish({ status: 'cancelled', error: 'Stopped', counts: { verified: 1 } }); await settle();
  assert.ok(a.$('[data-send]')); a.$('[data-send]').click(); a.fixture.copyFinish({ status: 'complete', counts: { verified: 4 }, sent: { sources: [{ source: 'This computer' }], kept_sidecars: [] } }); await settle();
  let b = a.$('[data-delete-laptop]'); b.click(); assert.match(b.textContent, /Click again/); assert.equal(a.calls.some(c => c.command === 'delete_laptop_copy'), false);
  a.removalTimeouts.pop()(); assert.equal(b.textContent, 'Delete laptop copy');
  b.click(); b.click(); await settle(); assert.equal(a.last('delete_laptop_copy').importId, r.started_at); assert.match(a.$('#history').textContent, /Laptop copy deleted/);
});

test('Delete laptop errors allow retry and changed or extra files are reported', async t => {
  const r = result({ offline: true, sent: {} });
  const a = await app(t, true, { ledger: { imports: [r] }, deleteError: 'Could not read the manifest' });
  const b = a.$('[data-delete-laptop]'); b.click(); b.click(); await settle(); assert.equal(b.disabled, false); assert.match(a.$('#toast').textContent, /manifest/);
  const c = await app(t, true, { ledger: { imports: [r] }, deleted: { deleted: 1, kept: ['edited.xmp', 'extra.jpg'], errors: [], complete: false } });
  c.$('[data-delete-laptop]').click(); c.$('[data-delete-laptop]').click(); await settle(); assert.match(c.$('#toast').textContent, /Kept changed or extra files: edited.xmp, extra.jpg/);
});

test('Delete laptop controls remain available when sent imports merge with newer NAS imports', async t => {
  const newest = result();
  const sent = result({ started_at: '2026-11-05T12:00:00', offline: true, sent: {} });
  const cats = [newest, sent].map(r => ({ import_id: r.started_at, shoots: [0], name: '2026-11-06_Tokyo', trip: false, state: 'none' }));
  const a = await app(t, true, { ledger: { imports: [newest, sent] }, catalogs: cats });
  assert.equal(a.window.document.querySelectorAll('#history tbody tr').length, 1);
  assert.ok(a.$('[data-hopen]')); assert.ok(a.$('[data-delete-laptop="1"]'));
  a.$('[data-delete-laptop]').click(); a.$('[data-delete-laptop]').click(); await settle();
  assert.equal(a.last('delete_laptop_copy').importId, sent.started_at);
});

test('backing up disables Deliver and a rejected Send stays resumable', async t => {
  const online = result(), offline = result({ started_at: '2026-11-05T12:00:00', offline: true, local_complete: true });
  const a = await app(t, true, { offline: offlineCopies([drive]), ledger: { imports: [online, offline] }, catalogs: [{ import_id: online.started_at, shoots: [0], name: '2026-11-06_Tokyo', trip: false, state: 'none' }] });
  a.$('[data-backup]').click(); assert.equal(a.$('[data-deliver]').disabled, true); assert.equal(a.$('[data-send]').disabled, true);
  a.fixture.copyError('Drive disconnected'); await settle(); assert.equal(a.$('[data-deliver]').disabled, false);
  a.$('[data-send]').click(); a.fixture.copyError('A different photo already exists'); await settle();
  assert.match(a.$('#send-job').textContent, /different photo/); assert.equal(a.$('[data-send]').disabled, false); assert.equal(a.$('[data-delete-laptop]'), null);
});

test('a failed import lists successful and failed drives and keeps the complete laptop copy available for Send', async t => {
  const a = await app(t, true, { offline: offlineCopies([drive]) });
  a.$('#opt-offline').click(); a.$('#opt-backup').click(); a.$('#start').click();
  a.fixture.finish(result({ status: 'failed', offline: true, local_complete: true, nas_root: a.fixture.offline.folder,
    error: 'The laptop copy is complete; reconnect the second drive. The card was not ejected.',
    backups: [{ label: 'Trip backup', uuid: drive.uuid, status: 'complete', counts: { verified: 4 }, error: null }, { label: 'Second drive', uuid: 'second-uuid', status: 'failed', counts: { verified: 1 }, error: 'Drive unplugged' }] }));
  await settle();
  assert.match(a.$('#progress').textContent, /Trip backup.*581ae938.*complete.*4 files verified.*Second drive.*second-uuid.*failed.*1 file verified.*Drive unplugged/);
  assert.equal(a.$('[data-send]').disabled, false);
  assert.equal(a.$('[data-hopen]'), null);
});
