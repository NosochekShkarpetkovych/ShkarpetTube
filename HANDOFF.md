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
- HEAD: `e42f07b2ad8b2d52919fb24bbec822d913168424` — `Keep playlist tail rows in virtualized window`.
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
- Home cache: `src/ui/pages/home.rs` коміти `02916fa3f1823a20d40338895585670cbcb3aa2e`, `ccc74ff71c2f`: 45 хв freshness, 3 дні max age, persistence continuation, повторне використання свіжого кешу, no stale flash.
- Home refresh: `src/ui/app.rs` коміт `7528670ca6a7910beab8f10613909d4a5566e53f`: повторний Home та F5 обходять кеш.
- Windows #156/#159/#162/#164: Build failure. #156 додатково показав застарілі виклики `HomePage::new` без bool у тодішньому стані файлу; актуальна версія `app.rs` вже використовує `build_page_with_home_refresh` і передає bool у Home/Explore. Спільна актуальна помилка #159/#162/#164: E0425 — залишився guard `Err(_) if from_cache` після видалення змінної `from_cache`.
- `src/ui/pages/home.rs` коміт `e42f07b2ad8b2d52919fb24bbec822d913168424`: прибрано застарілий guard, мережеві помилки тепер обробляються звичайною гілкою `Err(e)`. Очікується Windows CI на актуальному HEAD.
