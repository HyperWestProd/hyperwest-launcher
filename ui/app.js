// HyperWest launcher UI. Talks to the Rust side through window.__TAURI__.
const T = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

let ov = null;            // overview from Rust
let page = { name: 'home' };
let busy = null;          // mod id (or 'all') being worked on
let lu = null;            // launcher update info
let luBusy = null;        // null or download percent
let gate = null;          // access code screen: { changed, video, val, bad, wait }
let cl = null;            // DCS cleanup page: { info, on, days, ask, run, done }
let feat = null;          // home screen: the mod shown on the background
let view = { tab: 0, shot: 0, big: false, from: 'mods' }; // mod page: open tab, screenshot, full window, where to go back
let boot = null;           // first run: what the launcher is doing before the first screen (text key), or { err }
let wiz = null;            // first-run setup: { step, s: settings, chk: path check }

async function call(cmd, args) {
  if (T) return T.core.invoke(cmd, args);
  return demo(cmd, args); // opened in a normal browser: demo data
}

// ------------------------------------------------------------ helpers
const ST = { installed: 'ok', update: 'up', broken: 'bad', not_installed: 'no', no_module: 'no', no_download: 'no', locked: 'no' };
const pill = (s) => `<span class="pill ${ST[s]}">${esc(tr('st_' + s))}</span>`;
const fam = (id) => ov.families.find((f) => f.id === id);
const modsOf = (fid) => ov.mods.filter((m) => m.family === fid && (!only || page.name !== 'mods' || m.module === only || m.module === 'ALL'));
const ICON_OF = { nvg: 'nvg', lights: 'lights', drone: 'drone', jdam: 'jdam' }; // these used to borrow an icon of another mod
const iconKey = (f) => { const k = ICON_OF[f.id] || f.icon; return I[k] && C[k] ? k : 'ipad'; };
const tint = (f) => { const [a, b] = C[iconKey(f)]; return `--c1:${a};--c2:${b}`; };
const tile = (f, cls = '', size = 40) => `<span class="tile ${cls}" style="${tint(f)}">${I[iconKey(f)]('#fff', size)}</span>`;
const info = (f) => { const p = PAGES[f.key || f.id]; return p ? p[LANG] || p.en : null; }; // our text about the mod, see pages.js
const famName = (f) => (info(f) ? info(f).name : f.name);
const shortName = (f) => (info(f) && info(f).short) || famName(f); // where the aircraft is written next to it
// size: '' full, '-m' for a card in the list (first CARD_SHOTS photos only), '-s' tiny
const shot = (fid, i, size = '') => `shots/${fid}-${PAGES[fid].shots[i]}${size}.webp`;
// A photo over its own tiny copy: there is always a picture, even while the full one is being decoded.
// Mod page gallery: a demo video (shots/<mod>-video.mp4, poster <mod>-video.webp) goes before the photos.
const slides = (fid) => { const p = PAGES[fid], a = [...p.shots]; if (p.video) a.splice(p.video - 1, 0, 'video'); return a; }; // video: its place among the photos, from 1
const slidePic = (fid, i, size = '') => `shots/${fid}-${slides(fid)[i]}${size}.webp`;
const slide1 = (fid, i, size) => slides(fid)[i] !== 'video' ? photo(fid, i - (PAGES[fid].video && i >= PAGES[fid].video ? 1 : 0), size)
  : `<div class="ph vid" style="background-image:url('${slidePic(fid, i, '-s')}')"><img src="${slidePic(fid, i)}" alt=""><video muted loop playsinline preload="none" disablepictureinpicture data-vid="${fid}"></video><span class="vbadge">▶</span></div>`;
const photo = (fid, i, size) => `<div class="ph" style="background-image:url('${shot(fid, i, '-s')}')"><img src="${shot(fid, i, size)}" alt="" decoding="async"></div>`;
const plate = (m) => `<span class="mc">${m.module === 'ALL' ? I.any() : ['MiG-29', 'Su-27'].includes(m.module) ? I.mig() : ''}${esc(planeName(m))}</span>`;
const alphaTag = (cls = '') => `<span class="alpha ${cls}">ALPHA TEST</span>`; // a test version, "stage" in mod.json
const isAlpha = (fid) => modsOf(fid).some((m) => m.stage === 'alpha');
const NY = [11, 0].includes(new Date().getMonth()); // New Year look: December and January only
const spinner = '<span class="spin"></span>';
const isInst = (m) => ['installed', 'broken', 'update'].includes(m.status);

function famState(fid) {
  const ms = modsOf(fid);
  return {
    ms,
    inst: ms.filter((m) => m.status === 'installed' || m.status === 'update'),
    upd: ms.filter((m) => m.status === 'update'),
    broken: ms.filter((m) => m.status === 'broken'),
    can: ms.filter((m) => m.status === 'not_installed'),
  };
}

function toast(text, bad) {
  const t = $('toast');
  t.textContent = text;
  t.className = 'toast show' + (bad ? ' bad' : '');
  clearTimeout(toast.h);
  toast.h = setTimeout(() => (t.className = 'toast'), 5000);
}

// ------------------------------------------------------------ actions
async function act(ids, action) {
  if (busy) return;
  if (action === 'install') ids = withNeeds(ids);
  busy = ids.length > 1 ? 'all' : ids[0];
  openLog();
  render();
  const bad = [];
  let key = false;
  for (const id of ids) { // a mod that fails is put back and does not stop the others
    try { ov = await call('run_action', { modId: id, action, purge: action === 'uninstall' && purge }); }
    catch (e) {
      if (String(e) === KEY_REQUIRED) { key = true; break; }
      appendLog(String(e));
      bad.push(ids.length > 1 ? `${byId(id).title}: ${e}` : String(e));
    }
  }
  busy = null;
  render();
  if (key) return keyThenRefresh();
  toast(bad.length ? [...new Set(bad)].join(' ') : action === 'uninstall' ? tr('t_removed') : tr('t_done'), !!bad.length);
}

// the code was changed while the launcher was open
async function keyThenRefresh() {
  $('logbox').classList.remove('open');
  await askKey();
  return checkUpdates(false);
}

async function reinstallAll() {
  if (busy) return;
  busy = 'all';
  openLog();
  render();
  let err = null;
  try { ov = await call('reinstall_all'); } catch (e) { err = String(e); ov = await call('get_overview'); }
  busy = null;
  render();
  if (err === KEY_REQUIRED) return keyThenRefresh();
  toast(err ? err : tr('t_all_done'), !!err);
}

async function checkUpdates(loud) {
  try {
    const o = await call('check_updates');
    if (o.catalog_error === KEY_REQUIRED) {
      if (busy) return;
      await askKey();
      return checkUpdates(loud);
    }
    if (!busy) { ov = o; render(); }
    if (loud) {
      const n = ov.mods.filter((m) => m.status === 'update').length;
      toast(ov.catalog_error ? ov.catalog_error : n ? tr('t_upd_n', n) : tr('t_upd_0'), !!ov.catalog_error);
    }
  } catch (e) { if (loud) toast(String(e), true); }
}

async function checkLauncher() {
  try { lu = await call('launcher_update_info'); } catch (e) { lu = { available: false, error: String(e) }; }
}

async function updateLauncher() {
  if (busy || luBusy !== null) return;
  luBusy = 0; render();
  try { await call('launcher_update_apply'); }
  catch (e) { luBusy = null; render(); toast(String(e), true); }
}

async function setLang(l) {
  LANG = l;
  document.documentElement.lang = l;
  if (T) await call('set_lang', { lang: l });
  ov = await call('get_overview'); // catalog texts in the new language
  render();
}

// ------------------------------------------------------------ log
function openLog() { $('logbox').classList.add('open'); }
function appendLog(line) {
  const l = $('log');
  l.textContent += line + '\n';
  l.scrollTop = l.scrollHeight;
}
$('logClose').onclick = () => $('logbox').classList.remove('open');
if (T) {
  T.event.listen('log', (e) => appendLog(e.payload.line));
  T.event.listen('stage', (e) => onStage(e.payload.mod, e.payload.stage));
  T.event.listen('progress', (e) => {
    if (prog) return onStage(e.payload.mod, e.payload.pct);
    const l = $('log');
    const line = `… ${e.payload.pct}%`;
    const lines = l.textContent.split('\n');
    if (lines.length > 1 && lines[lines.length - 2].startsWith('… ')) lines[lines.length - 2] = line;
    else lines.splice(lines.length - 1, 0, line);
    l.textContent = lines.join('\n');
    l.scrollTop = l.scrollHeight;
  });
  T.event.listen('launcher_progress', (e) => { luBusy = e.payload; render(); });
}

// ------------------------------------------------------------ layout
// Draws only what really changed: a check in the background must not take away the element under the mouse.
function put(el, html, always) {
  if (!always && el.drawn === html) return false;
  el.innerHTML = el.drawn = html;
  return true;
}

// Support channels in the top bar: seen on every screen.
const renderSupport = () => put($('sup'), SUPPORT.map(([icon, name, url]) => `<button data-open="${url}" title="${esc(tr('support'))}: ${name}" aria-label="${esc(tr('support'))}: ${name}">${I[icon](19)}</button>`).join(''));

function renderTop() {
  renderSupport();
  $('brandSub').textContent = '· ' + tr('brand_sub');
  $('logTitle').textContent = tr('log');
  $('logClose').textContent = tr('hide');
  put($('langs'), ['en', 'uk', 'ru'].map((l) => `<button class="${LANG === l ? 'on' : ''}" data-lang="${l}" title="${l.toUpperCase()}">${FLAGS[l]}</button>`).join(''));
  const e = ov.env;
  let color = 'var(--ok)', text;
  if (!e.dcs_found) { color = 'var(--bad)'; text = tr('dcs_none'); }
  else {
    text = `DCS ${e.version || '?'}${e.edition ? ' · ' + e.edition : ''}`;
    if (ov.patch.changed) { color = 'var(--warn)'; text += ' · ' + tr('dcs_patch'); }
  }
  put($('dcsChip'), `<div class="dot" style="background:${color}"></div><span>${esc(text)}</span>`);
}

