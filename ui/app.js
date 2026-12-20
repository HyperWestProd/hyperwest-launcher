// HyperWest launcher UI. Talks to the Rust side through window.__TAURI__.
const T = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

let ov = null;            // overview from Rust
let page = { name: 'home' };
let busy = null;          // mod id (or 'all') being worked on
let lu = null;            // launcher update info
let luBusy = null;        // null or download percent

// ------------------------------------------------------------ backend
async function call(cmd, args) {
  if (T) return T.core.invoke(cmd, args);
  return demo(cmd, args); // opened in a normal browser: demo data
}

// ------------------------------------------------------------ helpers
const ST = {
  installed: ['ok', '● Установлен'],
  update: ['up', '● Обновление'],
  broken: ['bad', '● Слетел'],
  not_installed: ['no', 'Не установлен'],
  no_module: ['no', 'Нет модуля'],
  no_download: ['no', 'Нет связи'],
  locked: ['no', 'Скоро'],
};
const pill = (s) => `<span class="pill ${ST[s][0]}">${ST[s][1]}</span>`;
const fam = (id) => ov.families.find((f) => f.id === id);
const famOpen = (f) => modsOf(f.id).some((m) => m.status !== 'locked');
const families = () => [...ov.families.filter(famOpen), ...ov.families.filter((f) => !famOpen(f))];
const modsOf = (fid) => ov.mods.filter((m) => m.family === fid);
const iconKey = (f) => (I[f.icon] ? f.icon : 'ipad');
const tile = (f, size = 26) => `<div class="tile" style="background:${G[iconKey(f)]}">${I[iconKey(f)]('#fff', size)}</div>`;
const spinner = '<span class="spin"></span>';

function famState(fid) {
  const ms = modsOf(fid);
  const inst = ms.filter((m) => m.status === 'installed' || m.status === 'update');
  const upd = ms.filter((m) => m.status === 'update');
  const broken = ms.filter((m) => m.status === 'broken');
  const can = ms.filter((m) => m.status === 'not_installed');
  return { ms, inst, upd, broken, can };
}

function toast(text, bad) {
  const t = $('toast');
  t.textContent = text;
  t.className = 'toast show' + (bad ? ' bad' : '');
  clearTimeout(toast.h);
  toast.h = setTimeout(() => (t.className = 'toast'), 5000);
}

// ------------------------------------------------------------ actions
async function act(modIds, action) {
  if (busy) return;
  const ids = Array.isArray(modIds) ? modIds : [modIds];
  busy = ids.length > 1 ? 'all' : ids[0];
  openLog();
  render();
  let err = null;
  for (const id of ids) {
    try { ov = await call('run_action', { modId: id, action }); }
    catch (e) { err = String(e); appendLog('ОШИБКА: ' + err); break; }
  }
  busy = null;
  render();
  toast(err ? err : action === 'uninstall' ? 'Мод удалён.' : 'Готово. Можно запускать DCS.', !!err);
}

async function reinstallAll() {
  if (busy) return;
  busy = 'all';
  openLog();
  render();
  let err = null;
  try { ov = await call('reinstall_all'); } catch (e) { err = String(e); }
  if (err) ov = await call('get_overview');
  busy = null;
  render();
  toast(err ? err : 'Все моды переустановлены.', !!err);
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
  T.event.listen('progress', (e) => {
    const l = $('log');
    const line = `Скачивание: ${e.payload.pct}%`;
    const lines = l.textContent.split('\n');
    if (lines.length > 1 && lines[lines.length - 2].startsWith('Скачивание: ')) lines[lines.length - 2] = line;
    else lines.splice(lines.length - 1, 0, line);
    l.textContent = lines.join('\n');
    l.scrollTop = l.scrollHeight;
  });
}

