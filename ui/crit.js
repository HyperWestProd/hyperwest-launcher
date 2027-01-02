// A critical fix: a window with a red warning sign that comes before "What's new" and Kira. Used by app.js and uses its helpers.
// It opens once for everybody who already used the launcher, as soon as the catalog has the fixed mods.
// The old bombs themselves are updated before it without a question, by the window "Update your mods" (staleMods in news.js).
let crit = false;
const CRIT_ID = '2027-01-02-bombs', CRIT_FAM = 'jdam', CRIT_VER = '2.1';

// news_seen keeps two things: "<CRIT_ID>|<the last of NEWS and HELLO>". Without the first part this fix was not shown yet.
const critSeen = () => ov.news_seen.startsWith(`${CRIT_ID}|`);
const seenId = () => (critSeen() ? ov.news_seen.slice(CRIT_ID.length + 1) : ov.news_seen);
function saveSeen(id, withCrit = critSeen()) {
  ov.news_seen = withCrit ? `${CRIT_ID}|${id}` : id;
  call('news_seen', { id: ov.news_seen }).catch((e) => console.error(e));
}

const CR = {
  ru: { cr_tag: 'Критический баг исправлен', cr_t: 'Бомбы JDAM-ER и HAMMER 2.1', cr_show: 'Исправление бомб 2.1',
    cr_d: 'На Су-25, Су-27 и МиГ-29 ГС бомбы версии 2.0 ломали стрельбу. Это была ошибка нашего мода.',
    cr_l: [['Пушка', 'Больше не стреляет вместе с ракетами и НАР.'], ['Выбор оружия', 'Больше не сбивается.'], ['Удаление бомб', 'С каждого самолёта отдельно и полностью. Раньше баг оставался даже там, где бомбы уже удалили.']],
    cr_how: 'Закрой DCS и нажми «Обновить бомбы». Удалять ничего не нужно, старые файлы уберутся сами.', cr_none: 'Старых бомб у тебя нет, делать больше ничего не нужно.',
    cr_go: 'Обновить бомбы', cr_later: 'Позже', cr_ok: 'Понятно', cr_ban_t: 'Критический баг: обнови бомбы', cr_ban_d: 'В старой версии пушка стреляет вместе с ракетами.' },
  uk: { cr_tag: 'Критичний баг виправлено', cr_t: 'Бомби JDAM-ER і HAMMER 2.1', cr_show: 'Виправлення бомб 2.1',
    cr_d: 'На Су-25, Су-27 та МіГ-29 ГС бомби версії 2.0 ламали стрільбу. Це була помилка нашого мода.',
    cr_l: [['Гармата', 'Більше не стріляє разом із ракетами та НАР.'], ['Вибір зброї', 'Більше не збивається.'], ['Видалення бомб', 'З кожного літака окремо й повністю. Раніше баг залишався навіть там, де бомби вже видалили.']],
    cr_how: 'Закрий DCS і натисни «Оновити бомби». Видаляти нічого не треба, старі файли приберуться самі.', cr_none: 'Старих бомб у тебе немає, робити більше нічого не треба.',
    cr_go: 'Оновити бомби', cr_later: 'Пізніше', cr_ok: 'Зрозуміло', cr_ban_t: 'Критичний баг: онови бомби', cr_ban_d: 'У старій версії гармата стріляє разом із ракетами.' },
  en: { cr_tag: 'Critical bug fixed', cr_t: 'JDAM-ER and HAMMER bombs 2.1', cr_show: 'Bombs 2.1 fix',
    cr_d: 'On the Su-25, Su-27 and MiG-29 FC, bombs 2.0 broke the fire button. It was a bug in our mod.',
    cr_l: [['Cannon', 'No longer fires together with missiles and rockets.'], ['Weapon selection', 'No longer gets mixed up.'], ['Removing the bombs', 'From each aircraft on its own, and completely. The bug used to stay even where the bombs were already removed.']],
    cr_how: 'Close DCS and press “Update the bombs”. There is nothing to remove, the old files go away by themselves.', cr_none: 'You have no old bombs, there is nothing more to do.',
    cr_go: 'Update the bombs', cr_later: 'Later', cr_ok: 'Got it', cr_ban_t: 'Critical bug: update the bombs', cr_ban_d: 'In the old version the cannon fires together with missiles.' },
};
for (const l in CR) Object.assign(L[l], CR[l]);

const critBombs = () => allOf(CRIT_FAM);
const critReady = () => critBombs().length > 0 && critBombs().every((m) => verGe(m.version, CRIT_VER));
// 1.0 had no such bug, but it is old all the same. A mod put in by hand has no known version and is not offered here.
const critOld = () => critBombs().filter((m) => m.status === 'update' && !verGe(m.installed_version, CRIT_VER));

function renderCrit() {
  const old = critOld().length > 0;
  return `<div class="clask"><div class="wbox crit" role="dialog" aria-modal="true" aria-labelledby="critT"><div class="crh"><i>${I.warn('#fff')}</i><div><span>${esc(tr('cr_tag'))}</span><h2 id="critT">${esc(tr('cr_t'))}</h2></div></div>
    <p>${esc(tr('cr_d'))}</p><ul>${tr('cr_l').map(([a, b]) => `<li>${tickIcon}<div><b>${esc(a)}</b>${esc(b)}</div></li>`).join('')}</ul>
    <p class="how">${esc(tr(old ? 'cr_how' : 'cr_none'))}</p>
    <div class="wnav"><span class="sp"></span>${old ? `<button class="btn" data-critno>${esc(tr('cr_later'))}</button><button class="btn p" data-critgo>${I.upd('#1C0B00')}${esc(tr('cr_go'))}</button>` : `<button class="btn p" data-critno>${esc(tr('cr_ok'))}</button>`}</div></div></div>`;
}

const critBanner = () => (critReady() && critOld().length ? alertBox('', I.warn('#F87171'), esc(tr('cr_ban_t')), esc(tr('cr_ban_d')), `<button class="btn p" data-critgo ${busy ? 'disabled' : ''}>${esc(tr('cr_go'))}</button>`) : '');

function critClose() {
  crit = false;
  if (!critSeen()) saveSeen(ov.news_seen, true);
}

// The work is shown on the page "Updates", then the other windows get their turn.
async function critGo() {
  const ids = critOld().map((m) => m.id);
  critClose();
  page = { name: 'updates' }; openG = CRIT_FAM;
  render();
  await runPlanes(ids, 'install');
  if (!critOld().length) afterUpdate(); // after a failure the healer comes instead
}

document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-critgo],[data-critno],[data-critopen]');
  if (!el || el.disabled) return;
  ev.stopPropagation();
  if ('critgo' in el.dataset) return critGo();
  if ('critopen' in el.dataset) { crit = true; return render(); }
  critClose();
  afterUpdate();
});
document.addEventListener('keydown', (ev) => {
  if (!crit || !document.querySelector('.crit')) return;
  if (ev.key === 'Escape') { ev.stopImmediatePropagation(); critClose(); afterUpdate(); }
}, true);
