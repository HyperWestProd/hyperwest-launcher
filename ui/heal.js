// The healer: a window that looks for what is broken, repairs it with one button and, if it cannot, packs a report for us.
// What is checked and repaired is in heal.rs; here are the order of the steps, the window and the texts of every finding.
// heal: { step: 'ask' | 'scan' | 'found' | 'fix' | 'ok' | 'well' | 'tips' | 'still' | 'pack' | 'saved', hurt: the player has a problem (and is not just checking), ids, text, at, finds, notes, tries, doing, errs: {mod id: text}, past, bad, path, err }
let heal = null;
const H_STEPS = ['places', 'computer', 'game', 'mods', 'internet', 'logs'];
const H_OPEN = { folders: 1, disk: 1, other_place: 1, key: 1 }; // these buttons lead to a place in the launcher

const HT = {
  ru: {
    h_nav: 'Вылечить моды', h_try: 'Попробовать починить', h_close: 'Закрыть', h_again: 'Проверить ещё раз', h_heal: 'Вылечить', h_heal_n: (n) => `Вылечить всё (${n})`,
    h_ask_t: 'Починим моды?', h_ask_d: 'Проверю моды, папки, файлы DCS и логи. Без твоего согласия ничего не меняю.', h_go: 'Начать анализ',
    h_scan_t: 'Ищу, что болит', h_places: 'Папки и запущенные программы', h_computer: 'Место на диске и доступ к файлам', h_game: 'Файлы самолётов в DCS', h_mods: 'Файлы модов', h_internet: 'Связь с сервером модов', h_logs: 'Логи DCS',
    h_found_t: (n) => `Нашла ${n} ${many(n, 'проблему', 'проблемы', 'проблем')}`, h_found_d: 'Отмеченное колбой вылечу сама. Остальное подскажу, как сделать.', h_found_dcs: 'Сначала закрой DCS, потом вылечу остальное.', h_found_you: 'Сама это сделать не могу. Сделай по подсказке и нажми «Проверить ещё раз».',
    h_fix_t: 'Лечу', h_fix_d: 'Не закрывай лаунчер и не запускай DCS.',
    h_ok_t: 'Готово, проверяй!', h_ok_d: 'Запусти DCS и посмотри. Если проблема осталась, нажми «Не помогло».', h_ok_did: 'Что я сделала',
    h_tips_t: 'Странно, поломок не нашла', h_tips_d: 'Папки и файлы в порядке. Попробуй по порядку:',
    h_tips: ['Полностью закрой DCS и перезагрузи компьютер.', 'Открой антивирус и посмотри карантин. Если там есть файлы HyperWest Mods, верни их.', 'Зайди в одиночную миссию. Если там мод работает, а на сервере нет, значит сервер не пускает изменённые файлы.', 'Проверь кнопки мода в настройках управления DCS.', 'Если ставил другие моды на этот же самолёт, убери их на время.'],
    h_done: 'Сделал, проверь ещё раз',
    h_pack_t: 'Сама не справилась', h_pack_d: 'Сохрани отчёт и отправь его нам. По нему мы найдём причину.', h_pack_in: 'Имя пользователя Windows, IP-адреса, почту и ссылки я уберу. Игровые ники и названия миссий в логах останутся.',
    h_save: 'Сохранить отчёт', h_packing: 'Собираю отчёт', h_report: 'Собрать отчёт', h_saved_t: 'Теперь отправь отчёт', h_saved_d: 'Файл готов. Перетащи его в чат в Telegram или Discord.', h_folder: 'Показать файл', h_file: 'Отчёт HyperWest',
    h_err: (e) => `Не получилось: ${e}`, h_did_mod: (x) => `Поставила заново: ${x}`, h_did_web_on: 'Закрыла зависший браузер iPad', h_did_read_only: 'Открыла файлы для записи', h_did_dcs_on: 'Закрыла DCS',
    h_scan_d: 'Обычно это занимает меньше минуты.', h_scanning: 'Анализ', h_healing: 'Лечу', h_fine: 'Отлично', h_nohelp: 'Не помогло', h_saveas: 'Выбрать папку', h_on_desk: 'На рабочем столе', h_in_folder: 'Здесь',
    h_pack_do: ['Нажми «Сохранить отчёт». Файл ляжет на рабочий стол.', 'Отправь его нам в Telegram или Discord.'], h_you_t: 'Нужна твоя помощь', h_err_t: 'Ошибка',
    h_auto_t: (n) => (n === 1 ? 'Мод перестал работать' : 'Моды перестали работать'), h_auto_d: 'Заметила это при проверке. Скорее всего, обновилась DCS. Нажми, и я поставлю всё заново.',
    h_chk_t: 'Проверим моды?', h_well_t: 'Всё хорошо!', h_well_0: 'Моды ещё не стоят, а папки и DCS в порядке. Можно ставить.', h_hurt: 'В игре что-то не работает', h_told_t: 'Попробуй вот это', h_still_t: 'Теперь всё работает?', h_still_d: 'Файлы и папки в порядке. Запусти DCS и проверь мод в игре.', h_still_y: 'Да, работает', h_still_n: 'Нет, собрать отчёт', h_still_b: 'Показать советы', h_well_d: (n) => `Проверила ${n} ${many(n, 'мод', 'мода', 'модов')}, поломок нет. Можно летать.`,
    f: {
      dcs_on: ['DCS запущен', 'Пока игра открыта, моды не поставить. Если её не видно, она зависла в фоне. Несохранённое в игре пропадёт.', 'Закрыть DCS'],
      web_on: ['Завис браузер iPad', 'Он держит файлы мода и мешает установке.'],
      folders: ['Выбраны не те папки', 'Моды ставятся туда, где игра их не видит.', 'Исправить папки'],
      other_place: ['Ты летаешь в другой DCS', (x) => `Последний раз игра запускалась с папкой ${x}, а моды стоят в другой.`, 'Открыть настройки'],
      disk: ['Мало места на диске', (x) => `На диске ${x} меньше 3 ГБ. Спутниковая карта для iPad может занять до 2 ГБ.`, 'Открыть очистку'],
      read_only: ['Файлы закрыты для записи', (x) => `Игра или Windows запретили менять ${x}.`],
      no_ps: ['Windows не даёт запустить установщик', 'PowerShell запрещён антивирусом или настройками компьютера. Отключи запрет PowerShell в антивирусе. На рабочем ПК это делает администратор.'],
      no_write: ['Windows не даёт записать файлы', (x) => `Закрыто: ${x}. Обычно это «Контролируемый доступ к папкам». Добавь лаунчер и PowerShell в разрешённые приложения.`, 'Открыть защиту Windows'],
      game_steam: ['В DCS не хватает файлов самолёта', (x) => `Нет ${x}. Steam проверит игру и докачает их. Дождись конца проверки.`, 'Проверить игру в Steam'],
      game_files: ['В DCS не хватает файлов самолёта', (x) => `Нет ${x}. Починка DCS докачает их. Дождись конца починки.`, 'Запустить починку DCS'],
      pack: [(x) => `${x}: повреждены скачанные файлы`, 'Скачаю их заново и поставлю мод. Если повторится, файлы забирает антивирус.'],
      broken: [(x) => `${x}: мод сломан`, 'Такое бывает после обновления DCS. Поставлю заново.'],
      failed: [(x) => `${x}: не установился`, 'Уберу остатки, скачаю свежую копию и поставлю с нуля.'],
      need: [(x) => `Не хватает: ${x}`, 'Без него бомбы не ставятся. Поставлю его первым.'],
      old: [(x) => `${x}: старая версия`, 'Поставлю новую.'],
      again: [(x) => `${x}: всё ещё не ставится`, (x, e) => e],
      offline: ['Нет связи с сервером модов', 'Проверь интернет или попробуй с VPN. Без связи скачать моды не получится.'],
      key: ['Код доступа изменился', 'Введи новый код, и лаунчер снова сможет скачивать моды.', 'Ввести код'],
      lu: ['Вышел новый лаунчер', (x) => `Обнови до ${x}: в новой версии часть ошибок уже исправлена.`, 'Обновить'],
    },
  },
  uk: {
    h_nav: 'Вилікувати моди', h_try: 'Спробувати полагодити', h_close: 'Закрити', h_again: 'Перевірити ще раз', h_heal: 'Вилікувати', h_heal_n: (n) => `Вилікувати все (${n})`,
    h_ask_t: 'Полагодимо моди?', h_ask_d: 'Перевірю моди, теки, файли DCS і логи. Без твоєї згоди нічого не змінюю.', h_go: 'Почати аналіз',
    h_scan_t: 'Шукаю, що болить', h_places: 'Теки та запущені програми', h_computer: 'Місце на диску й доступ до файлів', h_game: 'Файли літаків у DCS', h_mods: 'Файли модів', h_internet: 'Звʼязок із сервером модів', h_logs: 'Логи DCS',
    h_found_t: (n) => `Знайшла ${n} ${many(n, 'проблему', 'проблеми', 'проблем')}`, h_found_d: 'Позначене колбою вилікую сама. Решту підкажу, як зробити.', h_found_dcs: 'Спочатку закрий DCS, потім вилікую решту.', h_found_you: 'Сама це зробити не можу. Зроби за підказкою й натисни «Перевірити ще раз».',
    h_fix_t: 'Лікую', h_fix_d: 'Не закривай лаунчер і не запускай DCS.',
    h_ok_t: 'Готово, перевіряй!', h_ok_d: 'Запусти DCS і подивись. Якщо проблема лишилася, натисни «Не допомогло».', h_ok_did: 'Що я зробила',
    h_tips_t: 'Дивно, поломок не знайшла', h_tips_d: 'Теки й файли в порядку. Спробуй по черзі:',
    h_tips: ['Повністю закрий DCS і перезавантаж компʼютер.', 'Відкрий антивірус і подивись карантин. Якщо там є файли HyperWest Mods, поверни їх.', 'Зайди в одиночну місію. Якщо там мод працює, а на сервері ні, значить сервер не пускає змінені файли.', 'Перевір кнопки мода в налаштуваннях керування DCS.', 'Якщо ставив інші моди на цей самий літак, прибери їх на час.'],
    h_done: 'Зробив, перевір ще раз',
    h_pack_t: 'Сама не впоралася', h_pack_d: 'Збережи звіт і надішли його нам. За ним ми знайдемо причину.', h_pack_in: 'Імʼя користувача Windows, IP-адреси, пошту й посилання я приберу. Ігрові ніки та назви місій у логах залишаться.',
    h_save: 'Зберегти звіт', h_packing: 'Збираю звіт', h_report: 'Зібрати звіт', h_saved_t: 'Тепер надішли звіт', h_saved_d: 'Файл готовий. Перетягни його в чат у Telegram або Discord.', h_folder: 'Показати файл', h_file: 'Звіт HyperWest',
    h_err: (e) => `Не вдалося: ${e}`, h_did_mod: (x) => `Встановила заново: ${x}`, h_did_web_on: 'Закрила завислий браузер iPad', h_did_read_only: 'Відкрила файли для запису', h_did_dcs_on: 'Закрила DCS',
    h_scan_d: 'Зазвичай це займає менше хвилини.', h_scanning: 'Аналіз', h_healing: 'Лікую', h_fine: 'Чудово', h_nohelp: 'Не допомогло', h_saveas: 'Вибрати теку', h_on_desk: 'На робочому столі', h_in_folder: 'Тут',
    h_pack_do: ['Натисни «Зберегти звіт». Файл зʼявиться на робочому столі.', 'Надішли його нам у Telegram або Discord.'], h_you_t: 'Потрібна твоя допомога', h_err_t: 'Помилка',
    h_auto_t: (n) => (n === 1 ? 'Мод перестав працювати' : 'Моди перестали працювати'), h_auto_d: 'Помітила це під час перевірки. Найімовірніше, оновилася DCS. Натисни, і я поставлю все заново.',
    h_chk_t: 'Перевіримо моди?', h_well_t: 'Усе добре!', h_well_0: 'Моди ще не стоять, а теки й DCS у порядку. Можна ставити.', h_hurt: 'У грі щось не працює', h_told_t: 'Спробуй ось це', h_still_t: 'Тепер усе працює?', h_still_d: 'Файли й теки в порядку. Запусти DCS і перевір мод у грі.', h_still_y: 'Так, працює', h_still_n: 'Ні, зібрати звіт', h_still_b: 'Показати поради', h_well_d: (n) => `Перевірила ${n} ${many(n, 'мод', 'моди', 'модів')}, поломок немає. Можна літати.`,
    f: {
      dcs_on: ['DCS запущено', 'Поки гра відкрита, моди не встановити. Якщо її не видно, вона зависла у фоні. Незбережене в грі пропаде.', 'Закрити DCS'],
      web_on: ['Завис браузер iPad', 'Він тримає файли мода й заважає встановленню.'],
      folders: ['Вибрано не ті теки', 'Моди ставляться туди, де гра їх не бачить.', 'Виправити теки'],
      other_place: ['Ти літаєш в іншій DCS', (x) => `Останній раз гра запускалася з текою ${x}, а моди стоять в іншій.`, 'Відкрити налаштування'],
      disk: ['Мало місця на диску', (x) => `На диску ${x} менше 3 ГБ. Супутникова карта для iPad може зайняти до 2 ГБ.`, 'Відкрити очищення'],
      read_only: ['Файли закриті для запису', (x) => `Гра або Windows заборонили змінювати ${x}.`],
      no_ps: ['Windows не дає запустити інсталятор', 'PowerShell заборонено антивірусом або налаштуваннями компʼютера. Вимкни заборону PowerShell в антивірусі. На робочому ПК це робить адміністратор.'],
      no_write: ['Windows не дає записати файли', (x) => `Закрито: ${x}. Зазвичай це «Контрольований доступ до папок». Додай лаунчер і PowerShell до дозволених програм.`, 'Відкрити захист Windows'],
      game_steam: ['У DCS бракує файлів літака', (x) => `Немає ${x}. Steam перевірить гру й докачає їх. Дочекайся кінця перевірки.`, 'Перевірити гру в Steam'],
      game_files: ['У DCS бракує файлів літака', (x) => `Немає ${x}. Відновлення DCS докачає їх. Дочекайся кінця відновлення.`, 'Запустити відновлення DCS'],
      pack: [(x) => `${x}: пошкоджено завантажені файли`, 'Завантажу їх заново й поставлю мод. Якщо повториться, файли забирає антивірус.'],
      broken: [(x) => `${x}: мод зламано`, 'Таке буває після оновлення DCS. Поставлю заново.'],
      failed: [(x) => `${x}: не встановився`, 'Приберу залишки, завантажу свіжу копію й поставлю з нуля.'],
      need: [(x) => `Бракує: ${x}`, 'Без нього бомби не ставляться. Поставлю його першим.'],
      old: [(x) => `${x}: стара версія`, 'Поставлю нову.'],
      again: [(x) => `${x}: усе ще не ставиться`, (x, e) => e],
      offline: ['Немає звʼязку із сервером модів', 'Перевір інтернет або спробуй з VPN. Без звʼязку завантажити моди не вийде.'],
      key: ['Код доступу змінився', 'Введи новий код, і лаунчер знову зможе завантажувати моди.', 'Ввести код'],
      lu: ['Вийшов новий лаунчер', (x) => `Онови до ${x}: у новій версії частину помилок уже виправлено.`, 'Оновити'],
    },
  },
  en: {
    h_nav: 'Heal my mods', h_try: 'Try to fix it', h_close: 'Close', h_again: 'Check again', h_heal: 'Heal', h_heal_n: (n) => `Heal everything (${n})`,
    h_ask_t: 'Shall we fix the mods?', h_ask_d: 'I will check the mods, folders, DCS files and logs. I change nothing without your consent.', h_go: 'Start the check',
    h_scan_t: 'Looking for what hurts', h_places: 'Folders and running programs', h_computer: 'Disk space and access to files', h_game: 'Aircraft files in DCS', h_mods: 'Files of the mods', h_internet: 'Connection to the mod server', h_logs: 'DCS logs',
    h_found_t: (n) => `I found ${n} problem${n === 1 ? '' : 's'}`, h_found_d: 'I heal the ones marked with a flask. For the rest I tell you what to do.', h_found_dcs: 'Close DCS first, then I heal the rest.', h_found_you: 'I cannot do this myself. Follow the hint and press “Check again”.',
    h_fix_t: 'Healing', h_fix_d: 'Do not close the launcher and do not start DCS.',
    h_ok_t: 'Done, try it!', h_ok_d: 'Start DCS and take a look. If the problem is still there, press “It did not help”.', h_ok_did: 'What I did',
    h_tips_t: 'Strange, nothing is broken', h_tips_d: 'The folders and files are fine. Try this, one by one:',
    h_tips: ['Close DCS completely and restart the computer.', 'Open your antivirus and look into the quarantine. If files of HyperWest Mods are there, restore them.', 'Start a single player mission. If the mod works there but not on a server, the server does not accept changed files.', 'Check the keys of the mod in the DCS control settings.', 'If you have other mods for the same aircraft, take them off for a while.'],
    h_done: 'Done, check again',
    h_pack_t: 'I could not fix it', h_pack_d: 'Save the report and send it to us. It shows us the cause.', h_pack_in: 'I remove your Windows user name, IP addresses, mail and links. Player names and mission names stay in the logs.',
    h_save: 'Save the report', h_packing: 'Packing the report', h_report: 'Make a report', h_saved_t: 'Now send the report', h_saved_d: 'The file is ready. Drag it into the chat on Telegram or Discord.', h_folder: 'Show the file', h_file: 'HyperWest report',
    h_err: (e) => `It did not work: ${e}`, h_did_mod: (x) => `Installed again: ${x}`, h_did_web_on: 'Closed the stuck iPad browser', h_did_read_only: 'Opened the files for writing', h_did_dcs_on: 'Closed DCS',
    h_scan_d: 'It usually takes less than a minute.', h_scanning: 'Checking', h_healing: 'Healing', h_fine: 'Great', h_nohelp: 'It did not help', h_saveas: 'Choose a folder', h_on_desk: 'On your desktop', h_in_folder: 'Here',
    h_pack_do: ['Press “Save the report”. The file goes to your desktop.', 'Send it to us on Telegram or Discord.'], h_you_t: 'I need your help', h_err_t: 'Error',
    h_auto_t: (n) => (n === 1 ? 'A mod stopped working' : 'Mods stopped working'), h_auto_d: 'I noticed it during a check. Most likely DCS was updated. Press the button and I will install it again.',
    h_chk_t: 'Shall we check the mods?', h_well_t: 'All is well!', h_well_0: 'No mods are installed yet, and the folders and DCS are fine. Go ahead.', h_hurt: 'Something does not work in the game', h_told_t: 'Try this', h_still_t: 'Does it work now?', h_still_d: 'The files and folders are fine. Start DCS and try the mod in the game.', h_still_y: 'Yes, it works', h_still_n: 'No, make a report', h_still_b: 'Show the advice', h_well_d: (n) => `${n} mod${n === 1 ? '' : 's'} checked, nothing is broken. You can fly.`,
    f: {
      dcs_on: ['DCS is running', 'Mods cannot be installed while the game is open. If you do not see it, it is stuck in the background. Anything unsaved in the game is lost.', 'Close DCS'],
      web_on: ['The iPad browser is stuck', 'It holds the files of the mod and blocks the install.'],
      folders: ['Wrong folders are chosen', 'The mods go where the game does not see them.', 'Fix the folders'],
      other_place: ['You fly another DCS', (x) => `The game last ran with the folder ${x}, but the mods are in another one.`, 'Open settings'],
      disk: ['Little disk space', (x) => `Drive ${x} has less than 3 GB. The satellite map of the iPad can take up to 2 GB.`, 'Open cleanup'],
      read_only: ['Files are write-protected', (x) => `The game or Windows does not let anyone change ${x}.`],
      no_ps: ['Windows does not run the installer', 'PowerShell is blocked by an antivirus or by the settings of this PC. Lift the block on PowerShell in the antivirus. On a work PC the administrator does it.'],
      no_write: ['Windows does not let files be written', (x) => `Blocked: ${x}. Usually it is “Controlled folder access”. Add the launcher and PowerShell to the allowed apps.`, 'Open Windows Security'],
      game_steam: ['DCS lacks files of an aircraft', (x) => `${x} is missing. Steam checks the game and downloads them. Wait until it is done.`, 'Verify the game in Steam'],
      game_files: ['DCS lacks files of an aircraft', (x) => `${x} is missing. DCS Repair downloads them. Wait until it is done.`, 'Start DCS Repair'],
      pack: [(x) => `${x}: the downloaded files are damaged`, 'I will download them again and install the mod. If it happens again, an antivirus takes the files.'],
      broken: [(x) => `${x}: the mod is broken`, 'This happens after a DCS update. I will install it again.'],
      failed: [(x) => `${x}: did not install`, 'I will clear what is left, download a fresh copy and install it from scratch.'],
      need: [(x) => `Missing: ${x}`, 'The bombs are not installed without it. I will put it in first.'],
      old: [(x) => `${x}: an old version`, 'I will install the new one.'],
      again: [(x) => `${x}: still does not install`, (x, e) => e],
      offline: ['No connection to the mod server', 'Check your internet or try a VPN. Mods cannot be downloaded without it.'],
      key: ['The access code has changed', 'Enter the new code, and the launcher can download mods again.', 'Enter the code'],
      lu: ['A new launcher is out', (x) => `Update to ${x}: some errors are already fixed in it.`, 'Update'],
    },
  },
};
for (const l in HT) Object.assign(L[l], HT[l]);