function renderSide() {
  const brokenN = ov.mods.filter((m) => m.status === 'broken').length;
  const updN = ov.mods.filter((m) => m.status === 'update').length;
  const nav = (name, icon, label, extra = '') =>
    `<button class="nav n-${name} ${page.name === name ? 'on' : ''}" data-go="${name}">${I[icon](page.name === name ? '#EEF2F8' : '#8C97A8')}${esc(label)}${extra}</button>`;
  put($('side'),
    nav('home', 'home', tr('home')) +
    nav('mods', 'grid', tr('all_mods')) +
    nav('mymods', 'box', tr('mymods'), brokenN ? `<span class="b">${brokenN}</span>` : '') +
    nav('updates', 'upd', tr('updates'), updN ? `<span class="b" style="background:var(--acc)">${updN}</span>` : '') +
    nav('cleanup', 'broom', tr('cleanup')) +
    `<div class="sh">${esc(tr('mods'))}</div>` +
    ov.families.map((f) => `<button class="mini ${page.name === 'family' && page.id === f.id ? 'on' : ''}" style="${tint(f)}" data-fam="${esc(f.id)}">${tile(f, 'xs', 21)}${esc(shortName(f))}${sideCount(f)}</button>`).join('') +
    `<div class="foot">${nav('settings', 'gear', tr('settings'))}Launcher ${esc(ov.launcher_version)}${lu && lu.available
      ? `<br><button class="btn s p" style="margin-top:8px;width:100%;justify-content:center" data-lupdate ${luBusy !== null ? 'disabled' : ''}>${luBusy !== null ? spinner + ' ' + luBusy + '%' : esc(tr('b_lu')) + ' ' + esc(lu.latest)}</button>`
      : ''}</div>`);
}

const alertBox = (kind, iconHtml, title, desc, btn) =>
  `<div class="alert ${kind}"><div class="ai" ${kind === 'info' ? 'style="background:rgba(96,165,250,.18)"' : ''}>${iconHtml}</div><div><div class="t">${title}</div><div class="d">${desc}</div></div><div class="sp"></div>${btn}</div>`;

function launcherBanner() {
  if (!lu || !lu.available) return '';
  return alertBox('info', I.upd('#60A5FA', 22), esc(tr('a_lu_t', lu.latest)), esc(tr('a_lu_d', lu.notes, lu.current)),
    `<button class="btn p" data-lupdate ${luBusy !== null || busy ? 'disabled' : ''}>${luBusy !== null ? spinner + ' ' + luBusy + '%' : I.dl('#1C0B00') + esc(tr('b_lu'))}</button>`);
}

function patchBanner() {
  let out = '';
  if (ov.catalog_error) out += alertBox('info', I.upd('#60A5FA', 22), esc(tr('a_off_t')), esc(ov.catalog_error), `<button class="btn" data-check>${esc(tr('b_retry'))}</button>`);
  const needDcs = ov.mods.some((m) => m.touches_dcs && m.status !== 'locked');
  if (!ov.env.dcs_found && needDcs) out = alertBox('', I.warn('#F87171'), esc(tr('a_nodcs_t')), esc(tr('a_nodcs_d')), `<button class="btn p" data-go="settings">${esc(tr('b_settings'))}</button>`) + out;
  const p = ov.patch;
  if (p.changed || p.broken) {
    out = alertBox('', I.warn('#F87171'), esc(p.changed ? tr('a_patch_t', p.to, p.broken) : tr('a_broken_t')), esc(tr('a_patch_d', p.changed ? p.from : '')),
      `<button class="btn p" data-reinstall ${busy ? 'disabled' : ''}>${busy === 'all' ? spinner : I.upd('#1C0B00')}${esc(tr('b_reinstall_all'))}</button>`) + out;
  }
  return out;
}

// State of a mod type and the one button that makes sense now.
function famAction(f, size = 's') {
  const s = famState(f.id);
  if (s.ms.length > 1) return multiAction(f, s, size);
  const ids = (arr) => esc(arr.map((m) => m.id).join(','));
  const isBusy = s.ms.some((m) => m.id === busy) || busy === 'all';
  const dis = busy ? 'disabled' : '';
  const go = (arr, cls, label, icon) => `<button class="btn ${size} ${cls}" data-act="install" data-ids="${ids(arr)}" ${dis}>${isBusy ? spinner : icon}${esc(tr(label))}</button>`;
  const open = `<button class="btn ${size}" data-fam="${esc(f.id)}">${esc(tr('b_open'))}</button>`;
  if (s.ms.length && s.ms.every((m) => m.status === 'locked')) return { st: pill('locked'), btn: `<button class="btn ${size}" disabled>${esc(tr('st_locked'))}</button>` };
  if (s.broken.length) return { st: pill('broken'), btn: go(s.broken, 'p', 'b_fix', I.upd('#1C0B00', 16)) };
  if (s.upd.length) return { st: pill('update'), btn: go(s.upd, 'p', 'b_update', I.upd('#1C0B00', 16)) };
  if (s.inst.length) return { st: pill('installed'), btn: open, open: true };
  if (s.can.length && !needOk(s.can[0])) return { st: `<span class="pill up">${lockIcon(12)}${esc(tr('ch_need', famName(fam(needOf(s.can[0]).family))))}</span>`, btn: `<button class="btn ${size} p" data-fam="${esc(f.id)}">${esc(tr('b_install'))}</button>` };
  if (s.can.length) return { st: pill('not_installed'), btn: go(s.can, 'p', 'b_install', I.dl('#1C0B00')) };
  return { st: pill(s.ms[0] ? s.ms[0].status : 'no_download'), btn: open, open: true };
}

const CARD_SHOTS = 6; // photos a card in the list turns over under the mouse

function familyCard(f) {
  const ms = modsOf(f.id), a = famAction(f), one = ms.length === 1 ? ms[0] : null, t = info(f), k = (one && pageKey(one)) || f.id; // with one aircraft chosen: its photos
  const ver = one ? (one.status === 'update' ? `${esc(one.installed_version)} → ${esc(one.version)}` : 'v' + esc(one.version)) : '';
  const cover = t ? `${photo(k, 0, '-m')}<div class="dots">${PAGES[k].shots.slice(0, CARD_SHOTS).map((_, i) => `<i class="${i ? '' : 'on'}"></i>`).join('')}</div>` : `<span class="noimg">${I[iconKey(f)]('#fff', 96)}${isAlpha(f.id) ? alphaTag('l') : ''}</span>`;
  return `<div class="card" style="${tint(f)}" data-fam="${esc(f.id)}" data-key="${esc(k)}"><div class="cover">${cover}<div class="mods">${plates(ms)}${t && ms.length === 1 && isAlpha(f.id) ? alphaTag('m') : ''}</div></div>
    <div class="in"><div class="top">${tile(f)}<div><button class="nm" data-fam="${esc(f.id)}">${esc(famName(f))}</button><div class="ds">${esc(f.desc)}</div></div></div>
    <div class="bot"><div class="row">${a.st}<span class="ver">${ver}</span></div>${a.btn}</div></div>${openG === f.id && ms.length > 1 ? cardPanel(f) : ''}</div>`;
}

// A string of lights under the title bar.
function garland() {
  const step = 132, n = Math.ceil(screen.width / step), dip = 15;
  let wire = 'M0 0';
  const bulbs = ['', '', '', '', ''];
  for (let i = 0; i < n; i++) {
    const x = i * step;
    wire += `Q${x + step / 2} ${dip * 2} ${x + step} 0`;
    [0.17, 0.39, 0.61, 0.83].forEach((t, j) => { // points on the curve
      const c = (i * 4 + j) % 5;
      bulbs[c] += `<circle cx="${(x + step * t).toFixed(1)}" cy="${(4 * dip * t * (1 - t) + 6).toFixed(1)}" r="8" fill="currentColor" opacity=".22"/><circle cx="${(x + step * t).toFixed(1)}" cy="${(4 * dip * t * (1 - t) + 6).toFixed(1)}" r="3.4" fill="currentColor"/>`;
    });
  }
  // one picture for the wire and one for every colour: blinking then only fades ready pictures and costs nothing
  const pic = (cls, body) => `<svg class="${cls}" width="${n * step}" height="34" aria-hidden="true">${body}</svg>`;
  return pic('', `<path d="${wire}" fill="none" stroke="#2C5A45" stroke-width="2"/>`) + bulbs.map((b, c) => pic('b' + c, `<g style="color:${BULB_COL[c]}">${b}</g>`)).join('');
}

const flagships = () => Object.keys(PAGES).map(fam).filter(Boolean);

function heroText() {
  const f = fam(feat), a = famAction(f, 'l');
  return `<div class="mods">${plates(modsOf(f.id))}${modsOf(f.id).length === 1 && isAlpha(f.id) ? alphaTag('m') : ''}${a.st}</div><h1>${esc(info(f).hero)}</h1><p>${esc(info(f).lead)}</p>
    <div class="row">${a.open ? '' : a.btn}<button class="btn l glass" data-fam="${esc(f.id)}">${esc(tr('b_more'))}</button></div>`;
}

function pageHome() {
  const avail = ov.mods.filter((m) => m.status !== 'locked').length;
  const inst = ov.mods.filter(isInst).length;
  const fl = flagships();
  if (!fl.some((f) => f.id === feat)) feat = fl.length ? fl[0].id : null;
  const head = `<div class="hello"><b>${esc(tr(NY ? 'hello_ny' : 'hello'))}</b><span>${esc(tr('avail', avail))} · ${esc(tr('installed_n', inst))}</span></div>${launcherBanner()}${patchBanner()}`;
  if (!feat) return `${head}<div class="grid">${ov.families.map(familyCard).join('')}</div>`;
  return `${head}<div class="hero" id="hero">${heroText()}</div>
    <div class="flags${fl.length > 5 ? ' many' : ''}">${fl.map((f) => `<button class="fcard ${f.id === feat ? 'on' : ''}" style="${tint(f)}" data-fam="${esc(f.id)}" data-feat="${esc(f.id)}">${tile(f)}<span class="ft"><b>${esc(shortName(f))}</b><small>${esc(whereShort(f.id))}</small></span></button>`).join('')}</div>`;
}

