# ShkarpetTube — handoff

Оновлено: 18.12.2026

## Обов’язкові правила
- Працюй тільки в `ChatGPT-RustTube`. Не змінюй `main`, не зливай PR і не роби destructive/rewrite дій без прямого дозволу.
- Перед кожною зміною перевіряй актуальний HEAD, стан PR/гілки та SHA файлів, які змінюєш.
- **Оновлюй `HANDOFF.md` після КОЖНОЇ правки коду, конфігурації або документації — обов’язково в тому самому коміті.** Записуй змінені файли, коротку суть, результати перевірок, Windows Build/Test, актуальний code HEAD і наступний крок. Не накопичуй кілька незадокументованих правок. Перед новою роботою звіряй live HEAD, PR і SHA handoff-файлу. Окремий HANDOFF-only commit дозволений для синхронізації застарілого стану.
- Для кожного логічного етапу перевіряй Windows Build і Test. Не оголошуй успіх до завершення обох. Аналізуй логи невдалих запусків до виправлення.
- **Linux CI і Linux-специфічні білди повністю ігнорувати.** Не аналізувати їхні помилки, не виправляти, не запускати вручну, не витрачати на них час і не включати їх у критерії готовності. Автоматичні Linux runs не впливають на рішення щодо роботи. Не змінювати Linux workflow.
- Package/artifact перевіряй окремо. Не називай пропущені кроки успішними.
- Ручне тестування UI може виконати лише користувач — не позначай його виконаним.
- Не змінюй recursion_limit без конкретного доказу потреби; зараз `src/main.rs` використовує 1024.
- Не починай Android/StreamTube port без прямого запиту. Upstream-код переносити лише як окремі перевірені source changes, не як бінарні оновлення.
- Спілкуйся українською, коротко й по суті.

## Репозиторій і перевірений стан
- Репозиторій: `NosochekShkarpetkovych/ShkarpetTube`; робоча гілка: `ChatGPT-RustTube`.
- Поточний code HEAD — `dd6a10ecc710c40391aac9daf12688b26eba1177`. PR #2 залишається Draft, base `main`; UI/player/comments зміни включені. Windows #286 і #287 обидва Build SUCCESS, Test FAILURE через rustc `STATUS_STACK_OVERFLOW` під час компіляції test binary.
- PR #2: відкритий Draft, base `main`, не злитий. Поточний branch/PR HEAD потрібно повторно перевіряти перед кожною новою правкою. `main` не змінювати.
- Останні перевірені Windows runs: #280 (`50355104477`), #281 (`50356437881`) і #283 (`50357322989`) — Build SUCCESS і Test SUCCESS; Package/Upload Artifact SKIPPED. Windows #286 (`50367076472`, commit `22976d5`) — Build SUCCESS, Test FAILURE: rustc stack overflow при компіляції test binary, не під час виконання тестів.
- Для #287 Features GPUI builder chain уже розбитий на короткі statements, але цього недостатньо. Новий діагностичний fix прибирає додане вкладення з глибокого `json!` fixture в `innertube.rs`: author payload вставляється після fixture через `serde_json::from_str`; нові web identity tests також використовують raw JSON. Перевірити Windows #288 Build/Test.
- Workflow `.github/workflows/windows.yml` має `workflow_dispatch` input `package` (boolean, default `false`). Звичайний PR CI не перевіряє створення інсталятора/ZIP.
- Windows packaging та фактичний installer/portable ZIP досі **не перевірені**. Build/Test green не дорівнює package green.
- Не аналізувати й не використовувати Linux CI як критерій роботи: його повністю ігнорувати, не виправляти, не запускати вручну й не змінювати Linux workflow.
- Попередні macro-recursion проблеми Home tests виправлені структурно через `src/ui/pages/home_cache.rs`; не повертати стару реалізацію й не піднімати recursion limit (у `src/main.rs` зараз 1024).

