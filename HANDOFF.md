# ShkarpetTube — handoff

Оновлено: 18.12.2026

## Обов’язкові правила
- Працюй тільки в `ChatGPT-RustTube`. Не змінюй `main`, не зливай PR і не роби destructive/rewrite дій без прямого дозволу.
- Перед кожною зміною перевіряй актуальний HEAD, стан PR/гілки та SHA файлів, які змінюєш.
- **Після КОЖНОЇ правки коду, конфігурації або документації оновлюй цей HANDOFF у тому самому коміті.** Фіксуй змінені файли, суть, commit SHA, актуальний HEAD, CI та наступний крок. HANDOFF-only commit дозволений для виправлення застарілого стану.
- Для кожного логічного етапу перевіряй Windows Build і Test. Не оголошуй успіх до завершення обох. Аналізуй логи невдалих запусків до виправлення.
- **Linux CI і Linux-специфічні білди повністю ігнорувати.** Не аналізувати їхні помилки, не виправляти, не запускати вручну, не витрачати на них час і не включати їх у критерії готовності. Автоматичні Linux runs не впливають на рішення щодо роботи. Не змінювати Linux workflow.
- Package/artifact перевіряй окремо. Не називай пропущені кроки успішними.
- Ручне тестування UI може виконати лише користувач — не позначай його виконаним.
- Не змінюй recursion_limit без конкретного доказу потреби; зараз `src/main.rs` використовує 1024.
- Не починай Android/StreamTube port без прямого запиту. Upstream-код переносити лише як окремі перевірені source changes, не як бінарні оновлення.
- Спілкуйся українською, коротко й по суті.

## Репозиторій і перевірений стан
- Репозиторій: `NosochekShkarpetkovych/ShkarpetTube`
- Робоча гілка: `ChatGPT-RustTube`
- Останній перевірений code HEAD перед updater size-limit hardening: `989836f5e390f07e29ed14751c3e90b3d234a334`.
- HANDOFF-only sync commit: `eed86ad6136cd3a5be10a9ae004e10d79e3d637b`. Він не змінював код.
- PR #2 `head_sha` є остаточним джерелом актуального HEAD: перевіряй його перед кожною правкою; SHA в цьому файлі — контрольні точки, не заміна live-перевірки.
- PR #2: відкритий Draft, base `main`; не злитий. `main` не змінювати.
- Windows workflow #251, run `50300171424`: Build SUCCESS, Test SUCCESS. Package та Upload Artifact SKIPPED.
- Windows #255, run `50312273846`: Build SUCCESS, Test SUCCESS.
- Windows #256, run `50312605431`: Build FAILURE at `watch.rs:1044` (`t` not imported); corrected to existing alias `translate` in `0332fd1`.
- Windows #257 (50314201974), #258 (50314368793), #259 (50317892103), #261 (50334633155), #262 (50335672334), #263 (50336425677), #264 (50337309774), #265 (50339200096), #266 (50340077549), #267 (50340713162), #268 (50341035858), #269 (50342189087), and #270 (50342630533): Build SUCCESS, Test SUCCESS. #271 (50343334623) is still in progress. Package and artifact steps were SKIPPED; packaging is still unverified.
- Windows installer/package та Windows artifact у PR ще не перевірені.
- Попередні помилки macro recursion у Home tests були структурно виправлені винесенням cache/test у `src/ui/pages/home_cache.rs`; не повертати стару реалізацію й не піднімати recursion limit.

## Реалізовано (не переписувати без знайденого дефекту)
- StopRU: фільтрація feed paths і YouTube feedback queue; евристика за літерами може давати хибні спрацювання.
- Quick Comments: групи, коментарі, Quick Like + Comment, Watch/Shorts, edit/delete та локалізації.
- Playlist paging і UI virtualization; bounded playlist models: компактні метадані для всіх записів, повні `VideoItem` лише для вікна прокрутки; rehydrate із SQLite/remote cache. Queue використовує компактні stubs і відновлює лише вибраний елемент. Incognito має окрему поведінку без remote persistent cache.
- Home cache: freshness 45 хв, persisted max age 3 дні, continuation, incognito bypass, expired cache не показується; повторний Home/F5 примусово оновлює.
- Channel page: локалізовані subscriber/video counts, повний опис і посилання, About metadata (views/country/joined/external links), один додатковий About запит при першому завантаженні; tab switches не повторюють його. Cache schema v3, старі snapshots сумісні.
- Channel/tab first-page cache: повторне використання знімків вкладок, захист від запису застарілих даних після зміни налаштувань; перевіряти call sites перед змінами.
- Settings: Features catalog; незалежна видимість елементів top bar/sidebar; блокування Russian у language selector; player speed controls та окремі autoplay/fill settings.
- About: build identity (commit/ref/Actions run).
- Українська локалізація: 15 locale catalogs, 1,119 ключів після поточного коміту; контекстні терміни, Shorts не перекладати як «короткі». 18.12: виправлено 6 неточностей у `uk.json`; у Watch/Shorts прибрано 4 hardcoded «Комент» через ключ `Comments`; Settings перевірено (153 пари заголовків/описів), відсутній ключ `Logo` додано в усі 15 каталогів і покрито українським regression test. Статичний аудит локалізації завершено: 70 Rust-модулів перевірено з багаторядковим пошуком `t`/`translate`/`t!`/`tf!`; немає відсутніх production keys. Всі 15 каталогів мають однакові 1,119 ключів; перевірка не знайшла порожніх значень, placeholder mismatch чи старого брендингу. Перевірено прямі UI literals, `MenuItem`, tooltips, confirm/prompt, empty states і toasts; untranslated literals залишилися лише як бренд/формати/ліцензії (`Shorts`, `Return YouTube Dislike`, MP4, `Creative Commons`) та `VIP`-feature label. В українському каталозі виправлено російське речення, кальку `Вступає в силу`, узгоджено навігаційні назви й уточнено кілька формулювань налаштувань. Ручне UI-тестування лишається pending-user-test.
- Fork-owned updater: перевіряє релізи лише `NosochekShkarpetkovych/ShkarpetTube`, ігнорує draft, не трактує порожній release feed як «актуально», перевіряє SHA-256 installer asset. Не приймає upstream/сторонні репозиторії.
- Release workflow підписує артефакти GitHub build provenance; README має інструкцію ручної перевірки. **In-app updater НЕ перевіряє Sigstore provenance** — лише SHA-256. Не заявляти протилежне.
- Брендинг ShkarpetTube у desktop UI, tray, protocol display name, userscript, docs та downloadable asset names. Збережені compatibility-sensitive ідентичності: `streamtube.exe`, `streamtube://`, Linux desktop/AppStream/package IDs, data/database paths, `STREAMTUBE_*`, portable marker, userscript filename/DOM ID/namespace.
- `docs/UPSTREAM_SYNC.md`: процедура безпечної source-only синхронізації. Android APK та unofficial macOS build позначені як upstream.