// The picture behind the home screen. It lives outside the page, so drawing the page again does not make it blink.
function renderBg() {
  const home = page.name === 'home' && feat, bg = $('bg');
  document.querySelector('.win').classList.toggle('onhome', !!home);
  if (!home || bg.dataset.id === feat) return;
  const id = bg.dataset.id = feat, first = !bg.children.length;
  const lay = document.createElement('div'), im = new Image();
  lay.className = 'lay';
  lay.innerHTML = `<div class="amb" style="background-image:url('shots/${id}-blur.webp')"></div><div class="pic169"></div>`;
  im.alt = '';
  im.src = `shots/${id}-bg.webp`;
  const show = () => {
    while (bg.children.length > 1) bg.firstChild.remove();
    bg.append(lay);
  };
  if (first) show(); // at the start: the soft colours at once, the photo as soon as it is ready
  const ready = () => {
    lay.lastChild.append(im);
    if (!first && bg.dataset.id === id) show(); // the mouse may be on another mod already
  };
  im.decode().then(ready, ready);
}

function showFeat(ev) {
  const b = ev.target.closest && ev.target.closest('[data-feat]');
  if (!b || b.dataset.feat === feat || page.name !== 'home') return;
  feat = b.dataset.feat;
  $('hero').innerHTML = heroText();
  document.querySelectorAll('[data-feat]').forEach((x) => x.classList.toggle('on', x === b));
  renderBg();
  drawnNow();
}
document.addEventListener('pointerover', showFeat);
// a mod in the menu or on the home screen may be opened next
let hover = 0;
document.addEventListener('pointerover', (ev) => {
  const b = ev.target.closest && ev.target.closest('.mini,.fcard');
  clearTimeout(hover);
  if (b && PAGES[b.dataset.fam]) hover = setTimeout(() => warm(shot(b.dataset.fam, 0)), 80); // not for every mod the mouse flies over
});
document.addEventListener('focusin', showFeat);

function pageMods() {
  return `<h1>${esc(tr('all_mods'))}</h1><div class="sub">${esc(tr('mods_sub'))}</div>${planeFilter()}<div class="grid">${ov.families.filter((f) => modsOf(f.id).length).map(familyCard).join('')}</div>`;
}

function modRow(m, showTitle) {
  const dim = ['no_module', 'no_download', 'locked'].includes(m.status);
  const mb = m.download_size ? (m.download_size / 1048576).toFixed(1) : '';
  const sub = {
    installed: needOk(m) ? tr('sub_installed', m.installed_version || m.version, m.installed_dcs_version) : tr('ch_lost'),
    update: tr('sub_update', m.installed_version, m.version),
    broken: tr('sub_broken'), not_installed: tr('sub_not_installed', mb),
    no_module: tr('sub_no_module'), no_download: tr('sub_no_download'), locked: tr('sub_locked'),
  }[m.status];
  const b = busy === m.id || busy === 'all';
  const dis = busy ? 'disabled' : '';
  const btn = (act, cls, label, icon = '') => `<button class="btn s ${cls}" data-act="${act}" data-ids="${esc(m.id)}" ${dis}>${b && act === 'install' ? spinner : icon}${esc(tr(label))}</button>`;
  let actions = '';
  if (isInst(m) && !needOk(m)) actions = btn('install', 'p', 'ch_back', I.upd('#1C0B00', 15)) + btn('uninstall', 'g danger', 'b_remove');
  else if (m.status === 'installed') actions = btn('install', 'g', 'b_reinstall', I.upd('#EEF2F8', 15)) + btn('uninstall', 'g danger', 'b_remove');
  else if (m.status === 'update') actions = btn('install', 'p', 'b_update', I.upd('#1C0B00', 15)) + btn('uninstall', 'g danger', 'b_remove');
  else if (m.status === 'broken') actions = btn('install', 'p', 'b_fix', I.upd('#1C0B00', 15)) + btn('uninstall', 'g danger', 'b_remove');
  else if (m.status === 'not_installed') actions = btn('install', 'p', 'b_install', I.dl('#1C0B00'));
  if (showTitle === 'side') return `<div class="mside"><div class="row">${plate(m)}${m.stage === 'alpha' ? alphaTag() : ''}${pill(m.status)}</div>${actions ? `<div class="acts">${actions}</div>` : ''}<div class="sb">${esc(sub)}</div></div>`;
  return `<div class="mrow ${dim ? 'dim' : ''}" style="${fam(m.family) ? tint(fam(m.family)) : ''}">${fam(m.family) ? tile(fam(m.family)) : ''}
    <div><div class="n">${esc(showTitle || m.module === 'ALL' ? m.title : m.module_name)}${m.stage === 'alpha' ? alphaTag() : ''}</div><div class="sb">${esc(sub)}</div></div>
    <div class="r">${pill(m.status)}${actions}</div></div>`;
}

// The full description that came with the mod: every line is a paragraph, lines in capitals are headings.
function guideText(m, showTitle) {
  if (!m.guide) return '';
  const line = (x) => (/\p{Lu}{3}/u.test(x) && x === x.toUpperCase() ? `<h3>${esc(x)}</h3>` : `<p>${esc(x)}</p>`);
  return `${showTitle ? `<h2>${esc(m.title)}</h2>` : ''}${m.guide.split('\n').filter((x) => x.trim()).map(line).join('')}`;
}

function famTabs(f, ms) {
  const t = info(f), out = [];
  const guide = ms.map((m) => guideText(m, ms.length > 1)).join('');
  const about = t ? `<div class="two"><div>${t.about.map((x) => `<p>${esc(x)}</p>`).join('')}</div><ul>${t.list.map(([a, b]) => `<li><b>${esc(a)}:</b> ${esc(b)}</li>`).join('')}</ul></div>` : '';
  out.push(['tab_about', about + guide || `<p>${esc(f.desc)}</p>`]);
  if (t && t.extra) t.extra.forEach((x) => out.push([x.tab, extraTab(x, ms[0])]));
  if (t && t.tips) out.push(['tab_tips', `<ul class="tips">${t.tips.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>`]);
  if (t && t.keys) {
    const keys = (k) => (k.includes(': ') ? `<b>${esc(k)}</b>` : k.split('+').map((x) => `<kbd>${esc(x)}</kbd>`).join('<i>+</i>'));
    out.push(['tab_keys', `<p>${esc(t.keysNote)}</p><div class="keys">${t.keys.map(([k, d]) => `<div><span>${keys(k)}</span><span>${esc(d)}</span></div>`).join('')}</div>`]);
  }
  const news = ms.filter((m) => m.changelog).map((m) => `${ms.length > 1 ? `<h3>${esc(m.title)}</h3>` : ''}<p>${esc(m.changelog)}</p>`).join('');
  if (news) out.push(['tab_new', news]);
  return out;
}

const BACK = { home: 'home', mods: 'all_mods', mymods: 'mymods', updates: 'updates' };

function pageFamily(fid) {
  const f = fam(fid);
  if (!f) return pageHome();
  if (modsOf(fid).length > 1 || modsOf(fid).some((m) => m.needs)) return pageMulti(f);
  const ms = modsOf(fid), m0 = ms[0], p = PAGES[fid];
  const touches = ms.some((m) => m.touches_dcs);
  const kv = (k, v) => `<div class="kv">${esc(k)}<b>${v}</b></div>`;
  const tabs = famTabs(f, ms), tab = Math.min(view.tab, tabs.length - 1);
  const gallery = p ? `<div class="shot"><button class="full" data-big aria-label="${esc(tr('b_big'))}">${slide1(fid, view.shot)}</button>
      <button class="ar l" data-step="-1" aria-label="${esc(tr('b_prev'))}">${I.left('#fff')}</button><button class="ar r" data-step="1" aria-label="${esc(tr('b_next'))}">${I.right('#fff')}</button><span class="cnt">${view.shot + 1} / ${slides(fid).length}</span></div>
    <div class="thumbs">${slides(fid).map((x, i) => `<button class="${i === view.shot ? 'on' : ''}${x === 'video' ? ' tv' : ''}" data-shot="${i}" aria-label="${i + 1}"><img src="${slidePic(fid, i, '-s')}" alt=""></button>`).join('')}</div>`
    : `<div class="shot noimg">${I[iconKey(f)]('#fff', 150)}${isAlpha(fid) ? alphaTag('xl') : ''}</div>`;
  return `<div class="modpage" style="${tint(f)}"><div class="crumb"><a data-back>${I.left('#A3AEBF', 15)}${esc(tr(BACK[view.from]))}</a></div>
    <div class="mhead"><div class="gal">${gallery}</div>
      <aside><div class="ttl">${tile(f, 'big', 50)}<h1${famName(f).length > 14 ? ' class="long"' : ''}>${esc(famName(f))}</h1></div><p class="lead">${esc(info(f) ? info(f).lead : f.desc)}</p>
        ${ms.map((m) => modRow(m, 'side')).join('')}
        <div class="facts">${kv(tr('info_author'), esc((m0 && m0.author) || 'HyperWest Mods'))}
          ${kv(tr('info_online'), `<span style="color:${touches ? 'var(--warn)' : 'var(--ok)'}">${esc(touches ? tr('ic_bad') : tr('ic_ok'))}</span>`)}
          ${p && p.fc ? `<div class="kv fc"><span>Flaming Cliffs</span><small>${esc(FC[LANG] || FC.en)}</small></div>` : ''}</div></aside></div>
    <div class="tabs" role="tablist">${tabs.map(([k], i) => `<button role="tab" aria-selected="${i === tab}" class="${i === tab ? 'on' : ''}" data-tab="${i}">${esc(tr(k))}</button>`).join('')}</div>
    <div class="guide" tabindex="0">${tabs[tab][1]}</div></div>`;
}

