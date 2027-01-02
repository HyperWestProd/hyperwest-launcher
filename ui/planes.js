// One mod for many aircraft: the list with ticks on the mod page and the drop-down lists in "All mods", "My mods" and "Updates".
// Used by app.js and uses its helpers. A mod gets this list as soon as its family has more than one entry in the catalog.
let pick = new Set();   // ids of the ticked aircraft
let prog = null;        // while working: { id: 'wait' | 'copy' | 'install' | 'remove' | 'check' | 'back' | 'ok' | 'fail' | percent of the download }
let result = null;      // what the last run did: { text, bad }
let ask = null;         // ids in the "Remove?" window
let only = '';          // "All mods": show only this module
let openG = '';         // the mod whose list is open in "All mods", "My mods" or "Updates"

const HAVE = (m) => !['no_module', 'locked'].includes(m.status);
const LOST = (m) => isInst(m) && !needOk(m); // its iPad is gone or too old
const CAN = (m) => ['not_installed', 'update', 'broken'].includes(m.status) || LOST(m);
const REDO = (m) => ['update', 'broken'].includes(m.status) || LOST(m);
const byId = (id) => ov.mods.find((m) => m.id === id);
const allOf = (fid) => ov.mods.filter((m) => m.family === fid);
const planeName = (m) => m.module_name.replace(/ \(.*\)$| Fulcrum$/, '');
const planeNames = (ms) => ms.map(planeName).join(', ');
const mbOf = (m) => m.download_size / 1048576;
const mbText = (n) => (LANG === 'en' ? n.toFixed(1) : n.toFixed(1).replace('.', ','));

// which page of pages.js the open mod shows ('' = no photos for this aircraft yet)
const pageKey = (m) => (PAGES[m.family] && PAGES[m.family].mod === m.id ? m.family : Object.keys(PAGES).find((k) => PAGES[k].mod === m.id) || '');
const curMod = () => allOf(page.id).find((m) => m.id === view.mod) || allOf(page.id)[0];
const curKey = () => (allOf(page.id).length > 1 ? pageKey(curMod()) : page.id);
const firstMod = (fid) => { const ms = allOf(fid); const m = (only && ms.find((x) => x.module === only)) || ms.find(isInst) || ms[0]; return m ? m.id : ''; };
const redoSet = (fid) => new Set(allOf(fid).filter(REDO).map((m) => m.id));

const plates = (ms) => (ms.length <= 3 ? ms.map(plate).join('') : ms.slice(0, 2).map(plate).join('') + `<span class="mc more">${esc(tr('pl_more', ms.length - 2))}</span>`);
const whereShort = (fid) => { const ms = allOf(fid); return ms.length <= 2 ? planeNames(ms) : tr('pl_modules', ms.length); };
const sideCount = (f) => { const ms = allOf(f.id), n = ms.filter(isInst).length; return ms.length > 1 && n ? `<span class="cn">${n}</span>` : ''; };

// The open mod drops down in the menu: its aircraft, like folders.
const sidePlanes = (f) => (page.name === 'family' && page.id === f.id && allOf(f.id).length > 1
  ? `<div class="msubs" style="${tint(f)}">${allOf(f.id).map((m) => `<button class="${curMod().id === m.id ? 'on' : ''}" data-plane="${esc(m.id)}">${esc(planeName(m))}${isInst(m) ? `<i class="${REDO(m) ? 'up' : ''}"></i>` : ''}</button>`).join('')}</div>` : '');

// ------------------------------------------------------------ pictures of the lists
const tickIcon = '<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3.2 8.4l3.1 3.1 6.5-7"/></svg>';
const minusIcon = '<svg viewBox="0 0 16 16" width="14" height="14" stroke="#F87171" stroke-width="2.4" stroke-linecap="round"><path d="M3.5 8h9"/></svg>';
const crossIcon = '<svg viewBox="0 0 16 16" width="13" height="13" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>';
const binIcon = '<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="#F87171" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9.5 7V4.5h5V7M6.5 7l.8 12.5h9.4L17.5 7M10.2 11v5M13.8 11v5"/></svg>';
const chev = '<svg class="chev" viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>';