## Реалізовано (не переписувати без знайденого дефекту)
- StopRU: фільтрація feed paths і YouTube feedback queue; евристика за літерами може давати хибні спрацювання.
- Quick Comments: групи, коментарі, Quick Like + Comment, Watch/Shorts, edit/delete та локалізації.
- Playlist paging і UI virtualization; bounded playlist models: компактні метадані для всіх записів, повні `VideoItem` лише для вікна прокрутки; rehydrate із SQLite/remote cache. Queue використовує компактні stubs і відновлює лише вибраний елемент. Incognito має окрему поведінку без remote persistent cache.
- Home cache: freshness 45 хв, persisted max age 3 дні, continuation, incognito bypass, expired cache не показується; повторний Home/F5 примусово оновлює.
- Channel page: локалізовані subscriber/video counts, повний опис і посилання, About metadata (views/country/joined/external links), один додатковий About запит при першому завантаженні; tab switches не повторюють його. Cache schema v3, старі snapshots сумісні.
- Channel/tab first-page cache: повторне використання знімків вкладок, захист від запису застарілих даних після зміни налаштувань; перевіряти call sites перед змінами.
- Settings: Features catalog; незалежна видимість елементів top bar/sidebar; блокування Russian у language selector; player speed controls та окремі autoplay/fill settings.
- About: build identity (commit/ref/Actions run).
- Локалізація: статичний аудит усіх 70 Rust-модулів завершено. Усі 15 locale catalogs мають однакові 1,119 ключів; перевірено відсутні/порожні ключі, placeholder mismatch і застарілий `Stream Tube`; production keys покриті. Для української додані regression assertions і виправлені термінологія, кальки та залишки російського тексту. Повторний повний аудит не потрібен без нових UI-рядків; ручна перевірка перекладів у самому UI лишається за користувачем.
- Fork-owned updater: приймає оновлення лише з `NosochekShkarpetkovych/ShkarpetTube`, ігнорує draft releases, не трактує порожній release feed як «актуально», перевіряє SHA-256. Завантаження має ліміт 2 GiB, перевірку заявленого/фактичного розміру та Content-Length; asset без коректного SHA-256 не пропонується. Часткові файли прибираються після помилок завантаження, перевірки розміру, metadata або digest. Тести покривають межі розміру, відсутній/некоректний digest, portable markers і ізоляцію тимчасових файлів.
- Release workflow підписує артефакти GitHub build provenance; README має інструкцію ручної перевірки. **In-app updater НЕ перевіряє Sigstore provenance** — лише SHA-256. Не заявляти протилежне.
- Брендинг ShkarpetTube у desktop UI, tray, protocol display name, userscript, docs та downloadable asset names. Збережені compatibility-sensitive ідентичності: `streamtube.exe`, `streamtube://`, Linux desktop/AppStream/package IDs, data/database paths, `STREAMTUBE_*`, portable marker, userscript filename/DOM ID/namespace.
- `docs/UPSTREAM_SYNC.md`: процедура безпечної source-only синхронізації. Android APK та unofficial macOS build позначені як upstream.

## Наступні кроки (актуальний порядок)
1. **Windows packaging/artifact — головний незакритий технічний пункт.** Потрібен запуск Windows Build workflow з `package=true` (звичайний PR запуск пропускає Package). Перевірити фактичний installer і portable ZIP: запуск, залежності/іконки, вміст, portable profile та uninstall без видалення користувацьких даних. У доступному наборі GitHub actions немає dispatch-дії; не позначати цей пункт виконаним до реальної збірки й огляду артефактів.
2. **Manual UI tests (pending-user-test):** великі плейлисти та тривале гортання/RAM/queue; Home cache між вкладками й після restart, F5/incognito; channel About/links/cache; Quick Comments; player speed/subtitles/seeking/next; top bar/sidebar visibility; language selector. Це може перевірити лише користувач; не ставити Done за CI.
3. **RAM/performance audit — наступна велика інженерна ціль.** Спочатку зафіксувати baseline (idle/startup, Home/feed, Watch/player, Shorts, вкладки, великі плейлисти й довге гортання), знайти власників пам’яті та кеші, потім оптимізувати підтверджені витрати. Перевіряти peak RAM і звільнення пам’яті після виходу зі сторінки/закриття вкладки; зберегти bounded playlist models та window virtualization.
4. **Updater provenance — відкладено, не інтегрувати зараз.** Залишити SHA-256 verification. Повернутися до `attestation-verify` лише після незалежного security review, плану оновлення/відкоту trust root, безпечного bounded fetch/decompression для GitHub `bundle_url` та тесту на реальному ShkarpetTube release fixture. Поточні обмеження кандидата задокументовані нижче.
5. **Merge/release — тільки за прямим дозволом користувача.** PR #2 лишається Draft; не змінювати `main`, не зливати PR і не створювати перший реліз самостійно. Після погодженого merge оновити userscript download/update URLs з `ChatGPT-RustTube` на `main` та підняти його version.
6. Перед будь-яким upstream sync повторити ancestry/merge-base check; переносити лише окремі перевірені source changes, ніколи upstream release binaries.