// ------------------------------------------------------------ drawing
// The flask: the liquid changes its colour, bubbles rise, and it shakes while the healer works.
const flask = (cls = '', s = 120) => `<svg class="flask ${cls}" width="${s}" height="${s}" viewBox="0 0 120 120" aria-hidden="true">
  <defs><clipPath id="fl-in"><path d="M50 16v32L24 92a10 10 0 0 0 9 15h54a10 10 0 0 0 9-15L70 48V16z"/></clipPath></defs>
  <ellipse class="fl-glow" cx="60" cy="82" rx="46" ry="34"/>
  <g class="fl-body"><g clip-path="url(#fl-in)"><rect width="120" height="120" fill="rgba(255,255,255,.07)"/>
    <path class="fl-liq" d="M-60 70q15-7 30 0t30 0 30 0 30 0 30 0 30 0 30 0 30 0V125H-60z"/>
    <g class="fl-bub"><circle cx="45" cy="104" r="4"/><circle cx="62" cy="106" r="3"/><circle cx="76" cy="103" r="5"/><circle cx="55" cy="107" r="2.500"/></g></g>
  <path d="M50 16v32L24 92a10 10 0 0 0 9 15h54a10 10 0 0 0 9-15L70 48V16" fill="none" stroke="#fff" stroke-width="4" stroke-linejoin="round"/><path d="M44 14h32" stroke="#fff" stroke-width="6" stroke-linecap="round"/><path d="M36 92l13-22" stroke="#fff" stroke-width="4" stroke-linecap="round" opacity=".5"/></g></svg>`;