const okBox = `<i class="ok">${tickIcon}</i>`;
const tickBox = (on) => `<i class="${on ? 'on' : ''}">${on ? tickIcon : ''}</i>`;
const progBox = (p) => `<span class="bx">${p === 'wait' ? '' : p === 'ok' ? okBox : p === 'fail' ? `<i class="ko">${crossIcon}</i>` : spinner}</span>`;
const progText = (p) => (typeof p === 'number' ? tr('pr_load', p) : tr('pr_' + p));
const PCT = { wait: 0, copy: 45, install: 70, remove: 70, check: 95, back: 70, ok: 100, fail: 100 }; // the first part of the line is the download
const progLine = (p) => `<span class="pb ${p === 'fail' ? 'ko' : ''}"><i style="width:${typeof p === 'number' ? p * 0.4 : PCT[p]}%"></i></span>`;

// ------------------------------------------------------------ mod page and card: where to install
function planeRow(m) {
  const on = page.name === 'family' && curMod().id === m.id, p = prog && prog[m.id], can = CAN(m), t = pick.has(m.id);
  const box = p !== undefined && p !== null ? progBox(p)
    : m.status === 'installed' && !can ? `<span class="bx">${okBox}</span>`
      : can ? `<button class="bx" role="checkbox" aria-checked="${t}" data-pick="${esc(m.id)}" aria-label="${esc(planeName(m))}" ${busy ? 'disabled' : ''}>${tickBox(t)}</button>`
        : '<span class="bx"><i class="off"></i></span>';
  const sub = p !== undefined && p !== null ? progText(p) : LOST(m) ? tr('ch_lost')
    : { installed: tr('pl_has', m.installed_version || m.version), update: `${m.installed_version} → ${m.version}`, broken: tr('pl_broken'), not_installed: `v${m.version}${m.download_size ? ` · ${mbText(mbOf(m))} ${tr('cl_mb')}` : ''}${needOk(m) ? '' : ` · ${tr('nd_with')}`}`,
      no_module: tr('sub_no_module'), locked: tr('st_locked'), no_download: tr('st_no_download') }[m.status];
  const tools = on && !busy && isInst(m) ? `<span class="pa"><button data-again="${esc(m.id)}" title="${esc(tr('b_reinstall'))}" aria-label="${esc(tr('b_reinstall'))}">${I.upd('#DCE3ED', 16)}</button><button data-ask="${esc(m.id)}" title="${esc(tr('b_remove'))}" aria-label="${esc(tr('b_remove'))}">${binIcon}</button></span>` : '';
  return `<div class="pl ${on ? 'on' : ''} ${can || m.status === 'installed' ? '' : 'dim'} ${REDO(m) && !p ? 'upd' : ''}">${box}<button class="pn" data-plane="${esc(m.id)}"><b>${esc(planeName(m))}${m.stage === 'alpha' ? '<em>ALPHA</em>' : ''}</b><small>${esc(sub)}</small></button>${tools}${p !== undefined && p !== null ? progLine(p) : ''}</div>`;
}

