mods = Моды
profiles = Профили
sources = Источники
preset = Пресет автора
mods-category-count = включено { $on } из { $all }
preset-marked = { $count ->
    [one] Отмечен { $count } мод из пресета автора. Снимите отметки с лишних и установите.
    [few] Отмечены { $count } мода из пресета автора. Снимите отметки с лишних и установите.
   *[many] Отмечено { $count } модов из пресета автора. Снимите отметки с лишних и установите.
}
preset-installed = Все моды из пресета автора уже установлены.
preset-nothing = Всё, что можно установить из пресета автора, у вас уже есть. У остальных модов указано, чего им не хватает.
mods-order = Порядок загрузки
mods-group = По категориям
mods-forget-order = Сбросить порядок
mods-off-config = Моды отключены в настройках игры и не загружаются.
mods-enabled-only = Загружаются только включённые здесь моды. Новые моды выключены по умолчанию.
mods-drop = Модов пока нет. Перетащите сюда ZIP-архив или папку мода.
mods-grouped = По категориям
mods-higher-wins = Приоритет у верхних
mods-no-match = Моды не найдены.
mods-add = Добавить  +
mods-add-zip = Добавить ZIP
mods-add-folder = Добавить папку
mods-search = Поиск модов
mod-choose = Выберите мод, чтобы посмотреть сведения о нём.
mod-live = Переключается на ходу
mod-restart = Нужен перезапуск
mod-runs-code = Мод запускает свой код.
mod-changelog = Что изменилось
mod-homepage = Сайт проекта
mod-restore = Вернуть прошлую версию
turn-off = Выключить
turn-on = Включить
mod-move-top = Переместить вверх списка
mod-change-order = Изменить порядок
up = Вверх
down = Вниз
mod-to-top = В начало
open-folder = Открыть папку
mod-settings = Настройки мода
mod-changes = Что меняет мод
mod-replacements = Заменяет модели или текстуры.
mod-no-replacements = Не заменяет исходные файлы игры.
mod-contents = Содержимое мода
mod-more-files = Остальное можно посмотреть в папке.
profiles-read-error = Не удалось прочитать mod-profiles.toml.
profiles-name = Имя профиля
profiles-replace = Заменить профиль
profiles-save = Сохранить профиль
profiles-saved = Профиль сохранён.
profiles-load = Загрузить профиль
profiles-loaded = Профиль загружен.
profiles-off = Выключить все
profiles-recovery-help = Все моды выключены. Для отмены загрузите профиль «До отключения всех модов».
picture-enlarge = Щелчок или Enter / A — увеличить
picture-loading = Загрузка изображения…
picture-unavailable = Изображение недоступно.
picture-close = Щелчок, Esc или B — закрыть
categories-total = Все категории ({ $count })
category-count = { $name } ({ $count })
mods-list-count = В списке: { $count }   /   Включено: { $on }   /   { $note }
mod-broken-folder = Не удалось загрузить { $folder }. { $reason }
mod-authors = Авторы: { $authors }
mod-source = Источник: { $repo }
mod-license = Лицензия: { $license }
mod-car-count = { $count ->
    [one] Содержит { $count } машину.
    [few] Содержит { $count } машины.
    [many] Содержит { $count } машин.
    *[other] Содержит { $count } машины.
    }
mod-file-add = { $count ->
    [one] Добавляет { $count } файл.
    [few] Добавляет { $count } файла.
    [many] Добавляет { $count } файлов.
    *[other] Добавляет { $count } файла.
    }
mod-file-replace = { $count ->
    [one] Заменяет { $count } файл игры.
    [few] Заменяет { $count } файла игры.
    [many] Заменяет { $count } файлов игры.
    *[other] Заменяет { $count } файла игры.
    }
mod-files-shared = { $count ->
    [one] { $count } общий файл
    [few] { $count } общих файла
    [many] { $count } общих файлов
    *[other] { $count } общего файла
    }
inventory-textures = Текстуры
inventory-audio = Аудиофайлы
inventory-replacements = Наборы замен
inventory-world = Файлы мира
inventory-races = Файлы гонок
inventory-interface = Файлы интерфейса
inventory-car-parts = Детали машин
inventory-effects = Файлы эффектов
inventory-partial-size = не менее { $size }
picture-nav = Влево / вправо    { $index } из { $count }        { $hint }
mod-version-older = Версия старее установленной { $version }. Прежнюю копию можно восстановить.
mod-version-same = Совпадает с установленной версией { $version }. Прежнюю копию можно восстановить.
mod-version-newer = Версия новее установленной { $version }. Прежнюю копию можно восстановить.
profiles-name-length = Введите имя профиля длиной до 80 байт.
profiles-mods-off = Моды отключены в файле настроек.
profiles-invalid = Некорректный профиль
profiles-recovery-name = До отключения всех модов
profiles-invalid-switch = Недопустимое состояние мода
profiles-invalid-priority = Недопустимый приоритет загрузки
