// The three folders of the launcher: found by itself, checked by what is inside, repaired with one button.
// What a folder is, is decided by the Rust side (paths.rs); here are the first screen, the folders in the settings and the message about wrong ones.
const KEYS3 = ['dcs_path', 'saved_games', 'mods_base'];
let found = { dcs_path: [], saved_games: [], mods_base: [] }; // every DCS and Saved Games on this PC: { path, edition, version, used }
let ovChk = null;       // the check of the saved folders: { bad, right }; the one of folders being chosen is wiz.chk
let popen = new Set();  // rows with the list open
let fixer = null;       // the message about wrong folders: { step: 'ask' | 'run' | 'done', steps, at, err, failed, left }
let carry = true;       // settings: take the installed mods to the new folder
let looking = false;    // "Check again" is running

const okDot = `<i class="pst ok">${tickIcon}</i>`, badDot = `<i class="pst ko">${crossIcon}</i>`;
const samePath = (a, b) => String(a).replace(/[\\/]+$/, '').toLowerCase() === String(b).replace(/[\\/]+$/, '').toLowerCase();
const chkNow = () => (wiz ? wiz.chk : ovChk) || { bad: wiz ? {} : ov.bad_paths || {}, right: {} };
const why = (k) => chkNow().bad[k] || '';
const badNow = () => KEYS3.filter(why);
const badSaved = () => KEYS3.filter((k) => (ov.bad_paths || {})[k]);
const instMods = () => ov.mods.filter(isInst);
const moving = (s) => ['dcs_path', 'saved_games'].some((k) => !samePath(s[k], ov.settings[k]));

const checkFolders = (s) => call('check_paths', { settings: s, found });
async function findFolders() { found = await call('find_paths'); }

function ago(sec) {
  if (!sec) return '';
  const d = new Date(sec * 1000), day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime(), n = Math.round((day(new Date()) - day(d)) / 864e5);
  return tr('pp_used', n <= 0 ? tr('pp_today') : n === 1 ? tr('pp_yest') : d.toLocaleDateString(LANG));
}
const optName = (k, f, some) => (k === 'dcs_path' ? `${f.edition || 'DCS'}${f.version ? ' ' + f.version : ''}` : some && k === 'saved_games' ? f.path.split(/[\\/]/).pop() : tr('pp_found'));

function pathRow(k, s) {
  const w = why(k), f = found[k], right = chkNow().right[k] || '', open = popen.has(k), some = f.length > 1, val = s[k];
  const own = val && !w && !f.some((x) => samePath(x.path, val)) ? [{ path: val, own: true }] : [];
  const opts = [...(w && !some ? [] : f), ...own];
  const list = open ? `<div class="popt">${opts.length ? `<div role="radiogroup" aria-label="${esc(tr('pn_' + k))}">${opts.map((x, i) => { const on = samePath(x.path, val), when = x.own ? '' : ago(x.used); return `<button role="radio" aria-checked="${on}" data-take="${k}" data-p="${esc(x.path)}"><i></i><span><b>${esc(x.own ? tr('pp_own') : optName(k, x, some))}${when ? `<em class="${i ? '' : 'top'}">${esc(when)}</em>` : ''}</b><small>${esc(x.path)}</small></span></button>`; }).join('')}</div>` : ''}
    <button class="oth" data-pickdir="${k}">${esc(tr('pp_other'))}</button></div>` : '';
  const first = k === 'saved_games' && w === 'none' && !right; // the game was never started
  const err = w ? `<div class="perr"><p>${esc(tr(first ? 'pb_never' : 'pb_' + w))}</p>${first ? `<ol>${tr('pp_steps').map((x) => `<li>${esc(x)}</li>`).join('')}</ol><button class="btn s p" data-again3 ${looking ? 'disabled' : ''}>${looking ? spinner : ''}${esc(tr('cl_recheck'))}</button>`
    : right ? `<small>${esc(tr('pp_right', right))}</small><button class="btn s p" data-take="${k}" data-p="${esc(right)}">${esc(tr('pp_set'))}</button>` : ''}</div>` : '';
  return `<section class="prow ${w ? 'ko' : ''}"><div class="ptop">${w ? badDot : okDot}<div class="ptx"><b>${esc(tr('pn_' + k))}</b><small>${esc(val || tr('pw_' + k))}</small></div>
    <button class="btn s g" data-popen="${k}" aria-expanded="${open}">${esc(tr(open ? 'pl_fold' : w && !right ? 'pp_self' : 'pp_change'))}</button></div>${err}${list}</section>`;
}
const pathRows = (s) => `<div class="prows">${KEYS3.map((k) => pathRow(k, s)).join('')}</div>`;

