//! Texts the Rust side shows to the player, in 3 languages.
pub fn lang() -> String {
    let l = crate::state::load_settings().lang;
    match l.as_str() {
        "en" | "uk" | "ru" => l,
        _ => "en".into(),
    }
}

/// Text by key, `{0}`, `{1}` replaced by args.
pub fn t(key: &str, args: &[&str]) -> String {
    let l = lang();
    let (ru, uk, en) = match key {
        "dcs_running" => ("DCS запущен. Закрой DCS полностью и повтори.", "DCS запущено. Закрий DCS повністю і повтори.", "DCS is running. Close DCS completely and try again."),
        "dcs_updating" => ("DCS сейчас обновляется или проверяет файлы. Дождись конца и повтори.", "DCS зараз оновлюється або перевіряє файли. Дочекайся кінця і повтори.", "DCS is updating or checking its files. Wait until it is done and try again."),
        "busy_other" => ("Открыт ещё один такой лаунчер, и он сейчас работает. Дождись его и повтори.", "Відкрито ще один такий лаунчер, і він зараз працює. Дочекайся його і повтори.", "Another window of this launcher is working now. Wait for it and try again."),
        "no_space" => ("Мало места на диске {0}. Освободи хотя бы {1} ГБ и повтори. Ничего не изменено.", "Мало місця на диску {0}. Звільни хоча б {1} ГБ і повтори. Нічого не змінено.", "Not enough space on drive {0}. Free at least {1} GB and try again. Nothing was changed."),
        "script_slow" => ("Установщик завис и был остановлен.", "Інсталятор завис, і його зупинено.", "The installer hung and was stopped."),
        "bad_paths" => ("Сначала исправь папки в Настройках.", "Спочатку виправ теки в Налаштуваннях.", "Fix the folders in Settings first."),
        "no_dcs" => ("Папка DCS не найдена. Укажи её в Настройках.", "Теку DCS не знайдено. Вкажи її в Налаштуваннях.", "DCS folder not found. Set it in Settings."),
        "no_sg" => ("Папка Saved Games не найдена: {0}", "Теку Saved Games не знайдено: {0}", "Saved Games folder not found: {0}"),
        "locked" => ("Этот мод пока недоступен.", "Цей мод поки недоступний.", "This mod is not available yet."),
        "busy" => ("Уже идёт другая операция, подожди.", "Вже виконується інша операція, зачекай.", "Another operation is running, please wait."),
        "unknown_mod" => ("Неизвестный мод.", "Невідомий мод.", "Unknown mod."),
        "no_installed" => ("Нет установленных модов.", "Немає встановлених модів.", "No mods installed."),
        "failed_list" => ("Не получилось: {0}. Подробности в журнале.", "Не вдалося: {0}. Подробиці в журналі.", "Failed: {0}. See the log for details."),
        "no_copy" => ("Не получилось сделать копии файлов, поэтому ничего не изменено. Проверь место на диске. ({0})", "Не вдалося зробити копії файлів, тому нічого не змінено. Перевір місце на диску. ({0})", "Could not make copies of the files, so nothing was changed. Check the free disk space. ({0})"),
        "needs_first" => ("Сначала нужен «{0}» {1} или новее.", "Спочатку потрібен «{0}» {1} або новіший.", "“{0}” {1} or newer is needed first."),
        "take_off_first" => ("Сначала удали «{0}», потом повтори, а после верни. Оба мода меняют одну модель самолёта.", "Спочатку видали «{0}», потім повтори, а після поверни. Обидва моди змінюють одну модель літака.", "Remove “{0}” first, then try again and install it back. Both mods change the same aircraft model."),
        "no_web" => ("Окно браузера не найдено. Переустанови «{0}».", "Вікно браузера не знайдено. Перевстанови «{0}».", "The browser window was not found. Reinstall “{0}”."),
        "check_failed" => ("Мод не прошёл проверку после установки.", "Мод не пройшов перевірку після встановлення.", "The mod did not pass the check after the install."),
        "hurts_other" => ("Это сломало бы другой мод: {0}.", "Це зламало б інший мод: {0}.", "This would break another mod: {0}."),
        "taken_back" => ("{0} Всё возвращено как было.", "{0} Усе повернуто як було.", "{0} Everything was put back as it was."),
        "not_taken_back" => ("{0} Вернуть всё как было не получилось, копии файлов сохранены. Напиши в поддержку.", "{0} Повернути все як було не вдалося, копії файлів збережено. Напиши в підтримку.", "{0} Could not put everything back, the copies of the files are kept. Please contact support."),
        "no_link" => ("Нет ссылки на этот мод. Проверь интернет и нажми «Проверить обновления».", "Немає посилання на цей мод. Перевір інтернет і натисни «Перевірити оновлення».", "No download link for this mod. Check your internet and press “Check for updates”."),
        "dl_failed" => ("Не удалось скачать: {0}", "Не вдалося завантажити: {0}", "Download failed: {0}"),
        "dl_broken" => ("Скачивание прервалось: {0}", "Завантаження перервалося: {0}", "Download interrupted: {0}"),
        "bad_hash" => ("Скачанный файл повреждён (не совпала контрольная сумма). Попробуй ещё раз.", "Завантажений файл пошкоджено (не збіглася контрольна сума). Спробуй ще раз.", "The downloaded file is damaged (checksum mismatch). Please try again."),
        "bad_zip" => ("Архив не открылся: {0}", "Архів не відкрився: {0}", "Could not open the archive: {0}"),
        "offline" => ("Сервер модов недоступен, проверь интернет или попробуй с VPN. Установленные моды работают. ({0})", "Сервер модів недоступний, перевір інтернет або спробуй з VPN. Встановлені моди працюють. ({0})", "Mod server unreachable, check your internet or try a VPN. Installed mods keep working. ({0})"),
        "bad_catalog" => ("Каталог модов повреждён: {0}", "Каталог модів пошкоджено: {0}", "Mod catalog is damaged: {0}"),
        "no_script" => ("Не найден установщик: {0}", "Не знайдено інсталятор: {0}", "Installer not found: {0}"),
        "no_ps" => ("Не удалось запустить PowerShell: {0}", "Не вдалося запустити PowerShell: {0}", "Could not start PowerShell: {0}"),
        "script_failed" => ("Установщик остановился (код {0}). Причина: {1}", "Інсталятор зупинився (код {0}). Причина: {1}", "The installer stopped (code {0}). Reason: {1}"),
        "script_silent" => ("Установщик остановился (код {0}) и не назвал причину.", "Інсталятор зупинився (код {0}) і не назвав причину.", "The installer stopped (code {0}) and gave no reason."),
        "game_file_steam" => ("В DCS не хватает файла самолёта: {0}. Проверь файлы игры: Steam, правая кнопка на DCS, Свойства, Установленные файлы, «Проверить целостность». Потом поставь мод снова.", "У DCS бракує файлу літака: {0}. Перевір файли гри: Steam, права кнопка на DCS, Властивості, Встановлені файли, «Перевірити цілісність». Потім встанови мод знову.", "DCS lacks a file of this aircraft: {0}. Check the game files: Steam, right click on DCS, Properties, Installed Files, “Verify integrity”. Then install the mod again."),
        "game_file" => ("В DCS не хватает файла самолёта: {0}. Запусти починку DCS (DCS Repair), потом поставь мод снова.", "У DCS бракує файлу літака: {0}. Запусти відновлення DCS (DCS Repair), потім встанови мод знову.", "DCS lacks a file of this aircraft: {0}. Run DCS Repair, then install the mod again."),
        "file_gone" => ("Файл {0} из скачанного мода пропал или повреждён. Часто его забирает антивирус: проверь карантин и попробуй ещё раз.", "Файл {0} зі скачаного мода зник або пошкоджений. Часто його забирає антивірус: перевір карантин і спробуй ще раз.", "The file {0} of the downloaded mod is gone or damaged. Often an antivirus takes it: check its quarantine and try again."),
        "hdr_install" => ("=== Установка: {0} {1} ===", "=== Встановлення: {0} {1} ===", "=== Installing: {0} {1} ==="),
        "hdr_remove" => ("=== Удаление: {0} ===", "=== Видалення: {0} ===", "=== Removing: {0} ==="),
        "downloading" => ("Скачиваю с GitHub: {0}", "Завантажую з GitHub: {0}", "Downloading from GitHub: {0}"),
        "saved_to" => ("Файлы мода сохранены в: {0}", "Файли мода збережено в: {0}", "Mod files saved to: {0}"),
        "using_pkg" => ("Файлы мода (уже скачаны): {0}", "Файли мода (вже завантажені): {0}", "Mod files (already downloaded): {0}"),
        "install_to" => ("Устанавливаю в: {0}", "Встановлюю в: {0}", "Installing into: {0}"),
        "old_off" => ("Снимаю старую версию {0} ...", "Знімаю стару версію {0} ...", "Removing old version {0} ..."),
        "old_off_fail" => ("(старая версия снялась не полностью: {0})", "(стара версія знялася не повністю: {0})", "(old version was not fully removed: {0})"),
        "copied" => ("  скопировано файлов: {0} -> {1}", "  скопійовано файлів: {0} -> {1}", "  copied {0} files -> {1}"),
        "removed" => ("  удалено: {0}", "  видалено: {0}", "  removed: {0}"),
        "done" => ("Готово.", "Готово.", "Done."),
        "err" => ("ОШИБКА: {0}", "ПОМИЛКА: {0}", "ERROR: {0}"),
        "lu_write" => ("Не получилось записать {0}: {1}", "Не вдалося записати {0}: {1}", "Could not write {0}: {1}"),
        "lu_replace" => ("Не получилось заменить лаунчер: {0}", "Не вдалося замінити лаунчер: {0}", "Could not replace the launcher: {0}"),
        "lu_start" => ("Новая версия не запустилась: {0}", "Нова версія не запустилася: {0}", "The new version did not start: {0}"),
        "dir_create" => ("Не получилось создать папку {0}: {1}", "Не вдалося створити теку {0}: {1}", "Could not create folder {0}: {1}"),
        _ => (key, key, key),
    };
    let mut s = match l.as_str() {
        "ru" => ru,
        "uk" => uk,
        _ => en,
    }
    .to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}
