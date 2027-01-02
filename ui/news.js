// Two windows that come after a big update. Used by app.js and uses its helpers.
// 1. "Update your mods": every installed mod has to be installed again once ("reinstall" in the catalog, m.stale from the Rust side).
// 2. "What's new": pages with pictures. Opens by itself once, later from the settings.
let must = null;   // { run, bad: [texts], later }
let mustAuto = false; // the work starts by itself once in every start of the launcher, later only with the button
let news = null;   // { i: page, p: picture of the page }

// need: the window waits until the mods it tells about are really there
const NEWS = {
  id: '2026-12-31', need: { 'mig29-tablet': '8.4', 'mig29-jdam': '2.0', 'su25-tablet': '1.8' },
  pages: [
    { pics: ['jdam-su27-1', 'ipad-su25-4', 'ipad-36', 'lights-su25-1'],
      ru: ['Новогоднее обновление', 'iPad и гирлянда на новых самолётах, бомба HAMMER с ракетным ускорителем, светящийся брелок и намного меньше нагрузки на игру. Полистай, тут всё в картинках.'],
      uk: ['Новорічне оновлення', 'iPad і гірлянда на нових літаках, бомба HAMMER з ракетним прискорювачем, брелок, що світиться, і набагато менше навантаження на гру. Погортай, тут усе в картинках.'],
      en: ['New Year update', 'iPad and lights on new aircraft, the HAMMER bomb with a rocket booster, a glowing charm and much less load on the game. Flip through, it is all in pictures.'] },
    { fam: 'ipad', pics: ['ipad-su25-4', 'ipad-mig29fc-1', 'ipad-su25-2', 'ipad-mig29fc-4'],
      ru: ['iPad на Су-25 и МиГ-29 ГС', 'Планшет появился на Су-25, МиГ-29А, МиГ-29Г и МиГ-29С из Flaming Cliffs. Карта, аэродромы, топливо, точки для бомб и браузер с YouTube прямо в кабине.'],
      uk: ['iPad на Су-25 і МіГ-29 ГС', 'Планшет зʼявився на Су-25, МіГ-29А, МіГ-29Г і МіГ-29С із Flaming Cliffs. Карта, аеродроми, паливо, точки для бомб і браузер з YouTube просто в кабіні.'],
      en: ['iPad on the Su-25 and MiG-29 FC', 'The tablet comes to the Flaming Cliffs Su-25, MiG-29A, MiG-29G and MiG-29S. Map, airfields, fuel, bomb points and a browser with YouTube right in the cockpit.'] },
    { fam: 'jdam', pics: ['jdam-su25-5', 'jdam-su27-7', 'jdam-18', 'jdam-su27-5'],
      ru: ['HAMMER: бомба с ракетным ускорителем', 'Бросай не только с кабрирования, но и с малой высоты: ускоритель включается, и бомба сама набирает высоту. До 4 бомб, у каждой своя цель.'],
      uk: ['HAMMER: бомба з ракетним прискорювачем', 'Кидай не лише з кабрування, а й з малої висоти: прискорювач вмикається, і бомба сама набирає висоту. До 4 бомб, у кожної своя ціль.'],
      en: ['HAMMER: a bomb with a rocket booster', 'Release it not only in a loft but from low altitude too: the booster fires and the bomb climbs by itself. Up to 4 bombs, each with its own target.'] },
    { fam: 'jdam', pics: ['jdam-su27-2', 'jdam-16', 'jdam-su27-8', 'jdam-su25-1'],
      ru: ['Своя раскраска бомб', 'Красные рули, наклейки и логотип Hyper West Solutions. Такой раскраски больше нигде нет, а памяти текстуры занимают в 4 раза меньше.'],
      uk: ['Власне розфарбування бомб', 'Червоні керма, наліпки й логотип Hyper West Solutions. Такого розфарбування більше ніде немає, а памʼяті текстури займають у 4 рази менше.'],
      en: ['Our own bomb paint', 'Red fins, stickers and the Hyper West Solutions logo. You will not find this paint anywhere else, and the textures take 4 times less memory.'] },
    { fam: 'jdam', pics: ['jdam-mig29fc-1', 'jdam-su25-8', 'jdam-su27-4', 'jdam-17'],
      ru: ['Бомбы на четырёх самолётах', 'JDAM-ER и HAMMER теперь есть на МиГ-29А, МиГ-29 ГС, Су-25 и Су-27. Каждый ставится отдельно и вместе с iPad своего самолёта: цель задаётся на нём.'],
      uk: ['Бомби на чотирьох літаках', 'JDAM-ER і HAMMER тепер є на МіГ-29А, МіГ-29 ГС, Су-25 і Су-27. Кожен ставиться окремо й разом з iPad свого літака: ціль задається на ньому.'],
      en: ['Bombs on four aircraft', 'JDAM-ER and HAMMER are now on the MiG-29A, MiG-29 FC, Su-25 and Su-27. Each is installed on its own, together with the iPad of that aircraft: the target is set there.'] },
    { fam: 'ipad', pics: ['ipad-40', 'ipad-36', 'ipad-41', 'ipad-35'],
      ru: ['Брелок в кабине МиГ-29А', 'Висит днём и ночью, болтается от перегрузок по своей физике, а ночью светится. FPS не нагружает. Ставится вместе с iPad для полного модуля МиГ-29А. Толкни его левым кликом.'],
      uk: ['Брелок у кабіні МіГ-29А', 'Висить удень і вночі, теліпається від перевантажень за своєю фізикою, а вночі світиться. FPS не навантажує. Ставиться разом з iPad для повного модуля МіГ-29А. Штовхни його лівим кліком.'],
      en: ['A charm in the MiG-29A cockpit', 'It hangs there day and night, swings with the g-load on its own physics and glows in the dark. It does not cost FPS. Comes with the iPad for the full MiG-29A module. Push it with a left click.'] },
    { fam: 'ipad', pics: ['ipad-34', 'ipad-su27-21', 'ipad-su27-22', 'ipad-36'],
      ru: ['Карту легче читать, игре легче жить', 'Зелёный круг значит «бомба долетит», фиолетовый «слишком близко». Красный и жёлтый остались только у ПВО. Сам iPad теперь намного меньше нагружает игру.'],
      uk: ['Карту легше читати, грі легше жити', 'Зелене коло означає «бомба долетить», фіолетове «надто близько». Червоний і жовтий залишилися лише в ППО. Сам iPad тепер набагато менше навантажує гру.'],
      en: ['An easier map, a lighter tablet', 'A green circle means “the bomb gets there”, purple means “too close”. Red and yellow are left to air defences. The iPad itself is now much lighter on the game.'] },
    { fam: 'lights', pics: ['lights-su25-1', 'lights-mig29fc-4', 'lights-su25-2', 'lights-mig29fc-3'],
      ru: ['Гирлянда на Су-25 и МиГ-29 ГС', '251 огонёк на Су-25 и 226 на МиГ-29 А, Г и С. Включается клавишами RShift+G, и друзья с этим модом видят её тоже.'],
      uk: ['Гірлянда на Су-25 і МіГ-29 ГС', '251 вогник на Су-25 і 226 на МіГ-29 А, Г і С. Вмикається клавішами RShift+G, і друзі з цим модом теж її бачать.'],
      en: ['Lights on the Su-25 and MiG-29 FC', '251 bulbs on the Su-25 and 226 on the MiG-29 A, G and S. RShift+G turns them on, and friends with this mod see them too.'] },
  ],
  // the last page: what changed in the mods players already have
  list: {
    ru: ['Что ещё изменилось', [['iPad для МиГ-29А 8.4', 'HAMMER на странице Stores. Случайное двойное нажатие Arm не ставит бомбы на предохранитель. После респауна старая музыка в браузере не играет.'], ['iPad для Су-27 3.1', 'Браузер, страница Stores, экран больше и стоит вплотную к панели.'], ['Зоны ПВО на всех iPad', 'Одна батарея теперь одна отметка, видно до 8 батарей. Зоны поражения больше не пропадают с карты.'], ['Гирлянда для МиГ-29А 0.6', 'Дружит с очками ПНВ в любом порядке и горит в новых записях. Друзьям тоже нужно обновиться.']]],
    uk: ['Що ще змінилося', [['iPad для МіГ-29А 8.4', 'HAMMER на сторінці Stores. Випадкове подвійне натискання Arm не ставить бомби на запобіжник. Після респауну стара музика в браузері не грає.'], ['iPad для Су-27 3.1', 'Браузер, сторінка Stores, екран більший і стоїть впритул до панелі.'], ['Зони ППО на всіх iPad', 'Одна батарея тепер одна позначка, видно до 8 батарей. Зони ураження більше не зникають з карти.'], ['Гірлянда для МіГ-29А 0.6', 'Дружить з окулярами ПНБ у будь-якому порядку й світиться в нових записах. Друзям теж треба оновитися.']]],
    en: ['What else changed', [['iPad for MiG-29A 8.4', 'HAMMER on the Stores page. An accidental double press of Arm no longer makes the bombs safe. The old music in the browser stops after a respawn.'], ['iPad for Su-27 3.1', 'A browser, the Stores page, a larger screen set right at the panel.'], ['Air defence zones on every iPad', 'One battery is now one mark, up to 8 batteries are shown. Kill zones no longer vanish from the map.'], ['Lights for MiG-29A 0.6', 'Get on with the NVG glasses in any order and are on in new recordings. Friends have to update too.']]],
  },
};
const newsN = () => NEWS.pages.length + 1;
const newsReady = () => Object.entries(NEWS.need).every(([id, v]) => byId(id) && verGe(byId(id).version, v));
const newsPic = (src, size = '') => `<div class="ph" style="background-image:url('shots/${src}-s.webp')"><img src="shots/${src}${size}.webp" alt=""></div>`;