Статичний аудит локалізації перенесено до «Реалізовано»: він завершений. Пакування, ручні UI-перевірки та RAM-аудит залишаються відкритими; CI не замінює жоден із цих пунктів.

## Останній запис
- 18.12.2026: Windows #287 diagnosis — Build SUCCESS, Test FAILURE повторив rustc stack overflow (`STATUS_STACK_OVERFLOW`, `0xc00000fd`) під час компіляції `streamtube` test binary. Flattened `SettingsPage::features` не усунув проблему повністю. Другий структурний крок: повернути дуже глибокий `json!` comment fixture до попередньої вкладеності, додавши `author` після його створення через runtime `serde_json::from_str`; нові account identity fixtures у `web.rs` теж переведені на raw JSON. `recursion_limit` лишається 1024. Windows #288 має перевірити цей крок.
- 18.12.2026: Windows #286 diagnosis — Build SUCCESS, Test failed before test execution because rustc overflowed its stack while compiling `streamtube` test binary (`STATUS_STACK_OVERFLOW`, exit `0xc00000fd`). Не змінювати `recursion_limit` (зараз 1024); структурно розбити довгий `SettingsPage::features` GPUI builder chain на окремі короткі statements, потім повторити Windows Build/Test. Handoff updated in this same fix commit.
- 18.12.2026: Player wheel volume — у звичайному програвачі колесо змінює гучність лише над іконкою звуку або повзунком. Глобальну зміну гучності над усім відео прибрано разом зі старим параметром. Поверхня всього відео реагує на колесо лише в окремому плаваючому PiP-вікні (коли основне вікно згорнуте); обробник зупиняє поширення з групи гучності, щоб уникнути подвійного кроку.
- 18.12.2026: Features catalogue перероблено: додано прямий пошук конкретного перекладеного налаштування для StopRU, Quick Comments, Fill Window, automatic PiP, full-resolution rendering, SponsorBlock, DeArrow, feed source, app icon і Windows tray. Додано вбудовані пункти Playlist memory, Home feed cache, Image memory, Channel pages та короткий підсумок змін форку внизу. Наявний перемикач Show Fill Window button не дублювався — Features веде прямо до нього.
- 18.12.2026: Quick Comments — групи стартують згорнутими після перезапуску та створення; видалення групи більше не розгортає іншу. Кількість коментарів показується лише для розгорнутої групи.
- 18.12.2026: Власні коментарі YouTube — у browser Session зберігаються channel ID і handle активного каналу; канал визначається через account menu, а за потреби — resolve_url. Edit/Delete перевіряються за точним channel ID, із fallback на нормалізовані ім’я/handle для старих відповідей. Додано parser та ownership regression-тести. Ручне тестування у UI ще потрібне.
- 18.12.2026: Локалізація — шість нових ключів Home feed cache, Image memory і Recent changes додано в усі 15 каталогів (по 1 125 ключів). Українське Minimize to tray виправлено на «Згортати в трей», опис — на «системний трей».
- 18.12.2026: RAM/image-cache hardening — `src/ui/image_cache.rs`: bounded HTTP queue (8 workers + at most 64 waiting requests), hard 256-entry cap with synchronous LRU eviction before insertion (including pending/failed loads), stale off-screen trimming based on elapsed time, and a 10-second retry cooldown for failed image loads. Added unit tests for byte/entry pressure and LRU victim selection. Playlist audit confirmed the normal-mode full `VideoItem` window is bounded to about 50 rows; this change targets the separate shared image cache. Windows #280 Build/Test SUCCESS; #281: Build SUCCESS, Test in_progress; #283: Build in_progress, Test pending.
- 18.12.2026: handoff синхронізовано з live PR #2. Останній code HEAD до документаційного оновлення — `fe5d57bdd2122930ec8437ab50bfb7f85185877f`; PR #2 відкритий Draft і не злитий. Windows #276/#277 Build і Test успішні; Package/Upload Artifact пропущені. Статичний аудит локалізації завершений (15 мов, по 1,119 однакових ключів). Наступні пріоритети: Windows package/artifact, ручні UI-перевірки, RAM/performance audit. Цей commit змінює лише HANDOFF, не код.

