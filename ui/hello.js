// "Meet Kira": opens once after the update that brings the healer, later from the settings. A short manual, page by page.
// The pages show the real buttons and colours of the healer window (heal.js), so the player recognises them.
let hello = null; // { i: page }
const HELLO_ID = '2027-01-02-kira'; // kept in news_seen, comes after NEWS.id

const HL = {
  ru: { hl_show: 'Как чинить моды с Кирой', hl_check: 'Проверить мои моды', hl_done: 'Понятно', hl_menu: 'Вылечить моды',
    hl: [
      ['Знакомься, это Кира', 'Теперь, если мод не ставится или перестал работать, она сама найдёт причину и починит. Разбираться в файлах не нужно.'],
      ['Что-то сломалось?', 'Окно Киры откроется само. Если закроешь его, жми зелёную кнопку под ошибкой. А ещё Кира всегда есть в меню слева.'],
      ['Дальше две кнопки', 'Кира проверит папки, моды, файлы DCS и логи и покажет, что нашла. Без твоего нажатия она ничего не меняет.'],
      ['Смотри на цвет окна', 'По нему сразу видно, что делать.'],
      ['Не вышло? Отправь отчёт', 'Кира соберёт один файл со всем, что нужно, и положит на рабочий стол. Пришли его нам, и мы разберёмся.'],
    ],
    hl_steps: ['Начать анализ', 'Вылечить всё', 'Проверяй в игре'],
    hl_cols: [['good', 'Всё хорошо, можно летать'], ['you', 'Нужна твоя помощь'], ['bad', 'Не вышло, пришли отчёт'], ['odd', 'Поломок не нашла, есть советы']] },
  uk: { hl_show: 'Як лагодити моди з Кірою', hl_check: 'Перевірити мої моди', hl_done: 'Зрозуміло', hl_menu: 'Вилікувати моди',
    hl: [
      ['Знайомся, це Кіра', 'Тепер, якщо мод не ставиться або перестав працювати, вона сама знайде причину й полагодить. Розбиратися у файлах не треба.'],
      ['Щось зламалося?', 'Вікно Кіри відкриється саме. Якщо закриєш його, тисни зелену кнопку під помилкою. А ще Кіра завжди є в меню ліворуч.'],
      ['Далі дві кнопки', 'Кіра перевірить теки, моди, файли DCS і логи та покаже, що знайшла. Без твого натискання вона нічого не змінює.'],
      ['Дивись на колір вікна', 'З нього одразу видно, що робити.'],
      ['Не вийшло? Надішли звіт', 'Кіра збере один файл з усім потрібним і покладе на робочий стіл. Надішли його нам, і ми розберемося.'],
    ],
    hl_steps: ['Почати аналіз', 'Вилікувати все', 'Перевіряй у грі'],
    hl_cols: [['good', 'Усе добре, можна літати'], ['you', 'Потрібна твоя допомога'], ['bad', 'Не вийшло, надішли звіт'], ['odd', 'Поломок не знайшла, є поради']] },
  en: { hl_show: 'How to fix mods with Kira', hl_check: 'Check my mods', hl_done: 'Got it', hl_menu: 'Heal my mods',
    hl: [
      ['Meet Kira', 'If a mod does not install or stops working, she finds the cause and fixes it. You do not have to dig through files.'],
      ['Something broke?', 'Kira’s window opens by itself. If you close it, press the green button under the error. She is always in the menu on the left too.'],
      ['Then two buttons', 'Kira checks the folders, mods, DCS files and logs and shows what she found. She changes nothing until you press.'],
      ['Look at the colour', 'It tells you at once what to do.'],
      ['No luck? Send a report', 'Kira packs everything into one file on your desktop. Send it to us and we will sort it out.'],
    ],
    hl_steps: ['Start the check', 'Heal everything', 'Try it in the game'],
    hl_cols: [['good', 'All is well, you can fly'], ['you', 'Your help is needed'], ['bad', 'No luck, send the report'], ['odd', 'Nothing broken, some advice']] },
};
for (const l in HL) Object.assign(L[l], HL[l]);