function renderBig() {
  return `<div class="lightbox" role="dialog" aria-modal="true" data-bigclose><div class="stage">${slide1(curKey(), view.shot)}</div>
    <button class="ar l" data-step="-1" aria-label="${esc(tr('b_prev'))}">${I.left('#fff', 24)}</button><button class="ar r" data-step="1" aria-label="${esc(tr('b_next'))}">${I.right('#fff', 24)}</button>
    <button class="ar x" data-bigclose aria-label="${esc(tr('hide'))}">${I.cross('#fff')}</button></div>`;
}

// ------------------------------------------------------------ demo video
// Only the video on screen plays: not while a page moves, not on another photo, not when another window is in front.
// The file is read once into memory (a blob), so turning the photos never loads it again.
const vfile = new Map(), vtime = new Map();
const vsrc = (fid) => { if (!vfile.has(fid)) vfile.set(fid, fetch(`shots/${fid}-video.mp4`).then((r) => r.blob()).then((b) => URL.createObjectURL(b)).catch(() => { vfile.delete(fid); return null; })); return vfile.get(fid); };
function syncVideo() {
  clearTimeout(syncVideo.t);
  const vids = document.querySelectorAll('video[data-vid]');
  if (!vids.length) return;
  if (motion) { syncVideo.t = setTimeout(syncVideo, 120); vids.forEach((v) => v.pause()); return; }
  const big = document.querySelector('.lightbox');
  vids.forEach((v) => {
    const ph = v.parentElement, fid = v.dataset.vid;
    const on = ph.isConnected && !ph.nextElementSibling && !v.closest('.ghost') && (!big || big.contains(v)) && !document.body.classList.contains('away') && !document.hidden;
    if (!on) { if (!v.paused) { vtime.set(fid, v.currentTime); v.pause(); } return; }
    if (!v.src) {
      v.addEventListener('playing', () => ph.classList.add('on'), { once: true });
      v.addEventListener('loadedmetadata', () => { const t = vtime.get(fid); if (t) v.currentTime = t; }, { once: true });
      vsrc(fid).then((u) => { if (u && !v.src && v.isConnected) { v.src = u; syncVideo(); } });
      return;
    }
    if (v.paused) v.play().catch(() => {});
  });
}
document.addEventListener('visibilitychange', syncVideo);
new MutationObserver(syncVideo).observe(document.body, { attributes: true, attributeFilter: ['class'] });

// ------------------------------------------------------------ motion
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const SLIDE = { duration: 230, easing: 'cubic-bezier(.22,.8,.24,1)', fill: 'both' };

// Photos that are likely to be next are decoded in advance, one at a time and the newest wish first; only the last ones are kept.
const pool = new Map();
let wishes = [], warming = false;
function warm(src) {
  const im = pool.get(src);
  if (im) { pool.delete(src); pool.set(src, im); return; }
  wishes = wishes.filter((x) => x !== src).slice(-7);
  wishes.push(src);
  warmNext();
}
function warmNext() {
  if (warming || !wishes.length) return;
  warming = true;
  const src = wishes.pop(), im = new Image();
  im.src = src;
  pool.set(src, im);
  if (pool.size > 16) pool.delete(pool.keys().next().value);
  const next = () => { warming = false; warmNext(); };
  im.decode().then(next, next);
}

// The new photo pushes the old one out: dir 1 to the left, -1 to the right. A new push finishes the one before it.
function slide(stage, fid, i, dir, size, make = slide1) { // make: slide1 on the mod page, photo on a card
  const old = [...stage.querySelectorAll('.ph')], cur = old.pop();
  old.forEach((x) => x.remove());
  if (!cur) return;
  cur.getAnimations().forEach((a) => a.cancel());
  cur.insertAdjacentHTML('afterend', make(fid, i, size));
  const nu = cur.nextElementSibling;
  if (calm.matches) return cur.remove();
  cur.animate([{ transform: 'none' }, { transform: `translateX(${-100 * dir}%)` }], SLIDE).finished.then(() => cur.remove(), () => {});
  nu.animate([{ transform: `translateX(${100 * dir}%)` }, { transform: 'none' }], SLIDE);
}

function setShot(n, dir) {
  const id = curKey(), all = slides(id).length;
  const i = view.shot = (n + all) % all;
  document.querySelectorAll('.main:not(.ghost) .shot .full,.lightbox .stage').forEach((x) => slide(x, id, i, dir));
  document.querySelector('.cnt').textContent = `${i + 1} / ${all}`;
  document.querySelectorAll('.main:not(.ghost) .thumbs button').forEach((b, k) => b.classList.toggle('on', k === i));
  showThumb(true);
  drawnNow();
  [1, -1, 2].forEach((d) => warm(slidePic(id, (i + d + all) % all)));
  syncVideo();
}
const stepShot = (d) => setShot(view.shot + d, d);

function showThumb(smooth) { // keep the open screenshot in sight
  const on = document.querySelector('.main:not(.ghost) .thumbs .on');
  if (!on) return;
  const t = on.parentElement;
  t.scrollTo({ left: on.offsetLeft - t.offsetLeft - (t.clientWidth - on.offsetWidth) / 2, behavior: smooth && !calm.matches ? 'smooth' : 'auto' });
}

// A mod page is a window that grows out of its card and shrinks back into it, like an app in iOS.
// The page that goes away is moved into a "ghost" as it is. Only transform and opacity change, so the graphics card does all
// the work, and the new page is alive from the first moment: a click in the middle just starts the next move.
const EASE = 'cubic-bezier(.2,.85,.25,1)';
let motion = null; // stops the current move

function moveTo(from, box) { // transform that puts box over from
  const k = Math.max(0.12, from.width / box.width);
  return `translate(${from.left + from.width / 2 - box.left - box.width / 2}px,${from.top + from.height / 2 - box.top - box.height / 2}px) scale(${k})`;
}

function turnPage(open, card, change) { // card finds the element the window belongs to
  if (motion) motion();
  if (calm.matches) return change();
  const main = $('main'), body = main.parentElement, box = main.getBoundingClientRect(), zero = body.getBoundingClientRect(), top = main.scrollTop;
  let at = open ? card().getBoundingClientRect() : null;
  const ghost = main.cloneNode(false);
  ghost.removeAttribute('id');
  ghost.classList.add('ghost');
  ghost.inert = true;
  Object.assign(ghost.style, { left: box.left - zero.left + 'px', top: box.top - zero.top + 'px', width: box.width + 'px', height: box.height + 'px' });
  ghost.append(...main.childNodes);
  main.drawn = null;
  body.append(ghost);
  ghost.scrollTop = top;
  change();
  if (!open) at = card().getBoundingClientRect();
  const win = open ? main : ghost, back = open ? ghost : main;
  win.classList.add('window');
  const small = { transform: moveTo(at, box), opacity: 0 }, full = { transform: 'none', opacity: 1 };
  const moves = [
    win.animate(open ? [small, { opacity: 1, offset: 0.35 }, full] : [full, { opacity: 1, offset: 0.5 }, small], { duration: open ? 300 : 260, easing: EASE, fill: 'both' }),
    back.animate(open ? [full, { transform: 'scale(.97)', opacity: 0 }] : [{ transform: 'scale(.97)', opacity: 0 }, full], { duration: 200, easing: 'ease-out', fill: 'both' }),
  ];
  const stop = motion = () => {
    if (motion === stop) motion = null;
    ghost.remove();
    win.classList.remove('window');
    moves.forEach((m) => m.cancel());
  };
  moves[0].finished.then(() => { if (motion === stop) stop(); syncVideo(); }, () => {});
}

const inSight = (el) => { const q = el && el.getBoundingClientRect(); return q && q.width && q.bottom > 60 && q.top < innerHeight ? el : null; };
const cardOf = (id) => { // the card of a mod on this screen, or its line in the menu
  const q = `[data-fam="${CSS.escape(id)}"]`;
  const el = $('main').querySelector(`.card${q},.fcard${q}`);
  if (el) el.scrollIntoView({ block: 'nearest' });
  return inSight(el) || document.querySelector(`.mini${q}`);
};

function openMod(id, el) {
  if (page.name === 'family' && page.id === id) return;
  const from = page.name === 'family' ? view.from : BACK[page.name] ? page.name : 'mods';
  const mod = firstMod(id);
  turnPage(true, () => el.closest('.card,.fcard,.mini') || cardOf(id), () => {
    page = { name: 'family', id };
    view = { tab: 0, shot: 0, big: false, from, mod };
    if (!busy) { openG = ''; pick = redoSet(id); result = null; }
    if (!(wiz && wiz.first)) wiz = null;
    render();
  });
  if (PAGES[id]) [1, -1].forEach((d) => warm(slidePic(id, (d + slides(id).length) % slides(id).length)));
}

function closeMod() {
  const id = page.id;
  if (!busy) result = null;
  if (view.from === 'home' && PAGES[id]) feat = id;
  turnPage(false, () => cardOf(id), () => { page = { name: view.from }; render(); });
}

// The photo grows from its place on the page to the whole window and goes back there.
function setBig(on) {
  const small = document.querySelector('.main:not(.ghost) .shot');
  view.big = on;
  if (on) render();
  const box = document.querySelector('.lightbox');
  if (!box) return;
  if (calm.matches) { if (!on) box.remove(); return; }
  const stage = box.querySelector('.stage');
  stage.getAnimations().forEach((a) => a.cancel());
  const place = [{ transform: moveTo(small.getBoundingClientRect(), stage.getBoundingClientRect()) }, { transform: 'none' }];
  const opt = { duration: 240, easing: EASE, fill: 'both' };
  if (!on) { place.reverse(); box.style.pointerEvents = 'none'; }
  stage.animate(place, opt);
  const fade = box.animate(on ? [{ opacity: 0 }, { opacity: 1, offset: 0.4 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 1, offset: 0.55 }, { opacity: 0 }], opt);
  if (!on) fade.finished.then(() => { box.remove(); syncVideo(); }, () => {});
  else fade.finished.then(syncVideo, () => {});
}

