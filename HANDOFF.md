# ShkarpetTube — актуальний handoff

Оновлено: 18.12.2026

## Головна інструкція для будь-якого наступного ШІ/сесії
Цей файл є єдиним повним джерелом робочих інструкцій і стану проєкту. Користувач майже ніколи не надаватиме додаткового контексту: самостійно відновлюй роботу за цим файлом, історією Git/CI та кодом. Не проси повторити вже записану інформацію й не чекай окремої команди на кожен наступний логічний крок. Після завершення перевірки однієї задачі переходь до наступної незаблокованої задачі зі списку.
- Працюй тільки в гілці `ChatGPT-RustTube`; ніколи не змінюй `main`, не зливай PR і не роби destructive/rewrite дій без прямого дозволу.
- Перед КОЖНОЮ зміною перевіряй актуальний HEAD, статус гілки та файли, які змінюєш.
- Після будь-якої зміни коду/проєктних файлів обов’язково оновлюй `HANDOFF.md` у тому самому робочому циклі/коміті. Записуй точні змінені файли, суть, commit SHA, актуальний HEAD, CI runs і наступний крок. HANDOFF-only commit допустимий для виправлення застарілого стану.
- Після змін перевіряй Windows Build і Test. Linux workflow не змінюй і не запускай навмисно; якщо GitHub сам запускає його, лише зафіксуй результат.
- Аналізуй CI logs при помилках; не перезапускай без розуміння причини. Не оголошуй успіх до завершення Build і Test. Package/artifact — окрема перевірка.
- Не стверджуй, що виконане ручне UI тестування: його може зробити лише користувач.
- Не піднімай recursion_limit навмання. Шукай структурну причину macro expansion.
- Не починай StreamTube port без прямого запиту. Старий RustTube — тільки UX-референс, код механічно не переносити.
- Відповідай користувачу українською, коротко й по суті. Не адресуй його на ім’я.