function planesHtml(f) {
  if (allOf(f.id).length === 1 && allOf(f.id)[0].needs) return chainHtml(allOf(f.id)[0]);
  const ms = allOf(f.id), mine = ms.filter(HAVE), rest = ms.filter((m) => !HAVE(m)), free = mine.filter(CAN), sel = free.filter((m) => pick.has(m.id));
  const redo = sel.filter(REDO).length, nw = sel.length - redo, todo = withNeeds(sel.map((m) => m.id)), size = todo.reduce((a, id) => a + mbOf(byId(id)), 0);
  // the iPad that goes in first with a bomb is not in this list: it gets a line of its own while the work goes on
  const extra = prog ? Object.keys(prog).map(byId).filter((m) => m.family !== f.id) : [];
  const label = busy ? tr('pl_busy') : !sel.length ? tr(free.length ? 'pl_tick' : 'pl_all_in')
    : sel.length === 1 ? tr(nw ? 'pl_in1' : 'pl_up1', planeName(sel[0])) : nw && redo ? tr('pl_mix', nw, redo) : tr(nw ? 'pl_in' : 'pl_up', sel.length);
  const done = result && !busy ? `<div class="pres ${result.bad ? 'ko' : ''}">${result.bad ? crossIcon : tickIcon}<span><span class="kot">${esc(result.text)}</span>${result.bad ? reportBtn() : ''}</span></div>` : '';
  const hint = busy ? tr('pl_rest') : sel.length ? (size ? tr('pl_size', mbText(size)) : '') : result ? '' : free.length ? tr('pl_hint') : '';
  return `<div class="ph2"><span>${esc(tr('pl_where'))}</span>${free.length > 1 && !busy ? `<button data-pickall>${esc(tr(sel.length === free.length ? 'pl_none' : 'pl_all'))}</button>` : ''}</div>
    <div class="plist">${extra.map((m) => chainRow(m, '', '', '')).join('')}${mine.map(planeRow).join('')}${rest.length ? `${mine.length ? `<div class="psep">${esc(tr('pl_later'))}</div>` : ''}${rest.map(planeRow).join('')}` : ''}</div>${ms.some((m) => m.needs) ? `<p class="why">${esc(tr('nd_why'))}</p>` : ''}${page.name === 'family' ? webButton(curMod()) : ''}
    <div class="pfoot">${done}<button class="btn p" data-apply ${busy || !sel.length ? 'disabled' : ''}>${busy ? spinner : sel.length ? I.dl('#1C0B00') : ''}${esc(label)}</button>${hint ? `<small>${esc(hint)}</small>` : ''}</div>`;
}

function pageMulti(f) {
  const m = curMod(), key = curKey(), p = PAGES[key], n = p ? slides(key).length : 0;
  const stage = p ? slide1(key, view.shot) : `<div class="ph"><span class="noimg">${I[iconKey(f)]('#fff', 130)}<span class="soon">${esc(tr('pl_nophoto', planeName(m)))}</span></span></div>`;
  const tabs = famTabs({ ...f, key: key || 'none' }, [m]), tab = Math.min(view.tab, tabs.length - 1);
  const fact = (k, v) => `<span>${esc(k)}: <b>${v}</b></span>`;
  tabs[0][1] += `<div class="fx">${fact(tr('info_author'), esc(m.author || 'HyperWest Mods'))}${fact(tr('info_online'), `<i style="color:${m.touches_dcs ? 'var(--warn)' : 'var(--ok)'}">${esc(tr(m.touches_dcs ? 'ic_bad' : 'ic_ok'))}</i>`)}${p && p.fc ? fact('Flaming Cliffs', esc(FC[LANG] || FC.en)) : ''}</div>`;
  return `<div class="modpage" style="${tint(f)}"><div class="crumb"><a data-back>${I.left('#A3AEBF', 15)}${esc(tr(BACK[view.from]))}</a></div>
    <div class="mhead"><div class="gal"><div class="shot"><button class="full" ${p ? `data-big aria-label="${esc(tr('b_big'))}"` : 'tabindex="-1"'}>${stage}</button><span class="who">${plate(m)}${m.stage === 'alpha' ? alphaTag('m') : ''}</span>
      ${p ? `<button class="ar l" data-step="-1" aria-label="${esc(tr('b_prev'))}">${I.left('#fff')}</button><button class="ar r" data-step="1" aria-label="${esc(tr('b_next'))}">${I.right('#fff')}</button><span class="cnt">${view.shot + 1} / ${n}</span>` : ''}</div>
      <div class="thumbs">${p ? slides(key).map((x, i) => `<button class="${i === view.shot ? 'on' : ''}${x === 'video' ? ' tv' : ''}" data-shot="${i}" aria-label="${i + 1}"><img src="${slidePic(key, i, '-s')}" alt=""></button>`).join('') : ''}</div></div>
      <aside class="multi"><div class="ttl">${tile(f, '', 40)}<h1>${esc(famName(f))}</h1></div><div class="planes gbody">${planesHtml(f)}</div></aside></div>
    <div class="tabs" role="tablist">${tabs.map(([k], i) => `<button role="tab" aria-selected="${i === tab}" class="${i === tab ? 'on' : ''}" data-tab="${i}">${esc(tr(k))}</button>`).join('')}</div>
    <div class="guide" tabindex="0">${tabs[tab][1]}</div></div>`;
}