document.addEventListener('click', (ev) => {
  const el = page.name === 'family' && ev.target.closest('[data-tab],[data-shot],[data-step],[data-big],[data-bigclose],[data-back]');
  if (!el) return;
  const d = el.dataset;
  if (d.tab) { view.tab = Number(d.tab); render(); document.querySelector('.guide').scrollTop = 0; }
  else if (d.shot) { const n = Number(d.shot); if (n !== view.shot) setShot(n, n > view.shot ? 1 : -1); }
  else if (d.step) stepShot(Number(d.step));
  else if ('back' in d) closeMod();
  else setBig('big' in d);
});
document.addEventListener('keydown', (ev) => {
  if (ask) { if (ev.key === 'Escape') { ask = null; render(); } return; }
  if (page.name !== 'family' || gate || ev.target.closest('input,select')) return;
  if (ev.key === 'Escape') return view.big ? setBig(false) : closeMod();
  if (!PAGES[curKey()]) return;
  if (ev.key === 'ArrowLeft') stepShot(-1);
  if (ev.key === 'ArrowRight') stepShot(1);
});

// A card in the list turns its photos over while the mouse is on it.
let flip = null; // { card, i, timer }
function flipTo(card, i, dir) {
  slide(card.querySelector('.cover'), card.dataset.key, i, dir, '-m', photo);
  card.querySelectorAll('.dots i').forEach((x, n) => x.classList.toggle('on', n === i));
}
function flipStop() {
  if (!flip) return;
  const { card, i, timer } = flip;
  clearInterval(timer);
  flip = null;
  if (i && card.isConnected) flipTo(card, 0, -1);
}
document.addEventListener('pointerover', (ev) => {
  const card = ev.target.closest && ev.target.closest('.main:not(.ghost) .card');
  if (flip && flip.card === card) return;
  flipStop();
  if (!card || calm.matches || !PAGES[card.dataset.key]) return;
  const id = card.dataset.key, n = Math.min(CARD_SHOTS, PAGES[id].shots.length);
  warm(shot(id, 0)); // the page may be opened next
  warm(shot(id, 1, '-m'));
  const f = flip = { card, i: 0 };
  f.timer = setInterval(() => {
    if (!card.isConnected || !card.closest('#main')) { clearInterval(f.timer); if (flip === f) flip = null; return; }
    f.i = (f.i + 1) % n;
    flipTo(card, f.i, 1);
    warm(shot(id, (f.i + 1) % n, '-m'));
  }, 1300);
});
document.documentElement.addEventListener('pointerleave', flipStop);

document.addEventListener('wheel', (ev) => { const t = ev.target.closest('.thumbs'); if (t) t.scrollLeft += ev.deltaY; }, { passive: true });

function pageMyMods() {
  const ms = ov.mods.filter(isInst);
  return `<h1>${esc(tr('my_t'))}</h1><div class="sub">${esc(ms.length ? tr('my_some') : tr('my_none'))}</div>
    ${patchBanner()}
    ${groups()}`;
}

function pageUpdates() {
  const ms = ov.mods.filter((m) => m.status === 'update');
  return `<h1>${esc(tr('upd_t'))}</h1><div class="sub">${esc(ms.length ? tr('upd_some') : tr('upd_none'))}</div>
    ${launcherBanner()}
    <div style="margin-top:18px;display:flex;gap:10px">
      <button class="btn" data-check ${busy ? 'disabled' : ''}>${I.upd('#EEF2F8')}${esc(tr('b_check'))}</button>
      ${ms.length ? `<button class="btn p" data-act="install" data-ids="${esc(ms.map((m) => m.id).join(','))}" ${busy ? 'disabled' : ''}>${esc(tr('b_update_all', ms.length))}</button>` : ''}
    </div>
    ${groups()}`;
}

// ------------------------------------------------------------ DCS cleanup
const CL_ROWS = [ // id, group, tag, pill colour
  ['shaders', 1, 'cl_safe', 'ok'], ['dxcache', 1, 'cl_shared', 'up'], ['amdcache', 1, 'cl_shared', 'up'], ['d3dcache', 1, 'cl_shared', 'up'],
  ['temp', 2, 'cl_safe', 'ok'], ['logs', 2, 'cl_safe', 'ok'], ['tracks', 2, 'cl_rec', 'up'],
];
const clNum = (n) => (LANG === 'en' ? String(n) : String(n).replace('.', ','));
function clSize(b) {
  if (b >= 1e9) return clNum((b / 1e9).toFixed(1)) + ' ' + tr('cl_gb');
  if (b >= 1e6) return Math.round(b / 1e6) + ' ' + tr('cl_mb');
  return Math.ceil(b / 1e3) + ' ' + tr('cl_kb');
}
const clItem = (id) => cl.info && cl.info.items.find((i) => i.id === id);
const clBytes = (id) => (id === 'tracks' ? ((cl.info && cl.info.tracks.find((x) => x[0] === cl.days)) || [0, 0])[1] : (clItem(id) || { size: 0 }).size);
const clPicked = () => CL_ROWS.map((r) => r[0]).filter((id) => cl.on.has(id) && clBytes(id) > 0);

async function clLoad() {
  if (!cl) cl = { info: null, on: new Set(['shaders', 'temp', 'logs']), days: 7, ask: false, run: false, done: null };
  try { cl.info = await call('cleanup_info'); } catch (e) { toast(String(e), true); }
  if (page.name === 'cleanup') render();
}

async function clRun() {
  if (busy || cl.run) return;
  const ids = clPicked();
  cl.ask = false; cl.run = true; cl.done = null; busy = 'cleanup';
  render();
  try {
    const r = await call('cleanup_run', { ids, trackDays: cl.days });
    cl.done = { ...r, shaders: ids.some((i) => ['shaders', 'dxcache', 'amdcache', 'd3dcache'].includes(i)) };
    if (!r.skipped) ids.forEach((i) => cl.on.delete(i));
  } catch (e) { toast(String(e), true); }
  cl.run = false; busy = null;
  await clLoad();
  $('main').scrollTop = 0; // the result is at the top
}

function clRow([id, , tag, color]) {
  const it = clItem(id);
  if (cl.info && !it.found) return ''; // no such folder on this PC
  const size = clBytes(id), on = cl.on.has(id) && (!cl.info || size > 0);
  const age = id === 'tracks' ? `<select data-cldays aria-label="${esc(tr('cl_tracks'))}">${[7, 30, 0].map((d) => `<option value="${d}" ${cl.days === d ? 'selected' : ''}>${esc(tr('cl_d' + d))}</option>`).join('')}</select>` : '';
  return `<div class="clrow ${on ? 'on' : ''}"><label><input type="checkbox" data-clid="${id}" ${on ? 'checked' : ''} ${!size || cl.run ? 'disabled' : ''}>
    <span><span class="n">${esc(tr('cl_' + id))}<span class="pill ${color}">${esc(tr(tag))}</span></span><span class="sb">${esc(tr(`cl_${id}_d`))}</span></span></label>
    ${age}<b>${!cl.info ? '…' : size ? clSize(size) : esc(tr('cl_empty'))}</b></div>`;
}

function clDone() {
  const d = cl.done;
  const text = [d.shaders ? tr('cl_done_sh') : '', d.binned ? tr('cl_done_bin', clSize(d.binned)) : '', d.skipped ? tr('cl_done_skip', d.skipped) : '', d.no_bin ? tr('cl_done_nobin') : ''].filter(Boolean).join(' ');
  return alertBox('good', I.check('#34D399'), esc(d.freed ? tr('cl_done', clSize(d.freed)) : tr('cl_done0')), esc(text), '');
}

function pageCleanup() {
  const running = cl.info && cl.info.running, ids = clPicked(), total = ids.reduce((a, i) => a + clBytes(i), 0);
  const group = (n) => {
    const rows = CL_ROWS.filter((r) => r[1] === n).map(clRow).join('');
    return rows ? `<div class="sec"><h2>${esc(tr('cl_g' + n))}</h2></div><div class="list">${rows}</div>` : '';
  };
  const hint = running ? 'cl_hint_run' : !cl.info ? 'cl_wait' : ids.length ? 'cl_hint_ok' : 'cl_hint_none';
  return `<h1>${esc(tr('cleanup'))}</h1><div class="sub">${esc(tr('cl_sub'))}</div>
    ${running ? alertBox('', I.warn('#F87171'), esc(tr('cl_run_t')), esc(tr('cl_run_d')), `<button class="btn" data-clre>${esc(tr('cl_recheck'))}</button>`) : ''}
    ${cl.done ? clDone() : ''}
    <div class="clcols"><div>${group(1)}${group(2)}</div>
      <div class="panel clkeep"><b>${esc(tr('cl_keep'))}</b>${tr('cl_keep_l').map((x) => `<div>${esc(x)}</div>`).join('')}</div></div>
    <div class="clbar"><div><b>${esc(ids.length ? tr('cl_sel', ids.length, clSize(total)) : tr('cl_none'))}</b><div class="sub">${esc(tr(hint))}</div></div><span class="sp"></span>
      <button class="btn p" data-clgo ${running || !ids.length || busy ? 'disabled' : ''}>${cl.run ? spinner : I.broom('#1C0B00')}${esc(tr('cl_go'))}</button></div>`;
}