// ------------------------------------------------------------ first run
function renderFirst() {
  const s = wiz.s, bad = badNow();
  const own = KEYS3.some((k) => s[k] && !found[k].some((x) => samePath(x.path, s[k])));
  const never = bad.length === 1 && bad[0] === 'saved_games' && why('saved_games') === 'none' && !chkNow().right.saved_games;
  const t = !wiz.chk ? 'wait' : never ? 'never' : bad.length > 1 ? 'bads' : bad.length ? 'bad' : wiz.some ? 'some' : own ? 'own' : 'auto';
  return `<div class="wiz photo paths"><div class="wbox pbox"><div class="phead"><img src="logo.png" alt=""><div><h1>${esc(tr(`p1_${t}_t`))}</h1><p>${esc(tr(`p1_${t}_d`))}</p></div></div>
    ${wiz.chk ? pathRows(s) : ''}<div class="pgo"><button class="btn p l" data-begin ${!wiz.chk || bad.length || wiz.wait ? 'disabled' : ''}>${esc(tr('w_finish'))}</button></div>${support()}</div></div>`;
}

// A slow or failed search leaves the folders empty: the player can choose them.
async function firstSetup() {
  bootSay('boot_dcs');
  const look = findFolders(), w = { first: true, s: { ...ov.settings }, chk: null, some: false };
  const fill = async () => {
    KEYS3.forEach((k) => { if (!w.s[k] && found[k].length) w.s[k] = found[k][0].path; });
    w.some = ['dcs_path', 'saved_games'].some((k) => found[k].length > 1);
    popen = new Set(w.some ? ['dcs_path', 'saved_games'].filter((k) => found[k].length > 1) : []);
    w.chk = await checkFolders(w.s);
  };
  wiz = w;
  const late = look.then(fill);
  try { await within(20000, late); } catch (e) { console.error(e); w.chk = await within(10000, checkFolders(w.s)).catch(() => ({ bad: { dcs_path: 'nogame' }, right: {} })); }
  late.then(() => { if (wiz === w) render(); }, () => {}); // a late answer is still shown
}

// ------------------------------------------------------------ message about wrong folders
async function askFix() {
  try { await findFolders(); ovChk = await checkFolders(ov.settings); } catch (e) { console.error(e); }
  if (wiz || busy || !badSaved().length) return;
  fixer = { step: 'ask' };
  render();
}
const canFix = () => ovChk && badSaved().every((k) => ovChk.right[k]);
const stepName = (x) => (['files', 'remove', 'paths'].includes(x) ? tr('ps_' + x) : tr('ps_mod', byId(x) ? byId(x).title : x));

function renderFixer() {
  const box = (role, html) => `<div class="clask"><div class="wbox fixb" role="${role}" aria-modal="true">${html}</div></div>`;
  const f = fixer, s = ov.settings, bad = badSaved(), n = instMods().length, sg = bad.includes('saved_games') && n > 0;
  if (f.step === 'run') return box('dialog', `<h2>${esc(tr('pf_run'))}</h2><ul class="fsteps">${f.steps.map((x, i) => `<li class="${i < f.at ? 'ok' : i === f.at ? 'now' : ''}"><i>${i < f.at ? tickIcon : i === f.at ? spinner : ''}</i>${esc(stepName(x))}</li>`).join('')}</ul>`);
  if (f.step === 'done') {
    const ok = !f.failed.length && !f.left.length;
    return box('dialog', `<h2>${esc(tr(ok ? 'pf_ok_t' : 'pf_part_t'))}</h2><p class="fl">${esc([ok ? tr('pf_ok_d') : '', f.failed.length ? tr('pf_failed', f.failed.join(', ')) : '', f.left.length ? tr('pf_left', f.left.join(', ')) : ''].filter(Boolean).join(' '))}</p><div class="wnav"><span class="sp"></span><button class="btn p" data-fixclose>${esc(tr('pf_close'))}</button></div>`);
  }
  const fix = canFix(), move = n && ['dcs_path', 'saved_games'].some((k) => bad.includes(k));
  return box('alertdialog', `<div class="fhead"><i>${I.warn('#F87171')}</i><h2>${esc(tr(sg ? 'pf_sg_t' : 'pf_t'))}</h2></div>
    <p class="fl">${esc(tr(!fix ? 'pf_self' : sg ? 'pf_sg_d' : 'pf_d'))}</p>
    ${bad.map((k) => `<div class="fix1"><b>${esc(tr('pn_' + k))}</b><div class="was">${crossIcon}<span>${esc(s[k] || tr('pp_empty'))}</span></div>${ovChk && ovChk.right[k] ? `<div class="now">${tickIcon}<span>${esc(ovChk.right[k])}</span></div>` : ''}</div>`).join('')}
    ${fix && move ? `<p class="fn">${esc(tr('pf_note', n))}</p>` : ''}${f.err ? `<p class="ferr" role="alert">${esc(f.err)}</p>` : ''}
    <div class="wnav"><button class="btn g" data-fixlater>${esc(tr('pf_later'))}</button><span class="sp"></span><button class="btn ${fix ? '' : 'p'}" data-fixown>${esc(tr('pf_own'))}</button>${fix ? `<button class="btn p" data-fixgo>${esc(tr('pf_go'))}</button>` : ''}</div>`);
}