// A click on the name of an aircraft: its photos push the old ones out, the list stays where it is.
function showPlane(id) {
  if (curMod().id === id) return;
  const ids = allOf(page.id).map((m) => m.id), dir = ids.indexOf(id) > ids.indexOf(curMod().id) ? 1 : -1, main = $('main');
  const old = main.querySelector('.shot .ph:last-child'), top = main.querySelector('.plist').scrollTop;
  view.mod = id; view.shot = 0;
  render();
  main.querySelector('.plist').scrollTop = top;
  const nu = main.querySelector('.shot .ph');
  if (!old || !nu || calm.matches) return;
  nu.before(old);
  old.animate([{ transform: 'none' }, { transform: `translateX(${-100 * dir}%)` }], SLIDE).finished.then(() => { old.remove(); syncVideo(); }, () => {});
  nu.animate([{ transform: `translateX(${100 * dir}%)` }, { transform: 'none' }], SLIDE);
}

// The button and the state on the home screen and on a card, for a mod with several aircraft.
function multiAction(f, s, size) {
  const n = s.ms.filter(isInst).length, redo = s.ms.filter(REDO).length, card = page.name === 'mods';
  const label = s.broken.length ? 'b_fix' : redo ? 'b_update' : card ? 'pl_btn' : n ? 'b_open' : 'pl_choose';
  const st = n ? `<span class="pill ${s.broken.length ? 'bad' : redo ? 'up' : 'ok'}">● ${esc(tr('pl_on', n, s.ms.filter(HAVE).length))}</span>` : pill(s.ms.some(CAN) ? 'not_installed' : s.ms[0].status);
  return { st, btn: `<button class="btn ${size} ${n && !redo ? '' : 'p'}" ${card ? 'data-gopen' : 'data-fam'}="${esc(f.id)}">${esc(tr(label))}${card ? chev : ''}</button>` };
}

// "All mods": show only what exists for my aircraft
function planeFilter() {
  const seen = new Map();
  ov.mods.filter((m) => m.module !== 'ALL' && HAVE(m)).forEach((m) => seen.set(m.module, planeName(m)));
  if (only && !seen.has(only)) only = '';
  if (seen.size < 2) return '';
  const b = (id, name) => `<button class="${only === id ? 'on' : ''}" aria-pressed="${only === id}" data-only="${esc(id)}">${esc(name)}</button>`;
  return `<div class="pf">${b('', tr('pl_any'))}${[...seen].map(([id, n]) => b(id, n)).join('')}</div>`;
}

// the list on a card in "All mods": it covers the photo
const cardPanel = (f) => `<div class="cpanel" data-stop><div class="ctop">${tile(f, 'xs', 21)}<b>${esc(famName(f))}</b><span class="sp"></span><button data-gopen="${esc(f.id)}" aria-label="${esc(tr('hide'))}">${I.cross('#DCE3ED')}</button></div><div class="planes gbody">${planesHtml(f)}</div></div>`;