const hVal = (x, ...a) => (typeof x === 'function' ? x(...a) : x);
const autoFinds = () => heal.finds.filter((f) => f.fix === 'auto');
function findRow(f, i) {
  const [t, d, b] = tr('f')[f.id] || [f.id, ''], auto = f.fix === 'auto';
  return `<li class="${auto ? 'auto' : f.id === 'again' ? 'err' : ''}"><i>${auto ? flask('tiny', 26) : I.warn('#FBBF24')}</i><div><b>${esc(hVal(t, f.arg))}</b><small>${esc(hVal(d, f.arg, f.err || ''))}</small>${b ? `<button class="btn s" data-hopen="${i}" ${busy ? 'disabled' : ''}>${esc(b)}</button>` : ''}</div></li>`;
}

// The window stands in the middle, Kira is a picture at its right side; the left half is for the text, so nothing runs over her.
// The frame is drawn once; healPaint changes only what is new, so nothing jumps and no animation starts again in the middle.
const plus = (n, cls = '') => `<span class="hfx ${cls}" aria-hidden="true">${'<i></i>'.repeat(n)}</span>`;
const alarm = '<svg class="alarm" viewBox="0 0 120 120" aria-hidden="true"><path d="M60 14 112 104H8z" fill="#FF2D46" stroke="#fff" stroke-width="7" stroke-linejoin="round"/><path d="M60 46v28" stroke="#fff" stroke-width="10" stroke-linecap="round"/><circle cx="60" cy="90" r="6" fill="#fff"/></svg>';
const renderHeal = () => `<div class="clask hk"><div class="kira" role="dialog" aria-modal="true" aria-label="${esc(tr('h_nav'))}"><div class="kp">
  <div class="khead"><div class="kh">${flask('', 92)}${alarm}${plus(10)}<span class="huh" aria-hidden="true"><i>?</i><i>?</i><i>?</i><i>?</i></span></div><div class="ktitle"></div></div>
  <div class="htext"></div><div class="kgo"></div><div class="hfoot"></div></div>
  <img class="kpic" src="kira.webp" alt=""><button class="ar x" data-h="close" aria-label="${esc(tr('h_close'))}">${I.cross('#fff')}</button></div></div>`;