// ------------------------------------------------------------ layout
function renderTop() {
  const e = ov.env;
  const chip = $('dcsChip');
  let color = 'var(--ok)', text;
  if (!e.dcs_found) { color = 'var(--bad)'; text = 'DCS не найден'; }
  else {
    text = `DCS ${e.version || '?'} · ${e.edition}`;
    if (ov.patch.changed) { color = 'var(--warn)'; text += ' · новый патч'; }
  }
  chip.innerHTML = `<div class="dot" style="background:${color}"></div><span>${esc(text)}</span>`;
}

function renderSide() {
  const brokenN = ov.mods.filter((m) => m.status === 'broken').length;
  const updN = ov.mods.filter((m) => m.status === 'update').length;
  const nav = (name, icon, label, extra = '') =>
    `<button class="nav ${page.name === name ? 'on' : ''}" data-go="${name}">${I[icon](page.name === name ? '#EEF2F8' : '#8C97A8')}${label}${extra}</button>`;
  $('side').innerHTML =
    nav('home', 'home', 'Главная') +
    nav('mymods', 'box', 'Мои моды', brokenN ? `<span class="b">${brokenN}</span>` : '') +
    nav('updates', 'upd', 'Обновления', updN ? `<span class="b" style="background:var(--acc)">${updN}</span>` : '') +
    nav('modules', 'heli', 'Модули DCS') +
    `<div class="sh">Моды</div>` +
    families().map((f) => `<button class="mini ${page.name === 'family' && page.id === f.id ? 'on' : ''}" data-fam="${esc(f.id)}"><div class="mi" style="background:${G[iconKey(f)]};${famOpen(f) ? '' : 'opacity:.4'}">${I[iconKey(f)]('#fff', 15)}</div>${esc(f.name)}</button>`).join('') +
    `<div class="foot">${nav('settings', 'gear', 'Настройки')}Лаунчер ${esc(ov.launcher_version)}${lu && lu.available ? `<br><button class="btn s p" style="margin-top:8px;width:100%;justify-content:center" data-lupdate ${luBusy !== null ? 'disabled' : ''}>${luBusy !== null ? spinner + ' ' + luBusy + '%' : 'Обновить лаунчер до ' + esc(lu.latest)}</button>` : ' · актуальный'}</div>`;
}

function launcherBanner() {
  if (!lu || !lu.available) return '';
  return `<div class="alert info"><div class="ai" style="background:rgba(96,165,250,.18)">${I.upd('#60A5FA', 22)}</div><div><div class="t">Вышла новая версия лаунчера ${esc(lu.latest)}</div><div class="d">${lu.notes ? 'Что нового: ' + esc(lu.notes) + '. ' : ''}Сейчас у тебя ${esc(lu.current)}, лаунчер перезапустится сам.</div></div><div class="sp"></div>
    <button class="btn p" data-lupdate ${luBusy !== null || busy ? 'disabled' : ''}>${luBusy !== null ? spinner + ' ' + luBusy + '%' : I.dl('#1C0B00') + 'Обновить лаунчер'}</button></div>`;
}

function patchBanner() {
  const p = ov.patch;
  if (!ov.env.dcs_found) {
    return `<div class="alert"><div class="ai">${I.warn('#F87171')}</div><div><div class="t">DCS не найден</div><div class="d">Укажи папку DCS World в настройках, и лаунчер увидит твои моды.</div></div><div class="sp"></div><button class="btn p" data-go="settings">Открыть настройки</button></div>`;
  }
  let off = '';
  if (ov.catalog_error) {
    off = `<div class="alert info"><div class="ai" style="background:rgba(96,165,250,.18)">${I.upd('#60A5FA', 22)}</div><div><div class="t">Не удалось проверить обновления</div><div class="d">${esc(ov.catalog_error)}</div></div><div class="sp"></div><button class="btn" data-check>Повторить</button></div>`;
  }
  if (!p.changed && !p.broken) return off;
  const title = p.changed ? `Вышел патч DCS ${esc(p.to)}${p.broken ? ' — часть модов слетела' : ''}` : 'Часть модов слетела';
  const desc = (p.changed ? `Моды ставились на ${esc(p.from)}. ` : 'Похоже, DCS обновился или прошла проверка файлов (Repair). ') +
    'Переустановка поставит все твои моды заново, с биндами.';
  const b = busy === 'all';
  return `<div class="alert"><div class="ai">${I.warn('#F87171')}</div><div><div class="t">${title}</div><div class="d">${desc}</div></div><div class="sp"></div>
    <button class="btn p" data-reinstall ${busy ? 'disabled' : ''}>${b ? spinner : I.upd('#1C0B00')}Переустановить всё</button></div>` + off;
}