## Updater provenance candidate review (18.12.2026)
- Перевірено `combinatrix-ai/attestation-verify` 0.1.0: `rust-version = 1.88`, `MIT OR Apache-2.0`, edition 2024, no unsafe code, sans-io core; README вказує 54 unique dependencies. Latest inspected commit `13acd13c143c47fb1bdedda4de564431aa99501f`; CI run `47029139441` succeeded across all jobs, including MSRV 1.88, cargo-deny, tests, fuzz smoke, conformance and cross-builds.
- Supported profile matches our release workflow's `actions/attest-build-provenance@v4` path (SLSA provenance v1, bundle v0.3, Rekor v1). Mandatory identity checks separate source repo/ref/optional commit from signer workflow repo/path/revision and require exact checkpoint-origin policy.
- Known scope limits: no Rekor v2, GitHub-native `initiator=github` TSA release profile, private GitHub trust root or non-SLSA-v1 predicate. Unsupported inputs return typed errors.
- Current GitHub API returns `bundle_url` rather than inline bundle; URL serves raw-snappy-compressed JSON. Crate intentionally does not fetch/decompress; its parser returns `BundlesNotInline` on current API shape. Any integration must implement bounded download/decompression, strict HTTPS/host/redirect policy, avoid forwarding GitHub credentials to blob storage, and fail closed on absent/ambiguous/malformed evidence.
- Embedded public-good trust root is a pinned snapshot; crate has no TUF refresh. README explicitly says it has not been independently audited; DESIGN.md lists a second-implementer review of X.509 profile as open. Do not add dependency until review and trust-root update/rollback plan are settled. Updater remains SHA-256-only.
- ShkarpetTube current HEAD before this handoff update: `2ea2e13ed36933dc16a8b93508dff50945ccf9b1`. Windows #253 run `50311684321` passed. Refresh live PR HEAD and Windows CI before further edits.

- 18.12.2026: точковий localization pass — оновлено `src/i18n/locales/uk.json`, додано шість regression assertions у `src/i18n.rs`, HANDOFF оновлено в тому самому коміті. Ручне UI-тестування не виконувалося; після коміту перевірити Windows Build/Test і Windows Build/Test.

- 18.12.2026: другий localization pass — чотири quick-comment labels у Watch/Shorts переведено на ключ `Comments` (наявний у всіх 15 мовах), додано український regression assertion; HANDOFF включено в цей самий коміт.


- 18.12.2026: Windows #256 (run 50312605431) failed at compile time: `src/ui/pages/watch.rs:1044` called `t("Comments")`, but this module imports the translator as `translate`. Fixed to `translate("Comments")` in commit `0332fd1fa5995129c5e33a4295690b0ac9b3ac26`. Windows #255 (run 50312273846) Build succeeded; Test SUCCESS. Linux CI explicitly excluded from all future work and acceptance criteria.

- 18.12.2026: HANDOFF уточнено за вимогою користувача: Linux CI повністю поза робочим процесом і критеріями готовності; зафіксовано майбутню ціль — вимірюваний RAM/performance audit після завершення поточного списку. Windows #255 Build/Test успішні; #256 compile failure виправлено у `0332fd1`; Windows #257 (run `50314201974`) і #258 (run `50314368793`) Build/Test SUCCESS.

- 18.12.2026: Settings localization audit — 153 row/stacked-row title/description pairs checked in `src/ui/pages/settings.rs`; the only missing source key was `Logo`. Added translated values to all 15 locale catalogs and a Ukrainian regression assertion (`Логотип`) in `src/i18n.rs`. This same commit updates HANDOFF. Full audit of player, panels and remaining UI modules continues.