const errBox = (x) => (x ? `<div class="errb" role="alert"><b>${I.warn('#FF8A96')}${esc(tr('h_err_t'))}</b>${esc(x)}</div>` : '');

function healPaint() {
  const box = document.querySelector('.kira'), h = heal;
  if (!h || !box) return;
  const s = h.step, work = s === 'scan' || s === 'fix' || !!h.packing;
  let title = '';
  const head = (t, d) => { title = `<h2>${esc(t)}</h2>${d ? `<p class="hd">${esc(d)}</p>` : ''}`; return ''; };
  const err = h.err ? errBox(h.err) : '';
  let mood = { ok: 'good', well: 'good', still: 'odd', saved: 'you', pack: 'bad', tips: 'odd' }[s] || '', body = '', main = null, side = []; // main: [action, text], side: the quiet buttons
  if (s === 'ask') { body = head(tr(h.hurt ? 'h_ask_t' : 'h_chk_t'), tr('h_ask_d')) + errBox(h.text); main = ['scan', tr('h_go')]; }
  if (s === 'scan') { body = `${head(tr('h_scan_t'), tr('h_scan_d'))}<ul class="fsteps">${H_STEPS.map((x, i) => `<li class="${i < h.at ? 'ok' : i === h.at ? 'now' : ''}"><i>${i < h.at ? tickIcon : i === h.at ? spinner : ''}</i>${esc(tr('h_' + x))}</li>`).join('')}</ul>`; main = ['', tr('h_scanning')]; }
  if (s === 'found') {
    const dcs = h.finds.some((f) => f.id === 'dcs_on'), n = dcs ? 0 : autoFinds().length; // nothing can be installed while DCS runs
    body = `${head(h.auto ? tr('h_auto_t', h.finds.length) : n ? tr('h_found_t', h.finds.length) : tr('h_you_t'), tr(h.auto ? 'h_auto_d' : dcs ? 'h_found_dcs' : n ? 'h_found_d' : 'h_found_you'))}<ul class="hfind">${h.finds.map(findRow).join('')}</ul>${err}`;
    main = n ? ['fix', n > 1 ? tr('h_heal_n', n) : tr('h_heal')] : ['scan', tr('h_again')];
    mood = n ? '' : 'you';
    if (h.tries > 1) side = [['pack', tr('h_report')]];
  }
  if (s === 'fix') { body = `${head(tr('h_fix_t'), tr('h_fix_d'))}<ul class="fsteps">${h.todo.map((f, i) => { const now = i === h.at, p = now && f.mod_id && prog ? prog[f.mod_id] : undefined; return `<li class="${i < h.at ? 'ok' : now ? 'now' : ''}"><i>${i < h.at ? (f.err ? crossIcon : tickIcon) : now ? spinner : ''}</i><span>${esc(f.mod_id ? f.arg : hVal(tr('f')[f.id][0], f.arg))}${p !== undefined ? `<small>${esc(progText(p))}</small>` : ''}</span></li>`; }).join('')}</ul>`; main = ['', tr('h_healing')]; }
  if (s === 'ok') { body = `${head(tr('h_ok_t'), tr('h_ok_d'))}${h.did.length ? `<p class="hs">${esc(tr('h_ok_did'))}</p><ul class="fsteps">${[...new Set(h.did)].map((x) => `<li class="ok"><i>${tickIcon}</i>${esc(x)}</li>`).join('')}</ul>` : ''}`; main = ['close', tr('h_fine')]; side = [['pack', tr('h_nohelp')]]; }
  if (s === 'well') { // nothing hurt and nothing found: good news, not a riddle
    const n = ov.mods.filter(isInst).length;
    body = `${head(tr('h_well_t'), tr(n ? 'h_well_d' : 'h_well_0', n))}<ul class="fsteps">${H_STEPS.map((x) => `<li class="ok"><i>${tickIcon}</i>${esc(tr('h_' + x))}</li>`).join('')}</ul>`;
    main = ['close', tr('h_fine')]; side = [['hurt', tr('h_hurt')]];
  }
  if (s === 'still') { body = head(tr('h_still_t'), tr('h_still_d')); main = ['close', tr('h_still_y')]; side = [['pack', tr('h_still_n')], ['tips', tr('h_still_b')]]; }
  if (s === 'tips') { body = `${head(tr(h.told ? 'h_told_t' : 'h_tips_t'), tr('h_tips_d'))}<ol class="htips">${tr('h_tips').map((x) => `<li>${esc(x)}</li>`).join('')}</ol>`; main = ['scan', tr('h_done')]; side = [['pack', tr('h_report')]]; }
  if (s === 'pack') { body = `${head(tr('h_pack_t'), tr('h_pack_d'))}${errBox([...new Set(Object.values(h.errs))].join(' ') || h.text)}<ol class="hdo">${tr('h_pack_do').map((x) => `<li>${esc(x)}</li>`).join('')}</ol><p class="hsm">${esc(tr('h_pack_in'))}</p>${err}`; main = h.packing ? ['', tr('h_packing')] : ['save', tr('h_save')]; if (!h.packing) side = [['saveas', tr('h_saveas')], ['scan', tr('h_again')]]; }
  if (s === 'saved') { body = `${head(tr('h_saved_t'), tr('h_saved_d'))}<p class="hq path"><small>${esc(tr(h.desk ? 'h_on_desk' : 'h_in_folder'))}</small>${esc(h.desk ? h.path.split(/[\\/]/).pop() : h.path)}</p><div class="hsup">${SUPPORT.map(([icon, name, url]) => `<button class="btn s" data-open="${url}">${I[icon]()}${name}</button>`).join('')}</div>`; main = ['folder', tr('h_folder')]; side = [['close', tr('h_close')]]; }
  box.className = `kira ${mood} at-${s} ${work ? 'work' : ''}`;
  put(box.querySelector('.ktitle'), title);
  const text = box.querySelector('.htext'), top = text.scrollTop, same = text.step === s;
  if (put(text, body)) {
    text.scrollTop = same ? top : 0;
    if (!same) { text.classList.remove('in'); void text.offsetWidth; text.classList.add('in'); }
  }
  text.step = s;
  put(box.querySelector('.hfoot'), side.map(([k, l]) => `<button class="btn s" data-h="${k}">${esc(l)}</button>`).join(''));
  // the same big button all the way: it is pressed, fills up, and offers the next step
  const go = box.querySelector('.kgo');
  put(go, work ? '<button class="hgo" disabled><b></b><span></span></button>' : `<button class="hgo ready" data-h="${main[0]}"><span>${esc(main[1])}</span></button>${main[0] !== 'save' && mood !== 'you' && mood !== 'odd' ? plus(8, 'around') : ''}`);
  if (work) { go.label = main[1]; healFill(); }
}
function healFill(part = 0) {
  const go = document.querySelector('.kgo'), h = heal, bar = go && go.querySelector('b');
  if (!bar) return;
  const pct = h.packing ? 100 : Math.round(100 * (h.step === 'scan' ? (h.at + (h.end ? 1 : 0)) / H_STEPS.length : (h.at + part) / h.todo.length));
  bar.style.width = `${pct}%`;
  go.querySelector('span').textContent = h.packing ? go.label : `${go.label} ${pct}%`;
}
// under a failed install: pops up once, then only sparkles
function healBtn() {
  const key = fails.map((f) => f.text).join('|');
  if (healBtn.key !== key) { healBtn.key = key; healBtn.at = Date.now(); }
  return `<span class="hwrap ${Date.now() - healBtn.at < 900 ? 'pop' : ''}"><button class="hbtn" data-heal>${flask('tiny', 24)}${esc(tr('h_try'))}</button>${plus(8, 'around')}</span>`;
}