function familyCard(f) {
  const s = famState(f.id);
  let st, btn;
  const ids = (arr) => esc(arr.map((m) => m.id).join(','));
  const isBusy = s.ms.some((m) => m.id === busy) || busy === 'all';
  if (s.ms.every((m) => m.status === 'locked')) { st = pill('locked'); btn = `<button class="btn s" disabled>Скоро</button>`; }
  else if (s.broken.length) { st = pill('broken'); btn = `<button class="btn s" data-act="install" data-ids="${ids(s.broken)}" ${busy ? 'disabled' : ''}>${isBusy ? spinner : ''}Починить</button>`; }
  else if (s.upd.length) { st = pill('update'); btn = `<button class="btn s p" data-act="install" data-ids="${ids(s.upd)}" ${busy ? 'disabled' : ''}>${isBusy ? spinner : ''}Обновить</button>`; }
  else if (s.inst.length) { st = pill('installed'); btn = `<button class="btn s" data-fam="${esc(f.id)}">Открыть</button>`; }
  else if (s.can.length) { st = pill('not_installed'); btn = `<button class="btn s p" data-act="install" data-ids="${ids(s.can)}" ${busy ? 'disabled' : ''}>${isBusy ? spinner : I.dl('#1C0B00')}Установить</button>`; }
  else { st = pill(s.ms.every((m) => m.status === 'no_module') ? 'no_module' : 'no_download'); btn = `<button class="btn s" data-fam="${esc(f.id)}">Открыть</button>`; }
  const chips = s.ms.map((m) => `<span class="mc" style="${m.status === 'no_module' ? 'opacity:.45' : ''}">${esc(m.module === 'ALL' ? 'все модули' : m.module)}</span>`).join('');
  const ver = s.ms.length === 1 ? (s.ms[0].status === 'update' ? `${esc(s.ms[0].installed_version)} → ${esc(s.ms[0].version)}` : 'v' + esc(s.ms[0].version)) : `${s.inst.length} из ${s.ms.filter((m) => m.status !== 'no_module').length}`;
  return `<div class="card" data-fam="${esc(f.id)}" style="${famOpen(f) ? '' : 'opacity:.5'}"><div class="glow" style="background:${G[iconKey(f)]}"></div>
    <div class="top">${tile(f)}<div><div class="nm">${esc(f.name)}</div><div class="ds">${esc(f.desc)}</div></div></div>
    <div class="mods">${chips}</div>
    <div class="bot"><div class="row">${st}<span class="ver">${ver}</span></div>${btn}</div></div>`;
}

function pageHome() {
  const inst = ov.mods.filter((m) => ['installed', 'broken', 'update'].includes(m.status)).length;
  const avail = ov.mods.filter((m) => m.status !== 'locked').length;
  return `<h1>Привет, пилот</h1><div class="sub">${avail} ${avail === 1 ? 'мод доступен' : 'модов доступно'} · ${inst} установлено</div>
    ${launcherBanner()}
    ${patchBanner()}
    <div class="sec"><h2>Моды</h2></div>
    <div class="grid">${families().map(familyCard).join('')}</div>`;
}