// ------------------------------------------------------------ "My mods" and "Updates": one line for a mod, its aircraft drop down
const inList = (m) => (prog && prog[m.id] !== undefined) || (page.name === 'updates' ? m.status === 'update' : isInst(m));
// what can be ticked on this screen
const cands = (fid) => allOf(fid).filter((m) => (page.name === 'mymods' ? isInst(m) : page.name === 'updates' ? m.status === 'update' : CAN(m)));
const picked = (fid) => cands(fid).filter((m) => pick.has(m.id));
const listId = () => (page.name === 'family' ? page.id : openG);

function listRow(m) {
  const p = prog ? prog[m.id] : undefined, on = pick.has(m.id), run = p !== undefined;
  const sub = run ? progText(p) : m.status === 'update' ? `${m.installed_version} → ${m.version}` : m.status === 'broken' ? tr('pl_broken') : `v${m.installed_version || m.version}`;
  const news = page.name === 'updates' && !run ? (m.changelog || '').replace(/^v[\d.]+:\s*/, '') : '';
  return `<button class="lr ${REDO(m) && !run ? 'upd' : ''}" role="checkbox" aria-checked="${on}" data-pick="${esc(m.id)}" ${busy ? 'disabled' : ''}>${run ? progBox(p) : `<span class="bx">${tickBox(on)}</span>`}<b>${esc(planeName(m))}</b>${m.stage === 'alpha' ? '<em>ALPHA</em>' : ''}<small>${esc(sub)}</small>
    <span class="nw">${esc(news)}</span>${page.name === 'mymods' && !run ? pill(m.status) : ''}${run ? progLine(p) : ''}</button>`;
}

function listBody(fid) {
  const c = cands(fid), sel = picked(fid), n = sel.length, all = n === c.length, dis = busy || !n ? 'disabled' : '';
  let acts;
  if (busy) acts = `<button class="btn s" disabled>${spinner}${esc(tr('pl_work'))}</button>`;
  else if (page.name === 'updates') acts = `<button class="btn s p" data-apply ${dis}>${I.upd('#1C0B00', 15)}${esc(!n ? tr('pl_tick') : all ? tr('b_update_n', n) : tr('b_update_of', n, c.length))}</button>`;
  else {
    const redo = sel.filter(REDO).length, label = n && redo === n ? tr('b_update') : redo ? tr('pl_upre') : tr('b_reinstall');
    acts = `<button class="btn s g danger" data-askmany ${dis}>${esc(tr('b_remove'))}</button><button class="btn s ${redo ? 'p' : ''}" data-apply ${dis}>${I.upd(redo ? '#1C0B00' : '#EEF2F8', 15)}${esc(label)}${n ? ` (${n})` : ''}</button>`;
  }
  return `${allOf(fid).filter(inList).map(listRow).join('')}<div class="gf">${busy ? `<span class="gs">${esc(tr('pl_rest'))}</span>` : `<button class="gall" data-pickall>${esc(tr(all ? 'pl_none' : 'pl_all'))}</button>`}<span class="sp"></span>${acts}</div>`;
}

function group(f) {
  const ms = allOf(f.id).filter(inList), open = openG === f.id;
  if (!ms.length) return '';
  if (allOf(f.id).length === 1 || (ms.length === 1 && !open)) return ms.map((m) => modRow(m, true)).join(''); // nothing to choose from
  const up = ms.filter((m) => m.status === 'update').length, bad = ms.filter((m) => m.status === 'broken').length;
  const right = page.name === 'updates' ? `<span class="btn s ${open ? 'g' : 'p'}">${esc(tr(open ? 'pl_fold' : 'b_update'))}${chev}</span>`
    : `<span class="pill ${bad ? 'bad' : up ? 'up' : 'ok'}">${esc(bad ? tr('st_broken') : up ? tr('pl_ups', up) : tr('st_installed'))}</span><span class="btn s g">${esc(tr(open ? 'pl_fold' : 'pl_pick'))}${chev}</span>`;
  return `<div class="grp ${open ? 'open' : ''}" style="${tint(f)}"><button class="gh" data-gopen="${esc(f.id)}" aria-expanded="${open}">${tile(f)}<span class="gt"><b>${esc(famName(f))}</b><small>${esc(planeNames(ms))}</small></span><span class="r">${right}</span></button>
    ${open ? `<div class="gbody">${listBody(f.id)}</div>` : ''}</div>`;
}
const groups = () => `<div class="list" style="margin-top:22px">${ov.families.map(group).join('')}</div>`;