// ------------------------------------------------------------ work
const healWait = (ms) => new Promise((r) => setTimeout(r, ms));

async function healScan() {
  const h = heal;
  Object.assign(h, { step: 'scan', auto: false, at: 0, err: '', bad: false, end: false, finds: [], notes: [], tries: h.tries + 1 });
  render();
  for (const [i, step] of H_STEPS.entries()) {
    h.at = i; render();
    try {
      // a step is seen for a moment even when it is over at once; a stuck one does not stop the rest
      const [got] = await Promise.all([within(60000, call('heal_scan', { step, ids: h.ids })), healWait(450)]);
      got.forEach((f) => (f.fix === 'note' ? h.notes : h.finds).push(f));
    } catch (e) { h.bad = true; h.notes.push({ id: `${step}: ${e}` }); }
    if (heal !== h) return;
    if (h.finds.some((f) => f.id === 'folders')) break; // the rest would look into wrong folders
  }
  if (h.at === H_STEPS.length - 1) { h.end = true; healFill(); await healWait(450); if (heal !== h) return; } // the button is seen full
  try { await within(8000, checkLauncher()); } catch (e) { /* no answer: what was known before is used */ } // it may have come out while this one was open
  if (heal !== h) return;
  if (lu && lu.available) h.finds.push({ id: 'lu', fix: 'open', arg: lu.latest });
  // what one round of healing did not help with is not promised again
  h.finds.forEach((f) => { if (f.mod_id && h.errs[f.mod_id]) Object.assign(f, { id: 'again', fix: 'you', err: h.errs[f.mod_id] }); });
  // the server matters only if something has to be downloaded, and a running game is no trouble for a player who only checks
  if (!h.finds.some((f) => f.mod_id)) h.finds = h.finds.filter((f) => f.id !== 'offline' && (h.hurt || f.id !== 'dcs_on'));
  h.notes.push(...h.finds.map((f) => ({ ...f })));
  const had = h.finds.length > 0; // found before and gone now: it is repaired, whoever did it
  h.step = h.finds.length ? (h.tries > 1 && h.finds.every((f) => f.id === 'again') ? 'pack' : 'found') : h.bad ? 'pack' : h.did.length || h.had ? 'ok' : !h.hurt ? 'well' : h.tries > 1 ? 'still' : 'tips';
  h.had = h.had || had;
  render();
}