function modRow(m) {
  const dim = m.status === 'no_module' || m.status === 'no_download' || m.status === 'locked';
  const sub = {
    installed: `Установлен v${esc(m.installed_version || m.version)}${m.installed_dcs_version ? ' · на DCS ' + esc(m.installed_dcs_version) : ''}`,
    update: `Установлен ${esc(m.installed_version)} · есть ${esc(m.version)}`,
    broken: 'Файлы мода в DCS сброшены (патч или Repair). Нужна переустановка.',
    not_installed: `Модуль найден в DCS${m.download_size ? ' · ' + (m.download_size / 1048576).toFixed(1) + ' МБ' : ''}`,
    no_module: 'Модуля нет в твоём DCS',
    no_download: 'Не удалось получить список модов с GitHub. Проверь интернет.',
    locked: 'Скоро будет доступен в лаунчере',
  }[m.status];
  const b = busy === m.id || busy === 'all';
  const dis = busy ? 'disabled' : '';
  let actions = '';
  if (m.status === 'installed') actions = `<button class="btn s g" data-act="install" data-ids="${esc(m.id)}" ${dis}>${b ? spinner : ''}Переустановить</button><button class="btn s g danger" data-act="uninstall" data-ids="${esc(m.id)}" ${dis}>Удалить</button>`;
  else if (m.status === 'update') actions = `<button class="btn s p" data-act="install" data-ids="${esc(m.id)}" ${dis}>${b ? spinner : ''}Обновить</button><button class="btn s g danger" data-act="uninstall" data-ids="${esc(m.id)}" ${dis}>Удалить</button>`;
  else if (m.status === 'broken') actions = `<button class="btn s p" data-act="install" data-ids="${esc(m.id)}" ${dis}>${b ? spinner : ''}Починить</button><button class="btn s g danger" data-act="uninstall" data-ids="${esc(m.id)}" ${dis}>Удалить</button>`;
  else if (m.status === 'not_installed') actions = `<button class="btn s p" data-act="install" data-ids="${esc(m.id)}" ${dis}>${b ? spinner : I.dl('#1C0B00')}Установить</button>`;
  return `<div class="mrow ${dim ? 'dim' : ''}"><div class="heli">${I.bigheli(dim ? '#5B6678' : '#AAB4C3')}</div>
    <div><div class="n">${esc(m.module === 'ALL' ? m.title : m.module_name)}</div><div class="sb">${sub}</div></div>
    <div class="r">${pill(m.status)}${actions}</div></div>`;
}

function pageFamily(fid) {
  const f = fam(fid);
  if (!f) return pageHome();
  const s = famState(fid);
  const todo = [...s.broken, ...s.can];
  const touches = s.ms.some((m) => m.touches_dcs);
  const vers = [...new Set(s.ms.map((m) => m.version))].join(', ');
  return `<div class="crumb"><a data-go="home">Моды</a> / <b>${esc(f.name)}</b></div>
    <div class="hero">${tile(f, 48)}
      <div style="flex:1"><h1>${esc(f.name)}</h1><div class="sub" style="font-size:15px">${esc(f.desc)}</div>
      <div class="meta"><span>Версия ${esc(vers)}</span><span>${touches ? 'Меняет файлы DCS' : 'Меняет только Saved Games'}</span></div></div>
      ${todo.length ? `<button class="btn p" style="height:46px" data-act="install" data-ids="${esc(todo.map((m) => m.id).join(','))}" ${busy ? 'disabled' : ''}>${I.dl('#1C0B00')}Установить для всех модулей (${todo.length})</button>` : ''}
    </div>
    <div class="cols"><div class="list">${s.ms.map(modRow).join('')}</div>
      <div><div class="panel">
        <div class="kv">Автор<b>HyperWest Mods</b></div>
        <div class="kv">Онлайн-серверы<b style="color:${touches ? 'var(--warn)' : 'var(--ok)'}">${touches ? 'может не пройти IC' : 'IC чистый'}</b></div>
        ${s.ms.filter((m) => m.package_dir).map((m) => `<div class="kv">${esc(m.title)}<b><a style="cursor:pointer;color:var(--mut)" data-open="${esc(m.package_dir)}">файлы мода</a></b></div>`).join('')}
      </div></div>
    </div>`;
}

