# ShkarpetTube — актуальний handoff

Оновлено: 17.12.2026

## Правила роботи
- Працювати тільки в гілці `ChatGPT-RustTube`; не змінювати `main`, не зливати PR без прямого дозволу.
- Перед кожною зміною перевіряти актуальний HEAD і вміст файлів.
- **Обов’язково оновлювати цей HANDOFF.md одразу після кожної зміни файлів проєкту.** Фіксувати змінені файли, суть змін, актуальний HEAD/коміт і стан Windows CI. Не завершувати сесію із застарілим handoff.
- Після логічного етапу перевіряти Windows Build і Test; Linux CI не запускати.
- Не заявляти про успішний CI до його завершення. Не вигадувати ручне тестування UI — його виконує користувач.
- Звітувати українською, коротко й конкретно.

## Поточний стан
- Гілка: `ChatGPT-RustTube`
- HEAD: f28c9a29326f3e8fa2212a9d01b77c3e8d2d565a; перевіряти GitHub перед наступною роботою.
- Windows workflow #140 (push) і #141 (pull_request): Success на цьому SHA.
- Раніше #135/#136 підтвердили успішний Windows Build/Test для playlist paging.

## Виконано
- StopRU: основна фільтрація, YouTube feedback queue та feed paths, включно з browser/TV; захист від повторів.
- Quick Comments: збереження груп/коментарів, керування, Quick Like + Comment, Watch/Shorts, редагування/видалення, API-дії та переклади 15 локалей.
- Локалізований парсер статистики каналів.
- Брендинг: підключення логотипів та App Icons з `brand/`; готовий інсталятор ще треба перевірити.
- Playlist paging: continuation за потреби, захист від повторних/порожніх токенів, retry.
- Playlist UI virtualization: у `src/ui/pages/playlist.rs` обмежене вікно UI-рядків із запасом і spacer-ами; тести меж. Коміти `a0267a58a32fdb82e27dc37c6d661c937ec2f0b7`, `71b57f2294e4a3093fdd1480fdcda4e0558a8698`; #140/#141 Success.
- Обмеження: `VideoItem` залишаються у векторі в пам’яті; віртуалізуються UI-рядки, а не повністю всі моделі/метадані.

## Наступні задачі
1. **Playlist virtualization — ручна перевірка:** великий плейлист, прокрутка в обидва боки, відсутність стрибків/порожніх зон, дві колонки, позиція, вибір, сортування, пошук і pagination. Зауваження щодо висоти рядка/toolbar offset/overscan — виправити за результатом.
2. **Home cache:** reuse між сторінками й перезапусками при віці <45 хв; Home/logo повторно на Home та F5 примусово оновлюють; свіжий кеш показувати одразу, прострочений не миготить; persistence, timestamp, continuation, мережеві помилки, incognito, джерела стрічки; max persisted age орієнтовно 3 дні.
3. **Список мов:** російську мову показувати сірою, перекресленою, із замочком і disabled; її не можна обрати ні мишею, ні клавіатурою. Решта мов доступні. Сортування назв за українським алфавітом і правилами української локалі, а не англійським/російським порядком.
4. **Quick Comments UX:** порожнє/напівпрозоре неактивне коло, зелене активне з білою галочкою й анімацією; саме коло перемикає; негайне оновлення; окрема disabled-кнопка надсилання для порожніх груп; меню не закривається при перемиканні; компактніші перемикачі.
5. **Player:** квадратна кнопка швидкості, hover-slider, wheel 0.1x–3x, центральний overlay; єдине значення для кнопки/slider/Settings; налаштування Fill Window/Auto Play; перевірити швидкість, субтитри, seeking, next video.
6. **Top bar/sidebar:** незалежна видимість back/forward/refresh/plus/logo/search/YouTube URL/download/Settings; плавне компонування без порожніх слотів; persistence; Settings під Downloads.
7. **Українська локалізація:** аудит Settings, описів, player, Quick Comments, панелей; перекласти залишкові англійські рядки; виправити Hide Shorts → «Приховати Shorts»; нові ключі додавати в усі локалі.
8. **Packaging/branding:** перевірити Windows icons/logos у реальному installer, Package/Upload artifact із package=true, build version у «Про застосунок», статистику за потреби.