// the player has changed something, so what failed before gets another chance; the report still knows about it
function healAgain() {
  Object.entries(heal.errs).forEach(([id, e]) => heal.past.push(`${id}: ${e}`));
  heal.errs = {};
  return healScan();
}

async function healFix() {
  const h = heal;
  if (busy || h.step !== 'found') return;
  h.todo = autoFinds();
  // what a bomb needs goes in before it
  const have = new Set(h.todo.map((f) => f.mod_id));
  h.todo = h.todo.flatMap((f) => (f.mod_id ? withNeeds([f.mod_id]).filter((id) => id === f.mod_id || !have.has(id)).map((id) => { have.add(id); return id === f.mod_id ? f : { id: 'old', fix: 'auto', arg: byId(id).title, mod_id: id }; }) : [f]));
  busy = 'planes';
  Object.assign(h, { step: 'fix', at: 0, err: '' });
  render();
  let key = false;
  for (const [i, f] of h.todo.entries()) {
    h.at = i;
    if (f.mod_id) prog = { [f.mod_id]: 'wait' };
    render();
    try {
      if (f.mod_id) { ov = await call('heal_mod', { modId: f.mod_id }); delete h.errs[f.mod_id]; h.did.push(tr('h_did_mod', f.arg)); }
      else { await call('heal_fix', { id: f.id }); h.did.push(tr('h_did_' + f.id)); }
    } catch (e) {
      if (String(e) === KEY_REQUIRED) { key = true; break; }
      f.err = String(e);
      if (f.mod_id) h.errs[f.mod_id] = f.err;
      appendLog(`${f.arg || f.id}: ${e}`);
    }
  }
  prog = null; busy = null;
  if (key) { heal = null; render(); return keyThenRefresh(); }
  try { ov = await call('get_overview'); } catch (e) { console.error(e); }
  return healScan(); // not "done" on its own word: everything is looked at once more
}

