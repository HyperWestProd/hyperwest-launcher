// Mods that need another mod ("needs" in mod.json: { id, min }) and the setup window of the iPad browser.
// JDAM-ER gets its targets from the iPad, so it is never installed alone: the iPad goes first, JDAM-ER right after it.
let purge = false;   // "Remove?" window: the player's own data too

const verGe = (a, b) => { const x = String(a).split('.').map(Number), y = String(b).split('.').map(Number); for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); return true; };
const needOf = (m) => m.needs && byId(m.needs.id);
function needOk(m) {
  if (!m.needs) return true;
  if ('ok' in m.needs) return m.needs.ok; // the Rust side looks into the files; the rest is for the browser preview
  const n = needOf(m);
  return !!n && ['installed', 'update'].includes(n.status) && verGe(n.installed_version || n.version, m.needs.min);
}
// An old mod under the one being installed is updated first: the new glasses do not go over an old garland ("before" in mod.json).
const oldUnder = (id) => (byId(id).status === 'installed' ? [] : ov.mods.filter((m) => m.before === id && REDO(m)).map((m) => m.id));
const withNeeds = (ids) => [...new Set(ids.flatMap((id) => (needOk(byId(id)) ? [...oldUnder(id), id] : [byId(id).needs.id, id])))];
const tiedTo = (ids) => ov.mods.filter((m) => m.needs && ids.includes(m.needs.id) && !ids.includes(m.id) && isInst(m)).map((m) => m.id);

const lockIcon = (s = 16) => `<svg viewBox="0 0 24 24" width="${s}" height="${s}" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="5" y="11" width="14" height="9.500" rx="2.500"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>`;

function chainRow(m, box, sub, cls, tools = '') {
  const f = fam(m.family), p = prog && prog[m.id], run = p !== undefined && p !== null, here = page.name === 'family' && page.id === f.id;
  return `<div class="pl ch ${cls}">${run ? progBox(p) : `<span class="bx">${box}</span>`}${tile(f, 'xs', 21)}<button class="pn" ${here ? 'tabindex="-1"' : `data-fam="${esc(f.id)}"`}><b>${esc(shortName(f))}${allOf(f.id).length > 1 ? esc(planeOf(m)) : ''}${tools ? '' : ' ' + esc(m.version)}</b><small>${esc(run ? progText(p) : sub)}</small></button>${busy ? '' : tools}${run ? progLine(p) : ''}</div>`;
}

function chainHtml(m) {
  const n = needOf(m), ok = needOk(m), has = isInst(m), name = famName(fam(m.family)), todo = withNeeds(CAN(m) ? [m.id] : []);
  if (!ok && has && !todo.includes(n.id)) todo.unshift(n.id);
  const mb = todo.reduce((a, id) => a + mbOf(byId(id)), 0), blocked = !HAVE(m);
  const label = busy ? tr('pl_busy') : blocked ? tr('sub_no_module') : !todo.length ? tr('ch_all')
    : ok ? tr(m.status === 'update' ? 'ch_new' : m.status === 'broken' ? 'ch_fix' : 'ch_one', name) : has ? tr('ch_back') : tr(isInst(n) ? 'ch_upd' : 'ch_both');
  const tools = has ? `<span class="pa"><button data-again="${esc(m.id)}" title="${esc(tr('b_reinstall'))}" aria-label="${esc(tr('b_reinstall'))}">${I.upd('#DCE3ED', 16)}</button><button data-ask="${esc(m.id)}" title="${esc(tr('b_remove'))}" aria-label="${esc(tr('b_remove'))}">${binIcon}</button></span>` : '';
  const done = result && !busy ? `<div class="pres ${result.bad ? 'ko' : ''}">${result.bad ? crossIcon : tickIcon}<span><span class="kot">${esc(result.text)}</span>${result.bad ? reportBtn() : ''}</span></div>` : '';
  return `<div class="ph2"><span>${esc(tr('ch_t'))}</span></div>
    <div class="plist">${chainRow(n, ok ? okBox : tickBox(true), ok ? tr('ch_has', n.installed_version || n.version) : isInst(n) ? tr('ch_old', n.installed_version || '?', m.needs.min + '+') : tr('ch_no'), ok ? '' : 'upd')}
      <div class="link ${ok ? 'ok' : ''}"></div>
      ${chainRow(m, has ? okBox : ok ? tickBox(true) : `<i class="lk">${lockIcon(13)}</i>`, has ? (ok ? tr('pl_has', m.installed_version || m.version) : tr('ch_lost')) : ok ? tr('ch_ready') : tr('ch_wait'), has || ok ? '' : 'wait', tools)}
      <p class="why">${esc(tr('ch_why'))}</p></div>
    <div class="pfoot">${done}<button class="btn ${todo.length ? 'p' : ''}" data-chain="${esc(todo.join(','))}" ${busy || !todo.length || blocked ? 'disabled' : ''}>${busy ? spinner : todo.length ? I.dl('#1C0B00') : ''}${esc(label)}</button>
      ${todo.length && !busy ? `<small>${esc(!ok && !has ? tr('ch_order', Math.ceil(mb)) : tr('pl_size', mbText(mb)))}</small>` : ''}</div>`;
}

// ------------------------------------------------------------ browser of the iPad
// m.web_ready comes from the Rust side: the file web\M29Web.exe is there.
const webButton = (m) => (m.web && m.web_ready ? `<button class="webb" data-web="${esc(m.id)}" ${busy ? 'disabled' : ''}><i>${I.globe('#fff', 20)}</i><span><b>${esc(tr('wb_btn'))}</b><small>${esc(tr('wb_sub'))}</small></span>${I.right('#fff', 16)}</button>` : '');

// key names inside a text look like keys
const withKeys = (s) => esc(s).replace(/([RL](?:Shift|Alt|Ctrl)) ?\+ ?([\p{L}\d])/gu, (_, a, k) => `<kbd>${a}</kbd><i class="pl1">+</i><kbd>${k}</kbd>`);

// Extra tab of a mod page: steps, a small table, a note.
function extraTab(x, m) {
  const key = withKeys;
  const steps = x.steps ? `<ol class="steps">${x.steps.map((s) => `<li>${key(s)}</li>`).join('')}</ol>` : '';
  const table = x.rows ? `<div class="xt ${x.steps ? '' : 'wide'}">${x.title ? `<h3>${esc(x.title)}</h3>` : ''}<table><thead><tr>${x.head.map((h) => `<th>${esc(h)}</th>`).join('')}</tr></thead><tbody>${x.rows.map((r) => `<tr>${r.map((c) => `<td>${key(c)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>` : '';
  const web = x.web ? `<div class="xt webx">${m.web_ready ? webButton(m) : `<div class="woff">${lockIcon(18)}<span>${esc(tr('wb_off'))}</span></div>`}${x.note ? `<p>${esc(x.note)}</p>` : ''}</div>` : '';
  return `<div class="xtra">${steps}${table}${web}</div>`;
}

document.addEventListener('change', (ev) => { if ('purge' in (ev.target.dataset || {})) { purge = ev.target.checked; render(); } });
document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-chain],[data-web]');
  if (!el || el.disabled) return;
  if (busy) return;
  if (el.dataset.chain) return runPlanes(el.dataset.chain.split(','), 'install');
  if (el.dataset.web) call('open_browser', { modId: el.dataset.web }).catch((e) => toast(String(e), true));
});
