mod-sources = Источники модов
installed-mods = Установленные моды
sources-unavailable = Список модов недоступен. Можно запустить игру и повторить попытку позже.
sources-github-prompt = Чтобы добавить источник, вставьте ссылку на публичный репозиторий GitHub.
sources-empty = Модов в списке нет.
sources-code-manual = Содержит код. Установите вручную.
all-categories = Все категории
sources-all = Все
sources-new = Не установлено
sources-select-all = Выбрать все
sources-install-marked = Установить выбранное
update = Обновить
sources-failed-details = Сбой   /   Нажмите для подробностей
sources-has-code = Содержит код
sources-add = Добавить источник
refresh = Обновить список
sources-cycle = У этих модов циклическая зависимость.
sources-installing = Установка модов
connecting = Подключение
downloading = Загрузка
sources-unpacking = Распаковка и проверка
sources-backing-up = Создание резервной копии
sources-cancel-keeps = Уже установленные моды сохранятся при отмене.
stopping = Остановка…
sources-review = Проверка перед установкой
sources-trust = Устанавливайте моды только от авторов, которым доверяете.
sources-confirm-play = Подтвердить и играть
confirm = Подтвердить
sources-stopped = Установка остановлена. Проверьте список установленных модов.
sources-install-play = { $count ->
    [one] Установить и играть   /   { $count } мод ({ $size })
    [few] Установить и играть   /   { $count } мода ({ $size })
    [many] Установить и играть   /   { $count } модов ({ $size })
    *[other] Установить и играть   /   { $count } мода ({ $size })
    }
sources-needed-by = Требуется для { $name }
sources-local = локальной папки или ZIP
sources-installed-version = Установлена версия { $version } из { $from }
sources-conflict = Конфликтует с { $name }.
sources-turn-off = Выключить { $name }
sources-min-game = Требуется версия игры { $version } или новее
sources-dependency = Требуется { $name }{ $version }
sources-game-files = Использует файлы { $game }
sources-authors-license = Авторы: { $authors }   /   { $license }
sources-needs-palmont = Нужен Палмонт на карте. Включите его в разделе «Файлы игры».
sources-feature = Требуется функция «{ $name }».
size-bytes = { $size } Б
size-kib = { $size } КиБ
size-mib = { $size } МиБ
sources-count = В списке: { $shown }   /   Выбрано: { $marked }
sources-count-skipped = В списке: { $shown }   /   Выбрано: { $marked }   /   Пропущено: { $skipped }
sources-install-count = { $count ->
    [one] Установить { $count } мод ({ $size })
    [few] Установить { $count } мода ({ $size })
    [many] Установить { $count } модов ({ $size })
    *[other] Установить { $count } мода ({ $size })
    }
sources-progress-index = Мод { $index } из { $count }
sources-progress-total = Общий прогресс   /   Всего { $size }
sources-review-count = { $count ->
    [one] { $count } мод   /   { $size }   /   { $repo }
    [few] { $count } мода   /   { $size }   /   { $repo }
    [many] { $count } модов   /   { $size }   /   { $repo }
    *[other] { $count } мода   /   { $size }   /   { $repo }
    }
sources-then-local = Затем будет добавлен { $name } версии { $version } из вашей копии.
sources-backup = Заменит версию { $version } из { $from }. Будет сохранена резервная копия.
sources-save-error = Не удалось сохранить источники. { $error }
sources-saved-count = Сохранённые ({ $count })
mod-needs = Требуется { $name }
sources-entry-code = Мод { $name } содержит код.
sources-entry-dependency = Для мода { $name } требуется { $id } { $version }.
sources-entry-conflict = Мод { $name } конфликтует с { $other }.
sources-unmark-parent = Требуется для { $name }. Сначала снимите отметку с него.
sources-setup-game = Сначала укажите папку { $name }.
sources-replace-id = Отключает { $id } версии { $version } из { $from }. Файлы останутся на месте, а новая копия унаследует состояние переключателя.
sources-installed-count = Установлено модов: { $installed } из { $count }.
sources-failed-count = Ошибок: { $count }.
sources-cancelled-count = Установка отменена. Осталось: { $count }.
sources-package-detail = Подробности: { $error }
sources-repo-link = Укажите ссылку вида https://github.com/owner/repository.
sources-repo-root = Укажите ссылку на репозиторий без имени ветки или файла.
sources-required-missing = Не удалось найти нужные моды. Часть источников недоступна.
sources-versions-missing = В сохранённых источниках нет всех нужных версий.
sources-error = Не удалось открыть источник. { $error }