function pageMyMods() {
  const ms = ov.mods.filter((m) => ['installed', 'broken', 'update'].includes(m.status));
  return `<h1>Мои моды</h1><div class="sub">${ms.length ? 'Что сейчас стоит в твоём DCS' : 'Пока ничего не установлено'}</div>
    ${patchBanner()}
    <div class="list" style="margin-top:22px">${ms.map((m) => modRow(m).replace('<div class="n">' + esc(m.module === 'ALL' ? m.title : m.module_name), '<div class="n">' + esc(m.title))).join('')}</div>`;
}

function pageUpdates() {
  const ms = ov.mods.filter((m) => m.status === 'update');
  return `<h1>Обновления</h1><div class="sub">${ms.length ? 'Для этих модов вышла новая версия' : 'Все установленные моды последней версии'}</div>
    <div style="margin-top:18px;display:flex;gap:10px">
      <button class="btn" data-check ${busy ? 'disabled' : ''}>${I.upd('#EEF2F8')}Проверить обновления</button>
      ${ms.length ? `<button class="btn p" data-act="install" data-ids="${esc(ms.map((m) => m.id).join(','))}" ${busy ? 'disabled' : ''}>Обновить всё (${ms.length})</button>` : ''}
    </div>
    <div class="list" style="margin-top:22px">${ms.map((m) => modRow(m).replace('<div class="n">' + esc(m.module === 'ALL' ? m.title : m.module_name), '<div class="n">' + esc(m.title))).join('')}</div>`;
}

function pageModules() {
  const mods = {};
  ov.mods.forEach((m) => { if (m.module !== 'ALL') (mods[m.module] ||= { name: m.module_name, found: m.status !== 'no_module', list: [] }).list.push(m); });
  return `<h1>Модули DCS</h1><div class="sub">Для каких вертолётов есть моды и что у тебя установлено</div>
    <div class="list" style="margin-top:22px">${Object.values(mods).map((x) => `<div class="mrow ${x.found ? '' : 'dim'}"><div class="heli">${I.bigheli('#AAB4C3')}</div>
      <div><div class="n">${esc(x.name)}</div><div class="sb">${x.found ? 'Найден в DCS' : 'Нет в твоём DCS'} · модов: ${x.list.length}</div></div>
      <div class="r">${x.list.map((m) => `<span class="mc">${esc(m.title)}</span>`).join('')}</div></div>`).join('')}</div>`;
}

function pageSettings() {
  const s = ov.settings, e = ov.env;
  const field = (key, label, val, auto, ok, okText, badText) => `<div class="field"><label>${label}</label>
    <div class="in"><input id="f_${key}" value="${esc(val)}" placeholder="${esc(auto ? 'Авто: ' + auto : 'Не найдено')}"><button class="btn" data-browse="${key}">Обзор…</button></div>
    <div class="hint ${ok ? 'ok' : 'bad'}">${ok ? okText : badText}</div></div>`;
  return `<h1>Настройки</h1><div class="sub">Пустое поле = лаунчер ищет сам</div>
    <div class="form">
      ${field('dcs_path', 'Папка DCS World', s.dcs_path, e.dcs_path, e.dcs_found, `Найдено: ${esc(e.dcs_path)} · DCS ${esc(e.version)} · ${esc(e.edition)}`, 'DCS не найден, укажи папку вручную (там, где лежит папка bin)')}
      ${field('saved_games', 'Папка Saved Games\\DCS', s.saved_games, e.saved_games, e.sg_found, `Найдено: ${esc(e.saved_games)}`, 'Папка не найдена. Запусти DCS один раз или укажи её вручную')}
      <div><button class="btn p" data-save>Сохранить</button></div>
      <div class="field" style="margin-top:12px"><label>Версия лаунчера</label>
        <div class="in" style="align-items:center;gap:12px"><b>${esc(ov.launcher_version)}</b>
        <span class="hint ${lu && lu.available ? 'bad' : 'ok'}" style="margin:0">${lu ? (lu.error ? esc(lu.error) : lu.available ? 'есть новая ' + esc(lu.latest) : 'актуальная') : ''}</span>
        <span class="sp"></span>
        ${lu && lu.available ? `<button class="btn p" data-lupdate ${luBusy !== null ? 'disabled' : ''}>Обновить лаунчер</button>` : `<button class="btn" data-lcheck>Проверить</button>`}</div></div>
    </div>`;
}

