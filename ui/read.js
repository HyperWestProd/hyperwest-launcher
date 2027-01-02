// "Read about the mod first": the purple plate on a mod page and the window after the first installation.
let readUp = null; // ids of the mods that were installed just now

const sparks = '<span class="sparks" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i><i></i></span>';
const readPlate = (names) => `<button class="readme" data-readkeys>${sparks}<span><b>${esc(tr('rd_t'))}</b><small>${esc(names.join(' · '))}</small></span>${I.right('#fff', 16)}</button>`;

// Only a mod that was not there before: updates and repairs do not bring the window.
const newOnes = (ids) => ids.filter((id) => byId(id).status === 'not_installed');
function askRead(ids) {
  const done = ids.filter((id) => isInst(byId(id)));
  if (done.length) readUp = done;
}

function renderRead() {
  const fams = [...new Set(readUp.map((id) => byId(id).family))], one = fams.length === 1 && byId(readUp[0]), t = one && info({ key: pageKey(one) || one.family });
  const row = (fid) => `<button class="rdm" data-readopen="${esc(readUp.find((id) => byId(id).family === fid))}">${tile(fam(fid), 'xs', 21)}<b>${esc(famName(fam(fid)))}</b>${I.right('#fff', 15)}</button>`;
  const keys = t && t.keys ? `<div class="guide rdk"><h3>${esc(tr('rd_keys'))}</h3><div class="keys">${t.keys.slice(0, 3).map(keyRow).join('')}</div></div>` : '';
  return `<div class="clask"><div class="wbox read" role="dialog" aria-modal="true">${sparks}<h2>${esc(one ? tr('rd_done', famName(fam(fams[0]))) : tr('rd_done_n'))}</h2><p>${esc(tr('rd_d'))}</p>
    ${keys}${one ? '' : `<div class="rdl">${fams.map(row).join('')}</div>`}
    <div class="wnav">${one ? `<button class="btn" data-readopen="${esc(one.id)}">${esc(tr('rd_open'))}</button>` : ''}<span class="sp"></span><button class="btn vio" data-readok>${esc(tr('rd_ok'))}</button></div></div></div>`;
}

// The description opens at its keys, and they light up for a moment.
function showKeys() {
  view.tab = 0; render();
  const el = $('main').querySelector('.keybox') || $('main').querySelector('.guide');
  el.scrollIntoView({ block: 'center', behavior: calm.matches ? 'auto' : 'smooth' });
  if (!calm.matches) el.animate([{ boxShadow: '0 0 0 0 rgba(168,85,247,0)' }, { boxShadow: '0 0 0 3px rgba(192,132,252,.95)', offset: 0.3 }, { boxShadow: '0 0 0 0 rgba(168,85,247,0)' }], { duration: 1600, delay: 250 });
}

document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-readkeys],[data-readok],[data-readopen]');
  if (!el) return;
  const d = el.dataset;
  if ('readkeys' in d) return showKeys();
  readUp = null;
  if (!d.readopen) return render();
  const m = byId(d.readopen), from = page.name === 'family' ? view.from : BACK[page.name] ? page.name : 'mods';
  openG = '';
  page = { name: 'family', id: m.family };
  view = { tab: 0, shot: 0, big: false, from, mod: m.id };
  pick = redoSet(m.family);
  render();
  $('main').scrollTop = 0;
});
document.addEventListener('keydown', (ev) => {
  if (!readUp || ev.key !== 'Escape' || !document.querySelector('.wbox.read')) return;
  ev.stopImmediatePropagation();
  readUp = null; render();
});