// what is shown over her hand
const helloArt = [
  () => `<div class="hlflask">${flask('', 96)}${plus(10)}</div>`,
  () => `<div class="hlbtn"><span class="hbtn">${flask('tiny', 24)}${esc(tr('h_try'))}</span>${plus(8, 'around')}</div><div class="hlnav">${flask('tiny', 20)}${esc(tr('hl_menu'))}</div>`,
  () => `<ol class="hlsteps">${tr('hl_steps').map((x, i) => `<li><i>${i < 2 ? i + 1 : tickIcon}</i>${esc(x)}</li>`).join('')}</ol>`,
  () => `<ul class="hlcols">${tr('hl_cols').map(([c, x]) => `<li class="${c}"><i></i>${esc(x)}</li>`).join('')}</ul>`,
  () => `<div class="hlfile">${I.dl('#fff')}<b>${esc(tr('h_file'))}.zip</b></div><div class="hlsup">${SUPPORT.map(([icon, name, url]) => `<button class="btn s" data-open="${url}">${I[icon]()}${name}</button>`).join('')}</div>`,
];

function renderHello() {
  const i = hello.i, all = tr('hl'), last = i === all.length - 1, [t, d] = all[i];
  return `<div class="clask hk"><div class="meet" role="dialog" aria-modal="true" aria-label="${esc(all[0][0])}"><div class="hlp"></div><img class="hlk" src="kira-hello.webp" alt="">
    <div class="hlt"><h2>${esc(t)}</h2><p>${esc(d)}</p>${helloArt[i]()}</div>
    <button class="ar x" data-hlclose aria-label="${esc(tr('h_close'))}">${I.cross('#fff')}</button>
    <div class="hlb"><span class="ndots">${all.map((_, k) => `<button class="${k === i ? 'on' : ''}" data-hlpage="${k}" aria-label="${k + 1}"></button>`).join('')}</span>
      <div>${i ? `<button class="btn" data-hlpage="${i - 1}">${esc(tr('b_prev'))}</button>` : ''}<button class="btn hlgo" ${last ? 'data-hlclose' : `data-hlpage="${i + 1}"`}>${esc(tr(last ? 'hl_done' : 'b_next'))}</button></div></div>
    ${last ? `<button class="btn hlcheck" data-hlcheck>${flask('tiny', 20)}${esc(tr('hl_check'))}</button>` : ''}</div></div>`;
}

// The window is drawn once; turning a page changes only the text, so Kira does not fly in again.
function helloPage(i) {
  const box = document.querySelector('.meet');
  hello = { i };
  if (!box) return render();
  const now = renderHello();
  render.over = now;
  const next = document.createElement('template');
  next.innerHTML = now;
  const fresh = next.content.querySelector('.meet');
  ['.hlt', '.hlb', '.hlcheck'].forEach((q) => { const a = box.querySelector(q), b = fresh.querySelector(q); if (a) a.remove(); if (b) box.append(b); });
}

function helloClose() {
  hello = null;
  ov.news_seen = HELLO_ID;
  call('news_seen', { id: HELLO_ID }).catch((e) => console.error(e));
}

document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-hlpage],[data-hlclose],[data-hlcheck],[data-hlopen]');
  if (!el || el.disabled) return;
  ev.stopPropagation();
  const d = el.dataset;
  if (d.hlpage) return helloPage(Number(d.hlpage));
  if ('hlopen' in d) return helloPage(0);
  helloClose();
  if ('hlcheck' in d) { healStart(); return healScan(); }
  render();
  afterUpdate();
});
document.addEventListener('keydown', (ev) => {
  if (!hello || !document.querySelector('.meet')) return;
  ev.stopImmediatePropagation();
  if (ev.key === 'Escape') { helloClose(); render(); afterUpdate(); }
  if (ev.key === 'ArrowRight' && hello.i < tr('hl').length - 1) helloPage(hello.i + 1);
  if (ev.key === 'ArrowLeft' && hello.i) helloPage(hello.i - 1);
}, true);