function render() {
  if (!ov) return;
  renderTop();
  renderSide();
  const p = page.name;
  $('main').innerHTML = p === 'family' ? pageFamily(page.id) : p === 'settings' ? pageSettings() : p === 'mymods' ? pageMyMods() : p === 'modules' ? pageModules() : p === 'updates' ? pageUpdates() : pageHome();
}

// ------------------------------------------------------------ clicks
document.addEventListener('click', async (ev) => {
  const el = ev.target.closest('[data-act],[data-go],[data-fam],[data-reinstall],[data-save],[data-browse],[data-open],[data-check],[data-lupdate],[data-lcheck]');
  if (!el || el.disabled) return;
  ev.stopPropagation();
  if (el.dataset.act) return act(el.dataset.ids.split(','), el.dataset.act);
  if (el.hasAttribute('data-reinstall')) return reinstallAll();
  if (el.hasAttribute('data-check')) return checkUpdates(true);
  if (el.hasAttribute('data-lcheck')) { await checkLauncher(); render(); return toast(lu.error || (lu.available ? 'Есть новая версия ' + lu.latest : 'Лаунчер актуальный.'), !!lu.error); }
  if (el.hasAttribute('data-lupdate')) return updateLauncher();
  if (el.dataset.go) { page = { name: el.dataset.go }; return render(); }
  if (el.dataset.fam) { page = { name: 'family', id: el.dataset.fam }; return render(); }
  if (el.dataset.open) { return call('open_folder', { path: el.dataset.open }).catch((e) => toast(String(e), true)); }
  if (el.dataset.browse) {
    if (!T || !T.dialog) return;
    const dir = await T.dialog.open({ directory: true });
    if (dir) $('f_' + el.dataset.browse).value = dir;
    return;
  }
  if (el.hasAttribute('data-save')) {
    const settings = { dcs_path: $('f_dcs_path').value.trim(), saved_games: $('f_saved_games').value.trim() };
    try { ov = await call('save_settings', { settings }); render(); toast('Сохранено.'); } catch (e) { toast(String(e), true); }
  }
});

// ------------------------------------------------------------ start
async function checkLauncher() {
  if (!T) { lu = { current: '0.3.1', latest: '0.3.2', available: true, notes: '', error: '' }; return; }
  try { lu = await call('launcher_update_info'); } catch (e) { lu = { available: false, error: String(e) }; }
}

async function updateLauncher() {
  if (busy || luBusy !== null) return;
  luBusy = 0; render();
  try { await call('launcher_update_apply'); }
  catch (e) { luBusy = null; render(); toast(String(e), true); }
}
if (T) T.event.listen('launcher_progress', (e) => { luBusy = e.payload; render(); });

async function checkUpdates(loud) {
  try {
    const o = await call('check_updates');
    if (!busy) { ov = o; render(); }
    if (loud) {
      const n = ov.mods.filter((m) => m.status === 'update').length;
      toast(ov.catalog_error ? ov.catalog_error : n ? `Есть обновления: ${n}` : 'Все моды последней версии.', !!ov.catalog_error);
    }
  } catch (e) { if (loud) toast(String(e), true); }
}