// ------------------------------------------------------------ "Update your mods"
// bombs with the critical bug are among them (crit.js)
const staleMods = () => ov.mods.filter((m) => m.stale || (critReady() && critOld().includes(m))).sort((a, b) => !!a.needs - !!b.needs); // the iPad goes before its bombs
// with the mods they need: bombs are not put in without the iPad of their aircraft, even when the iPad itself was taken off
const mustIds = () => withNeeds(staleMods().map((m) => m.id));
const planeOf = (m) => (m.module === 'ALL' ? '' : ` · ${planeName(m)}`);

// Called when the list of mods has changed. Says whether one of the windows is open.
function afterUpdate() {
  if (busy || gate || boot || wiz || fixer || heal || hello || crit || ask) return;
  const old = staleMods();
  if (!old.length) must = null;
  else if (!must && ov.env.dcs_found && !badSaved().length) must = { run: false, bad: [], later: false };
  if (!(must && !must.later) && !news) {
    if (!critSeen() && critReady()) crit = true;
    else if (seenId() !== NEWS.id && seenId() !== HELLO_ID && newsReady()) news = { i: 0, p: 0 };
    else if (seenId() !== HELLO_ID) hello = { i: 0 };
    else healWatch();
  }
  render();
  if (must && !must.later && !mustAuto) { mustAuto = true; mustRun(); }
}