## Примітки
- StopRU — евристика за літерами, можливі хибні спрацювання.
- Не вигадувати механізм feedbackToken/feed_page.
- Live chat replay і player speed wheel потребують перевірки актуальних UI call sites.
- Старий RustTube — лише UX-референс, не переносити код механічно.
- StreamTube port не починати без прямого запиту.

## Журнал змін
- Home cache implementation: `src/ui/pages/home.rs` (45 хв freshness, max age 3 дні, continuation, bypass explicit refresh).
- Home explicit refresh: `src/ui/app.rs` (Home повторно та F5).
- #165/#166/#167: Build succeeded, Test failed at `src/ui/pages/home.rs:540` with "recursion limit reached while expanding #[test]". This was a test-macro expansion limit, not a failing assertion or Home runtime issue.
- `src/main.rs` commit `9bb5ff9dc06d49f8afe8b37a5cb45aaea4afc3e3`: raised crate `recursion_limit` from 256 to 512 after Windows #168/#169 repeated the same macro expansion error and compiler explicitly recommended 512. Windows CI must verify this change; do not treat Home cache as complete until tests pass.

- 17.12.2026: Windows #168/#169 still failed in `cargo test --release --locked` at `src/ui/pages/home.rs:540`; compiler recommended `recursion_limit = "512"`. Updated `src/main.rs` accordingly. Linux #78 succeeded; no Linux workflow files changed. Windows rerun pending.

- 17.12.2026: Windows #171 (push, 4f030e511b0f) і #172 (pull_request, 17629d3e723c) — Build success, Test failed: rustc thread stack overflow / Windows STATUS_STACK_OVERFLOW під час компіляції test harness з `-C opt-level=3 -C lto=thin`. Зміна тільки Windows workflow: `cargo test --locked` запускає тести без release LTO; окремий `cargo build --release --locked` залишається для release Build. `recursion_limit = 512` збережено, бо 256 раніше давав macro expansion limit. Очікується Windows CI перевірка цього підходу; тестування UI не виконувалось.

- 17.12.2026: Windows #173 (push) і #174 (pull_request) повторили `recursion limit reached while expanding #[test]` у `src/ui/pages/home.rs:540`. Логи явно рекомендують `recursion_limit = "1024"`; попереднє збільшення до 512 недостатнє. Змінено `src/main.rs` на 1024. Збережено попередню зміну Windows workflow: `cargo test --locked` без release LTO; Build лишається release. Очікується перевірка наступними Windows runs.

- 17.12.2026: Windows #175/#176 знову впали на macro expansion у `src/ui/pages/home.rs:540`. #175 з SHA до зміни 1024 рекомендував 1024; #176 на SHA з `recursion_limit=1024` рекомендував 2048. Build пройшов, Test упав; повільність ~20 хв спричинена компіляцією залежностей/тестового crate, а не зависанням. Після перевірки HEAD `3d378117652e12c75c74823862d6d41016bd4908` піднято `src/main.rs` до `recursion_limit=2048` (commit `ff92b1413c1f51fafc335a171a9a2141ace1ac4a`). Наступний крок — перевірити Windows CI; якщо помилка лишиться, не збільшувати ліміт без аналізу, а винести cache helper-и/тести в окремий модуль або integration test.

- 17.12.2026: Паралельний експеримент для діагностики macro recursion. Windows #178 перевіряє варіант із `recursion_limit=2048`. Окремий варіант у наступному commit повертає ліміт до 1024 та переносить Home cache у `src/ui/pages/home_cache.rs`; тест використовує лише явні імпорти замість `use super::*`. Це порівнює підвищення ліміту з ізоляцією cache/test-модуля. Якщо новий варіант не допоможе, відкотити саме цей експеримент після аналізу CI; не збільшувати ліміт далі без доказів.