- 18.12.2026: Extended localization scan covered all 70 Rust modules. Added 9 missing production keys — `Mark A (start)`, `Mark B (end)`, `Clear A-B repeat`, `Muted`, `Accounts`, `Video information is still loading`, `Move up`, `Move down`, `Loop playlist` — to all 15 locale catalogs (1,123 keys each), with regression assertions for every Ukrainian value. Replaced the stale updater source key `Stream Tube {0} is the latest version` with the already-localized ShkarpetTube key. `HANDOFF.md` updated in the same commit. Windows #259 Build/Test passed; next Windows validation is required.

- 18.12.2026: Dialog localization pass — `prompt_text` now translates prompt title and placeholder; `confirm` translates title, body and button label. Playlist bulk-remove notifications/confirmation now use translated templates (singular/plural separated) instead of English `format!` strings. Added 5 keys to every locale (1,128 keys each) and Ukrainian regression assertions. `HANDOFF.md` updated in the same commit.

- 18.12.2026: Final toast pass — localized the two remaining direct toast fallbacks (`yt-dlp not found`, playlist library save/remove) instead of passing raw English. Improved Ukrainian `Saved to library` to `Додано до бібліотеки` and added regression assertions. HANDOFF updated in the same commit.

- 18.12.2026: localized the last direct external-error subtitle found in the UI empty-state scan: library history errors now pass through `friendly_error` before display. HANDOFF updated in the same commit.

- 18.12.2026: Ukrainian terminology pass — normalized all remaining `watch history` translations that said “історія спостереження” or inconsistent “історія перегляду” to “історія переглядів”; improved the deletion warning wording about resume positions. Added four Ukrainian regression assertions. `HANDOFF.md` updated in the same commit.

- 18.12.2026: stale branding catalog cleanup — all 70 Rust modules scanned for legacy `Stream Tube` source strings. Only the Windows missing-libmpv message was still referenced; updated its source text to ShkarpetTube and translated it in all 15 locales. Removed 9 obsolete, unreferenced legacy keys from every locale. Catalogs now contain 1,119 matching keys; added a Ukrainian translation assertion and a cross-locale regression guard against `Stream Tube` source keys. HANDOFF updated in this same commit.

- 18.12.2026: terminology/branding follow-up — corrected Ukrainian `Search history` and `Search history cleared`, corrected German `About` from the legacy product name to `ShkarpetTube`, and added a test guard against the old `Stream Tube` wording appearing in any translated catalog value. HANDOFF updated in the same commit.

- 18.12.2026: Ukrainian wording polish — changed the awkward `Muted preview` translation to “Беззвучний попередній перегляд під час наведення вказівника на мініатюру.” and added a regression assertion. HANDOFF updated in the same commit.

- 18.12.2026: Shorts terminology polish — retained the product name `Shorts` and clarified the Ukrainian labels for auto-next playback, YouTube-style layout and edge navigation. Added three Ukrainian regression assertions. HANDOFF updated in the same commit.

- 18.12.2026: Ukrainian language-quality pass found one untranslated Russian sentence under `This hasn't started yet.` (`Это еще не началось.`); corrected it to `Це ще не почалося.` and added a regression assertion. Rechecked all 1,119 Ukrainian entries against common Russian-only wording; no other Russian sentence-level leftovers found. `HANDOFF.md` updated in the same commit.

- 18.12.2026: Ukrainian navigation-copy consistency pass — corrected the channel-blocked toast so its destination names match the actual Settings section (`Налаштування → Фільтри вмісту`), matching the existing Video hidden toast. Added a Ukrainian regression assertion. HANDOFF updated in the same commit.

- 18.12.2026: Ukrainian terminology polish — replaced the Russian calque `Вступає в силу` with `Набуває чинності`; improved startup update-check wording and the >4K scaling explanation. Added three Ukrainian regression assertions. `HANDOFF.md` updated in the same commit.

- 18.12.2026: Localization audit closeout — scanned all 70 Rust modules with multiline-aware literal key extraction; no missing production source keys. Verified every locale catalog has exactly 1,119 identical keys, no empty values, no placeholder mismatches and no stale `Stream Tube` source/value strings. Raw UI labels and tooltip, menu, toast, empty-state, confirm and prompt paths checked. Remaining identical English values are intentional brand/product/format/license labels. Manual UI verification remains pending-user-test. Windows #269, #270, #271, #272 and #273 Build/Test SUCCESS.