// Only the open list is drawn again: photos and texts around it stay as they are.
function drawList() {
  const el = $('main').querySelector('.gbody'), fid = listId();
  renderSide();
  if (!el || !fam(fid)) return;
  const l = el.querySelector('.plist'), top = l ? l.scrollTop : 0;
  el.innerHTML = page.name === 'family' || page.name === 'mods' ? planesHtml(fam(fid)) : listBody(fid);
  if (l) el.querySelector('.plist').scrollTop = top;
  drawnNow();
}

async function toggleList(fid) {
  if (busy) return;
  const cards = page.name === 'mods', here = page.name;
  const fold = (back) => {
    const b = $('main').querySelector('.gbody');
    if (calm.matches || !b) return null;
    const box = cards ? b.closest('.cpanel') : b;
    const a = cards ? { transform: 'translateY(24px)', opacity: 0 } : { height: '0px', opacity: 0 }, z = cards ? { transform: 'none', opacity: 1 } : { height: b.offsetHeight + 'px', opacity: 1 };
    return box.animate(back ? [z, a] : [a, z], { duration: back ? 160 : 240, easing: EASE }).finished.catch(() => {});
  };
  if (openG) {
    const was = openG;
    await fold(true);
    if (busy || page.name !== here) return;
    openG = '';
    if (was === fid) return render();
  }
  openG = fid; result = null;
  pick = here === 'mymods' ? new Set() : redoSet(fid);
  render();
  fold(false);
  const b = $('main').querySelector('.gbody');
  if (b) b.closest('.grp,.card').scrollIntoView({ block: 'nearest', behavior: calm.matches ? 'auto' : 'smooth' });
}

// ------------------------------------------------------------ work
function onStage(id, s) { if (prog && prog[id] !== undefined) { prog[id] = s; if (heal) healStage(s); else drawList(); } }

// One aircraft after another. A failure of one is taken back by the Rust side and does not stop the others.
async function runPlanes(ids, action) {
  if (busy || !ids.length || (action === 'install' && pathsStop())) return;
  if (action === 'install') ids = withNeeds(ids);
  busy = 'planes'; result = null;
  prog = Object.fromEntries(ids.map((id) => [id, 'wait']));
  const good = [], bad = [];
  let key = false;
  drawList();
  for (const id of ids) {
    const f = byId(id).family, name = new Set(ids.map((x) => byId(x).family)).size > 1 ? shortName(fam(f)) + (allOf(f).length > 1 ? ` · ${planeName(byId(id))}` : '') : allOf(f).length > 1 ? planeName(byId(id)) : famName(fam(f));
    if (action === 'install' && !needOk(byId(id))) { prog[id] = 'fail'; continue; } // what it needs was not installed
    try {
      const o = await call('run_action', { modId: id, action, purge: action === 'uninstall' && purge });
      ov = o; prog[id] = 'ok'; good.push(name); pick.delete(id);
    } catch (e) {
      if (String(e) === KEY_REQUIRED) { key = true; break; }
      prog[id] = 'fail'; failed(id, e, !bad.length); bad.push(`${name}: ${e}`); appendLog(`${name}: ${e}`);
    }
    drawList();
  }
  prog = null; busy = null;
  const text = [good.length ? tr(action === 'uninstall' ? 'pl_gone' : 'pl_done', good.join(', ')) : '', [...new Set(bad)].join(' ')].filter(Boolean).join(' ');
  if (page.name !== 'family' && page.name !== 'mods' && !bad.length) openG = '';
  if (text) { if ($('main').querySelector('.pfoot')) result = { text, bad: !!bad.length }; else toast(text, !!bad.length); }
  render();
  if (key) return keyThenRefresh();
  if (bad.length && action === 'install') healSoon();
}