// Changes the folders and, with `take`, puts the installed mods into the new ones.
async function runMove(s, take) {
  if (busy) return;
  const from = fixer;
  busy = 'all';
  fixer = { step: 'run', steps: ['files'], at: 0 };
  render();
  try {
    const r = await call('move_paths', { settings: { ...s, lang: LANG, setup_done: true }, carry: take });
    ov = r.overview; wiz = null; popen.clear(); ovChk = null;
    fixer = from || take || r.failed.length || r.left.length ? { step: 'done', failed: r.failed, left: r.left } : null;
    if (!fixer) toast(tr('t_saved'));
  } catch (e) {
    const key = String(e) === KEY_REQUIRED;
    try { ov = await call('get_overview'); } catch (x) { console.error(x); }
    fixer = from && !key && badSaved().length ? { step: 'ask', err: String(e) } : null;
    if (!fixer && !key) toast(String(e), true);
    busy = null; render();
    return key ? keyThenRefresh() : undefined;
  }
  busy = null;
  render();
  if (page.name === 'settings') loadFolders();
  checkUpdates(false);
}
function onMoving(p) { if (fixer && fixer.step === 'run') { fixer = { step: 'run', ...p }; render(); } }

const pathBanner = () => (badSaved().length ? alertBox('', I.warn('#F87171'), esc(tr('pf_t')), esc(tr('pf_ban')), `<button class="btn p" data-fixopen ${busy ? 'disabled' : ''}>${esc(tr('pf_go'))}</button>`) : '');
// nothing is installed into a wrong folder
const pathsStop = () => { if (!badSaved().length) return false; askFix(); return true; };

// ------------------------------------------------------------ settings
async function loadFolders() {
  try { await findFolders(); const c = await checkFolders(ov.settings); ovChk = c; } catch (e) { console.error(e); }
  if (page.name === 'settings') render();
}

function settingsPaths() {
  const s = wiz ? wiz.s : ov.settings, bad = badNow(), diff = KEYS3.some((k) => !samePath(s[k], ov.settings[k])), n = instMods().length;
  return `<h3 class="pst3">${esc(tr('pp_folders'))}</h3>${pathRows(s)}${moving(s) && !bad.length && n ? `<label class="purge pcar"><input type="checkbox" data-carry ${carry ? 'checked' : ''}><span><b>${esc(tr('pp_carry', n))}</b><small>${esc(tr('pp_carry_d'))}</small></span></label>` : ''}
    ${diff ? `<div class="psave"><button class="btn p" data-psave ${bad.length || busy || !wiz.chk || wiz.wait ? 'disabled' : ''}>${esc(tr('b_save'))}</button><button class="btn g" data-pundo>${esc(tr('cl_cancel'))}</button></div>` : ''}`;
}

// a folder was chosen, on the first screen or in the settings
async function take(k, path) {
  if (!wiz) { wiz = { s: { ...ov.settings }, chk: ovChk || { bad: { ...ov.bad_paths }, right: {} } }; carry = true; }
  const w = wiz, n = w.n = (w.n || 0) + 1;
  w.s = { ...w.s, [k]: path }; w.wait = true;
  let c = null;
  try { c = await checkFolders(w.s); } catch (e) { toast(String(e), true); }
  if (wiz !== w || w.n !== n) return; // another one was chosen meanwhile
  if (c) w.chk = c;
  w.wait = !c;
  render();
}