async function healOpen(f) {
  const go = (name) => { heal = null; page = { name }; openG = ''; render(); };
  if (f.id === 'folders') { heal = null; render(); return askFix(); }
  if (f.id === 'disk') { go('cleanup'); return clLoad(); }
  if (f.id === 'other_place') { go('settings'); loadStats(); return loadFolders(); }
  if (f.id === 'key') { heal = null; render(); return keyThenRefresh(); }
  if (f.id === 'lu') { heal = null; render(); return updateLauncher(); }
  const h = heal;
  h.err = '';
  try {
    if (f.id !== 'dcs_on') return await call('heal_open', { what: f.id });
    busy = 'all'; render();
    await call('heal_fix', { id: 'dcs_on' });
    busy = null;
    h.did.push(tr('h_did_dcs_on'));
    return healAgain();
  } catch (e) { busy = null; h.err = String(e); render(); }
}

// only the text is changed: a full redraw with every percent would freeze the flask
function healStage(s) { const el = document.querySelector('.healer .fsteps .now small'); if (el) el.textContent = progText(s); healFill(typeof s === 'number' ? s * 0.004 : (PCT[s] || 0) / 100); }

// own: the player chooses the folder; otherwise the report goes to the desktop, where it is easy to find
async function healSave(own) {
  const h = heal, d = new Date(), two = (n) => String(n).padStart(2, '0');
  const name = `${tr('h_file')} ${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}-${two(d.getMinutes())}.zip`;
  h.err = '';
  try {
    let path = 'C:\\Users\\pilot\\Desktop\\' + name;
    if (T) path = own ? await T.dialog.save({ defaultPath: name, filters: [{ name: 'ZIP', extensions: ['zip'] }] }) : await T.path.join(await T.path.desktopDir(), name);
    if (!path) return;
    if (!/\.zip$/i.test(path)) path += '.zip';
    h.packing = true; render();
    const errs = [...new Set([...h.past, ...Object.entries(h.errs).map(([id, e]) => `${id}: ${e}`)])].join('\n');
    const about = await call('error_report', { ids: h.ids, text: [h.text, errs].filter(Boolean).join('\n') });
    const seen = h.notes.map((f) => [f.id, f.arg, f.mod_id, f.err].filter(Boolean).join(' | ')).join('\n');
    await call('heal_report', { path, ids: h.ids, text: `${about}\n\n== Healer: ${h.tries} checks, ${h.hurt ? 'the player has a problem' : 'only a check'}\nFound:\n${seen}\nDone:\n${h.did.join('\n')}` });
    Object.assign(h, { step: 'saved', path, desk: !own });
  } catch (e) { h.err = String(e); }
  h.packing = false;
  render();
}