function renderAsk() {
  const ids = clPicked(), lines = [];
  if (ids.includes('tracks')) lines.push(tr('cl_ask_rec', clSize(clBytes('tracks'))));
  if (ids.some((i) => ['dxcache', 'amdcache', 'd3dcache'].includes(i))) lines.push(tr('cl_ask_shared'));
  return `<div class="clask"><div class="wbox" role="dialog" aria-modal="true"><h2>${esc(tr('cl_ask'))}</h2>${lines.map((x) => `<div class="d">${esc(x)}</div>`).join('')}
    <div class="wnav"><span class="sp"></span><button class="btn" data-clno>${esc(tr('cl_cancel'))}</button><button class="btn p" data-clyes>${esc(tr('cl_go'))}</button></div></div></div>`;
}

document.addEventListener('change', (ev) => {
  const d = ev.target.dataset || {};
  if (d.clid) { cl.on[ev.target.checked ? 'add' : 'delete'](d.clid); cl.done = null; render(); }
  if ('cldays' in d) { cl.days = Number(ev.target.value); cl.done = null; render(); }
});
document.addEventListener('click', (ev) => {
  const hit = (a) => { const b = ev.target.closest(`[${a}]`); return b && !b.disabled; };
  if (hit('data-clre')) clLoad();
  if (hit('data-clno')) { cl.ask = false; render(); }
  if (hit('data-clyes')) clRun();
  if (hit('data-clgo')) {
    if (clPicked().some((i) => ['tracks', 'dxcache', 'amdcache', 'd3dcache'].includes(i))) { cl.ask = true; render(); } else clRun();
  }
});

// path fields (setup and settings)
function pathField(key, label, val, ok, okText, badText) {
  return `<div class="field"><label>${esc(label)}</label>
    <div class="in"><input id="f_${key}" data-path="${key}" value="${esc(val)}" spellcheck="false"><button class="btn" data-browse="${key}">${esc(tr('b_browse'))}</button></div>
    <div class="hint ${ok ? 'ok' : 'bad'}">${esc(ok ? okText : badText)}</div></div>`;
}

// Download numbers in small print at the end of the settings. No numbers (offline, old server): no line.
let stats = null;
async function loadStats() {
  try { stats = await call('stats'); } catch (e) { return; }
  if (page.name === 'settings') render();
}
function statsLine() {
  if (!stats || !stats.mods) return '';
  const sum = (f) => modsOf(f.id).reduce((n, m) => n + (stats.mods[m.id] || 0), 0);
  const parts = ov.families.map((f) => [famName(f), sum(f)]).filter(([, n]) => n);
  if (stats.launcher) parts.unshift([tr('dl_launcher'), stats.launcher]);
  return parts.length ? `<div class="stats">${esc(tr('dl_n'))}: ${parts.map(([name, n]) => `${esc(name)} ${Number(n)}`).join(' · ')}</div>` : '';
}

function pageSettings() {
  const s = wiz ? wiz.s : ov.settings, c = wiz ? wiz.chk : null;
  return `<h1>${esc(tr('set_t'))}</h1><div class="sub">${esc(tr('set_sub'))}</div>
    <div class="form">
      ${pathField('mods_base', tr('f_mods'), s.mods_base, c ? c.mods_ok : true, tr('f_mods_hint', c ? c.mods_dir : ov.mods_dir), tr('f_mods_bad'))}
      ${pathField('saved_games', tr('f_sg'), s.saved_games, c ? c.sg_ok : ov.env.sg_found, tr('f_sg_ok'), tr('f_sg_bad'))}
      ${pathField('dcs_path', tr('f_dcs'), s.dcs_path, c ? c.dcs_ok : ov.env.dcs_found, tr('f_dcs_ok', c ? c.dcs_version : ov.env.version), tr('f_dcs_bad'))}
      <div><button class="btn p" data-save>${esc(tr('b_save'))}</button></div>
      <div class="field" style="margin-top:12px"><label>${esc(tr('set_lang'))}</label>
        <div class="in" style="gap:8px">${['en', 'uk', 'ru'].map((l) => `<button class="btn ${LANG === l ? 'p' : ''}" data-lang="${l}">${FLAGS[l]} ${{ en: 'English', uk: 'Українська', ru: 'Русский' }[l]}</button>`).join('')}</div></div>
      <div class="field" style="margin-top:12px"><label>${esc(tr('set_ver'))}</label>
        <div class="in" style="align-items:center;gap:12px"><b>${esc(ov.launcher_version)}</b>
        <span class="hint ${lu && (lu.available || lu.error) ? 'bad' : 'ok'}" style="margin:0">${lu ? esc(lu.error ? lu.error : lu.available ? tr('lu_new', lu.latest) : tr('lu_actual')) : ''}</span>
        <span class="sp"></span>
        ${lu && lu.available ? `<button class="btn p" data-lupdate ${luBusy !== null ? 'disabled' : ''}>${luBusy !== null ? spinner + ' ' + luBusy + '%' : esc(tr('b_lu'))}</button>` : `<button class="btn" data-lcheck>${esc(tr('b_lcheck'))}</button>`}</div></div>
      ${statsLine()}
    </div>`;
}

// ------------------------------------------------------------ first-run setup
const WSTEPS = 4;
const SUPPORT = [['telegram', 'Telegram', 'https://t.me/HyperWest_official'], ['discord', 'Discord', 'https://discord.gg/GeaySCyWnq']];
// Where to ask for help: under every window of the first start.
const support = () => `<div class="help"><span>${esc(tr('help'))}</span>${SUPPORT.map(([icon, name, url]) => `<button type="button" class="btn s" data-open="${url}">${I[icon]()}${name}</button>`).join('')}</div>`;
// First run: nothing to show yet, so say what is going on (or what went wrong).
function renderBoot() {
  const err = boot.err;
  const text = err ? err : forced ? `${tr('b_lu')} ${lu.latest}: ${luBusy}%` : tr(boot);
  return `<div class="wiz photo"><div class="wbox gate boot"><img class="glogo" src="logo.png" alt="">
    <h1>${esc(tr(err ? 'boot_err' : 'boot_t'))}</h1>
    <div class="d">${err ? '' : spinner}<span>${esc(text)}</span></div>
    ${err ? `<button class="btn p" data-reboot>${esc(tr('b_retry'))}</button>` : ''}
    ${support()}</div></div>`;
}

function renderWizard() {
  const w = wiz, s = w.s, c = w.chk || {};
  let body = '';
  if (w.step === 1) body = `<h2>${esc(tr('w1_t'))}</h2><div class="d">${esc(tr('w1_d'))}</div>` + pathField('mods_base', tr('f_mods'), s.mods_base, c.mods_ok, tr('f_mods_hint', c.mods_dir || ''), tr('f_mods_bad'));
  if (w.step === 2) body = `<h2>${esc(tr('w2_t'))}</h2><div class="d">${esc(tr('w2_d'))}</div>` + pathField('saved_games', tr('f_sg'), s.saved_games, c.sg_ok, tr('f_sg_ok'), tr('f_sg_bad'));
  if (w.step === 3) body = `<h2>${esc(tr('w3_t'))}</h2><div class="d">${esc(tr('w3_d'))}</div>` + pathField('dcs_path', tr('f_dcs'), s.dcs_path, c.dcs_ok, tr('f_dcs_ok', c.dcs_version), tr('f_dcs_bad'));
  if (w.step === 4) body = `<h2>${esc(tr('w4_t'))}</h2><div class="d">${esc(tr('w4_d'))}</div><div class="panel sum">
      <div class="kv">${esc(tr('f_mods'))}<b title="${esc(c.mods_dir)}">${esc(c.mods_dir)}</b></div>
      <div class="kv">${esc(tr('f_sg'))}<b title="${esc(s.saved_games)}">${esc(s.saved_games)}</b></div>
      <div class="kv">${esc(tr('f_dcs'))}<b title="${esc(s.dcs_path)}">${esc(s.dcs_path)}${c.dcs_version ? ' · ' + esc(c.dcs_version) : ''}</b></div></div>`;
  const okStep = w.step === 1 ? c.mods_ok : w.step === 2 ? c.sg_ok : w.step === 3 ? c.dcs_ok : true;
  return `<div class="wiz"><div class="wbox">
    <h1>${esc(tr('w_title'))}</h1><div class="sub">${esc(tr('w_sub'))}</div>
    <div class="wsteps">${Array.from({ length: WSTEPS }, (_, i) => `<div class="${i < w.step ? 'on' : ''}"></div>`).join('')}</div>
    <div class="sub" style="margin:-10px 0 14px;font-size:12px">${esc(tr('w_step', w.step, WSTEPS))}</div>
    ${body}
    <div class="wnav">${w.step > 1 ? `<button class="btn" data-wback>${esc(tr('w_back'))}</button>` : ''}<span class="sp"></span>
      ${w.step < WSTEPS ? `<button class="btn p" data-wnext ${okStep ? '' : 'disabled'}>${esc(tr('w_next'))}</button>` : `<button class="btn p" data-wfinish>${esc(tr('w_finish'))}</button>`}</div>
    ${support()}
  </div></div>`;
}

async function wizCheck() {
  wiz.chk = await call('check_paths', { settings: wiz.s });
}

async function startWizard() {
  const s = await call('setup_defaults');
  wiz = { step: 1, s, chk: null };
  await wizCheck();
  render();
}

// ------------------------------------------------------------ render
function pageHtml() {
  if (forced) return `<h1>${esc(tr('b_lu'))} ${esc(lu.latest)}</h1><div class="sub">${luBusy}%</div>`;
  switch (page.name) {
    case 'family': return pageFamily(page.id);
    case 'settings': return pageSettings();
    case 'mods': return pageMods();
    case 'mymods': return pageMyMods();
    case 'updates': return pageUpdates();
    case 'cleanup': return pageCleanup();
    default: return pageHome();
  }
}

// The window over everything, if there is one.
function overHtml() {
  if (gate) return renderGate();
  if (boot) return renderBoot();
  if (wiz && wiz.first) return renderWizard();
  if (page.name === 'family' && view.big && PAGES[curKey()]) return renderBig();
  if (ask) return renderRemove();
  return page.name === 'cleanup' && cl.ask ? renderAsk() : '';
}