## Поточний стан репозиторію
- Репозиторій: `NosochekShkarpetkovych/ShkarpetTube`
- Робоча гілка: `ChatGPT-RustTube`
- HEAD перед current CI fix: `4342cfe5eb52560eef7a41d867311b0a0ed20757` (PR #2, draft).
- Попередній top-bar патч `cdbc8a6c67051be455a7cecb254928a6370299d1` перевірявся Windows run `50207036245` (#244): Build FAILURE, Test SKIPPED. Точна причина E0061: `src/ui/app.rs:3769` викликав `crate::ui::logo(px(28.), cx)`, хоча функція `logo` приймає лише один аргумент. Виправлення `logo(px(28.))` входить у цей combined patch.
- Базовий HEAD `63e60b8ec4f1cdb870962453c683077f9c738fa0` мав Windows run `50203992297`: Build SUCCESS, Test SUCCESS; Package/Upload artifact skipped.
- `src/main.rs`: `recursion_limit = "1024"`; не змінювати без конкретного доказу macro-expansion потреби.
- `src/ui/pages/home.rs` підключає `home_cache.rs`; кеш винесений у `src/ui/pages/home_cache.rs`.
- Наступний commit має включити всі поточні зміни коду разом із цим HANDOFF.

## Остання CI-діагностика (17.12.2026)
| Windows run | SHA / варіант | Build | Test | Висновок |
|---|---|---|---|---|
| #178 | `ff92b1413c1f51fafc335a171a9a2141ace1ac4a`, старий layout, recursion 2048 | success | failure | У логах macro recursion у `home.rs:540`, компілятор рекомендує 4096. Саме збільшення ліміту не розв’язує проблему. |
| #179 | `0f03a0db271bda310ccd23b5b4d1b9daf39fb3da`, старий layout, recursion 1024 | success | failure | Та сама macro recursion у `home.rs:540`. |
| #180 | `f28c9a29326f3e8fa2212a9d01b77c3e8d2d565a`, cache винесено в модуль, recursion 1024 | success | success | Підтвердив структурний fix. |
| #181 | той самий кодовий SHA `f28c9a...` | success | success | Pull-request перевірка того самого коду. |
| #182 | `b30c065d4428bbc50d4215c77b351a39cfcb8c77` | success | success | Поточний HEAD, незалежна Windows перевірка. |

У #180/#181/#182 кроки Package, Get libmpv, Vulkan loader та Upload artifact були skipped через конфігурацію workflow. Це підтверджує Build/Test, але НЕ підтверджує готовність інсталятора чи artifact. #178 остаточно завершився failure, лог рекомендував 4096; не повертати його варіант і не піднімати ліміт.
Windows run #182: https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50147437332
Windows run #180: https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50147363184
Windows run #181: https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50147376162

## Виконано / стан функцій
- StopRU: основна фільтрація, YouTube feedback queue та feed paths, включно з browser/TV; захист від повторів. Евристика за літерами, можливі хибні спрацювання.
- Quick Comments: збереження груп/коментарів, керування, Quick Like + Comment, Watch/Shorts, редагування/видалення, API-дії та переклади 15 локалей.
- Локалізований парсер статистики каналів.
- Брендинг: логотипи та App Icons з `brand/`; installer ще потребує перевірки.
- Playlist paging: continuation за потреби, захист від повторних/порожніх токенів, retry.
- Playlist UI virtualization: у `src/ui/pages/playlist.rs` обмежене вікно UI-рядків із запасом і spacer-ами; тести меж. Коміти `a0267a58a32fdb82e27dc37c6d661c937ec2f0b7`, `71b57f2294e4a3093fdd1480fdcda4e0558a8698`.
- Обмеження virtualization: `VideoItem` лишаються у векторі в пам’яті; віртуалізуються UI-рядки, не всі моделі/метадані.
- Home cache: `src/ui/pages/home_cache.rs`; CACHE_VERSION=3, freshness 45 хв, max persisted age 3 дні, зберігає continuation, bypass у incognito, expired cache не показується. Home повторно та F5 force refresh через `src/ui/app.rs`. Windows #180/#181/#182 Build+Test success після винесення cache/test в окремий модуль. Реальна поведінка UI після restart/navigation/F5 ще потребує ручної перевірки користувачем.

## Черга наступних задач
Після закриття кожного автоматично перевірюваного етапу переходь до наступної задачі. Якщо пункт потребує лише ручної перевірки користувача — познач його як pending-user-test і продовжуй із наступним пунктом.
1. **Playlist virtualization — pending-user-test:** великий плейлист; прокрутка в обидва боки; відсутність стрибків/порожніх зон; дві колонки; позиція; вибір; сортування; пошук; pagination. Висота рядка/toolbar offset/overscan — виправляти лише за фактичним фідбеком.
2. **Home cache — pending-user-test:** reuse між сторінками й перезапусками при віці <45 хв; Home/logo повторно на Home та F5 примусово оновлюють; свіжий кеш одразу, прострочений не миготить; persistence, timestamp, continuation, мережеві помилки, incognito, джерела стрічки; max persisted age 3 дні. Автоматичні Windows Build/Test пройшли.
3. **Список мов — implementation verified:** на HEAD `1d6a082111bbd972d1265194b1227f0820e3a70b` перевірено `src/i18n.rs` і `src/ui/pages/settings.rs`: Russian не selectable, назва в каталозі перекреслена, елемент dropdown disabled/сірий/із lock і має guard у click handler; `set_app_language` відхиляє Russian; порядок опцій за українським алфавітом, є unit tests на порядок і блокування. Ці файли входили в Windows #182 Build+Test success. Не переписувати повторно без виявленого дефекту. UI вручну не перевірено.
4. **Quick Comments UX — implementation verified:** у `src/ui/pages/watch.rs` меню груп має активні/неактивні стани, окремий send/disabled trailing action для кожної групи, keep_open при перемиканні; arrow trigger використовує `toggle_quick_comments_menu`. У `src/ui/app.rs` індикатор групи — компактне 19px коло, прозоре без галочки в off state, зелене з білою галочкою в on state та 180ms animation. Клік по рядку перемикає групу і оновлює вікна. Реалізація вже відповідає записаному UX; ці файли були включені в Windows #182 Build+Test success. Ручна перевірка UI pending; не переписувати без дефекту.
5. **Player — implementation complete:** speed controls і незалежні перемикачі Fill Window/Player Autoplay/Related Autoplay реалізовані та перевірені Windows Build/Test; ручна перевірка швидкості, субтитрів, seeking і next video лишається pending-user-test.
6. **Top bar/sidebar:** реалізація незалежної видимості Back/Forward/Refresh/New tab/Logo/Search+YouTube URL/Downloads/Settings і перенесення Settings під Downloads вже у гілці. Windows #244 виявив лише E0061 у виклику logo; виправлення включене в наступний combined patch.
7. **Channel page metadata (поточний блок):** виправити локалізоване розпізнавання числа підписників і кількості відео; показувати повний опис із клікабельними посиланнями; під час «Показати більше» показувати views каналу, країну, дату приєднання та зовнішні посилання, якщо YouTube повернув їх; зберігати поля в кеші та сумісність зі старими snapshot; показувати views окремих відео, коли API їх надає, із повагою до hide_view_counts.
8. **Українська локалізація:** поточний combined patch виправляє контекстні терміни (Shorts, прямі трансляції, учасники каналу, стрічки), пошкоджені назви yt-dlp/SponsorBlock і два неперекладені рядки updater; нові 4 підписи channel-info додаються в усі 15 locale JSON. Подальший повний аудит Settings, описів, player, Quick Comments і панелей залишається.
9. **Packaging/branding:** перевірити Windows icons/logos у реальному installer, Package/Upload artifact із package=true, build version у «Про застосунок», статистику за потреби.
8. **Packaging/branding:** перевірити Windows icons/logos у реальному installer, Package/Upload artifact із package=true, build version у «Про застосунок», статистику за потреби.

## Журнал handoff
- 17.12.2026: звірено language selector у `src/i18n.rs` та `src/ui/pages/settings.rs`; вимоги щодо заблокованої російської мови, lock/disabled/сірого вигляду, перекресленого написання, setter guard і українського сортування вже реалізовані й мають unit tests. Позначено як implementation verified; ручний UI test pending. Наступна активна задача — Quick Comments UX.

## Журнал handoff
- 17.12.2026: Player speed controls: додано квадратну кнопку з поточним speed біля autoplay/subtitles/settings, hover-slider із drag, wheel +/-0.1x (межі 0.1–3.0), speed feedback overlay для wheel/drag/plus/minus; Default speed у Settings тепер має значення 0.1x–3.0x. Код і HANDOFF змінюються атомарно; CI очікується.
- 17.12.2026: перевірено Quick Comments UI в `src/ui/pages/watch.rs` та `src/ui/app.rs`: компактне анімоване коло, immediate refresh, окрема send/disabled дія, меню залишається відкритим при перемиканні, arrow trigger toggles popup. Позначено implementation verified; ручний UI test pending. Наступна активна задача — Player speed controls/settings.

## Примітки для подальшої роботи
- Не вигадувати механізм feedbackToken/feed_page.
- Live chat replay і player speed wheel потребують перевірки актуальних UI call sites.
- Перевірити актуальні кодові call sites, перш ніж міняти UI/API.
- Для кожної зміни використовувати актуальні GitHub file SHA і branch HEAD; при атомарному commit оновлювати HANDOFF у тому ж tree.
- Не змінювати Linux workflow файли.
- Не завершувати сесію, якщо HANDOFF не відображає поточний HEAD, CI і наступний конкретний крок.

## Журнал змін (попередні спроби)
- Home cache implementation: `src/ui/pages/home.rs` (45 хв freshness, max age 3 дні, continuation, bypass explicit refresh).
- Home explicit refresh: `src/ui/app.rs` (Home повторно та F5).
- #165/#166/#167: Build succeeded, Test failed at `src/ui/pages/home.rs:540` with "recursion limit reached while expanding #[test]".
- `src/main.rs` піднімали з recursion 256 → 512 → 1024 → 2048. Збільшення не вирішило macro expansion issue; #178 на 2048 рекомендував 4096.
- Windows #171/#172: спершу помилково інтерпретовано як stack overflow через release LTO; Windows workflow налаштовано запускати `cargo test --locked` без release LTO, окремий release Build збережено. Пізніші логи показали окрему проблему macro recursion.
- Кодове рішення: commit `f28c9a29326f3e8fa2212a9d01b77c3e8d2d565a`: повернув recursion 1024; переніс cache/helpers/test із `home.rs` у `home_cache.rs`; явні імпорти замість `use super::*`.
- HANDOFF перед цим оновленням помилково відставав: вказував HEAD `f28c9a...`, хоча актуальний HEAD уже був `b30c065...`. Цей commit виправляє це й додає обов’язкове правило: вважати HANDOFF єдиним джерелом інструкцій та самостійно продовжувати наступну незаблоковану задачу.


## Windows CI: прискорення збірок (17.12.2026)
- Windows #187 (pull_request) і #186 (push) перевірили один і той самий SHA `66a80c2110fa461ae8d977edaaa5c7a1d74594a0`; обидва успішні. Це дубльовані Windows runs для кожного push у гілку з відкритим PR.
- #187 тривав приблизно 17 хв 33 с: Release Build ~4 хв 23 с; Test ~12 хв 27 с. Rust cache мав full hit (~665 MB), отже довгий Test не пояснюється холодним кешем.
- Причина зайвої оптимізації test-залежностей: `[profile.dev.package."*"] opt-level=2` успадковувався тестовим профілем. У `Cargo.toml` явно задано `[profile.test] opt-level=0` і `[profile.test.package."*"] opt-level=0`. Це змінює тільки профіль тестів; release build лишається оптимізованим. Після першого нового CI заміряти час і підтвердити всі тести.
- У `.github/workflows/windows.yml` push-trigger залишено тільки для `main`; робоча `ChatGPT-RustTube` перевіряється через pull_request. Це прибирає дубльований Windows run (#186/#187) для одного SHA. Linux workflow не змінювався.
- Наступний Windows PR run має підтвердити Cargo profile override та єдину перевірку. Не зменшувати набір тестів і не вимикати Test step заради швидкості.

- 17.12.2026: Аналіз Windows #187: 17:33 загалом, Build 4:23, Test 12:27; cache full hit 665 MB. #186 був дублем push run для того самого SHA. Додано test-only opt-level=0 та прибрано duplicate Windows push trigger для ChatGPT-RustTube; release build і повний test suite залишені.


## Player: незалежна видимість елементів (17.12.2026)
- Windows #189 для CI-оптимізації на SHA `86e2bc7c3bc6504c4fb6607aeb9bd85d8c9f8e1c` завершився `success`: Build і Test успішні. Package та Upload artifact були skipped, тож перевірено саме Build/Test.
- Наступний підетап Player: додано три незалежні persistent settings, усі з default `true`: `show_player_fill_window`, `show_player_autoplay`, `show_related_autoplay`.
- Settings UI має окремі перемикачі для Fill Window у нижній панелі, Autoplay у нижній панелі та Autoplay над рекомендаціями.
- Player toolbar умовно показує autoplay і Fill Window окремо; Theater лишається видимим за старими умовами. Related autoplay toggle керується тільки `show_related_autoplay`. Ці параметри змінюють видимість кнопок, а не значення `autoplay_next`.
- Старі settings.json сумісні завдяки `#[serde(default)]` на Settings: відсутні нові поля отримають значення з `Settings::default()`.
- Код змінено у `src/store.rs`, `src/ui/pages/settings.rs`, `src/player/view.rs`, `src/ui/pages/watch.rs`; цей HANDOFF має входити до того самого атомарного commit.
- Після commit обов'язково перевірити Windows Build/Test; ручна перевірка UI залишається за користувачем.


## Нові вимоги користувача та архітектурний backlog (17.12.2026)

### Вимоги, додані користувачем
1. **Кешування інших вкладок/сторінок за моделлю Home:** не перезавантажувати дані без потреби; користувач має контролювати оновлення. Перед реалізацією провести аудит сторінок і API: окремі кеші за типом сторінки, обліковим записом/регіоном/фільтрами; зберігати pagination/continuation; інвалідувати при зміні акаунта, фільтра, підписок або явному Refresh. Не копіювати сліпо Home TTL: визначити політику freshness/max-age для кожного джерела. Не показувати кеш іншого акаунта.
2. **Повна українська локалізація:** інвентаризувати всі видимі англомовні рядки UI, перекласти, перевірити параметризовані рядки та pluralization. Окремо редакторський аудит вже перекладених рядків на природність і контекст. Назви продуктів/брендів не перекладати буквально: Shorts лишається Shorts; наприклад, `Hide Shorts` має бути «Приховати Shorts», не «Прибрати короткі». Не змінювати технічні назви/бренди без контекстної причини. Перевірити відсутні ключі у `src/i18n/locales/uk.json` та fallback behavior.3. **Quick Comments UX:** при вході в Settings → Comments всі групи згорнуті, щоб повідомлення не було видно. Індикатори ввімкнення/вимкнення груп і окремих коментарів мають мати однакову зрозумілу текстуру з меню кнопки «Комент»: активний — зелений заповнений кружечок із білою галочкою; неактивний — порожній контрастний контурний кружечок. Кнопка має бути видима й натискатися в обох станах. Не змінювати правила мінімум однієї активної групи.
4. **Окремий пункт «Можливості» в Settings під «Про застосунок»:** каталог функцій, які додані/розширені у форку (Quick Comments, Stop RU та інші). Це не дублікати налаштувань: кожен елемент має вести до відповідного наявного розділу/пункту налаштувань. Зробити навігацію до правильного місця, не копіювати controls.
5. **Версія в «Про застосунок»:** версійна інформація має оновлюватися на кожному build. Не забувати оновлювати її під час релізів. Переважне технічне рішення — генерувати build metadata (package version + commit SHA/build number) під час CI та показувати в About, замість ручного редагування статичного рядка при кожному коміті. Перевірити, чи очікує користувач semver bump на кожний реліз; не вигадувати build номер.
6. **Оновлення застосунку та upstream:** поточний `src/updater.rs` використовує `REPO = "Avaneesh-Inamdar/Stream-Tube-Desktop"` та список upstream release repos; це не updater нашого форку. Потрібен власний release feed/asset у `NosochekShkarpetkovych/ShkarpetTube`, чіткий app identity, перевірка checksum/signature та сумісності. Не встановлювати бінарники оригінального upstream поверх форкнутого застосунку: це зітре наші функції. Окремо спроєктувати безпечну синхронізацію вихідного коду з upstream: upstream remote → контрольована sync branch → merge/rebase з вирішенням конфліктів → повний CI → review → тільки тоді переносити в ChatGPT-RustTube. Наші відмінності мають залишатися окремими комітами/патчами; не робити автоматичний blind overwrite. In-app auto-update має завантажувати лише релізи нашого форку, а upstream source sync — окремий контрольований процес.

### Пріоритети виконання
- Поточна активна задача: завершити Quick Comments UI polish (усі групи згорнуті за замовчуванням; однаковий індикатор стану для груп і коментарів). Перевірити Windows Build/Test.
- Далі: аудит і дизайн кешування інших сторінок, реалізовувати по одній сторінці з tests та invalidation.
- Далі: повний аудит української локалізації, спершу всі видимі англомовні рядки, потім редакторський аудит контекстних перекладів; не перекладати Shorts як «короткі».
- Далі: розділ-каталог «Можливості» під «Про застосунок» із переходами до наявних settings sections.
- Далі: CI-generated build metadata у About та окремий план власного updater/release feed і upstream sync workflow.

### Відомий стан updater та version
- На HEAD `c2298f3d9dd63ba271fe997df51a0ffcc12242d6` у `src/updater.rs` константа `REPO` вказує на `Avaneesh-Inamdar/Stream-Tube-Desktop`; `RELEASE_REPOS` також приймає `StreamTubeProject/Stream-Tube-Desktop`. Отже зараз механізм оновлення прив'язаний до upstream, а не до нашого форку. Не стверджувати, що він оновлює ShkarpetTube.
- Перед зміною updater треба перевірити `Cargo.toml`, About UI, release workflow, installer naming, app identifiers, signature/checksum handling і поточні GitHub release assets. До завершення цього аудиту не перемикати updater на інший репозиторій.

### Поточна реалізація Quick Comments UI (цей commit)
- При створенні SettingsPage список `quick_expanded_groups` тепер ініціалізується всіма групами, а не лише першою.
- Індикатор стану групи та індикатор стану окремого коментаря приведені до тієї самої схеми, що вже використовується у випадаючому меню «Комент»: зелений заповнений круг + біла галочка для enabled, контурний порожній круг для disabled.
- Потрібен Windows Build/Test і ручна перевірка обох станів у Settings → Comments та меню «Комент».

### Інші незавершені задачі, збережені з попереднього backlog
- Player: ручна перевірка швидкості, субтитрів, перемотування та наступного відео; перевірити три нові перемикачі видимості (Fill Window, player Autoplay, related Autoplay).
- Quick Comments: остаточна UX-перевірка меню, груп, коментарів і кнопок надсилання; не прибирати запобіжники від спаму.
- Top bar/sidebar: незалежні налаштування видимості Back/Forward/Refresh/Plus/Logo/Search/YouTube URL/Download/Settings; без порожніх слотів, плавне приховування, вузьке вікно; порядок Settings нижче Downloads і вище Subscriptions/Explore.
- Branding/release: перевірити Windows icons/logos в реальному packaged installer, Package та Upload artifact на workflow з package enabled; динамічна версія About; повторно перевірити video stats за наявності проблем.
- Playlist virtualization: потрібна ручна перевірка великого плейлиста.
- Home cache: потрібна ручна перевірка cache/navigation/restart/F5; не вважати повністю завершеним лише на підставі CI.


## Актуальний стан і аудит кешування (18.12.2026)

### CI та HEAD
- Windows workflow #192, run ID `50167974701`, перевірив кодовий SHA `5971db949bb83e87190785d8098350f524750c97`: Build success, Test success. Package та Upload artifact — skipped, отже installer/artifact не перевірені.
- Після нього HANDOFF-only commit `bea7775e53dc7494317bee104093d821843d1034` оновив контекст. Поточний HEAD перед цим записом: `bea7775e53dc7494317bee104093d821843d1034`.
- Quick Comments: реалізація з commit `5971db9` пройшла Windows Build/Test. Ручна UI-перевірка залишається за користувачем; не заявляти її виконаною.

### Аудит кешування сторінок — результати
- Навігаційна історія AppView зберігає поточні сторінки як AnyView у back/forward history, тому повернення назад може відновити їхній стан у межах поточного сеансу. Це не persistent cache. Повторний перехід на той самий маршрут викликає build_page_with_home_refresh і створює нову сторінку.
- Home має окремий persistent cache у `src/ui/pages/home_cache.rs`: ключ `home_cache`, джерело web/account/local, freshness 45 хв, max age 3 дні, continuation, incognito bypass.
- Subscriptions: `src/store.rs` має SQLite `feed_cache` по channel_id із JSON та fetched_at; `src/feed.rs` збирає кешовані записи та оновлює їх. `FeedPage::new` спершу читає кеш, але запускає refresh, якщо активний акаунт підписаний (кожне створення сторінки) або локальний кеш старший за 30 хв/відсутній. Є явна кнопка Refresh. Account feed і continuation живуть лише в AccountFeed у пам'яті сторінки; після створення нового FeedPage втрачаються. SQLite feed_cache не має fingerprint джерела RSS/Innertube, include Shorts/live, region/language чи account identity; отже перед розширенням використання треба виправити ключ/метадані, щоб не показувати несумісні дані. Profile filter — окремий runtime filter.
- Channel: `ChannelPage::new` заново завантажує channel header і Videos tab. Перемикання tab, sort, channel search і continuation виконують нові запити; окремого persistent cache немає. Потенційні ключі мають включати channel id, tab/sort/search, region/language і відповідний continuation.
- Playlist: remote playlist завантажується при створенні сторінки; continuation та вже завантажені VideoItem зберігаються тільки в об'єкті сторінки. Local playlists уже читаються з SQLite і не потребують мережевого кешу. Watch Later/private account playlists вимагають account isolation.
- Search: `SearchPage::new/load` повторює запит для query + SearchFilter; результати й continuation зберігаються лише в екземплярі сторінки. Ключ має включати нормалізований query, усі поля SearchFilter, region/language; короткий TTL, оскільки результати швидко змінюються.
- Library: local playlists/history читаються з SQLite; YouTube playlists у `LibraryPage::new` повторно завантажуються через `auth::my_playlists`, без окремого persistent cache. Cache має бути ізольований за стабільним account key.
- History: вже є окремий глобальний `AccountHistory`, що ізольований за Account::key(), coalesces pending requests і має мінімальний інтервал оновлення; не дублювати його загальним кешем сторінок.
- Shorts/Watch: мають активні playback, comments, related continuation та account-bound actions. Не кешувати механічно разом із звичайними browse pages; потрібен окремий аудит кожного підресурсу та session binding.

### Наступний підетап — Subscriptions cache design
- Перш ніж змінювати код, перевірити стабільний account key API, механізм перемикання акаунтів, інвалідацію при sync_subscriptions/unsubscribe/profile changes і всі feed settings.
- Розділити account subscriptions feed від local per-channel feed. Для account feed використовувати стабільний account key (не Arc pointer/session token) як namespace та перевіряти активний акаунт після async response. Зберігати snapshot + continuation разом.
- Для local feed cache додати version/config fingerprint: feed_source (RSS/Innertube), include Shorts/live та інші параметри, що змінюють payload; врахувати region/language лише якщо вони реально впливають на конкретний fetch path. Не показувати кеш, якщо fingerprint не збігається.
- Визначити явну freshness/max-age policy, залишити явну кнопку Refresh і не запускати автоматичне оновлення при простому повторному відкритті, якщо є придатний кеш. Визначити поведінку stale cache та помилок мережі.
- Profile/channel filter має застосовуватися поверх snapshot, не створюючи витоку даних між профілями/акаунтами. Subscription mutations/sync та зміни feed settings мають інвалідовувати або змінювати fingerprint.
- Реалізовувати тільки Subscriptions як першу сторінку; tests на cache key, freshness, config invalidation, account isolation, continuation і incognito. Потім Windows Build/Test. Інші сторінки не змінювати в тому самому етапі.
- Поточний аудит — read-only; код не змінювався. Наступна дія: завершити дизайн Subscriptions і реалізувати його одним невеликим перевірюваним підетапом із HANDOFF у тому самому commit.


## Subscriptions cache — перший implementation step (18.12.2026)
- У `src/api/auth.rs` додано внутрішній `account_cache_key()`: стабільний random history_key акаунта, що переживає перезапуск і відрізняється для різних акаунтів; Incognito повертає None.
- У `src/ui/pages/subscriptions.rs` додано persistent account-feed snapshot у kv з account key, region, language, timestamp, videos і continuation. Максимальний вік — 3 дні; кеш не читається в Incognito або для іншого акаунта/регіону/мови.
- Після async refresh дані зберігаються лише якщо session, account key і region/language усе ще відповідають активному стану. Continuation оновлює той самий snapshot; account switch/session change відкидає in-memory snapshot і завантажує кеш відповідного акаунта.
- Повторне відкриття Subscriptions більше не запускає refresh, якщо є придатний кеш. Автоматичне завантаження лишається для першого відкриття без кешу; явна кнопка Refresh зберігається. Для локальної стрічки наявна SQLite feed cache також повторно використовується без автоматичного refresh при кожному відкритті; перше завантаження без кешу лишається автоматичним.
- Додано unit tests на account/region/language isolation, максимальний вік та майбутній timestamp. Ручне UI тестування не виконувалося.
- Змінені файли: `src/api/auth.rs`, `src/ui/pages/subscriptions.rs`, `HANDOFF.md`. Перед commit перевірити актуальний HEAD; після commit перевірити Windows Build/Test.


- 18.12.2026: Follow-up у Subscriptions cache: додано явний Incognito bypass у `load_cached` (не читає ані account, ані local feed cache) та виправлено всі unit-test call sites після розширення `receive_feed`. Windows #195 для попереднього SHA `76b3a868` ще виконується; його результат не приписувати цьому follow-up. Новий commit повторно перевірити окремим Windows workflow.


- 18.12.2026: Виправлено unit test profile/account-feed: тест тепер перевіряє ізоляцію snapshot між профільним і account feed без підміни глобального активного auth session; production path і далі перевіряє account key + session identity. Windows #195 для SHA `76b3a868` перевіряє попередній варіант, а не цей follow-up.


## Windows CI failure analysis and recursion-limit policy (18.12.2026)
- Windows #195 (run `50171212201`, SHA `76b3a868f4cc4a9005b0b99f1231690ea072d2f0`), #196 (run `50171359501`, SHA `cc6eb266cce7a75f54c0b6b1a436d5f7bcdeac5c`) and #197 (run `50171467386`, SHA `237433d78fd2df2cb66c6d40fd06208dcdd14db7`) failed in **Build**, before Test. Their actual compiler error is E0507, not macro recursion: `cannot move out of an Arc` at `src/ui/pages/subscriptions.rs`, because `settings_snapshot()` returns an Arc-backed settings snapshot and code moved its String fields using `settings.region` / `settings.language`. Correct fix is to clone those two strings, not increase recursion_limit. This fix is committed in the follow-up after #197; it still requires a fresh Windows Build/Test run.
- **Permanent rule: do not try to fix compiler errors by blindly increasing `recursion_limit` to 512/1024/2048 or higher.** An increased limit only changes macro expansion depth and does not fix ownership/type errors or pathological macro context. First inspect the exact compiler diagnostic and its source location. Increase the limit only with concrete evidence that a legitimate macro expansion needs more depth, and document that evidence.
- Proven structural fix from the earlier Home cache incident: #179 reported `recursion limit reached while expanding #[test]` at `src/ui/pages/home.rs:540`. The successful approach was to extract Home cache helpers/tests into the separate `src/ui/pages/home_cache.rs` module, replace broad `use super::*` in tests with explicit imports, and keep `recursion_limit = "1024"`. Windows #180/#181/#182 passed Build/Test with this structural refactor (recorded earlier at commit `b30c065`). The competing limit-only attempt at 2048 was not retained; structural separation solved the actual macro expansion problem. Prefer reducing module/test macro context over raising limits.
- Current fix: `src/ui/pages/subscriptions.rs` now clones `settings.region` and `settings.language` from the Arc-backed snapshot. HANDOFF updated atomically with this source change. Next: verify the new Windows workflow; do not mark this change successful until Build and Test both pass.


## Subscriptions cache — Windows CI confirmation (18.12.2026)
- Windows workflow #198, run ID `50173184835`, перевірив HEAD SHA `2f0a5d74574e5a0920ef5bee93654abc970b4457`: workflow completed with conclusion `success`; job `windows`, кроки Build і Test — `success`. Package та Upload artifact — `skipped`, тому інсталятор/пакет не перевірялися.
- #198 підтверджує виправлення E0507 у Subscriptions cache: копіювання `settings.region` і `settings.language` через `.clone()` замість переміщення String із Arc-backed settings snapshot.
- Наступний функціональний крок кешування: окремо дослідити Channel page та спроєктувати cache keys/invalidation для header, tabs, sorting, search і continuation. Не змінювати інші сторінки в цьому етапі; зберігати account/region/language isolation там, де дані залежать від них. Після завершення аудиту реалізовувати лише один підетап і перевірити Windows Build/Test.
- Ручне UI-тестування Subscriptions cache не виконувалося; його результат має підтвердити користувач.


## Channel page cache — read-only audit (18.12.2026)
- Перевірено `src/ui/pages/channel.rs` (blob `47ada499e7c6c16749c0fd4dae247846c433c235`), `src/store.rs` (blob `a2243e1d34545ed0fa9a5ebcfa77af562fa01a18`), `src/api/types.rs` (blob `f6336f7eec83d566f8f44fc5b5b66bee96ecaf3d`) та `src/api/auth.rs` (blob `65613e3bfb2421377206334abe4e030cd54ad9d1`).
- ChannelPage::load завантажує header + Videos tab при кожному створенні сторінки. `select_tab` повторно запитує вкладку; `select_sort` використовує sort continuation token; `search_channel` виконує окремий пошук; `load_more` додає continuation до поточного екземпляра. Результати й continuation існують лише в пам'яті сторінки; persistent cache для Channel відсутній.
- У `store.rs` вже є загальне SQLite kv сховище (`kv_get/kv_set`), придатне для компактного JSON snapshot. Існуючий `feed_cache` прив'язаний до channel_id і має іншу семантику; не перевикористовувати його для Channel page.
- `Item` та `ChannelItem` уже підтримують Serde, але `ChannelTab`, `Page`, `ChannelPage` і `SortChip` наразі не мають потрібних Serde derives. Перед реалізацією вирішити, чи додати derives до типів, чи створити окремий serializable cache DTO; не серіалізувати неявно весь API response без перевірки.
- Попередній дизайн: окремі записи для channel header/metadata та кожного виду вкладки; ключ щонайменше включає channel id, params/tab identity, region і language. Search cache має включати normalized query; sort cache — ідентичність sort token/режиму. Snapshot зберігає items і continuation разом. Не змішувати різні вкладки, сортування чи пошукові результати.
- Дані публічного каналу не потребують account namespace, але Incognito має обходити persistent cache. Region/language мають входити до ключа, оскільки впливають на запити/локалізований payload. При зміні settings кеш із несумісним fingerprint не використовувати.
- Врахувати короткий TTL для актуальності каналу й обережність із persisted continuation tokens: при помилці продовження не ламати сторінку; користувач має мати змогу Refresh/перезавантажити. Блокування каналів, keyword filters, hide_shorts та інші локальні фільтри застосовувати поверх snapshot під час render, а не зберігати як відфільтрований набір.
- Цей аудит read-only; код Channel не змінювався. Наступний підетап — уточнити invalidation/refresh поведінку та реалізувати тільки базовий cache header + звичайних tab first-page snapshots із тестами key/freshness/Incognito/region-language isolation. Search/sort/continuation cache додавати окремим підетапом після перевірки базового варіанта.


## Channel page cache — first implementation (18.12.2026)
- Added `src/ui/pages/channel_cache.rs` as a separate cache module. It stores channel metadata/header, visible tab definitions, first-page items, continuation and sort chips in SQLite kv. Cache key includes channel ID, tab params, region and language; cache version is explicit.
- Cache is bypassed in Incognito. Only nonempty snapshots are persisted. Read path rejects mismatched channel ID, invalid/future timestamps and entries older than the 45-minute freshness window (3-day hard maximum). Only fresh entries are served.
- ChannelPage initial load now uses the cached Videos first page when valid and avoids a network request. Successful network load writes the snapshot. Selecting a regular tab writes its first-page snapshot using that tab's params. Added an explicit Refresh control in the channel header to bypass cache and fetch the latest Videos page.
- Search results and sort-selected pages are not cached in this step. Continuation and sort chips are retained with each first-page snapshot; snapshots are served only for 45 minutes. Local filters remain applied during render and are not baked into cached items.
- Added unit tests for 45-minute freshness, 3-day hard age bound, and future timestamps. Windows Build/Test must verify this implementation before extending caching. Manual UI verification remains with the user.


- Follow-up before CI: tab selection now checks its own tab-params cache key before making a request (not merely writing snapshots); `hide_shorts` is included in the cache key because it changes the visible tab list saved in the snapshot. This avoids serving a tab layout created under a different Shorts-visibility setting.


- Safety follow-up before Windows verification: Channel cache writes now use the region/language/Shorts-visibility snapshot captured before each request and are discarded if those settings changed before the response arrives. This prevents an in-flight request made under old settings from being written under a new settings key.

## Channel cache — Windows build failure and visibility fix (18.12.2026)
- Windows #50179202495 (run ID `50179202495`) перевіряв PR merge commit `fe37cfa9323deabfec3a216d79a6d8fbc7a14336`, який містив Channel cache commit `b69baf8b5a173d9df18e4fcba5d76f97ca460345`. Job `windows` завершився failure на кроці Build; Test був skipped.
- Лог показав 15 помилок Rust E0616 у `src/ui/pages/channel.rs`: усі поля `CachedChannel` були приватними всередині дочірнього модуля `channel_cache`, хоча батьківський модуль читав їх для відновлення snapshot. Це visibility issue, не recursion/macro issue; `recursion_limit` не змінювати.
- Виправлення: у `src/ui/pages/channel_cache.rs` усім полям `CachedChannel` надано `pub(super)`. Доступ відкритий тільки батьківському модулю `channel`, не всьому crate. Інші файли/поведінка кешу не змінювалися.
- Кодове виправлення commit: `17a647c320d216108918ae8f66cc634422fcf948` (`fix(channel): expose cached snapshot to parent module`). HANDOFF оновлюється окремим наступним commit у тій самій робочій сесії.
- Наступний крок: перевірити Windows PR workflow для нового HEAD; підтвердити Build і Test success до продовження Channel cache. Не заявляти ручне UI тестування.


## Channel cache — follow-up syntax correction (18.12.2026)
- Windows #204, run ID `50183481650`, checked PR merge SHA `e94e3464abf7c0de2d00d0ab63f5602e370d8138` (containing source commit `17a647c320d216108918ae8f66cc634422fcf948`). Build failed; Test skipped.
- Actual log diagnosis: the previous automated replacement correctly added `pub(super)` to `CachedChannel` fields but incorrectly also added it to parameters of `save(...)`. Rust rejected these parameter declarations at `channel_cache.rs:50-56` with parser errors, followed by unresolved parameter names. This was a patching mistake, not a new cache design issue.
- Corrected `src/ui/pages/channel_cache.rs`: retained `pub(super)` only on the `CachedChannel` struct fields; restored ordinary function parameters in `save`. Commit: `d29749f948509f82e735ec82875585f60c3c6683`.
- Next: Windows Build/Test for this new source commit must finish successfully before proceeding. Do not change recursion_limit. No manual UI test has been performed.


## Playlist RAM window — backing-store groundwork (18.12.2026)
- Current confirmed issue: playlist virtualization limits constructed UI rows, but PlaylistPage still retains every fetched full VideoItem in RAM. Reducing overscan alone does not solve this.
- Added store::playlist_item(playlist_id, video_id) to hydrate one local playlist item directly from SQLite, avoiding full-list deserialization for window reloads.
- Added account/namespace-scoped per-video remote backing-cache helpers: playlist_remote_video_get/set. Cache keys use length-prefixed namespace/playlist/video identifiers; entries expire after 3 days; Incognito is guarded on both read and write. The caller must provide a stable account namespace for private/account playlists and an explicit public namespace where appropriate.
- This is storage groundwork only; it does NOT yet bound PlaylistPage RAM. Do not claim the memory issue is fixed until the page uses compact metadata entries plus a bounded Option<VideoItem> resident window and can rehydrate rows when scrolling back. Preserve Incognito's no-persistent-write rule. Next step: integrate the metadata/resident-window model into playlist.rs, then Windows Build/Test.


### Windows CI #2 failure and correction (18.12.2026)
- Run #2 / run ID 50190958042 failed in Windows Build (Test skipped) at src/store.rs:1576.
- Exact compiler error E0308: assigning the result of `.optional().ok()?` to `String` yielded `Option<String>`; the outer Result conversion had been unwrapped, but the optional row itself had not.
- Correct fix: use `.optional().ok()??` to propagate both query errors and a missing row from the Option-returning helper. No recursion-limit change.
- The failing run was on PR merge SHA deba228211e3dccb9bc63f8721746e3150fbdbe2; source head at the time was 4278330b1ad950f57400a5398a860e71b0d20336.


## Playlist RAM window — bounded resident model integration (18.12.2026)
- Windows run `50191544412` on SHA `228e111ced9d30265f4a839bf0e8603a3db256e4` completed successfully; Windows Build and Test passed. Packaging steps were skipped.
- Playlist page conversion started: compact `PlaylistVideoEntry` metadata with optional resident `VideoItem`; local rehydration via `store::playlist_item`, remote via account/public-scoped backing cache. Incognito and authenticated sessions without stable account key do not evict.
- This source change requires Windows Build/Test and further review of rendering, scroll-back, bulk actions, watched removal, and local playlist ordering. Manual UI testing remains unperformed.


## Playlist resident-window follow-up (18.12.2026)
- Bulk Play all and Download all now hydrate missing models into a temporary vector without retaining those models in PlaylistPage; the normal resident set remains bounded to the visible virtual rows.
- Resident-window membership uses a HashSet for linear membership checks while walking metadata entries.
- Remote per-video cache now rejects future timestamps as well as expired entries.
- Added a test asserting a middle virtual window remains within 40–50 rows (for the current 880px viewport and 110px row height).
- Windows run `50193256896` for prior source SHA `478eafb195a612c3c2ed4a6d829317e6b3e44a4c` was still in progress at the time of this follow-up; its result must be recorded separately. This follow-up needs its own Windows Build/Test run.


## Playlist RAM window — CI diagnosis and integrated hardening (18.12.2026)
- Windows #212 / run `50193256896`, source SHA `478eafb195a612c3c2ed4a6d829317e6b3e44a4c`, failed in Build; Test was skipped. Windows #213 / run `50193421733`, source SHA `51875c228e0e0ba3b5d9e419778bcbccd015c445`, failed in Build; Test was skipped.
- Both logs identify the same E0382 at `src/ui/pages/playlist.rs:58`: playlist `id` was moved into the blocking request closure, then used by the async response closure for backing-cache writes. A separate `request_id` clone now belongs to the blocking request. No recursion-limit change.
- Remote backing namespace is captured from the initial account identity and region/language settings and remains fixed for the page lifetime; Incognito bypasses reads, writes and eviction.
- Added metadata fallback reconstruction when a local/remote backing item is missing or expired, so a row never disappears just because its full-model cache entry is unavailable.
- Play-from-row resolves the queue position by video ID rather than a possibly compacted index. Bulk Play/Shuffle and Download keep hydrated models in temporary vectors only.
- Removed remote videos now have their per-video backing entries deleted. Corrupt, future-dated and expired cache records are cleaned up on read.
- Virtual window caps overscan at 50 full models on tall screens while retaining every actually visible row. Tests cover tall viewport bounds, fallback models, queue identity mapping and length-prefixed cache-key collisions.
- Integrated changes require a fresh Windows Build/Test run before validation. Manual UI testing remains unperformed.


- Incognito transition hardening: when a page enters Incognito (or loses a stable cache namespace), resident-window maintenance restores missing rows from compact metadata and switches to the all-models-resident behavior. It does not read or write the persistent remote backing cache in that mode.
- Extracted the remote cache age predicate and added tests for fresh, exact-boundary, expired and future-dated entries.


## Playlist RAM window — avoid full-model spikes during list construction (18.12.2026)
- Remote first-page and continuation responses are now converted directly into compact metadata entries after the per-video backing write. When a safe cache namespace exists, full VideoItem models are dropped as each entry is constructed instead of remaining resident until the first UI render. Incognito and unidentified-account sessions keep the full models resident as required.
- Local playlists now query only video ID, title, channel name, duration and thumbnail from stored JSON when constructing the page. Full local VideoItem models are loaded from SQLite only for the current virtual row window. This removes the previous full-list deserialization spike on local playlist entry.
- Added tests for compact metadata parsing and compatibility with older JSON entries that omit optional metadata fields.


- Incognito policy clarified and tested for both local and remote playlists: no full-model eviction occurs in Incognito, even when local SQLite reads are available. Existing evicted entries are rehydrated from non-writing fallback paths; remote persistent cache remains bypassed. The normal local-playlist path still uses point reads and bounded residency.


## Playlist compact metadata preserves visible card behavior (18.12.2026)
- Compact playlist entries now retain the fields used by row rendering and routing: channel ID, compact thumbnail, duration label, views/date, live/Shorts/upcoming/member-only flags and playlist ID. If a remote backing row expires, reconstructed VideoItem values still display badges/meta lines and preserve channel navigation and show/series playlist routing.
- Session-bound feedback tokens stay in page RAM metadata and are reattached after backing reload; they are not written to SQLite because VideoItem Serde deliberately skips them.


## Playlist bulk rehydration performance (18.12.2026)
- Bulk local Play/Download now loads the local playlist with one ordered SQLite query rather than one point query per video.
- Bulk remote Play/Download now loads all fresh records for the playlist with one prefix-scoped SQLite query; expired/corrupt rows encountered in that batch are deleted. The remote namespace/playlist prefix is length-delimited and uses SQLite substring matching instead of LIKE wildcards.
- These temporary queues do not repopulate PlaylistPage's resident set; the normal on-screen window remains bounded.


## Playlist RAM window — batch persistence and incremental resident tracking (18.12.2026)
- Remote first-page and continuation pages now persist all newly fetched models in a single SQLite transaction. The bulk cache writer serializes borrowed VideoItem references (no per-item model clone) and commits the page atomically; the page then immediately retains only compact metadata entries when a safe backing namespace exists.
- Remote bulk rehydration now moves cached VideoItems out of its temporary HashMap instead of cloning each model again. Local Play/Download remains a single ordered query.
- Bulk remote removals delete all backing rows in one SQLite transaction.
- PlaylistPage tracks resident entry indices. Normal scroll renders hydrate only newly entering rows and evict only rows leaving the previous window instead of scanning/reassigning every metadata entry on each render. It rebuilds the index map only after removals/reordering.
- Remote cache reads are disabled if the authenticated account changes while a page remains open; the page switches away from the old account's backing namespace rather than reading data from a stale account context.
- Added batch-key prefix-isolation test. Windows Build/Test for the resulting HEAD are required; no manual UI test has been performed.


## Playlist fallback rows remain rehydratable (18.12.2026)
- A missing or blocked backing read no longer stores a metadata-only fallback as if it were a full resident VideoItem. The fallback is now constructed temporarily for rendering/bulk queue use; the resident slot stays empty, allowing a later normal-mode/account-restored render to rehydrate the original full model.
- The Incognito/unavailable-cache path records only indices that truly have full resident models. Previously evicted remote entries remain nonresident without any persistent cache read/write; visible fallback cards remain present rather than collapsing their spacer slots.


## Playlist cache durability and batch-reader correctness (18.12.2026)
- Fixed the batch remote-cache reader to decode the JSON-string layer written by the existing kv abstraction before deserializing CachedPlaylistVideo. Added a round-trip test using the exact on-disk encoding. This restores remote bulk Play/Download from backing entries; previously the batch reader could misread the double-encoded kv value and fall back to metadata.
- Remote batch persistence now returns success only after a complete transaction. Serialization/SQLite errors roll back the page write. PlaylistPage evicts full models only when the backing transaction succeeded; otherwise it keeps models resident and disables eviction for that page.
- If a continuation-page cache write fails after earlier pages were evicted, the page stops eviction and rehydrates previously cached entries using the captured namespace (except in Incognito), while keeping newly fetched models resident.
- The resident index set now retains only rows that actually have a full VideoItem after a cache miss; subsequent renders retry the backing read rather than treating a fallback as a successful hydration.


## Playlist remote backing moved to a dedicated SQLite table (18.12.2026)
- Replaced the experimental general-kv key/value cache with a dedicated `playlist_remote_items` table keyed by (namespace, playlist_id, video_id), plus an index on cached_at. Namespace includes account/public identity and region/language.
- Single-row rehydration and bulk playlist lookup now query this table directly through its composite primary-key index. This avoids scanning unrelated settings/cache keys and removes the former double-encoded JSON-string layer.
- Batch writes serialize borrowed page models in a transaction, verify every write, and only permit eviction after successful commit. Batch remove uses the same composite key.
- Every successful batch write prunes expired/future-dated rows globally under the three-day retention policy using the cached_at index. Reads additionally delete corrupt, expired or ID-mismatched rows for the requested playlist.
- Existing databases receive the new table/index through the regular CREATE TABLE IF NOT EXISTS schema initialization and database repair schema. The old experimental kv keys are no longer read by this feature.
- Windows Build/Test is required for this schema/storage migration and the current resident-window implementation.


- Final source review caught and removed a stray Serde derive attribute left above the TTL constant during the switch from the old key/value cache struct to the dedicated SQLite table. This correction is included before the current Windows validation.


## Windows Build diagnosis — mutable batch cache extraction (18.12.2026)
- Windows #215 / run `50195719039`, source SHA `ea20919e265b5019036562acb61742426d83df73`, failed in Build before Test. Exact compiler error E0596 at `src/ui/pages/playlist.rs:349`: `cached.remove(&entry.id)` requires a mutable HashMap binding in `rehydrate_all`; changed `let cached` to `let mut cached`.
- Removed the unrelated `unused_mut` warning on the playback queue index. No recursion-limit change.
- Current dedicated-table migration and full resident-window changes still require the newest Windows Build/Test result.


## Playlist final resident-set consistency follow-up (18.12.2026)
- Bulk remote queue reconstruction reattaches each entry's session-bound feedback token after moving its full VideoItem from the dedicated SQLite table. The token remains RAM-only and never enters persisted JSON.
- Resident-index delta bookkeeping now starts with an empty next set and inserts only rows confirmed to contain a full resident model. Failed/missing backing reads stay out of the set and are retried on subsequent renders rather than being treated as hydrated.


## Playlist card/menu model sharing (18.12.2026)
- Playlist resident models are now stored as `Arc<VideoItem>`. The virtualized playlist card uses the same Arc allocation as the page's resident entry.
- Added `compact_row_with_shared` for callers that already own a shared model. The playlist render passes an Arc clone, and both the right-click menu and three-dots menu capture Arc handles rather than independently cloning full VideoItem structs.
- Existing compact-row API signatures remain available for non-playlist callers; those callers still supply borrowed VideoItems and are adapted through the shared implementation. Visual/menu behavior and route handling are unchanged.
- This keeps menu closures from silently adding two extra full VideoItem copies per visible playlist row. The resident-window count now reflects the same underlying full model objects retained by row/menu closures.


## Windows Build diagnosis — single-item remote cache row (18.12.2026)
- Windows run `50196317683`, merge SHA `20c81c461eb02769cba9a2b8326a96a8c0ebefcc` (source head `2783c498cd575136da300d9a5ce458cbc6f9918`), failed in Build at `src/store.rs:1682`; Test was skipped.
- Exact E0308: `.optional().ok().flatten()?` already unwraps the outer optional result via `?`, yielding the row tuple, but the binding incorrectly declared `Option<(i64, String)>`. Corrected to destructure the tuple directly and use `.optional().ok()??`, matching the established rusqlite/Option error propagation pattern.
- This E0308 was still present in the newer dedicated-table implementation; it is corrected here before the next Windows validation. No recursion-limit change.


## Playlist cache context changes cannot enable unsafe eviction (18.12.2026)
- The remote cache namespace now validates both the captured account key and the region/language settings still active when a page reads or writes backing data. A settings change while the page is open therefore disables backing access for that page instead of mixing responses from different locales.
- A failed backing transaction or unavailable cache context permanently marks the current page's backing as not ready. Later switching back to the previous account/locale cannot accidentally make newly appended, never-persisted models eligible for eviction.
- Added a pure locale-context test for region and language isolation.


## Playlist playback queue is now metadata-backed (18.12.2026)
- Removed the last major RAM bypass: `PlaylistPage::play` previously rehydrated every full VideoItem and passed that vector into Player.queue; Player then also drained every remaining continuation page into a second full-model queue. The queue itself now stores compact metadata stubs backed by the same local/remote per-video SQLite storage.
- Added `PlaylistQueueBacking` to Player. Selecting Next/Previous or a queue row restores only the selected full VideoItem from the local point-read or remote per-video table. The active playback model is full; the queue retains only row-visible metadata.
- Background continuation pages are persisted transactionally to the dedicated remote table and immediately converted to compact queue stubs. If backing fails or the account/locale context changes, the newly returned page remains full in the queue instead of being discarded.
- Queue panel, numbering, shuffle, move/remove, repeat, next/previous, and tab snapshots continue using the same ordered `Vec<VideoItem>` interface, now populated with small metadata stubs for backed playlist queues. Feedback tokens are reattached from each stub when restoring the full model.
- Local Watch routes now load compact playlist metadata instead of deserializing every local VideoItem; the queue uses local point reads when a video is selected. Incognito retains the original full-model path and bypasses persistent remote backing.
- A Watch page skips merging another full YouTube playlist window into an already metadata-backed Player queue. Non-playlist/manual queues retain their prior behavior.
- Added a controller test asserting queue stubs preserve row-visible fields while dropping description payload. Windows Build/Test is required for this integrated cross-module change; manual UI verification remains unperformed.


- Final review of the integrated playback-queue patch caught a duplicated `queue_backing()` getter in `Player`; removed the duplicate before the next Windows validation. This is a source-level method duplication, not a behavioral change.


## Watch route starts from the restored queue model (18.12.2026)
- Fixed the initial Watch-page bootstrap for metadata-backed queues. Previously PlaylistPage populated Player.queue with compact metadata stubs, navigated to Watch, and Watch::new called `p.play(stub, ...)` directly. That bypassed `PlaylistQueueBacking` for the first selected video, even though Next/Previous correctly restored models.
- Watch::new now finds the selected video in the existing queue and calls `play_queue_index_with_start`, which restores the full local/remote VideoItem first and preserves an optional deep-link start timestamp.
- When a local playlist queue is created during Watch construction, the same backed queue-selection path is used. Incognito still plays from the full local playlist model without attaching persistent backing.


## Watch queue panel virtualization (18.12.2026)
- The Watch queue panel no longer clones the entire Player.queue or constructs card/menu elements for every queued video on each render. It clones only the compact metadata stubs in a small viewport window (400px panel, fixed row-height estimate, 3-row overscan) and inserts top/bottom spacer rows to preserve scroll geometry.
- Queue item actions and numbering retain the original absolute indices. When Next/Previous, shuffle or queue reordering changes the active position, the scroll handle moves to the active row before calculating the virtual range; saved/restored scroll positions remain unchanged.
- Added tests for top/middle queue windows, end clamping, empty queues and short queues.
- Windows run `50201837467` for SHA `7159917f4e5a74c0b59df38cc5659a3b4210fc1c` was still running during this edit; its result is tracked separately from the next combined Windows validation.


- Pre-CI source review corrected the virtual queue row callbacks to capture copied absolute indices rather than references into the temporary visible-row vector. Also removed a duplicated `plc2` binding introduced while restructuring the queue panel. These are included in the queue-virtualization commit below.


- Fixed queue row geometry to exactly `QUEUE_ROW_HEIGHT` and marked row/spacer elements non-shrinking. The scroll-to-index calculation and the actual flex layout now use the same height, so the virtual range stays aligned even deep in a very long queue.


## Incognito local-playlist loading and bulk deletion (18.12.2026)
- Local PlaylistPage initialization/reload now branches on Incognito. Normal mode reads compact metadata only and hydrates the current row window. Incognito reads the full local list once and retains the original all-models-resident behavior, avoiding a burst of per-video point reads during the first render.
- Remove-watched on local playlists now deletes all selected rows inside one SQLite transaction through `playlist_remove_many`, then reloads the page once. This replaces one independent write/lock cycle per video.


## Watch response no longer retains a duplicate full playlist window (18.12.2026)
- For a Player queue with durable playlist backing, the Watch API response's own nearby playlist window is compacted with `playlist_queue_stub` after the legacy non-backed queue merge has had its opportunity to run and after the playlist title is read.
- The Watch page now retains only metadata from both the Player queue and its `WatchInfo.playlist.items` window. This removes a hidden extra set of full VideoItem models (typically the nearby YouTube playlist window) that otherwise survived in WatchInfo even though it was not used by the backed queue UI.
- Non-backed/manual/Incognito queues retain the original WatchInfo models and merge behavior.


## Windows CI diagnosis — queue panel virtualization (18.12.2026)
- Windows #f2cc4c1 / run `50202254699` failed in Build with E0597 at `src/ui/pages/watch.rs:1938`: row menu closures captured a reference to the index in the temporary `visible_queue` vector, requiring that vector to live for `'static`. Fixed in `ab958bb` by copying `let index = *i` before constructing each callback and capturing the owned usize.
- The same run reported an unused `can_back` local in `PlaylistPage::append_videos`; removed it here. A prior duplicate `plc2` binding was also removed before this HEAD.
- Test was skipped for #f2cc4c1 because Build failed. The exact fix is included in later HEADs; Windows Build/Test validation is pending for the latest commits.


## Watch route local-playlist membership guard (18.12.2026)
- Fixed a direct-route regression in Watch::new: a local playlist URL used to default a missing video ID to queue index 0 when the requested video was absent from the playlist or the playlist was empty. That could start the first playlist video instead of the exact ID in the URL.
- The local-backed queue is now constructed only when the requested ID is found. Otherwise the queue is reset and the requested Watch stub is played, preserving the previous direct-URL behavior.


## Avoid duplicate full models in played-before history (18.12.2026)
- Player previously copied every current full VideoItem into the bounded `played_before` history even when advancing through a playlist-backed queue. That queue already holds compact stubs for every previous position, so the full-model history copy was redundant and could retain up to 50 extra full VideoItems alongside the PlaylistPage's resident window.
- `remember_played` now skips this duplicate retention when a backed queue advances to an index greater than zero. Previous/Next still uses the queue stubs and rehydrates only the selected model. The first queue item and all ordinary non-backed playback retain the previous-history behavior.
- Added pure tests for backed queue advancement, first-item behavior and non-backed playback.


- Refined the played-before guard to check whether the *current video ID* is already present in the backed queue, rather than inspecting the next queue index. This avoids recording a playlist item as a separate history entry when navigating from queue index 1 back to index 0, while still remembering a video that was playing before a new playlist queue was installed.


## Windows CI results — integrated playlist/queue work (18.12.2026)
- Windows run `50201837467` for SHA `7159917f4e5a74c0b59df38cc5659a3b4210fc1c`: Build SUCCESS, Test SUCCESS. Covers the metadata-backed Player queue and selected-model restoration on Watch entry.
- Windows run `50202312792` for SHA `ab958bb10c1fcada651c35c43ac40ceaba9ba3c2`: Build SUCCESS, Test SUCCESS. Confirms the queue-panel virtualization callback ownership fix (`E0597` from earlier #f2cc4c1 was resolved by copying each absolute index into the closure).
- Windows run `50202400484` for SHA `1456ef397ea2a1e7575184698b65e5e05fdcb597`: Build SUCCESS, Test SUCCESS. Covers fixed-height queue rows/spacers and virtualization range tests.
- The most recent prior checks also show Build SUCCESS while Test was still running: `50202532093` (SHA `8337235a49e116091fd1fc7fc19d4d79e6559ea6`), `50202655359` (SHA `00751ea30e70742a8e00ac377efa30f8ea344e7d`), and `50202733035` (SHA `56aa74793af1b6b0dbc0159aa9e625d54980fa4d`).
- Windows run `50203209823` (SHA `46f5483d4220bea0efe5e9adc9f41ce8deddf1fe`) and `50203527848` (SHA `8511cecc606e8442fb98aac665d2901bad486014`) were still building when checked.
- Current code SHA before this documentation-only update: `6482fb59683c234200dde7a5e1ebbdad3639bf20`; Windows run `50203616433` was still in Build, Test pending. Re-run/complete validation for the resulting documentation HEAD as well.
- All of these are Windows job results; Linux workflows are not used as the acceptance gate. No recursion-limit change was made. Manual UI testing remains unperformed.


## Top bar/sidebar visibility customization (18.12.2026)
- Added eight persistent Settings fields with default `true`: Back, Forward, Refresh, New tab, app logo, search/YouTube URL input, Downloads and Settings header button. The first Windows validation (#244, run `50207036245`) caught an extra second argument on the one-parameter `logo(size)` helper; the next combined commit corrects it.
- Each control is conditionally omitted from the top-bar element tree. Hiding a control removes its layout slot rather than leaving an empty placeholder. Existing width-aware behavior remains: Refresh and New tab still require the roomy breakpoint, while remaining controls reflow naturally.
- The search field is the same input for search queries and pasted YouTube links (`parse_youtube_url`); the current UI has no separate URL field/button. Its visibility toggle deliberately controls both behaviors together. Ctrl+L/Ctrl+K/slash focus is disabled while that field is hidden.
- Settings in the full sidebar now appears immediately after Downloads and before the channel-subscription list and Explore section. The compact rail also gets a Settings entry after Downloads. The top-bar Settings button remains independently hideable; the sidebar entry stays available as a recovery path.
- Added all eight titles and descriptions to every locale JSON in `src/i18n/locales`, including contextual Ukrainian wording. Old `settings.json` files retain the visible-by-default behavior through struct-level Serde defaults.
- Added tests for default visibility, compatibility with legacy settings objects, and explicit false values.
- Source files: `src/store.rs`, `src/ui/app.rs`, `src/ui/pages/settings.rs`; translations: all locale JSON files; this HANDOFF is included atomically.
- Baseline parent `63e60b8ec4f1cdb870962453c683077f9c738fa0` had Windows run `50203992297` Build SUCCESS and Test SUCCESS. The new source patch requires its own Windows Build/Test. Manual UI testing has not been performed.
- Next implementation backlog: full Ukrainian UI/localization audit (including natural contextual translations and Shorts terminology), then the «Можливості» catalog in Settings, then CI-generated build metadata/About and a separate safe updater/upstream-sync design. Do not replace the existing upstream updater until its release/assets/signature audit is complete.



## Channel page: subscriber count, video views and expanded About details (18.12.2026)
- User request: the Channel page should resemble YouTube's creator page more closely by showing subscriber totals, video view counts, and the full description with links and available channel facts.
- Root cause found: the current page-header parser recognized subscriber count only when its label contained the English substring `subscriber`. With Ukrainian or other localized YouTube metadata, the count was silently discarded. The description UI used `rich_text` without the `DescriptionLink` command-run spans, so link labels could not retain their destinations.
- `ChannelItem` is extended with backward-compatible, serialized description links, owner URLs, channel view count, country and joined date. Old cached `ChannelItem` JSON remains deserializable through `#[serde(default)]`; channel cache version is bumped to 2 so stale snapshots are refreshed.
- The channel header parser recognizes subscriber/video labels in multiple languages and has a stable metadata-part fallback for locales whose label text is not known. It also reads `aboutChannelViewModel` fields when YouTube supplies them and keeps only HTTP(S) external links.
- The expanded description now uses `rich_text_with_links`; its «Показати більше» section reveals available channel views, country, joined date and owner links. Fields are omitted when the API does not provide them rather than fabricated.
- Individual video views continue to flow through `VideoItem.views_text` into the shared card metadata line and remain subject to the user's `hide_view_counts` setting. Added a localized lockup regression test to ensure the video count is retained.
- Added parser/cache compatibility tests and Ukrainian localization regression tests. Corrected 39 existing Ukrainian strings where terminology was misleading (including `Hide Shorts` → `Приховати Shorts`), and added four Channel About labels to all 15 locale catalogs.
- The combined patch includes the previous top-bar compile fix. Windows Build/Test for the resulting commit are required; manual UI verification remains pending.


## Windows Build diagnosis — ChannelItem initializers after metadata extension (18.12.2026)
- Windows run `50208961846` (#245) for SHA `4342cfe5eb52560eef7a41d867311b0a0ed20757` failed in Build; Test was skipped.
- Exact compiler diagnostics: E0063 at `src/ui/pages/shorts.rs:1309` and `src/api/innertube.rs:525`: two explicit `ChannelItem` literals did not provide the five newly-added metadata fields (`description_links`, `external_links`, `view_count_text`, `country_text`, `joined_text`).
- Corrective change: append `..Default::default()` to the Shorts fallback ChannelItem and the search-result `parse_channel_renderer` initializer. This preserves their existing explicitly parsed values while defaulting the new optional metadata. No recursion-limit change.
- These two fixes are committed together with this HANDOFF; rerun Windows Build/Test for the new HEAD. Package/artifact steps remain separate, and manual UI testing has not been performed.


## Windows Test diagnosis — lockup fixture shape (18.12.2026)
- Windows run `50209484343` for SHA `694ea3679140c4793b37887f9c8bc05fbe1c5d7f`: Build SUCCESS, Test FAILURE; Linux Build SUCCESS.
- Test summary: 293 passed, 1 failed, 41 ignored. Only failure was `api::innertube::channel_metadata_tests::channel_video_lockup_recovers_a_localized_view_count`, panicking at `src/api/innertube.rs:2590` because `parse_lockup(&lockup)` returned None.
- Root cause is test fixture shape, not parser behavior: `walk_items` unwraps the outer `lockupViewModel` before calling `parse_lockup`, while the test passed the wrapper itself. Correct test call is `parse_lockup(&lockup["lockupViewModel"])`. No production parsing code change and no recursion-limit change.
- Fix and this HANDOFF are committed together; the new Windows Test must confirm.


## Windows green baseline and next combined feature batch (18.12.2026)
- Confirmed current source HEAD before this batch: `8d84e50bf7ef3f4089ba64b1020efa967cbd9361`; PR #2 remains draft and unmerged, `main` unchanged.
- Windows run `50283452138`: Build SUCCESS, Test SUCCESS. Linux run `50283452214`: Build SUCCESS. This closes the previous lockup test fixture fix; the Windows test suite passed on `8d84e50bf7ef3f4089ba64b1020efa967cbd9361`.
- The next source batch adds the actual channel About-panel continuation request. It is deliberately called only by the initial ChannelPage load through `channel_with_about`; tab changes continue using the normal `channel` method, so switching Videos/Shorts/Live does not issue another About request. Failures to fetch the panel are non-fatal to the page.
- About-panel parsing reads the full owner description, subscriber/video/view totals, country, joined date and titled outbound links. YouTube redirect URLs are unwrapped to their final HTTP(S) target; non-web schemes are rejected. The business-email sign-in prompt is not treated as an email address.
- Channel cache schema is bumped to v3 to keep the new destination-display text and enriched About data. Tab-cache hits no longer replace the initial channel header with a less-complete tab snapshot.
- Adds a Settings > Features catalog with direct navigation to existing setting sections, plus a Build identifier in About (short commit, branch/tag and Actions run). Build metadata is sourced from GitHub Actions variables and falls back to local git metadata for local builds; values are sanitized before Cargo directives.
- Manual UI testing has not been performed. New Windows Build/Test required for this batch.


## Full Ukrainian UI terminology and missing-key audit (18.12.2026)
- Baseline before this patch: `bdcf5e8a94609aa077142f0c54835390a64fd254`; PR #2 remains draft/unmerged and `main` remains unchanged.
- Audited the main application UI sources for translation calls (`t()`, `tf!`, and labels/descriptions passed to common UI helpers such as `row` and `pill`). This exposed 78 user-facing English messages that were used by current source but absent from every locale catalog, despite all catalogs having matching key counts.
- Added those 78 missing source keys to all 15 locale catalogs. Ukrainian contains contextual translations; other locales receive the unchanged English source as a fallback until translated. All 15 catalogues now contain exactly 1,112 keys.
- Reworked 66 existing Ukrainian translations/terminology entries in the same pass: Shorts is kept as the product feature name (not translated as “короткі”), feed becomes “стрічка”, playlists use “плейлист”, chat is “чат”, podcasts are “подкасти”, and brand references use ShkarpetTube. Also corrected broken apostrophe spacing, awkward literal wording, login/subscription wording, FFmpeg/yt-dlp descriptions and several error messages.
- Added Ukrainian strings for Quick Comments, A–B repeat controls, new player/settings controls, StopRU filters, tab behavior and tray behavior. Expanded `i18n.rs` regression assertions for Shorts/feed, playlists, chat, podcasts, sign-in, Quick Comments formatting and A–B repeat.
- Validation performed before commit: all 15 catalogues have 1,112 keys, identical key sets and placeholder-index sequences matching each English source key. No broken spaces after apostrophes or hyphens remain in Ukrainian values. The only remaining match for “коротк” is the valid phrase “протягом короткого часу”.
- Manual UI testing has not been performed. This localization batch requires its own Windows Build/Test CI validation.


## Safe fork updater / upstream-source separation (18.12.2026)
- Baseline: source SHA `4fba3a8bbdb0a4ea061a37332b63dc38504a5b13`, whose Windows Build/Test passed (workflow `50291647571`); Linux Build passed (workflow `50291647637`). PR #2 is still draft/unmerged and `main` is untouched.
- Verified repository identity: this repository is a fork of `Avaneesh-Inamdar/Stream-Tube-Desktop`. The fork's GitHub API currently reports no published releases; its Cargo version is still `1.0.7`, matching the upstream release version.
- The upstream's latest published desktop release seen during this audit is `v1.0.7` (published 13 Dec 2026). Its release page documents `SHA256SUMS.txt` and signed build-provenance attestations. The fork's own `.github/workflows/release.yml` already creates releases in `github.repository`, emits SHA-256 checksums and signs each `dist/*` file with `actions/attest-build-provenance@v4`.
- The old updater queried the parent repository and explicitly accepted assets from both the parent and a speculative `StreamTubeProject/Stream-Tube-Desktop` location. That is unsafe for this fork: a newer upstream binary would overwrite ShkarpetTube's custom code and branding. The org name is referenced by the old migration comment, but this audit did not confirm a public repository there.
- Decision: updater source, accepted download origin and Releases page now all point only to `NosochekShkarpetkovych/ShkarpetTube`. Release assets from the parent, the speculative org and arbitrary repositories are rejected. Source synchronization from upstream remains a deliberate reviewed code merge/cherry-pick, never an automatic binary update.
- The fork currently has no published releases. A manual update check therefore reports the localized “No published releases for ShkarpetTube yet” message instead of incorrectly claiming that an empty feed means the installed version is up to date. Startup checks stay quiet.
- Updated installer publisher/support/update URLs, README desktop release/issue/download/provenance links, Linux package links and release title. The current upstream Android APK link is explicitly labelled as upstream; the stable Linux desktop ID, protocol scheme, executable name and AppStream ID are intentionally retained to preserve installed-app continuity.
- AppStream's historical upstream release list is removed; ShkarpetTube will add only releases it publishes itself.
- Security follow-up remains open: the updater validates the downloaded installer against GitHub's release-asset SHA-256 digest, but it does not yet independently verify the Sigstore provenance attestation. The public Release workflow signs artifacts and the README documents `gh attestation verify`; implementing in-app attestation verification needs a separate dependency/trust-root review. Do not describe the current updater as verifying provenance.
- Manual UI testing has not been performed. The current updater-source batch needs its own Windows Build/Test validation.


## Desktop branding alignment and safe upstream-sync procedure (18.12.2026)
- Baseline source HEAD: 8dd840492945ef5558db09cc575c6e4b15cb4eab. Its Windows workflow 50295403924 passed Build and Test; Linux workflow 50295403717 passed Build. PR #2 remains draft/unmerged and main remains unchanged.
- Aligned remaining visible desktop branding with ShkarpetTube: update-release title parsing, tray tooltip, player audio-client metadata and version overlay, Windows protocol's friendly display name, background-playback toast/comment, Linux installer messages, README and CONTRIBUTING. The userscript display name, button/menu text and repository links now identify ShkarpetTube; script version is 1.0.1.
- Renamed user-downloadable release assets in the packaging workflows and README: Windows portable ZIP ShkarpetTube-{version}-windows-x64.zip, Linux tarball ShkarpetTube-{version}-linux-x86_64.tar.gz, and AppImage ShkarpetTube-{version}-x86_64.AppImage. The setup installer and GitHub release title were already ShkarpetTube from the preceding updater batch.
- Preserved compatibility-sensitive names: executable/binary streamtube.exe / streamtube, streamtube: URL scheme, Linux desktop/AppStream/package IDs, STREAMTUBE_* environment variables, existing database and data directories, portable marker, and Pictures/Stream Tube screenshot folder. The userscript filename, DOM ID and old @namespace also stay stable; the namespace is an install/update identity, not a public product link.
- The userscript download/update URLs point to the current ChatGPT-RustTube branch while this PR remains a draft; after integration, retarget them to main in a small follow-up and bump the script version. The old @namespace remains unchanged so installed managers can retain the same script identity.
- The Android project is deliberately kept as a separate upstream-branded track for now. The README now labels its current APK as upstream. The unofficial macOS community build is also explicitly labelled upstream-only.
- Updated the background-playback translation key to use ShkarpetTube across all 15 locale catalogs and added a Ukrainian regression assertion. Every locale retains 1,113 keys; the Japanese duplicate legacy key was removed so it matches the other catalogs. The {0} placeholder is retained.
- Added docs/UPSTREAM_SYNC.md with the repeatable fetch/compare/review/cherry-pick process, fork-owned release rules, compatibility boundaries and validation requirements. Linked it from README and CONTRIBUTING.
- Upstream ancestry snapshot: fork main was 1b608cb4e41e2c9e9d8d9a8d1beef146a583c6cb; upstream main was 0d2435f680fdab078aab4e2c4e7e40e348a2b82d; GitHub reported the upstream tip itself as the merge base. Therefore no upstream-only main commits remained to port at the time of this check. Re-run this check before future syncs; never merge upstream release binaries or push this work to main.
- Manual UI testing has not been performed. This branding/packaging/documentation batch requires fresh Windows Build/Test and Linux Build validation.