// ------------------------------------------------------------ the window comes by itself
const healFree = () => !heal && !readUp && !busy && !gate && !boot && !wiz && !fixer && !ask && !news && !hello && !crit;

// An install has just failed: a moment to see the red error and the green button, then the window opens over them.
function healSoon() {
  const was = fails;
  setTimeout(() => {
    if (!healFree() || fails !== was || !was.length) return;
    if (must) must.later = true;
    healStart(was.map((f) => f.id).filter(Boolean), was.map((f) => f.text).join('\n'));
  }, 1600);
}

// After the start and with every check for updates: a mod that the player has and that no longer works (a DCS update, an antivirus).
// The same trouble is shown once, so a player who closed the window is not asked again and again.
async function healWatch() {
  if (healWatch.on || !healFree() || !ov.env.dcs_found || (!T && !location.hash.includes('watch'))) return;
  healWatch.on = true;
  try {
    const got = await within(60000, call('heal_scan', { step: 'mods', ids: [] }));
    const finds = got.filter((f) => f.fix === 'auto' && f.id !== 'old' && byId(f.mod_id) && byId(f.mod_id).status === 'broken');
    const sig = finds.map((f) => `${f.id} ${f.mod_id} ${byId(f.mod_id).version} ${ov.env.version || ''}`).sort().join('|');
    let seen = '';
    try { seen = localStorage.getItem('heal_seen') || ''; } catch (e) { /* then it is shown once in every start */ }
    if (!finds.length || sig === seen || sig === healWatch.sig || !healFree() || (must && !must.later)) return;
    healWatch.sig = sig;
    try { localStorage.setItem('heal_seen', sig); } catch (e) { /* see above */ }
    healStart();
    Object.assign(heal, { step: 'found', auto: true, finds, tries: 1, notes: finds.map((f) => ({ ...f })) });
    render();
  } catch (e) { console.error(e); } finally { healWatch.on = false; }
}

// ids: mods that have just failed, text: what the launcher said about them
function healStart(ids = [], text = '') {
  if (busy) return;
  heal = { step: 'ask', hurt: ids.length > 0 || !!text, ids, text, at: 0, finds: [], notes: [], tries: 0, did: [], past: [], errs: {}, err: '' };
  render();
}

document.addEventListener('click', (ev) => {
  const el = ev.target.closest('[data-heal],[data-h],[data-hopen]');
  if (!el || el.disabled) return;
  ev.stopPropagation();
  const d = el.dataset;
  if ('heal' in d) { const mine = d.heal !== 'all'; if (must) must.later = true; return healStart(mine ? fails.map((f) => f.id).filter(Boolean) : [], mine ? fails.map((f) => f.text).join('\n') : ''); }
  if (!heal) return;
  if (d.hopen) return healOpen(heal.finds[+d.hopen]);
  if (d.h === 'scan') return healAgain();
  if (d.h === 'fix') return healFix();
  if (d.h === 'hurt' || d.h === 'tips') { Object.assign(heal, { step: 'tips', told: heal.told || d.h === 'hurt', hurt: true }); return render(); }
  if (d.h === 'pack') { heal.step = 'pack'; heal.err = ''; return render(); }
  if (d.h === 'save' || d.h === 'saveas') return healSave(d.h === 'saveas');
  if (d.h === 'folder') return call('open_path', { path: heal.path.replace(/[\\/][^\\/]*$/, '') }).catch((e) => toast(String(e), true));
  if (d.h === 'close') { if (['ok', 'still'].includes(heal.step)) result = null; heal = null; return render(); }
});

// ------------------------------------------------------------ demo data (browser preview only)
// #heal: a mod is broken and can be healed, #heal-you: needs the player, #heal-no: nothing helps, else nothing is found
function demoHeal(cmd, a, d) {
  const on = (x) => location.hash.includes(x);
  if (cmd === 'heal_scan') {
    if (on('watch') && !demoHeal.fixed) return Promise.resolve(a.step === 'mods' ? d.mods.filter((m) => m.status === 'broken').map((m) => ({ id: 'broken', fix: 'auto', arg: m.title, mod_id: m.id })) : []);
    const { fixed, web } = demoHeal, f = (id, fix, arg = '', mod_id = '') => ({ id, fix, arg, mod_id });
    const all = on('heal-you') ? (fixed ? {} : { computer: [f('no_write', 'open', 'Saved Games')], game: [f('game_steam', 'open', 'keyboard/default.lua')] })
      : on('heal') && !fixed ? { places: web ? [] : [f('web_on', 'auto')], mods: [f('failed', 'auto', 'iPad для Су-27', 'su27-tablet'), f('pack', 'auto', 'LiteMap (PvE)', 'litemap')] } : {};
    return Promise.resolve(all[a.step] || []);
  }
  if (cmd === 'heal_mod') return new Promise((ok, no) => setTimeout(() => { if (on('heal-no')) return no('Установщик остановился (код 1). Причина: Access is denied. Всё возвращено как было.'); demoHeal.fixed = true; if (on('watch')) d.mods.filter((m) => m.status === 'broken').forEach((m) => { m.status = 'installed'; }); ok(d); }, 1300));
  if (cmd === 'heal_fix') demoHeal.web = true;
  if (cmd === 'heal_open') demoHeal.fixed = true;
  return new Promise((ok) => setTimeout(ok, 500));
}