// The page was changed in place (another photo, another mod on the home screen): remember it as drawn.
function drawnNow() {
  $('main').drawn = pageHtml();
  render.over = overHtml();
}

function render() {
  if (!ov) return;
  const foc = document.activeElement, field = foc && foc.id && foc.matches('input') ? { id: foc.id, a: foc.selectionStart, b: foc.selectionEnd } : null;
  renderTop();
  renderSide();
  const p = page.name, main = $('main');
  // a mod description scrolls inside its own box: keep the place when the same page is drawn again
  const at = page.name + (page.id || ''), box = document.querySelector('.guide');
  const same = render.at === at, top = box && same ? box.scrollTop : 0;
  const strip = document.querySelector('.thumbs'), left = strip && same ? strip.scrollLeft : 0;
  render.at = at;
  const fresh = put(main, pageHtml(), p === 'settings' || p === 'cleanup'); // these two have fields with their own state
  main.classList.toggle('fit', p === 'family' || p === 'home');
  main.classList.toggle('mod', p === 'family');
  if (!same) main.scrollTop = 0;
  if (fresh) {
    if (top) main.querySelector('.guide').scrollTop = top;
    if (p === 'family') { const t = main.querySelector('.thumbs'); if (t && same) t.scrollLeft = left; showThumb(false); }
  }
  renderBg();
  const over = overHtml(), old = document.querySelectorAll('.wiz,.clask,.lightbox');
  if (over !== render.over || old.length !== (over ? 1 : 0)) {
    old.forEach((x) => x.remove());
    if (over) document.querySelector('.win').insertAdjacentHTML('beforeend', over);
    render.over = over;
  }
  syncVideo();
  const again = field && $(field.id);
  if (again && again !== document.activeElement) { again.focus(); again.setSelectionRange(field.a, field.b); }
}

// typing in a path field: re-check paths (setup and settings)
document.addEventListener('input', async (ev) => {
  const k = ev.target.dataset && ev.target.dataset.path;
  if (!k) return;
  if (!wiz) wiz = { s: { ...ov.settings }, chk: null };
  wiz.s[k] = ev.target.value.trim();
  clearTimeout(document.ih);
  document.ih = setTimeout(async () => {
    const pos = ev.target.selectionStart;
    await wizCheck(); render();
    const el = $('f_' + k); if (el) { el.focus(); el.setSelectionRange(pos, pos); }
  }, 400);
});

document.addEventListener('click', async (ev) => {
  const el = ev.target.closest('[data-act],[data-go],[data-fam],[data-reinstall],[data-save],[data-browse],[data-open],[data-check],[data-lupdate],[data-lcheck],[data-lang],[data-wnext],[data-wback],[data-wfinish]');
  if (!el || el.disabled) return;
  const own = ev.target.closest('[data-stop],[data-gopen]'); // a list on a card: a click in it does not open the card
  if (own && !own.contains(el)) return;
  ev.stopPropagation();
  const d = el.dataset;
  if (d.lang) return setLang(d.lang);
  if (d.act === 'uninstall') { purge = false; ask = d.ids.split(','); return render(); }
  if (d.act) return act(d.ids.split(','), d.act);
  if (el.hasAttribute('data-reinstall')) return reinstallAll();
  if (el.hasAttribute('data-check')) return checkUpdates(true);
  if (el.hasAttribute('data-lcheck')) { await checkLauncher(); render(); return toast(lu.error || (lu.available ? tr('t_lu_new', lu.latest) : tr('t_lu_ok')), !!lu.error); }
  if (el.hasAttribute('data-lupdate')) return updateLauncher();
  if (el.hasAttribute('data-wnext')) { wiz.step++; return render(); }
  if (el.hasAttribute('data-wback')) { wiz.step--; return render(); }
  if (d.go) { if (!busy) openG = ''; if (motion) motion(); page = { name: d.go }; if (!(wiz && wiz.first)) wiz = null; if (d.go === 'cleanup') { if (cl) { cl.ask = false; cl.done = null; } clLoad(); } if (d.go === 'settings') loadStats(); return render(); }
  if (d.fam) return openMod(d.fam, el);
  if (d.open) return call('open_path', { path: d.open }).catch((e) => toast(String(e), true));
  if (d.browse) {
    if (!T || !T.dialog) return;
    if (!wiz) wiz = { s: { ...ov.settings }, chk: null };
    const cur = wiz.s[d.browse];
    const dir = await T.dialog.open({ directory: true, defaultPath: cur || undefined });
    if (dir) { wiz.s[d.browse] = dir; await wizCheck(); render(); }
    return;
  }
  if (el.hasAttribute('data-save') || el.hasAttribute('data-wfinish')) {
    const s = { ...(wiz ? wiz.s : ov.settings), lang: LANG, setup_done: true };
    try {
      ov = await call('save_settings', { settings: s });
      const first = wiz && wiz.first;
      wiz = null; render();
      toast(tr('t_saved'));
      if (first) checkUpdates(false);
    } catch (e) { toast(String(e), true); }
  }
});

// ------------------------------------------------------------ start
// The answer of a slow step, or an error when it takes too long: the start must never wait forever.
const within = (ms, p) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error('timeout')), ms))]);
const bootSay = (key) => { if (boot) { boot = key; render(); } };

let forced = false;
async function forceUpdate() {
  // temporary: every launcher installs a newer version on start
  try { lu = await within(8000, call('launcher_update_info')); } catch (e) { return; }
  if (!lu || !lu.available || busy) return;
  const page = () => { try { render(); } catch (e) { /* a page that cannot be drawn must not stop the update */ } };
  forced = true; busy = 'launcher'; luBusy = 0; page();
  try { await call('launcher_update_apply'); } catch (e) { toast(String(e), true); }
  forced = false; busy = null; luBusy = null; page();
}

// ------------------------------------------------------------ access code
const KEY_REQUIRED = 'HW_KEY_REQUIRED'; // same text as in net.rs

function renderGate() {
  const g = gate;
  const steps = g.video ? `<button type="button" class="btn p gvid" data-gvideo>${esc(tr('pw_video'))}</button>
    <ol class="gsteps"><li>${esc(tr('pw_s1'))}</li><li>${esc(tr('pw_s2'))}</li><li>${esc(tr('pw_s3'))}</li></ol>` : '';
  return `<div class="wiz photo"><form class="wbox gate" id="gateForm"><img class="glogo" src="logo.png" alt="">
    <h1>${esc(tr(g.changed ? 'pw_new_t' : 'pw_t'))}</h1>
    <div class="d">${esc(tr(g.video ? (g.changed ? 'pw_new_d' : 'pw_d') : 'pw_sub'))}</div>
    ${steps}
    <div class="field ${g.bad ? 'bad' : ''}"><div class="in"><input id="pw" value="${esc(g.val)}" placeholder="${esc(tr('pw_ph'))}" autocomplete="off" spellcheck="false"><button class="btn p" ${g.wait ? 'disabled' : ''}>${esc(tr(g.wait ? 'pw_wait' : 'pw_go'))}</button></div>
    <div class="gerr">${esc(g.bad ? tr(g.link ? 'pw_link' : 'pw_bad') : '')}</div></div>
    ${support()}
  </form></div>`;
}

// Shows the access code screen; resolves when the server accepted the code.
async function askKey() {
  if (gate) return gate.done;
  let ok;
  gate = { changed: false, video: '', val: '', bad: false, wait: false, done: new Promise((r) => { ok = r; }) };
  gate.ok = ok;
  const g = gate;
  const hint = call('access_info').then((i) => { g.video = i.video; g.changed = i.had_key; });
  try { await within(2500, hint); } catch (e) { /* no hint yet, only the field */ }
  render();
  if ($('pw')) $('pw').focus();
  hint.then(() => { if (gate === g) render(); }, () => {}); // a late hint is still shown
  return g.done;
}

document.addEventListener('submit', async (ev) => {
  if (ev.target.id !== 'gateForm') return;
  ev.preventDefault();
  const g = gate;
  if (!g || g.wait || !g.val.trim()) return;
  g.link = /https?:|www\.|youtu/i.test(g.val); // the link to the video instead of the code from it
  if (g.link) { g.bad = true; render(); return $('pw').focus(); }
  g.wait = true; g.bad = false; render();
  let ok = false;
  try { ok = await call('key_set', { key: g.val }); g.bad = !ok; } catch (e) { toast(String(e), true); }
  g.wait = false;
  if (ok) { gate = null; render(); return g.ok(); }
  render();
  $('pw').focus();
});
document.addEventListener('input', (ev) => { if (ev.target.id === 'pw' && gate) gate.val = ev.target.value; });
document.addEventListener('click', (ev) => {
  if (gate && gate.video && ev.target.closest('[data-gvideo]')) { ev.preventDefault(); call('open_path', { path: gate.video }).catch((e) => toast(String(e), true)); }
});

document.body.classList.toggle('ny', NY);
renderSupport(); // there even if the start fails
if (NY) $('garland').innerHTML = garland();

document.addEventListener('click', (ev) => { if (ev.target.closest('[data-reboot]')) location.reload(); });

// First-run setup. A slow or failed search for DCS leaves the paths empty: the player can type them in.
async function firstSetup() {
  bootSay('boot_dcs');
  let s = { ...ov.settings };
  try { s = await within(15000, call('setup_defaults')); } catch (e) { console.error(e); }
  wiz = { step: 1, s, chk: null, first: true };
  const w = wiz, check = wizCheck();
  try { await within(15000, check); } catch (e) { console.error(e); }
  check.then(() => { if (wiz === w) render(); }, () => {}); // a late answer is still shown
}