## Наступні кроки (актуальний порядок)
0. **Жорсткий пріоритет CI: лише Windows Build + Test. Linux повністю ігнорувати** — його статуси, логи та помилки не аналізувати й не виправляти.
1. **Windows packaging/artifact:** `.github/workflows/windows.yml` має `workflow_dispatch` input `package` (boolean, default false); запускати потрібно з `package=true`. У цьому чаті немає доступної GitHub Actions dispatch-дії, тож запуск лишається pending. Перевірити реальний installer, іконки/логотипи та вміст portable artifact. Build/Test green не дорівнює packaging green.
2. **Updater provenance security review — candidate identified, integration blocked pending review:** `attestation-verify` 0.1.0 (MIT OR Apache-2.0, Rust 1.88, README claims 54 unique deps) is the closest fit. Its CI #61 / run `47029139441` passed tests, Clippy, docs, cargo-deny, MSRV, fuzz smoke, Sigstore conformance and cross-builds. It verifies `actions/attest-build-provenance` SLSA v1 bundles with Rekor v1, Fulcio/SCT and strict GitHub source/signer policy. It fails closed on unsupported Rekor v2, GitHub-native TSA release attestations, private-repo profile and other predicates. GitHub's current API returns short-lived `bundle_url` values with raw-snappy data; the crate's `BundleSet::from_github_response` explicitly rejects the current non-inline shape, so caller-side bounded fetch/decompression and strict URL-host/redirect handling are required. Its public-good trust root is embedded/pinned (no in-crate TUF refresh); the project states it has not been independently audited and DESIGN.md still lists a second-implementer X.509 review as open. **Decision: do not add it yet.** Keep updater SHA-256-only until the critical path, trust-root update plan and API acquisition layer receive review and a real ShkarpetTube release fixture can be tested.
3. **Продовжити повний аудит локалізації:** player, описи, Quick Comments, panels/sidebar та інші модулі. Settings пройшов аудит: перевірено 153 пари title/description; єдиний відсутній ключ `Logo` додано до всіх 15 каталогів, український варіант `Логотип` закріплено regression test. Повний статичний прохід 70 Rust-модулів знайшов ще 9 відсутніх production keys (A–B, mute, accounts, queue, loading), доданих до всіх каталогів; старий updater key `Stream Tube` замінено на `ShkarpetTube`. Окремо централізовано локалізовано `confirm`/`prompt_text`; динамічні повідомлення про видалення переглянутих відео тепер використовують `tf!` і нові plural-specific keys. Перевіряти hardcoded UI strings поза locale JSON; не ламати терміни Shorts/feed.
4. **Manual UI tests (pending-user-test):** великі плейлисти/scroll/RAM/queue; Home cache між вкладками й restart, F5/incognito; channel About links/cache; Quick Comments; player speed/subtitles/seeking/next; top bar/sidebar visibility; language selector.
5. **Після майбутнього merge PR (лише з дозволу користувача):** перевести userscript download/update URLs з `ChatGPT-RustTube` на `main` і підняти userscript version. До цього PR лишається Draft.
6. Перед кожним майбутнім upstream sync повторити ancestry/merge-base check; не переносити upstream release binaries.
7. **Наступна велика ціль після завершення поточного списку — RAM/performance audit.** Спочатку виміряти baseline (idle/startup, Home/feed, Watch/player, Shorts, перемикання вкладок, великі плейлисти, тривале гортання), визначити власників пам'яті й кеші, потім оптимізувати тільки підтверджені джерела витрат. Цілі: стабільне споживання RAM, обмежені кеші/черги/моделі, своєчасне звільнення ресурсів, плавний scroll/render без регресій. Зберегти playlist bounded-model/window virtualization як еталон; перевіряти не лише peak, а й чи повертається пам'ять після виходу зі сторінки/закриття вкладки.

## Останній запис
- 18.12.2026: HANDOFF скорочено й звірено з PR #2; документаційний sync commit — `eed86ad6136cd3a5be10a9ae004e10d79e3d637b`. Windows #251 Build/Test успішні. Windows package/artifact залишаються неперевіреними. Перед наступною зміною повторно зчитати PR head і Windows CI.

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
