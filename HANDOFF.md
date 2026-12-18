# ShkarpetTube — handoff

Оновлено: 18.12.2026

## Обов’язкові правила
- Працюй тільки в `ChatGPT-RustTube`. Не змінюй `main`, не зливай PR і не роби destructive/rewrite дій без прямого дозволу.
- Перед кожною зміною перевіряй актуальний HEAD, стан PR/гілки та SHA файлів, які змінюєш.
- **Після КОЖНОЇ правки коду, конфігурації або документації оновлюй цей HANDOFF у тому самому коміті.** Фіксуй змінені файли, суть, commit SHA, актуальний HEAD, CI та наступний крок. HANDOFF-only commit дозволений для виправлення застарілого стану.
- Для кожного логічного етапу перевіряй Windows Build і Test. Не оголошуй успіх до завершення обох. Аналізуй логи невдалих запусків до виправлення.
- Не змінюй Linux workflow і не запускай його навмисно; якщо він запускається автоматично, лише зафіксуй результат.
- Package/artifact перевіряй окремо. Не називай пропущені кроки успішними.
- Ручне тестування UI може виконати лише користувач — не позначай його виконаним.
- Не змінюй recursion_limit без конкретного доказу потреби; зараз `src/main.rs` використовує 1024.
- Не починай Android/StreamTube port без прямого запиту. Upstream-код переносити лише як окремі перевірені source changes, не як бінарні оновлення.
- Спілкуйся українською, коротко й по суті.

## Репозиторій і перевірений стан
- Репозиторій: `NosochekShkarpetkovych/ShkarpetTube`
- Робоча гілка: `ChatGPT-RustTube`
- Останній перевірений code HEAD перед синхронізацією HANDOFF: `7bcd88b83f20bc234a757f42d58814f35df48fd3`.
- HANDOFF-only sync commit: `eed86ad6136cd3a5be10a9ae004e10d79e3d637b`. Він не змінював код.
- PR #2 `head_sha` є остаточним джерелом актуального HEAD: перевіряй його перед кожною правкою; SHA в цьому файлі — контрольні точки, не заміна live-перевірки.
- PR #2: відкритий Draft, base `main`; не злитий. `main` не змінювати.
- Windows workflow #251, run `50300171424`: Build SUCCESS, Test SUCCESS. Package та Upload Artifact SKIPPED.
- Linux workflow #149, run `50300170958`: Build SUCCESS; Package, .deb/.rpm, AppImage, install check та Upload Artifact SUCCESS. Це лише зафіксований автоматичний результат; Linux workflow не редагувати.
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
- Українська локалізація: 15 locale catalogs, 1,113 ключів; контекстні терміни, Shorts не перекладати як «короткі». Подальший аудит неперекладених/неточних рядків ще потрібен.
- Fork-owned updater: перевіряє релізи лише `NosochekShkarpetkovych/ShkarpetTube`, ігнорує draft, не трактує порожній release feed як «актуально», перевіряє SHA-256 installer asset. Не приймає upstream/сторонні репозиторії.
- Release workflow підписує артефакти GitHub build provenance; README має інструкцію ручної перевірки. **In-app updater НЕ перевіряє Sigstore provenance** — лише SHA-256. Не заявляти протилежне.
- Брендинг ShkarpetTube у desktop UI, tray, protocol display name, userscript, docs та downloadable asset names. Збережені compatibility-sensitive ідентичності: `streamtube.exe`, `streamtube://`, Linux desktop/AppStream/package IDs, data/database paths, `STREAMTUBE_*`, portable marker, userscript filename/DOM ID/namespace.
- `docs/UPSTREAM_SYNC.md`: процедура безпечної source-only синхронізації. Android APK та unofficial macOS build позначені як upstream.

## Наступні кроки (актуальний порядок)
1. **Windows packaging/artifact:** перевірити Windows workflow і спосіб безпечно запустити Package/Upload Artifact; не змінювати Linux workflow. Перевірити реальний installer, іконки/логотипи та вміст portable artifact. Build/Test green не дорівнює packaging green.
2. **Updater provenance security review:** продовжити аудит GitHub Artifact Attestations, policy-полів, trust roots, API та Rust dependency. Потрібна fail-closed перевірка, прив’язана до власного repo/workflow/source identity. Не додавати бібліотеку, доки не перевірені код, ліцензія, API й ризики. До реалізації updater залишається SHA-256-only.
3. **Повний аудит української локалізації:** Settings, описи, player, Quick Comments, panels/sidebar; виправляти контекстно, не ламати терміни Shorts/feed.
4. **Manual UI tests (pending-user-test):** великі плейлисти/scroll/RAM/queue; Home cache між вкладками й restart, F5/incognito; channel About links/cache; Quick Comments; player speed/subtitles/seeking/next; top bar/sidebar visibility; language selector.
5. **Після майбутнього merge PR (лише з дозволу користувача):** перевести userscript download/update URLs з `ChatGPT-RustTube` на `main` і підняти userscript version. До цього PR лишається Draft.
6. Перед кожним майбутнім upstream sync повторити ancestry/merge-base check; не переносити upstream release binaries.

## Останній запис
- 18.12.2026: HANDOFF скорочено й звірено з PR #2; останній перевірений source HEAD перед doc-only sync — `7bcd88b83f20bc234a757f42d58814f35df48fd3`. Документаційний sync commit — `eed86ad6136cd3a5be10a9ae004e10d79e3d637b`; код не змінювався. Windows #251 Build/Test успішні; Linux #149 Build і package/artifact кроки успішні. Windows package/artifact залишаються неперевіреними. Перед наступною зміною повторно зчитати PR head_sha та CI.