async function start() {
  LANG = (navigator.language || 'en').startsWith('uk') ? 'uk' : (navigator.language || '').startsWith('ru') ? 'ru' : 'en';
  ov = await call('get_overview');
  LANG = ov.settings.lang || LANG;
  document.documentElement.lang = LANG;
  const first = !ov.settings.setup_done;
  if (first) boot = 'boot_upd';
  try { render(); } catch (e) { console.error(e); } // the window is ready at once, the checks go on behind it
  if (first && T) call('set_lang', { lang: LANG }).catch((e) => console.error(e));
  if (T) await forceUpdate();
  bootSay('boot_code');
  let ok = true;
  try { ok = await within(15000, call('key_ok')); } catch (e) { /* offline: installed mods and the saved catalog still work */ }
  if (!ok) await askKey();
  if (first) await firstSetup();
  boot = null;
  render();
  if (!wiz) checkUpdates(false);
  setTimeout(() => flagships().forEach((f) => warm(`shots/${f.id}-bg.webp`)), 1500); // backgrounds of the home screen, when the start is over
  checkLauncher().then(() => { if (!busy) render(); });
  setInterval(() => { checkUpdates(false); checkLauncher().then(() => { if (!busy) render(); }); }, 30 * 60 * 1000);
}

start().catch((e) => {
  console.error(e);
  boot = { err: String((e && e.message) || e) };
  document.querySelectorAll('.wiz').forEach((x) => x.remove());
  document.querySelector('.win').insertAdjacentHTML('beforeend', renderBoot());
});

// ------------------------------------------------------------ demo data (browser preview only)
function demo(cmd, args) {
  const d = demo.data ||= {
    env: { dcs_path: 'E:\\Games\\DCS World', saved_games: 'C:\\Users\\pilot\\Saved Games\\DCS', dcs_found: true, sg_found: true, version: '2.9.34.31370', edition: '' },
    settings: { dcs_path: 'E:\\Games\\DCS World', saved_games: 'C:\\Users\\pilot\\Saved Games\\DCS', mods_base: 'D:\\Games', lang: 'ru', setup_done: !location.hash.includes('setup') },
    mods_dir: 'D:\\Games\\HyperWest Mods', catalog_error: '', launcher_version: '0.3.28', repo_url: 'https://github.com/HyperWestProd/hyperwest-mods',
    families: [['ipad', 'iPad', 'ipad', 'Планшет в кабине: карта, браузер, точки для бомб'], ['jdam', 'JDAM-ER', 'jdam', 'Планирующая GPS-бомба, цель задаётся на iPad'], ['nvg', 'ПНВ + солнцезащитные очки', 'nvg', 'Одни очки на день и на ночь'], ['map', 'Карта', 'map', 'Лёгкая карта вместо F10: монитор и VR, любой модуль'],
      ['lights', 'Гирлянда', 'fps', 'Новогодняя гирлянда на самолёт'], ['drone', 'Дроны', 'pylon', 'Shahed-238 под управлением ИИ для своих миссий']].map(([id, name, icon, desc]) => ({ id, name, icon, desc })),
    // the address says what the player has now: #none (no iPad), #old (iPad 6.0.2), #ready (iPad 7.5), #full (iPad 7.5 and JDAM-ER)
    mods: [['mig29-tablet', 'ipad', 'MiG-29', 'iPad для МиГ-29А', '7.5', { '#none': 'not_installed', '#ready': 'installed', '#full': 'installed' }[location.hash] || 'update', '6.0.2', 19.5, 'v7.5: на iPad появился настоящий браузер, вкладка Web: YouTube, TikTok, Google, любые сайты, избранное и клавиатура. Окно настройки браузера открывается и вне игры. Нажатия на экране стали точнее, страницы листаются колесом мыши. Новая страница Stores: своя точка для каждой GPS-бомбы, сброс по точке и зона сброса на карте. Шашки убраны.'],
      ['su27-tablet', 'ipad', 'Su-27', 'iPad для Су-27', '2.3', location.hash === '#none' ? 'not_installed' : 'installed', '2.3', 6, 'v2.3: все страницы нарисованы заново в стиле iPad, три темы.'],
      ['mig29-jdam', 'jdam', 'MiG-29', 'JDAM-ER для МиГ-29А', '1.0', location.hash === '#full' ? 'installed' : 'not_installed', '1.0', 35.4, 'v1.0: первая версия. Бомба JDAM-ER с раскрытием крыльев и зарядом как у Mk-84, подвеска на P1-P4, цель и сброс через iPad.'],
      ['litemap', 'map', 'ALL', 'LiteMap (PvE)', '0.45', 'installed', '0.45', 4.1, 'LiteMap 0.45, сборка PvE.'],
      ['mig29-nvg', 'nvg', 'MiG-29', 'ПНВ + солнцезащитные очки для МиГ-29А', '1.0', 'update', '0.12', 1, 'v1.0: очки ПНВ и солнцезащитные очки теперь один мод. Новая кнопка RShift+O: солнцезащитные очки без ночного видения. Если очки уже надеты, лётчик касается оправы, и линзы загораются. После выключения ПНВ очки остаются на лице. Старую версию удалять не нужно. Если ПНВ был на джойстике, назначь его один раз заново.'],
      ['mig29-lights', 'lights', 'MiG-29', 'Новогодняя гирлянда для МиГ-29А', '0.6', 'installed', '0.6', 2.7, 'Гирлянда работает вместе с очками, ставить можно в любом порядке.'],
      ['su27-lights', 'lights', 'Su-27', 'Новогодняя гирлянда для Су-27', '0.4', 'not_installed', '', 3, 'v0.4: первая пробная версия (ALPHA TEST), 333 лампочки.'],
      ['shahed-238-ai', 'drone', 'ALL', 'Shahed-238 (дрон ИИ)', '0.9.8', 'not_installed', '', 9, 'v0.9.8: дрон для своих миссий.']].map(([id, family, module, title, version, status, had, mb, changelog]) => ({
      id, family, module, title, version, status, changelog, stage: module === 'Su-27' ? 'alpha' : '', module_name: { ALL: 'Любой модуль', 'MiG-29': 'МиГ-29А', 'Su-27': 'Су-27 (Flaming Cliffs)' }[module] || module, touches_dcs: module !== 'ALL', author: family === 'drone' ? 'HyperWest Mods, 3D: TPG' : '',
      needs: id === 'mig29-jdam' ? { id: 'mig29-tablet', min: '6.8' } : null, web: id === 'mig29-tablet', web_ready: id === 'mig29-tablet' && status === 'installed', can_purge: id === 'mig29-tablet' && status === 'installed', guide: '',
      installed_version: status === 'not_installed' ? '' : status === 'installed' ? version : had, installed_dcs_version: '2.9.34.31370', package_dir: '', source_url: '', download_size: mb * 1048576 })),
    patch: { changed: false, from: '', to: '2.9.34.31370', broken: 0 },
  };
  if (cmd === 'key_ok') return Promise.resolve(!location.hash.includes('key'));
  if (cmd === 'access_info') return Promise.resolve({ video: location.hash.includes('novideo') ? '' : 'https://youtu.be/xxxxxxxxxxx', had_key: location.hash.includes('changed') });
  if (cmd === 'key_set') return Promise.resolve(args.key.trim().toUpperCase() === 'DEMO');
  if (cmd === 'stats') return Promise.resolve({ launcher: 128, mods: { 'mig29-tablet': 28, litemap: 31, 'mig29-nvg': 19, 'mig29-lights': 19, 'shahed-238-ai': 7 } });
  if (cmd === 'setup_defaults') return Promise.resolve({ ...d.settings, mods_base: 'C:\\Users\\pilot\\Documents' });
  if (cmd === 'check_paths') return Promise.resolve({ dcs_ok: true, dcs_version: '2.9.34.31370', sg_ok: true, mods_ok: true, mods_dir: (args.settings.mods_base || '') + '\\HyperWest Mods' });
  if (cmd === 'launcher_update_info') return Promise.resolve({ current: '0.3.28', latest: '0.3.29', available: location.hash.includes('lu'), notes: 'Новые языки', error: '' });
  if (cmd === 'cleanup_info') {
    const z = demo.cleaned ||= new Set(), n = (id, b) => (z.has(id) ? 0 : b);
    return Promise.resolve({ running: location.hash.includes('running'), items: [['shaders', 17e6], ['dxcache', 13e8], ['amdcache', 6e8], ['d3dcache', 549e6], ['temp', 34e7], ['logs', 22e6], ['tracks', 19e8]].map(([id, b]) => ({ id, found: id !== (location.hash.includes('amd') ? 'dxcache' : 'amdcache'), size: n(id, b) })), tracks: [[7, n('tracks', 9e8)], [30, 0], [0, n('tracks', 19e8)]] });
  }
  if (cmd === 'cleanup_run') {
    return demo('cleanup_info').then((i) => { const sum = (f) => i.items.filter((x) => args.ids.includes(x.id) && f(x)).reduce((a, x) => a + x.size, 0);
      const r = { freed: sum((x) => x.id !== 'tracks'), binned: args.ids.includes('tracks') ? 9e8 : 0, skipped: 0, no_bin: false }; args.ids.forEach((x) => demo.cleaned.add(x)); return r; });
  }
  if (cmd === 'run_action') return (async () => {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms)), gone = args.action === 'uninstall', m = d.mods.find((x) => x.id === args.modId);
    if (!gone && !needOk(m)) throw tr('ch_first', m.needs.min); // the program itself refuses too, not only the button
    if (!gone) for (let k = 0; k <= 100; k += 20) { onStage(m.id, k); await wait(60); }
    for (const x of ['copy', gone ? 'remove' : 'install', 'check']) { onStage(m.id, x); await wait(300); }
    if (location.hash.includes('fail') && m.module === 'Su-27') { onStage(m.id, 'back'); await wait(400); throw 'Мод не прошёл проверку после установки. Всё возвращено как было.'; }
    m.status = gone ? 'not_installed' : 'installed'; m.installed_version = gone ? '' : m.version; if (m.web) m.web_ready = m.can_purge = !gone;
    return d;
  })();
  return Promise.resolve(d);
}