function mustRow(m) {
  const p = prog ? prog[m.id] : undefined, run = p !== undefined, had = m.installed_version;
  const sub = run ? progText(p) : had && had !== m.version ? `${had} → ${m.version}` : `v${m.version}`;
  return `<div class="mu ${run && p === 'ok' ? 'ok' : ''}">${run ? progBox(p) : '<span class="bx"><i class="off"></i></span>'}${tile(fam(m.family), 'xs', 21)}<b>${esc(shortName(fam(m.family)))}${esc(planeOf(m))}</b><small>${esc(sub)}</small>${run ? progLine(p) : ''}</div>`;
}

function renderMust() {
  const ms = (must.run ? must.ids : mustIds()).map(byId), n = ms.length, bad = must.bad.length;
  return `<div class="clask"><div class="wbox must" role="dialog" aria-modal="true"><h2>${esc(tr(bad ? 'mu_bad_t' : 'mu_t'))}</h2>
    <div class="d">${esc(tr(bad ? 'mu_bad_d' : 'mu_d'))}</div>${bad ? `<div class="pres ko">${crossIcon}<span><span class="kot">${esc([...new Set(must.bad)].join(' '))}</span>${reportBtn()}</span></div>` : ''}
    <div class="mus">${ms.map(mustRow).join('')}</div>
    <div class="wnav"><small>${esc(tr(must.run ? 'pl_rest' : 'mu_keep'))}</small><span class="sp"></span>${bad && !must.run ? `<button class="btn" data-mustlater>${esc(tr('mu_later'))}</button>` : ''}
      <button class="btn p" data-mustgo ${must.run ? 'disabled' : ''}>${must.run ? spinner : I.upd('#1C0B00')}${esc(tr(must.run ? 'pl_busy' : bad ? 'b_retry' : 'mu_go', n))}</button></div></div></div>`;
}

// Closed after a failure: a line stays on the screen until everything is updated.
const mustBanner = () => (must && must.later && staleMods().length ? alertBox('', I.warn('#F87171'), esc(tr('mu_ban_t', staleMods().length)), esc(tr('mu_ban_d')), `<button class="btn p" data-mustopen ${busy ? 'disabled' : ''}>${esc(tr('mu_ban_b'))}</button>`) : '');

