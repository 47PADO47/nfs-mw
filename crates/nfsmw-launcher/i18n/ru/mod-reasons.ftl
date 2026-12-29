mod-cannot-load = Не удалось загрузить мод
mod-turn-on = Включить
mod-turn-off = Выключить
mod-install-dependency = Установить
mod-find-source = Найти в источниках
mod-needs-version = Требуется другая версия { $name }
mod-works-with = Работает с { $name }
mod-needs-loaded = Для загрузки требуется { $name }
mod-conflicts = Конфликтует с { $name }
reject-manifest = Ошибка в mod.toml. { $error }
reject-no-manifest = В папке нет файла mod.toml.
reject-not-allowed = Мод отсутствует в списке разрешённых модов.
reject-duplicate = Идентификатор мода повторяется. Используется версия { $version }.
reject-game = Мод предназначен для других игр. { $game } не поддерживается.
reject-version = Требуется версия игры { $min } или новее. Текущая сборка: { $current }.
reject-abi = Моду нужен ABI { $required }, в игре доступен { $host }.
reject-interface = Требуемый интерфейс { $id } недоступен.
reject-interface-version = Моду нужен интерфейс { $id } версии { $required }. Доступна версия { $offered }.
reject-install = Укажите папку игры { $name } в разделе «Файлы игры».
reject-install-unknown = Мод требует игру { $id }, которая не поддерживается этой сборкой.
reject-feature-off = Требуется функция «{ $name }», которая выключена.
reject-feature-unknown = Требуется функция «{ $id }», которой нет в этой сборке.
reject-conflict = Не работает вместе с { $id } версии { $version }.
reject-dependency = Отсутствует зависимость { $id }.
reject-dependency-version = Установлен { $id } версии { $found }, требуется { $required }.
reject-dependency-rejected = Зависимость { $id } не загрузилась.
reject-cycle = Циклическая зависимость: { $members }.
reject-library = В папке нет библиотеки { $file }.
reject-load = Не удалось загрузить библиотеку мода. { $error }
shared-car-parts = список деталей машин
shared-car-settings = настройки машин
shared-with-mods = { $count ->
    [one] { $name } также использует { $count } мод
    [few] { $name } также используют { $count } мода
    [many] { $name } также используют { $count } модов
    *[other] { $name } также используют { $count } мода
    }
need-game-version = Игра версии { $min } или новее. Текущая сборка: { $current }.
need-game-files = Файлы { $name }{ $required ->
    [yes] { "" }
   *[no] { " (необязательно)" }
    }: { $state ->
    [found] найдены
   *[missing] не найдены
    }.
need-palmont = Палмонт на карте
need-feature-state = { $name }: { $state ->
    [on] включено
   *[off] выключено или недоступно в этой версии
    }.