function renderRemove() {
  const ms = ask.map(byId), f = fam(ms[0].family), names = planeNames(ms), tied = tiedTo(ask).map(byId), web = ms.some((m) => m.can_purge), many = ms[0].module !== 'ALL';
  const others = allOf(f.id).filter((x) => !ask.includes(x.id) && isInst(x));
  const li = (a, c) => a.map((x) => `<li>${c}<span>${esc(x)}</span></li>`).join('');
  return `<div class="clask"><div class="wbox rm" role="dialog" aria-modal="true"><h2>${esc(many ? tr('rm_t', famName(f), names) : tr('rm_t1', famName(f)))}</h2>
    <div class="rmc"><div><b>${esc(tr('rm_out'))}</b><ul>${li([many ? tr('rm_mod', names) : ms[0].title, ...(ms[0].touches_dcs ? [tr('rm_lines')] : []), ...tied.map((x) => tr('rm_tied', `${famName(fam(x.family))} · ${planeName(x)}`)), ...(web && purge ? [tr('rm_webdata')] : [])], minusIcon)}</ul></div>
    <div><b>${esc(tr('rm_in'))}</b><ul class="keep">${li([...(others.length ? [tr('rm_other', famName(f), planeNames(others))] : []), ...(web && !purge ? [tr('rm_webdata')] : []), ...(ms[0].touches_dcs && !purge ? [tr('rm_copies')] : []), tr('rm_rest')], tickIcon)}</ul></div></div>
    ${web ? `<label class="purge"><input type="checkbox" data-purge ${purge ? 'checked' : ''}><span><b>${esc(tr('rm_purge'))}</b><small>${esc(tr('rm_purge_d'))}</small></span></label>` : ''}
    <div class="wnav"><span class="sp"></span><button class="btn" data-rmno>${esc(tr('cl_cancel'))}</button><button class="btn rmy" data-rmyes>${esc(tr('b_remove'))}</button></div></div></div>`;
}

document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-gopen],[data-only],[data-pick],[data-plane],[data-pickall],[data-apply],[data-again],[data-ask],[data-askmany],[data-rmno],[data-rmyes]');
  if (!el || el.disabled) return;
  const d = el.dataset;
  if (d.gopen) return toggleList(d.gopen);
  if ('only' in d) { if (busy) return; only = d.only; openG = ''; return render(); }
  if (d.plane && page.name === 'family') return showPlane(d.plane);
  if ('rmno' in d) { ask = null; return render(); }
  if (busy) return;
  if (d.plane && CAN(byId(d.plane))) d.pick = d.plane;
  if (d.pick) { result = null; if (!pick.delete(d.pick)) pick.add(d.pick); return drawList(); }
  if ('pickall' in d) { result = null; const c = cands(listId()), all = c.every((m) => pick.has(m.id)); c.forEach((m) => (all ? pick.delete(m.id) : pick.add(m.id))); return drawList(); }
  if ('apply' in d) return runPlanes(picked(listId()).map((m) => m.id), 'install');
  if (d.again) return runPlanes([d.again], 'install');
  if (d.ask) { purge = false; ask = [d.ask]; return render(); }
  if ('askmany' in d) { purge = false; ask = picked(openG).map((m) => m.id); return render(); }
  if ('rmyes' in d) {
    const own = ask, ids = [...tiedTo(ask), ...ask]; ask = null; // first the mods that cannot live without it
    render();
    return $('main').querySelector('.gbody') && own.every((id) => byId(id).family === listId()) ? runPlanes(ids, 'uninstall') : act(ids, 'uninstall');
  }
});