document.addEventListener('change', (ev) => { if ('carry' in (ev.target.dataset || {})) { carry = ev.target.checked; render(); } });
document.addEventListener('click', async (ev) => {
  const el = ev.target.closest('[data-popen],[data-take],[data-pickdir],[data-again3],[data-begin],[data-fixgo],[data-fixlater],[data-fixown],[data-fixopen],[data-fixclose],[data-psave],[data-pundo]');
  if (!el || el.disabled) return;
  const d = el.dataset;
  if (d.popen) { if (!popen.delete(d.popen)) popen.add(d.popen); return render(); }
  if (d.take) return take(d.take, d.p);
  if (d.pickdir) {
    const cur = (wiz ? wiz.s : ov.settings)[d.pickdir], dir = await (T ? T.dialog.open({ directory: true, defaultPath: cur || undefined }) : demo.pick);
    return dir ? take(d.pickdir, dir) : undefined;
  }
  if ('again3' in d) {
    if (looking) return;
    looking = true; render();
    try { await findFolders(); } catch (e) { toast(String(e), true); }
    looking = false;
    const f = found.saved_games[0];
    if (f) return take('saved_games', f.path);
    render();
    return toast(tr('pp_still'), true);
  }
  if ('begin' in d) {
    if (busy) return;
    busy = 'setup';
    let err = '';
    try { ov = await call('save_settings', { settings: { ...wiz.s, lang: LANG, setup_done: true } }); wiz = null; popen.clear(); } catch (e) { err = String(e); }
    busy = null; render();
    toast(err || tr('p1_done'), !!err);
    return err ? undefined : checkUpdates(false);
  }
  if ('fixopen' in d) return askFix();
  if ('fixlater' in d || 'fixclose' in d) { fixer = null; return render(); }
  if ('fixown' in d) { fixer = null; wiz = null; openG = ''; page = { name: 'settings' }; popen = new Set(badSaved()); loadStats(); return render(); }
  if ('fixgo' in d) { const s = { ...ov.settings }; badSaved().forEach((k) => { s[k] = ovChk.right[k]; }); return runMove(s, true); }
  if ('pundo' in d) { wiz = null; popen.clear(); return render(); }
  if ('psave' in d) return runMove(wiz.s, carry && moving(wiz.s) && instMods().length > 0);
});

// ------------------------------------------------------------ demo data (browser preview only)
// The folders in the preview. The address: #setup (first run), with -many (several DCS), -never (DCS was not started yet), -nogame; #wrong (wrong folders saved before)
const demoPaths = (() => {
  const H = 'C:\\Users\\pilot\\', G = 'E:\\Games\\DCS World', SG = H + 'Saved Games\\DCS', on = (x) => location.hash.includes(x), now = Date.now() / 1000;
  const f = (path, used = 0, edition = '', version = '') => ({ path, used, edition, version }), is = (p, root) => (p + '\\').toLowerCase().startsWith(root.toLowerCase() + '\\');
  const games = [G, 'D:\\SteamLibrary\\steamapps\\common\\DCSWorld'], sgs = [SG, H + 'Saved Games\\DCS.openbeta', 'F:\\Saved Games\\DCS'];
  let tries = 0;
  const list = () => ({
    dcs_path: on('nogame') ? [] : on('many') ? [f(games[1], now, 'Steam', '2.9.34.31370'), f(G, now - 4e6, 'Standalone', '2.9.31.1')] : [f(G, now, 'Standalone', '2.9.34.31370')],
    saved_games: on('never') && tries < 2 ? [] : on('many') ? [f(SG, now), f(sgs[1], now - 4e6)] : [f(SG, now)], mods_base: [f(H + 'Documents')],
  });
  const bad = (s) => ({
    dcs_path: !s.dcs_path ? 'nogame' : games.some((g) => samePath(g, s.dcs_path)) ? '' : 'nodcs',
    saved_games: !s.saved_games ? 'none' : sgs.some((g) => samePath(g, s.saved_games)) ? '' : sgs.some((g) => is(s.saved_games, g)) ? 'deep' : games.some((g) => is(s.saved_games, g)) ? 'game' : sgs.some((g) => is(g, s.saved_games)) ? 'parent' : 'other',
    mods_base: !s.mods_base ? 'nodir' : sgs.some((g) => is(s.mods_base, g)) ? 'insg' : games.some((g) => is(s.mods_base, g)) ? 'ingame' : '',
  });
  return {
    init(d) {
      if (on('setup')) d.settings = { ...d.settings, dcs_path: '', saved_games: '', mods_base: '' };
      if (on('wrong')) d.settings = { ...d.settings, saved_games: G + '\\Mods', mods_base: SG + '\\Mods' };
      if (on('lost')) d.settings = { ...d.settings, saved_games: H + 'Desktop' };
      d.bad_paths = bad(d.settings);
    },
    find_paths: () => { tries++; return Promise.resolve(on('lost') ? { ...list(), saved_games: [] } : list()); },
    check_paths: (d, { settings: s, found: x }) => { const b = bad(s); return Promise.resolve({ bad: b, right: Object.fromEntries(KEYS3.map((k) => [k, b[k] && x[k][0] ? x[k][0].path : ''])) }); },
    save_settings: (d, { settings }) => { d.settings = settings; d.bad_paths = bad(settings); return Promise.resolve(d); },
    move_paths: async (d, { settings, carry: c }) => {
      if (on('running')) throw 'DCS запущен. Закрой DCS полностью и повтори.';
      const ids = c ? instMods().map((m) => m.id) : [], steps = ['files', ...(ids.length ? ['remove'] : []), 'paths', ...ids];
      for (let at = 0; at < steps.length; at++) { onMoving({ steps, at }); await new Promise((r) => setTimeout(r, 250)); }
      return { overview: await demoPaths.save_settings(d, { settings }), failed: on('fail') ? ['LiteMap (PvE)'] : [], left: [] };
    },
  };
})();