- 18.12.2026: Windows installer data-safety fix — replaced `[UninstallDelete] filesandordirs: {app}` with `dirifempty: {app}`. The old rule recursively deleted user-created files/subdirectories, including a portable `Data` profile when `portable.txt` is present. New rule removes the install folder only if empty; installed files remain handled by Inno Setup's normal uninstall log. Package build is still required to verify the script on Windows. HANDOFF updated in the same commit.

- 18.12.2026: Updater test isolation — `portable_update_targets_the_running_copy` now uses a unique temporary directory with RAII cleanup instead of the shared `store::data_dir()` test profile. This prevents fixture residue between tests and keeps the assertion independent of other tests. No runtime updater behavior or dependencies changed. HANDOFF updated in the same commit; validate Windows Build/Test.

- 18.12.2026: Portable-install regression coverage — updater test now checks both the current `streamtube.portable` marker and backward-compatible `README.md` detection. Added a script-level assertion that Inno Setup keeps portable user data and only removes an empty install directory (`dirifempty`), never recursively deleting `{app}`. HANDOFF updated in the same commit; validate Windows Build/Test.

- 18.12.2026: Updater download hardening — release assets now require a nonzero declared size <= 2 GiB; download aborts if the received byte count or Content-Length disagrees with GitHub's size. Partial files are removed on transfer, length, and digest-verification failures. SHA-256 remains mandatory before launching the installer. Added boundary tests for missing, zero, over-limit and exactly-at-limit sizes. HANDOFF updated in the same commit; validate Windows Build/Test.

- 18.12.2026: Updater fail-closed asset selection — `pick_asset` now rejects missing/malformed SHA-256 digests before presenting the update as installable; added tests for missing and invalid digest. Download metadata read failures now also remove the partial installer. This complements the existing size cap, byte-count checks and mandatory digest verification. HANDOFF updated in the same commit; validate Windows Build/Test.

## Поточна контрольна точка (18.12.2026)
- PR #2 відкритий Draft, base `main`, не злитий. Code HEAD до другого test-stack fix: `dd6a10ecc710c40391aac9daf12688b26eba1177`.
- Windows #280/#281/#283 — Build/Test SUCCESS. #286 (`50367076472`) і #287 (`50374265411`) — Build SUCCESS, Test FAILURE через rustc stack overflow під час компіляції test binary; це не runtime assertion failure.
- Перший structural fix — короткі GPUI builder statements у `SettingsPage::features` — недостатній. Другий fix знижує макроглибину: новий author payload додається до JSON fixture після `json!` через raw JSON parsing; web identity fixtures теж raw JSON. #288 має підтвердити.
- Не змінювати `recursion_limit` понад 1024. Після зеленого Test повернутися до RAM feed limits; підготовлені, але ще не закомічені зміни мають 500 VideoItem/page та 120/channel cache.
- Після кожної наступної правки коду, конфігурації або документації оновлювати цей файл у тому самому коміті. Linux CI повністю ігнорувати; `main` не змінювати.

- 18.12.2026: RAM follow-up — кеш зображень тепер синхронно витісняє найдавніший LRU-запис перед новою вставкою, тому кількість записів фізично не може перевищити 256 під час швидкого гортання. Додано regression-тест пріоритету старих сторінок і найстарішого запису поточної сторінки. Windows Build/Test для цього коміту очікуються окремо.

- 18.12.2026: Image decode peak-memory hardening — `src/api/http.rs` додає limited-response reader із жорстким byte cap (8 MiB для зображень, включно з chunked-відповідями); `src/ui/image_cache.rs` перевіряє розміри до повного decode, задає decoder allocation limits та обробляє GIF/WebP двома проходами: перший рахує до 150 кадрів без збереження, другий масштабує кожен кадр одразу. Це прибирає накопичення до 150 повнорозмірних кадрів у RAM. Додано regression-тести для byte cap, обмеження кадрів і streaming scaling. Windows Build/Test pending; одночасно триває перевірка image-cache hard-cap коміту (#281).