(async () => {
  try { ov = await call('get_overview'); render(); }
  catch (e) { $('main').innerHTML = `<h1>Ошибка</h1><div class="sub">${esc(e)}</div>`; return; }
  checkUpdates(false);
  checkLauncher().then(render);
  setInterval(() => { checkUpdates(false); checkLauncher().then(() => { if (!busy) render(); }); }, 30 * 60 * 1000);
})();

// ------------------------------------------------------------ demo data (browser preview only)
function demo(cmd) {
  const d = demo.data ||= {
    env: { dcs_path: 'E:\\Games\\DCS World', saved_games: 'C:\\Users\\pilot\\Saved Games\\DCS', dcs_found: true, sg_found: true, version: '2.9.22.1234', edition: 'Steam' },
    settings: { dcs_path: '', saved_games: '' }, catalog_error: '', launcher_version: '0.2.0',
    families: [
      { id: 'ipad', name: 'iPad', icon: 'ipad', desc: 'Планшет в кабине: оружие, карта, чек-листы' },
      { id: 'map', name: 'Карта', icon: 'map', desc: 'Лёгкая карта вместо F10, монитор и VR' },
      { id: 'hover', name: 'Hover', icon: 'hover', desc: 'Помощник висения' },
      { id: 'pylons', name: 'Подвесы', icon: 'pylon', desc: 'Новые варианты подвески: 3×M260' },
      { id: 'fps', name: 'FPS кабины', icon: 'fps', desc: 'Облегчённая кабина: больше кадров в VR' },
      { id: 'fonts', name: 'Шрифты', icon: 'fonts', desc: 'Тонкие шрифты на экранах и в IHADSS' }],
    mods: [
      ['oh58d-tablet', 'ipad', 'OH-58D', 'OH-58D Kiowa Warrior', 'iPad для OH-58D', '14', 'update', true],
      ['ah64d-tablet', 'ipad', 'AH-64D', 'AH-64D Apache', 'iPad для AH-64D', '19', 'no_module', true],
      ['mi24-tablet', 'ipad', 'Mi-24P', 'Mi-24P Hind', 'iPad + HUD для Mi-24P', '3.4', 'not_installed', true],
      ['litemap', 'map', 'ALL', 'Любой модуль', 'LiteMap (PvE)', '0.45', 'installed', false],
      ['hover-oh58', 'hover', 'OH-58D', 'OH-58D Kiowa Warrior', 'Hover OH-58', '1.0', 'installed', false],
      ['oh58d-rockets', 'pylons', 'OH-58D', 'OH-58D Kiowa Warrior', '3×M260 для OH-58D', '1.0', 'not_installed', true],
      ['oh58d-fps', 'fps', 'OH-58D', 'OH-58D Kiowa Warrior', 'FPS-кабина OH-58D', '1.0', 'broken', true],
      ['ah64d-thinfonts', 'fonts', 'AH-64D', 'AH-64D Apache', 'Тонкие шрифты AH-64D', '1.0', 'no_module', true],
    ].map(([id, family, module, module_name, title, version, status0, touches_dcs]) => { const status = id === 'litemap' ? status0 : 'locked'; return { id, family, module, module_name, title, version, status, touches_dcs,
      installed_version: status === 'update' ? '13c' : status === 'installed' || status === 'broken' ? version : '', changelog: '', download_size: 1700000, installed_dcs_version: status === 'broken' ? '2.9.21' : status === 'installed' ? '2.9.22.1234' : '', package_dir: '' }; }),
    patch: { changed: true, from: '2.9.21', to: '2.9.22.1234', broken: 1 },
  };
  if (cmd === 'check_updates') return new Promise((r) => setTimeout(() => r(d), 300));
  if (cmd === 'run_action') return new Promise((r) => setTimeout(() => r(d), 800));
  return Promise.resolve(d);
}