async function mustRun() {
  if (busy || !must || must.run) return;
  const ids = mustIds();
  Object.assign(must, { run: true, bad: [], ids });
  busy = 'planes';
  prog = Object.fromEntries(ids.map((id) => [id, 'wait']));
  render();
  let key = false;
  for (const id of ids) {
    const name = `${shortName(fam(byId(id).family))}${planeOf(byId(id))}`;
    if (must.bad.length && !needOk(byId(id))) { prog[id] = 'fail'; continue; } // what it needs has just failed, that error is told already
    try { ov = await call('run_action', { modId: id, action: 'install', purge: false }); prog[id] = 'ok'; } catch (e) {
      if (String(e) === KEY_REQUIRED) { key = true; break; }
      prog[id] = 'fail'; failed(id, e, !must.bad.length); must.bad.push(ids.length > 1 && !/DCS/.test(e) ? `${name}: ${e}` : String(e)); appendLog(`${name}: ${e}`);
    }
    render();
  }
  prog = null; busy = null; must.run = false;
  if (key) { must = null; return keyThenRefresh(); }
  if (!staleMods().length) { must = null; toast(tr('mu_done')); }
  afterUpdate();
  if (must && must.bad.length) healSoon();
}

// ------------------------------------------------------------ "What's new"
function renderNews() {
  const i = news.i, last = i === newsN() - 1, pg = NEWS.pages[i], [t, d] = last ? NEWS.list[LANG] : pg[LANG];
  const body = last ? `<div class="nlist"><h2>${esc(t)}</h2>${d.map(([a, b]) => `<div><b>${esc(a)}</b><p>${esc(b)}</p></div>`).join('')}</div>`
    : `<div class="nstage">${newsPic(pg.pics[news.p])}</div>
      <div class="nth">${pg.pics.map((x, k) => `<button class="${k === news.p ? 'on' : ''}" data-npic="${k}" aria-label="${k + 1}"><img src="shots/${x}-s.webp" alt=""></button>`).join('')}</div>
      <div class="ntx"><h2>${esc(t)}</h2><p>${esc(d)}</p></div>`;
  return `<div class="clask"><div class="wbox news" role="dialog" aria-modal="true"><button class="ar x" data-nclose aria-label="${esc(tr('hide'))}">${I.cross('#fff')}</button>${body}
    <div class="nnav"><span class="ndots">${Array.from({ length: newsN() }, (_, k) => `<button class="${k === i ? 'on' : ''}" data-npage="${k}" aria-label="${k + 1}"></button>`).join('')}</span><span class="sp"></span>
      ${pg && pg.fam && fam(pg.fam) ? `<button class="btn" data-nmod="${pg.fam}">${esc(tr('nw_open'))}</button>` : ''}${i ? `<button class="btn" data-npage="${i - 1}">${esc(tr('b_prev'))}</button>` : ''}
      <button class="btn p" ${last ? 'data-nclose' : `data-npage="${i + 1}"`}>${esc(tr(last ? 'nw_done' : 'b_next'))}</button></div></div></div>`;
}

function newsPage(i) {
  news = { i, p: 0 };
  render();
  const next = NEWS.pages[i + 1];
  if (next) warm(`shots/${next.pics[0]}.webp`);
}

function newsClose() {
  news = null;
  if (seenId() !== HELLO_ID) saveSeen(NEWS.id);
  render();
}

const winOpen = () => render.over && (must || news); // is one of the two windows really on the screen
document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-mustgo],[data-mustlater],[data-mustopen],[data-npage],[data-npic],[data-nclose],[data-nmod],[data-newsopen]');
  if (!el || el.disabled) return;
  const d = el.dataset;
  if ('mustgo' in d) return mustRun();
  if ('mustlater' in d) { must.later = true; return afterUpdate(); }
  if ('mustopen' in d) { must.later = false; return render(); }
  if ('newsopen' in d) return newsPage(0);
  if (d.npage) return newsPage(Number(d.npage));
  if (d.npic) { news.p = Number(d.npic); return render(); }
  if (d.nmod) { newsClose(); return openMod(d.nmod, document.querySelector(`.mini[data-fam="${d.nmod}"]`)); }
  newsClose();
  afterUpdate();
});
document.addEventListener('keydown', (ev) => {
  if (!winOpen()) return;
  ev.stopImmediatePropagation(); // the page under the window does not move
  if (!news || (must && !must.later)) return;
  if (ev.key === 'Escape') { newsClose(); afterUpdate(); }
  if (ev.key === 'ArrowRight' && news.i < newsN() - 1) newsPage(news.i + 1);
  if (ev.key === 'ArrowLeft' && news.i) newsPage(news.i - 1);
}, true);
