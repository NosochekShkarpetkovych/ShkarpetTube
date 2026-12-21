# CURRENT REPOSITORY STATUS — 2026-12-21 (authoritative; supersedes older branch/PR status notes below)

- Repository: `NosochekShkarpetkovych/ShkarpetTube`.
- README hero photo added directly to `main` after the prior docs-only state `b821545fc7e7eac0a0233682b50a383eabf36264`; new files/changes are limited to `docs/screenshots/readme-hero.jpg`, `README.md` and this HANDOFF update. No application source was changed.
- **PR #3 is MERGED into `main`**, not Draft. It was merged at 2026-12-21 13:36:40 UTC (15:36 Europe/Kyiv) using merge commit `d0d10bcb5847247d2de59faf03945d751bb6a1b2`. PR: https://github.com/NosochekShkarpetkovych/ShkarpetTube/pull/3
- This merge was intentional and authorized: the user explicitly asked to finish the mini-player/PiP work, README/release-note preparation, run Windows Build/Test/Package, merge the validated branch into `main`, and close PR #3 (see the user authorization recorded in the historical project notes below). The feature work was developed on `provenance-session-diagnostics`; `main` received it through the PR merge, not through direct file edits on `main`.
- PR #3 head before merge: `2ee4d1350c2b27cab01d471d23a4d4cae19c43ce`. The merge commit and that head have the **same Git tree** (`438247a4cf819a2ba844939fcbc8f6005f12eace`); therefore the packaged source tree validated by Windows run #446 is byte-for-byte the same repository tree now present on `main`.
- Windows workflow #446 (run `50712169550`, branch `provenance-session-diagnostics`, tested code SHA `2ee4d1350c2b27cab01d471d23a4d4cae19c43ce`) completed SUCCESS. Build SUCCESS; root tests: **378 passed, 0 failed, 41 ignored**; native Windows PiP resize geometry: **2 passed, 0 failed**; libmpv acquisition, Vulkan loader build/check, Package and artifact upload all SUCCESS. Artifact `windows-x64`, ID `17401227564`, size 117,341,180 bytes; uploaded artifact SHA-256 `ef796d3ac44a7f732e466750f59c3d8e77c40ccd5adb337e4755738544410b3c`. Download page: https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50712169550/artifacts/17401227564
- Post-merge Windows workflow #447 (run `50812742437`) on exact merge SHA `d0d10bcb5847247d2de59faf03945d751bb6a1b2` completed SUCCESS. Build SUCCESS, root Test SUCCESS and native Windows PiP resize geometry Test SUCCESS. Its libmpv/Vulkan/package/artifact steps were SKIPPED for this push-triggered run; a complete package and artifact were already produced by #446 on the identical Git tree. **Ignore all Linux CI results and jobs**, per the user's standing instruction.
- At the time of this documentation-only update, GitHub exposes only the `main` branch; `provenance-session-diagnostics` is no longer present. The user explicitly authorized this README/media update to go directly to `main`. For future application-code work, create a fresh feature branch from the current `main` and validate it before opening a PR; do not rely on the deleted branch.
- **Still pending:** user-facing manual acceptance of PiP aspect-locked resizing (all 8 edges/corners, toggle-off free resize, multiple monitor/DPI behavior); localized view-count + compact-age display on Home/channel Videos and cache hits; Watch Up Next cache restoration when navigating Watch → Home → same Watch item, continuation, playlist context, account switching and Incognito bypass. Do not publish a tag or release until the user confirms manual testing.
- Older notes below saying PR #3 is Draft, that `main` was not changed, or that PR #3 must not be merged describe earlier states and are historical only. Preserve them as history; use this top section for the live repository state.

---

## Native PiP test macro recursion fix (21.12.2026)

- Windows workflow #445 built the application and passed root cargo test --locked, but the explicit gpui-pre-windows test target failed while expanding #[test] with recursion limit reached.
- Cause: the test module used a wildcard super import; events.rs itself has a wildcard GPUI import, exposing GPUI procedural macros in the nested test scope. The test module now imports only constrain_sizing_rect, the eight edge constants and Win32 RECT explicitly. No global recursion limit is increased, and no runtime code is changed by this test-only fix.
- The exact native test must be rerun on the new HEAD. If it still fails, inspect attribute macro expansion before considering any crate-specific recursion setting.

## Windows compile fix for Watch related-cache worker (21.12.2026)

- Windows Build #444 exposed E0282 in `WatchPage::load`: after wrapping `watch_page` in a worker closure and appending cache logic, the `Ok(w)` return no longer constrained the closure's error type. The closure now declares `-> anyhow::Result<WatchInfo>` explicitly.
- Removed an unrelated `unused_mut` warning in the account feed cache loader (`subscriptions.rs`).
- The prior run failed at application Build before Test/Package; this compile fix must be revalidated on a new exact SHA.

## Ukrainian compact relative-time round-trip fix (21.12.2026)

- The compact UI format uses `год` for hours and `р` for years. The general relative-time parser already treats Russian `год` as a year, so it now recognizes the Ukrainian `тому` suffix as the disambiguator: `9 год тому` = 9 hours; `3 р тому` = 3 years.
- Added parser regression tests for both abbreviations. This prevents the compact Home/channel metadata text from being interpreted as the wrong age if parsed again.

## Arabic digit normalization correction (21.12.2026)

- Rust `char::to_digit(10)` does not cover Arabic Unicode decimal digit blocks, so replaced it with explicit Arabic-Indic U+0660–U+0669 and Eastern Arabic-Indic U+06F0–U+06F9 mappings.
- Arabic decimal separator U+066B maps to `.` and grouping separator U+066C maps to `,`, then the existing culture-agnostic grouping/decimal normalization runs.
- Parser tests use Arabic-Indic numbers and separators to guard the real Unicode path.

## Arabic/Kazakh localized number parsing (21.12.2026)

- Added Arabic thousand/million/billion word aliases and Kazakh `мың` to parse_count.
- Arabic-Indic digits are normalized to ASCII decimal digits. Arabic decimal separator `٫` is accepted; Arabic thousands separator `٬` is discarded during normalization.
- Regression tests cover 125 ألف, 1.2 مليون, 1.2 مليار and 125 мың view labels. This ensures Arabic/Kazakh count values are not truncated or left unscaled.

## Watch cache module path resolution (21.12.2026)

- `watch.rs` imports its sibling cache module explicitly through `super::watch_related_cache`, avoiding reliance on parent-module name lookup. This is a source-organization correction only; cache semantics and bounds are unchanged.

## Localized view-count parser final edge cases (21.12.2026)

- Added Polish, Arabic, Kazakh and Chinese character markers to the relative-time exclusion list so count labels with a `min` unit are never parsed as minutes.
- Added French `Md` as a billion unit, Chinese/Japanese/Korean 10-million units (`千万`/`千萬`/`천만`), and ten-billion-form aliases (`十亿`/`십억`) at the correct decimal scales.
- Unit tests cover each added case, including Polish/Arabic `125 min ...` not being classified as publication time.

## Watch related-cache implementation review (21.12.2026)

- Tightened the SHA-256 hex formatter to use a fixed-capacity output string; no per-byte temporary String allocation.
- Removed the unused 3-day age constant: the actual cache policy is precisely 45-minute freshness plus a 48-entry LRU bound. Expired entries are ignored and are removed naturally by LRU eviction/replacement, not by a scheduled cleanup pass.
- Corrected the cache module test name so it describes what it really tests (empty video IDs are rejected); incognito bypass is enforced by the identity_key implementation.

## Watch-page Up Next cache (21.12.2026)

- User requested the right-side Watch page recommendation list be cached just like Home/Subscriptions, so leaving a video for Home and returning does not visually replace the Up Next list each time.
- Added `src/ui/pages/watch_related_cache.rs`: SQLite KV LRU of at most 48 recent video/context entries, each at most 500 compact rows and 1 MiB; 45-minute freshness, 3-day cleanup eligibility, SHA-256 keys. Keys are isolated by video ID, playlist context, region/language, and source identity (dedicated browser session / YouTube account / local). No account name, auth token, or raw playlist ID is placed in the cache key. Incognito and unidentified private sessions bypass caching.
- WatchPage reads the fresh snapshot at construction and can render it immediately while the rest of WatchInfo loads. The current watch response still supplies title, channel, description, chapters, comments/live-chat tokens and playlist data; a fresh related cache wins for the Up Next list to keep it stable. New responses and related continuation pages update the bounded cache only when no fresh snapshot is available / after a page is loaded.
- The cached rows are passed through the existing compact related-item transformation, are bounded by RELATED_KEEP=500, and preserve the continuation only when the cached prefix is complete. Failed continuations are cleared and persisted, preventing repeated attempts on return.
- Manual acceptance: play video A, navigate Home, return to A and confirm the right column appears immediately and keeps the same order; load more then leave/return and confirm continuation resumes; switch to video B and confirm its own list; test playlist context and account switching; Incognito must not read/write this cache. Fresh cache expires after 45 minutes so recommendations can eventually refresh. No network-per-card requests are added.
- The latest Windows validation run before this change is #437 (run 50708297171) for prior HEAD `b87ae5474dd4e3cbd808e09b50ee1867f71d37fe`; check its final status, then require a new full Windows Build/Test/Native PiP geometry Test/Package/upload on the combined exact HEAD.

## Windows backend test execution without changing the main lockfile (21.12.2026)

- The attempted workspace-member route made the root `cargo test --locked` require a Cargo.lock change, so it was reverted before any package was built. Root Cargo.toml remains a single package and the repository Cargo.lock is unchanged.
- The Windows workflow instead runs the vendored gpui-pre-windows lib unit-test target as a standalone manifest with an explicit local gpui-pre patch. Its standalone test resolution may create a vendor-local Cargo.lock on the ephemeral runner, but does not mutate the root lockfile used by the application build.
- This backend-specific test command runs the WM_SIZING aspect-locked geometry test module on Windows after the normal application test suite.

## Current locale/catalog status and CI concurrency (21.12.2026)

- Current catalogs have 1,150 keys each across all 15 locales. Earlier 1,139-key references in historical notes describe the prior state before video metadata labels were added.
- Windows workflow now uses concurrency group windows-PR-number/ref with cancel-in-progress enabled, so new PR commits cancel obsolete Windows runs instead of queueing many stale builds. Validate the newest run only.

## Native Windows resize tests are now part of the Cargo workspace (21.12.2026)

- Added vendor/gpui-pre-windows as a workspace member using resolver 3 (matching the root edition 2024 resolver) so its library unit tests can be invoked from the repository root with the existing Cargo.lock.
- Windows CI runs `cargo test --locked -p gpui-pre-windows --lib aspect_locked_resize_tests -- --nocapture` after the app's regular test suite. This executes the WM_SIZING 8-edge/corner geometry tests rather than merely compiling the dependency.
- README now explicitly documents that Home, channel Videos and Search cards display localized view counts and publication ages on a single compact line.

## Azerbaijani view-count ambiguity regression (21.12.2026)

- Added localized count markers (Azerbaijani baxış, Turkish görüntüleme, Vietnamese lượt xem and East Asian view labels) to the relative-time parser's exclusion list. This prevents a numeric view count from being misclassified as a publication date when a localized unit overlaps with a time abbreviation.
- Added both parser-level and channel lockup regression tests for Azerbaijani “125 min baxış”: it must remain the view count, while “2 days ago” remains the publication age.
- Corrected the explicit Windows backend test command so Cargo's patch configuration is passed before the test subcommand.

## CI: explicitly execute native PiP resize geometry tests (21.12.2026)

- The Windows resize geometry tests are in the vendored gpui-pre-windows dependency. Root cargo test does not run unit tests in dependencies, so the Windows workflow now explicitly invokes that crate's lib test target with the local gpui-pre patch. This ensures WM_SIZING edge/corner tests actually execute.
- Side-edge centering assertions allow at most one physical pixel of integer-RECT rounding drift; exact opposite edge/corner anchors and aspect ratio tolerance remain asserted.
- Windows workflow now requires both app tests and native backend geometry tests before packaging.

## Native PiP sizing test rounding tolerance (21.12.2026)

- Side-edge resize tests allow at most 1 physical pixel of center drift because the constrained native RECT is integer-pixel geometry. Exact opposite-edge/corner anchoring is still asserted, and the aspect ratio is still checked within 0.01.

## Ambiguous short-unit parsing correction (21.12.2026)

- Short million/billion abbreviations must match the whole first token, not an arbitrary substring. In particular, Azerbaijani “min baxış” is thousand, not million just because it begins with the letters “mi”. The parser now recognizes mi/mn/tr and mr/bi by exact unit token, and word-based localized aliases through full substrings.
- The parser test for 125 min baxış must produce 125,000. The same test suite also covers Turkish Mr, Vietnamese Tr/Tỷ and CJK ten-thousand/hundred-million units.

## Final localized count parser test corrections (21.12.2026)

- Corrected the Azerbaijani test: “min” means thousand, so 125 min baxış parses to 125,000 views.
- Added Vietnamese million/billion abbreviations, and correct Japanese/Chinese/Korean 10^4 / 10^8 units rather than treating every 億/亿/억 as one billion.
- These are formatter/parser correctness details; the public acceptance remains the visible Home and channel view-count line.

## Cache invalidation and localized count parser follow-up (21.12.2026)

- Fixed the Rust pattern-matching issue in parse_count by dereferencing the char borrowed by Iterator::find.
- Count multiplier detection no longer treats any suffix starting with b or m as billion/million. This matters for Azerbaijani baxış and short localized units. Explicit aliases are used for K/M/B, mn/mi/mr/bi, German Tsd., Polish tys., Turkish min, Spanish/Portuguese mil millones/mil milhões, and East Asian units.
- Bumped channel cache version 4 → 5 and Home cache version 6 → 7 so previously cached card metadata without views is not reused after the parser fix. This forces a fresh API response and then repopulates the bounded caches.
- New parser unit cases cover German, Polish, Azerbaijani, Turkish, Spanish large counts, comma decimal marks and grouped thousands.
- The exact final Windows CI must compile and run these tests before distribution; source-level checks are not substitutes.

## PiP jitter fix: native WM_SIZING and video metadata follow-up (21.12.2026)

- The user tested the post-render PiP ratio correction and reported that it visibly jittered: Windows accepted free-form sizes, then GPUI resized the window back after render. The post-render sync implementation is now removed.
- New mechanism: GPUI has an optional PlatformWindow aspect-ratio constraint. Windows stores the active ratio and adjusts the proposed RECT synchronously in WM_SIZING, before Windows accepts the drag frame. All 8 edge/corner directions are covered. The opposite edge/corner remains anchored, while side drags preserve the perpendicular center. This produces scale-only behavior like the in-app mini-player; disabling the preference removes the native constraint.
- PiP now fits once when opened, when the setting changes, or when the current stream's dwidth/dheight ratio changes. It does not repeatedly call Window::resize during drag. Manual test is still required to confirm native Windows feel and monitor/DPI behavior.
- Added Windows geometry tests for every edge/corner, opposite anchors, minimum dimensions, and 16:9/portrait ratios. PiP fit tests cover wide, portrait, 4:3 and ultrawide ratios.
- User also reiterated that view counts were missing from channel > Videos. The metadata parser now examines nested fields for viewCountText / shortViewCountText and uses numeric parsing across localized renderer labels. Card metadata is shared across Home, channel videos, search and compact rows, and displays localized counts and publication age inline.
- All 15 locales now have 1,150 keys: compact view labels plus short relative-age units (min, hour, day, week, month, year). The UI should show one line such as "1,2 млн переглядів · 9 год тому" in Ukrainian. The "Hide view counts" setting still suppresses the count.
- Required CI acceptance on exact final HEAD: Windows Build, Test, Get libmpv, Vulkan loader, bundled loader check, Package and artifact upload. Linux CI is ignored forever by user instruction.
- Required manual acceptance: channel Videos counts appear on first page and continuation/cache pages; Home count/date share one line; localized abbreviations are compact; Hide view counts still works; PiP can be increased/reduced from all four edges and all four corners without independent width/height stretch or post-drag snap; off switch restores free-form resize; changing to portrait/ultrawide videos fits once.
- Previous verified base artifact (before these changes) was Windows run #424 / SHA 3a0bf3b27454790de77df9ffd141c84e0da9e367, artifact 17393248743, digest sha256:081f63c610dd85428618277f212acad4df2767fc7edea869ceeb6cd2909ddc7e. Do not give this obsolete build to the user.

## Compact count source-key alignment (21.12.2026)

- The translated catalogs now use the exact source keys used by the UI: {0}K views, {0}M views and {0}B views. This avoids English long-form fallback and ensures each catalog translation is selected.
- Locale catalog parity remains 1,150 keys across all 15 languages.

## View-count and compact-age locale batch completed (21.12.2026)

- All 15 locale catalogs now contain 11 new metadata keys: singular/plural views, K/M/B view abbreviations and compact relative-age units (min/h/d/wk/mo/yr).
- Expected locale key count is 1,150 for every catalog. The i18n test suite verifies identical keys and valid placeholders.
- The English source strings intentionally use K/M/B, while localized catalogs translate those units. Ukrainian forms are «тис. переглядів», «млн переглядів», «млрд переглядів» and «хв/год/дн/тиж/міс/р тому».

## ВАЖЛИВО: відображення переглядів і компактного часу для карток відео (21.12.2026)

- Користувач повторно повідомив про відсутність кількості переглядів у вкладці «Відео» на сторінках каналів. Це must-fix до першого публічного релізу, а не побажання на потім.
- Усі поверхні відеокарток (Home, канал > Відео, пошук, списки/черга) мають брати metadata через спільний cards::meta_line: кількість переглядів і вік публікації в одному рядку через розділювач, а не на двох рядках. Повага до налаштування Hide view counts зберігається.
- Розширено parsing для старих videoRenderer/gridVideoRenderer та нових lockupViewModel: count text шукається також у вкладених полях; локалізовані підписи типу «125 тис. переглядів» і «1,2 млн переглядів» розпізнаються незалежно від того, чи містять вони англійське слово view.
- Views formatting централізовано локалізується (одиничне число, перегляди, тис./млн/млрд). Compact publication age використовує короткі локалізовані одиниці: хв, год, дн, тиж, міс, р.
- Required automated tests: localized parse_count forms (K/M/B, comma decimals, grouped thousands, Ukrainian/Russian/German labels); gridVideoRenderer direct and nested metadata; existing lockup metadata test; Ukrainian/English view formatting; compact relative age localization. Final acceptance also requires visually verifying that Home and channel Videos show views plus publication age in one line, including continuation pages and cache hits.
- Avoid adding a network request per card. Counts must come from the already-fetched channel/home item payload or the existing response model. If YouTube truly supplies no count in a given response, don't fabricate one; record the renderer shape in a bounded test fixture and keep the field absent.

## README and release notes preparation (21.12.2026)

- README.md now has a Ukrainian-only opening section that lists ShkarpetTube-specific differences from upstream, followed by the detailed English description, feature guide, install/build instructions and project notes adapted from the upstream README.
- The top branding uses the classic YouTube play-mark asset already tracked at `assets/brand/icon-1.png`, while the project name, badges and repository links use ShkarpetTube. The source project is explicitly credited; the MIT license and original copyright notice are preserved.
- Desktop package names and links point to this repository. The Android companion section accurately states that the Android source remains under its upstream package/application identifiers and that an APK is not yet published here. The unofficial upstream-only macOS download instructions were removed.
- Resolved 2026-12-21: the user supplied `фото.zip`, containing the selected ShkarpetTube Home screenshot (`streamtube_Pyv2Krj26k.jpg`, 3840×2040, 1,210,040 bytes; SHA-256 `b0affb208109f77044d7d47629934dfb1291062377b89742818c2fa2a030ea0c`). Added a web-optimized copy at `docs/screenshots/readme-hero.jpg` (400×212, 12,398 bytes; SHA-256 `984407ef950f7cac5ddd2b1d7e15330c7a861c34005a0273e984e1b0f9887764`) near the top of README below the branding and badges, before the Ukrainian change summary. The image preserves the source framing; only dimensions/JPEG compression were reduced for README loading performance. The existing screenshots gallery is unchanged. This is a documentation/media-only update: no application source or workflow files changed, so Windows CI was not rerun.
- This README/HANDOFF documentation update was explicitly requested directly on `main`; no application source or workflow code was changed. Parent SHA before this change: `54a4a8f7f7ec39e9e5fae71eae8b2fe5a3005270`.
- README follow-up review corrected the Android download destination (no unverified Android tag link), restored the original upstream contributors link, and documented that the desktop updater verifies both SHA-256 and signed GitHub/Sigstore build provenance.
- Added docs/RELEASE_NOTES_v1.0.7.md as a draft only. Do not tag or publish until user manually tests the final artifact. Current Cargo.toml version remains 1.0.7.
- PiP lock preference is translated in all 15 locales; current catalog parity is 1,150 keys per locale.

## PiP localization batch 3/3 (21.12.2026)

- Added the final aspect-lock preference translations to Turkish, Ukrainian, Vietnamese, Simplified Chinese and Traditional Chinese. All 15 locale catalogs should now have the same 1,139 keys; verify with a JSON/key-parity CI script before declaring localization complete.

## PiP localization batch 2/3 (21.12.2026)

- Added the same aspect-lock preference keys to Japanese, Kazakh, Polish, Portuguese and Russian catalogs. Russian remains present as a translation catalog, but the UI language availability policy remains as previously documented.

## PiP localization batch 1/3 (21.12.2026)

- Added the aspect-lock preference label and description to Arabic, Azerbaijani, German, Latin American Spanish and French catalogs. The same two English source keys are used across all 15 catalogs; final catalog parity target is 1,139 keys per locale.

## PiP aspect-ratio lock implementation update (21.12.2026)

- Settings field pip_lock_aspect_ratio defaults to true and is backward compatible because Settings uses serde(default).
- Settings > Player now includes Keep PiP window aspect ratio; OFF is the explicit opt-out for free resizing.
- Floating PiP correction reads the actual mpv display size through Player.video_size (dwidth/dheight). The embedded PlayerView invokes the correction while in PiP mode so aspect changes on subsequent videos are picked up too.
- Aspect helper tests cover 16:9, 4:3, portrait, invalid dimensions, and display bounds. Windows runtime testing is still required to confirm that native OS resize events and the UI do not visibly fight during drag.
- Internal mini-player right-edge resize implementation is in preceding commit e53f9ce7377e865f058c166761f7727a055a4e4f; its two geometry tests preserve the left edge on grow/shrink.

## FINAL RELEASE TRACK — Mini-player resizing and floating PiP aspect ratio (21.12.2026)

- User reports that Windows system-wide RAM/commit stayed nearly flat during the heaviest scenarios: screenshot showed about 5.0 GB physically used (510 MB compressed), 2.7 GB available, 10.0/23.8 GB committed, 2.6 GB cached, paged pool 366 MB and nonpaged pool 308 MB. This is user-reported system-level context, not process-specific proof that every memory incident is resolved.
- User explicitly authorized: finish the requested mini-player/PiP changes, update the full README using screenshots already tracked in docs/screenshots/, prepare release notes, run Windows Build/Test/Package, merge the validated branch into main, close PR #3, and clean up obsolete branches where tool permissions allow. Do not publish a release/tag until the user manually tests the supplied build.
- Internal mini-player: add a right-edge resize handle while retaining existing left/top behavior. Right edge must change width while anchoring the left coordinate.
- Floating PiP: default-on setting in Settings > Player to lock window aspect ratio to current video display dimensions (mpv dwidth/dheight). Off restores free independent width/height resizing. This preference applies only to the separate floating PiP window.
- README should be Ukrainian, comprehensive and polished, use actual repository screenshots, and preserve truthful install/build/credits/privacy details. New user screenshots show pre-fix black bars and must not be used as promotional images.
- Release text is a draft only. Do not tag or publish until the user reports successful manual testing.
- Base branch HEAD: provenance-session-diagnostics at a9bec6b05d67a58a80c46eba2aca171f00aa02eb; main was 4c52cc3bf11c6046c551a1c6caa8c3d2d7ac4acb. Latest baseline Windows workflow #418 / run 50558308975 had Build, Test, Package and artifact upload all SUCCESS. Artifact ID 17337924383, exact head SHA a9bec6b..., digest sha256:a3764e5ed143265ab04e9a88792ef689de75da7b8240813d072755915b25cd37.
- After all edits, require new Windows workflow on exact final HEAD and confirm Build + Test + Package + upload steps. Linux CI remains out of scope and ignored permanently per user instruction.
- If a delete-ref action is not exposed by the GitHub connector, do not pretend branches were deleted; report that limitation.

## ОБОВ'ЯЗКОВІ ПРАВИЛА РОБОТИ, АВТОТЕСТІВ І МАЙБУТНЬОГО ПУБЛІЧНОГО РЕЛІЗУ (20.12.2026)

Цей розділ є постійною інструкцією для кожного наступного агента. Перед будь-якою роботою перечитати HANDOFF.md повністю або цілеспрямовано потрібні розділи, звірити live GitHub branch/HEAD/CI та не покладатися на пам'ять попередньої розмови. Уявляти, що HANDOFF.md — єдине джерело контексту, яке залишиться після повної втрати історії чату.

### Обов'язковий цикл кожної зміни

1. Перед зміною прочитати відповідні частини коду, тести, workflow та HANDOFF; визначити наявні інваріанти й ризики.
2. Перед реалізацією сформулювати перевірювані acceptance criteria та додати/оновити автоматизовані тести разом зі зміною, а не відкладати їх на потім.
3. Після КОЖНОЇ логічної зміни запускати доступні автоматизовані перевірки на точному новому HEAD. Мінімум: формат/статичні перевірки, компіляція, unit/integration tests, перевірки локалізацій і Windows workflow. Якщо кілька змін розбиті на окремі commits, кожен commit має отримати належну перевірку; не накопичувати неперевірені зміни.
4. Ручні перевірки — додаткові, а не заміна автоматизованих. Якщо сценарій неможливо автоматизувати в CI (реальний UI, GPU, WinRT, браузерна авторизація, довготривале навантаження), чітко позначити це як manual/runtime acceptance, не заявляти його перевіреним лише на підставі unit tests.
5. Не називати перевірку успішною, доки не перевірено статус усіх потрібних Windows jobs/steps і SHA, який вони реально тестували. Пакет можна передавати користувачу лише якщо artifact існує та його commit SHA відповідає перевіреному HEAD.
6. Якщо перевірка не пройшла — отримати логи, знайти причину, виправити її, оновити тести й HANDOFF, повторити перевірку. Не приховувати помилки й не послаблювати тести лише для зеленого CI.
7. Після кожної зміни файлів оновлювати HANDOFF.md в тому самому commit/логічному change set. Не робити кодові commits без синхронного handoff update.

### Автоматизована якість, безпека та пам'ять

- Розвивати систематичний набір скриптових тестів, а не покладатися лише на ручний перегляд RAM. Цільові напрями: memory/resource leaks, bounded queues/caches, lifecycle/drop correctness, cancellation and stale async responses, thread/handle/GDI/USER growth, stress/regression tests, security and privacy, dependency/supply-chain integrity, update provenance, authentication/session isolation, input validation, unsafe code and error handling.
- Для пам'яті: де можливо, створювати повторювані scripted stress/soak tests із вимірюваними межами та assertions (наприклад, bounded growth після warm-up, стабілізація після idle, відсутність необмеженого зростання handles/threads/queues/cache entries). Відрізняти детерміновані unit tests від реального процесного profiling: тест на ліміти структури даних не доводить відсутність усіх runtime/GPU/driver leaks.
- Діагностичні скрипти мають бути безпечними, read-only щодо користувацьких даних/системних налаштувань, мати чіткі інструкції запуску, логування, timestamps, версію/SHA тестованої збірки та обмежений розмір логів. Не змінювати pagefile, реєстр, захист Windows чи інші системні налаштування автоматично.
- Для security tests додавати як перевірки коду, так і скриптові/CI checks там, де це реально: dependency audit, secret scanning, permissions/update verification, URL/input validation, session/account isolation, cookie/profile boundaries, artifact checksum/signature/provenance. Не заявляти "повністю безпечно"; фіксувати охоплення, обмеження та невирішені ризики.
- Не передавати full memory dumps, cookies, токени, персональні URL або інші секрети в публічний репозиторій/CI artifacts. Дампи можуть містити приватні дані; передача лише приватним безпечним каналом за згодою користувача.
- На Windows пріоритет тільки Windows Build/Test/Package. Linux CI назавжди ігнорувати за прямою інструкцією користувача; не витрачати час на його аналіз і не називати його blocker.

### HANDOFF як єдине джерело правди

- Записувати в HANDOFF усі важливі факти з коду, архітектурні рішення, точні шляхи/символи/ліміти, причини змін, відхилені підходи, відомі баги, відтворення, логи/метрики, результати тестів, точні commit/run/artifact IDs, поточний статус і наступні кроки.
- Записувати важливі вимоги й рішення користувача настільки точно, щоб новий агент не просив повторити їх і не робив протилежного. Зберігати навіть незвичні буквальні фрази користувача, якщо вони мають значення для контексту; наприклад, буквальний фрагмент «ахзвахзхваз» був наведений як приклад фрази, яку не слід мовчки втрачати. Не трактувати цей приклад як технічну вимогу до програми.
- Розділяти підтверджені факти, гіпотези, user-reported observations, результати CI та невиконані ручні перевірки. Додавати дату й SHA; не залишати старі статуси так, ніби вони актуальні.
- Періодично оптимізовувати структуру HANDOFF: прибирати дублікати лише після перенесення інформації, створювати короткий актуальний статус на початку та зберігати детальну історію/інциденти в структурованих секціях. Не видаляти важливі висновки заради скорочення.
- HANDOFF має бути достатнім для незалежного агента з доступом лише до GitHub: повністю зрозуміти архітектуру, workflow, гілки/PR, правила користувача, поточні задачі, перевірені й неперевірені результати та наступний конкретний крок.

### Майбутнє відкриття репозиторію та фінальне очищення

- Користувач планує колись зробити репозиторій загальнодоступним. До цього моменту не видаляти гілки, HANDOFF, workflow, тести, скрипти, вихідний код чи інші розробницькі матеріали без окремої прямої згоди.
- Підготувати публічну презентацію проєкту: якісний README українською/потрібними мовами, послідовний брендинг ShkarpetTube, власні тексти, скриншоти реального застосунку, зрозумілі інструкції встановлення/оновлення/використання, посилання на оригінальні проєкти, бібліотеки, авторів і ліцензії для всіх запозичених компонентів та ресурсів. Не видавати чужі скриншоти/тексти/брендинг за власні; перевіряти ліцензії й attribution requirements.
- Публічний реліз має пройти окремий security/privacy/license audit: секрети й персональні дані відсутні в історії Git, CI logs та assets; ліцензії/NOTICE/атрибуція коректні; updater, provenance, checksums/signatures і релізні артефакти перевірені; репозиторій не розкриває приватні дампи/логи користувача.
- Лише в САМОМУ фіналі, після явного погодження користувача щодо публікації та окремого backup/tag/release checkpoint, провести cleanup: видалити непотрібні для кінцевих користувачів службові/тимчасові матеріали, застарілі експериментальні гілки й внутрішній HANDOFF, якщо він справді не потрібен у публічному репозиторії. Залишити повний вихідний код програми, необхідні build/release workflows, ліцензії/NOTICE, документацію користувача, тести/скрипти, потрібні для підтримки якості та безпеки. Не видаляти тести чи CI лише тому, що це "не потрібно користувачам": вони потрібні проєкту для підтримки. HANDOFF видаляти тільки після перенесення всіх потрібних користувацьких/технічних інструкцій у відповідні публічні документи та після остаточного підтвердження користувача.
- До цього фінального етапу зберігати робочу історію, гілки та HANDOFF. Користувач уже сказав, що в майбутньому бажає залишити main як єдину публічну гілку, але видалення гілок — тільки в самому кінці, після перевіреного релізу й прямого підтвердження.

# ShkarpetTube — handoff

## ОНОВЛЕННЯ ДІАГНОСТИКИ ТА WINDOWS MEDIA LIFETIME HARDENING (20.12.2026)

- Користувач запустив mdsched.exe; Windows Memory Diagnostic повідомила, що помилок пам'яті не знайдено. Це зменшує підозру на фізичну несправність RAM, але не виключає intermittent hardware/driver faults або commit exhaustion.
- Windows repair: DISM /Online /Cleanup-Image /RestoreHealth завершився успішно; перший sfc /scannow знайшов і виправив пошкоджені системні файли; повторний sfc /scannow не знайшов порушень цілісності. Не робити висновок, що це було root cause аварії ShkarpetTube.
- Важливий WinDbg уточнювальний результат із crash dump PID 4140: після .ecxr RIP=streamtube+0x12f5c70, RAX=0x00007ffb126c1508; інструкція jmp qword ptr [rax+10h] намагається прочитати 0x00007ffb126c1518. !address показує, що ця адреса раніше належала Windows.Media.MediaControl.dll (base 0x7ffb12660000, end 0x7ffb126ea000) і модуль був unloaded.
- Технічна інтерпретація: у COM IUnknown vtable offset +0x10 — третій слот Release. Отже, інструкція дуже схожа на виклик Release для WinRT/COM interface pointer, чий vtable знаходиться в уже вивантаженому Windows.Media.MediaControl.dll. Це сильна ознака проблеми lifetime/stale COM interface pointer, але без full dump і точних private symbols не встановлено, який саме об'єкт/власник зробив pointer недійсним. Не називати це доведеним double-free або конкретним багом SystemMediaTransportControls.
- У доступному app source єдиний прямий користувацький код, який створює SystemMediaTransportControls, — src/media_controls.rs. Перед зміною він копіював SystemMediaTransportControls у кілька observer closures; кнопковий event handler і async receiver жили незалежно, а cleanup лише знімав event на app quit.

- Follow-up static review before CI: restored the initial Published::update call in observe_player (so an already-playing video is reflected immediately), retained the global PlayerHandle observer Subscription instead of detaching it, and explicitly drops both global and active-player subscriptions before revoking the WinRT event. This narrows the shutdown window and prevents observer closures from extending the transport owner's lifetime unnecessarily.
- У цьому commit src/media_controls.rs переводить WinRT transport у єдиного Rc<RefCell<MediaControls>> owner на GPUI thread; player observers лише тимчасово позичають transport; app quit встановлює stopping flag, від'єднує поточний player observer, потім знімає ButtonPressed і вимикає transport. Event callback та receiver ігнорують нові події після початку shutdown. Це lifetime/race hardening, не доказ остаточного усунення AV і не підстава закривати incident.
- Memory issue лишається окремо відкритим: custom image cache і playlist residency мають hard bounds, але вони не охоплюють усі GPUI/GPU/driver allocations, тимчасові decode buffers, інші player resources або allocator retention. Поточний patch не зменшує cache budgets і не заявляє RAM saving.
- Після цього commit обов'язково перевірити Windows Build + Test на точному новому HEAD. Windows #403 (run 50512062123) — SUCCESS на code parent de68a68390a92967efb727c74d9e9a8a4508f589 (360 passed, 0 failed, 41 ignored); він не валідує поточний lifetime patch. Linux не відкривати/не аналізувати.
- Наступний крок після зеленого Windows CI: отримати portable package для користувацького smoke test; за можливості увімкнути full LocalDumps лише з поясненням admin права та приватності дампа. Повторювати 1500-item scrub test тільки на новій збірці, після того як користувач підтвердить готовність; виміряти Working Set, Private Bytes, system commit та STREAMTUBE_IMAGE_STATS. Raw full dump не завантажувати в публічний GitHub.




## ПІДТВЕРДЖЕНА ПОМИЛКА EVICTION АКТИВНОГО ВІКНА — 20.12.2026

- У gpui-pre `App::drop_image(image, current_window)` є документований контракт: вікно, яке зараз проходить update/draw, тимчасово вилучається з `App.windows`; передача `None` видаляє image texture з інших вікон, але не з поточного. Поточне вікно треба передати окремо як `Some(window)`.
- `LruImageCache::load(resource, window, cx)` має саме це `window`, але його synchronous entry/Avatar eviction шляхи раніше викликали `evict_lru(cx)` → `evict_key(cx)` → `cx.drop_image(img, None)`. Отже, при кожному витісненні з 256-entry LRU поточне вікно могло зберігати стару GPU/atlas texture, навіть коли app-level entry вже видалено. Це прямий кодовий дефект, який дуже добре відповідає user reproduction: scrub по 1,500 унікальних thumbnails → LRU churn → texture atlas активного вікна накопичує ресурси без правильного eviction.
- Fix у цьому commit: synchronous LRU та avatar eviction передає `Some(&mut *window)`; `cx.drop_image(img, Some(window))` тепер прибирає текстуру і з поточного вікна, і з усіх інших. Deferred timer trimming лишається з `None`, бо виконується з App context поза поточним window update, коли всі windows доступні в App.
- Це **перший підтверджений прямий memory-retention bug** у шляху швидкого скролу. Він правдоподібно пояснює накопичення per-window image textures і високий Private Bytes, але остаточно підтвердити величину/відновлення можна лише Windows runtime measurement після fix. Не заявляти 4.56 GB повністю поясненими, поки немає before/after telemetry.
- Acceptance для наступного build: 1) Windows Build + Test exact HEAD; 2) package/artifact; 3) opt-in `STREAMTUBE_IMAGE_STATS` під час перегляду великого playlist; 4) порівняти Private Bytes + Working Set до/після scrub і після 1–2 хв idle; 5) переконатися, що texture growth припиняється, кеш зберігає межі та немає crash. Не збільшувати 256-entry/48 MiB limits як workaround.

## 🔴 КРИТИЧНИЙ USER-REPORTED BUG — аварія та різке зростання Private Bytes під час швидкого скролу великого плейлиста (19.12.2026)

**Цей інцидент має найвищий пріоритет для наступного агента. Не вважати RAM-оптимізацію плейлистів завершеною лише тому, що звичайний scroll працює добре. Не змінювати ліміти навмання: спочатку зібрати докази та локалізувати власника пам'яті.**

### Відтворення зі слів користувача

- Користувач має лише portable build; вихідні файли, Rust toolchain і локальний checkout на його ПК відсутні. Усі source changes, builds і unit tests мають виконуватися через GitHub/Windows CI. Не просити його встановлювати Rust, клонувати repo чи збирати програму локально.
- Звичайний інтенсивний перегляд Home, Subscriptions і відео у фоні пройшов нормально; видиме споживання RAM лишалося адекватним.
- Потім користувач відкрив найбільший playlist приблизно на **1,500 відео**. Звичайне швидке прокручування вниз затиснутим middle mouse button працювало плавно, без помітного навантаження.
- Далі користувач кілька хвилин дуже енергійно переміщувався вгору/вниз по всьому playlist за допомогою scrollbar thumb, повторно показуючи вже раніше переглянуті ділянки. За його описом, повні video models уже були завантажені/підтримувалися backing/cache, а під час такого переміщення повторно завантажувалися переважно thumbnails, metadata та UI resources.
- У цей час програма залишалася плавною, без помітних зависань. У Task Manager звичайне споживання RAM зросло приблизно з типових ~300 MB до ~400–500 MB (оцінка користувача), тобто саме фізичний RAM зростав помірно.
- **Після цього стрес-тесту ShkarpetTube аварійно завершився.** Користувач підтвердив, що виліт стався саме в цьому сценарії швидкого scrollbar scrubbing великого playlist, а не в попередньому Home/Subscriptions перегляді.
- Це user-reported reproduction path; точна інструкція/стан scrollbar, build SHA portable binary, crash timestamp і точний dump PID ще мають бути зіставлені.

### CSV process telemetry — фактичні значення, передані/проаналізовані в чаті

PowerShell sampler спостерігав за процесом ShkarpetTube PID **10644**, записав близько **400 samples / 6 хв 40 с**. У попередньому аналізі CSV були отримані такі значення:

| Metric | Початок | Кінець |
|---|---:|---:|
| Working Set (physical resident RAM) | 277.6 MB | 523.8 MB |
| Private Bytes / PrivateMemorySize64 | 550.5 MB | **4,560.1 MB** |
| Handles | 915 | 1,008 |
| Threads | 98 | 120 |

Private Bytes зросли приблизно на **4.0 GB** за короткий час, тоді як Working Set — приблизно на 246 MB. Не називати ці 4.56 GB «RAM у Task Manager»: це приватна committed virtual memory процесу, не тотожна resident physical RAM. Частина може бути resident, частина — nonresident/pagefile-backed; для системного commit pressure це все одно суттєво. Working Set і Private Bytes — різні метрики, вони не повинні додаватися.

**Важливе застереження:** попередній аналіз показував кінцеві значення й загальний тренд; треба повторно перевірити оригінальний CSV, якщо він буде доступний, перш ніж робити висновки про точний момент/форму стрибка. CSV зберігався користувачем як `C:\Users\Komp\ShkarpetTube-stress-test.csv`. У цьому інциденті sampler був простим PowerShell process sampler, а не heap profiler; він не показує, які саме allocations зросли.

### Попередній Windows crash evidence

WER report, який користувач передав раніше:
- Problem Event Name: `BEX64`
- Faulting application/module: `streamtube.exe`
- Exception code: `0xc0000409`
- Exception data / first parameter: `0x7`
- Exception offset: `0x0000000001d82d6d`
- OS: Windows 10.0.19045

Це сумісно з fail-fast termination (`FAST_FAIL_FATAL_APP_EXIT` для fast-fail code 7), але короткий WER summary **не встановлює root cause**. Не стверджувати без WinDbg dump analysis, що це buffer overflow, Rust panic, heap corruption або конкретний bug.

Раніше користувач повідомляв про такі файли в `%LOCALAPPDATA%\CrashDumps` (список із PowerShell; timestamps локальні):
- `streamtube.exe.15376.dmp` — 49,724,485 bytes, 19.12.2026 19:41:51
- `streamtube.exe.12332.dmp` — 18,694,461 bytes, 19.12.2026 15:14:25
- `streamtube.exe.25676.dmp` — 18,674,501 bytes, 19.12.2026 13:55:21
- `streamtube.exe.15864.dmp` — 18,685,767 bytes, 19.12.2026 13:00:03
- `streamtube.exe.17864.dmp` — 5,568,009 bytes, 19.12.2026 11:50:34
- `streamtube.exe.7124.dmp` — 18,687,865 bytes, 19.12.2026 11:43:59
- `streamtube.exe.17044.dmp` — 18,622,735 bytes, 19.12.2026 01:30:12

Також у папці були дампи Discord/Telegram/Chrome. Не плутати сторонні процеси з ShkarpetTube. **Не припускати, що dump PID 15376 є саме аварією sampler PID 10644:** PID/timestamp/build мають бути звірені. Користувач уже мав проблему з доступом denied при створенні HKLM LocalDumps key без elevated PowerShell; не змушувати його змінювати реєстр без пояснення та admin elevation.

### Що вже є в коді (перевірено в `main` та/або гілці на час розслідування)

- `src/ui/pages/playlist.rs`: playlist virtualization має `PLAYLIST_ROW_HEIGHT=110`, `PLAYLIST_OVERSCAN=18`, `PLAYLIST_MAX_RESIDENT_ROWS=50`. `playlist_virtual_range` обмежує побудовані rows приблизно 50-ма (але не менше реально видимих на дуже високому viewport). `maintain_resident_window` очищає `resident` для попередніх індексів поза wanted visible+overscan window і гідрує нові.
- `src/ui/image_cache.rs`: bounded LRU image cache — 8 worker threads, 64 pending queue slots, 256 cache entries, 48 MiB decoded image budget, 64 avatar retention; image responses max 8 MiB, decoded pixel cap 4M, decode allocation cap 24 MiB (animated 16 MiB); web image target max 854x480. Off-screen trimming запускається через 1.2s timer, коли cache byte/entry budget перевищено; off-screen визначається за 1s since last draw.
- У cache є opt-in агрегована діагностика `STREAMTUBE_IMAGE_STATS=<file>`, приблизно кожні 4 секунди: cache entries/decoded MB/largest dimensions, cache hits/misses, inflight reuse, retries, queue submitted/full/evicted/retry, queue wait, network/decode duration, failures. Вона не записує URL, image keys, account/channel identity чи cookies; файл обмежується приблизно 1 MiB.
- Ці межі обмежують конкретний app-level image cache/queue, але **не гарантують обмеження всіх allocations GPUI, GPU/driver resources, HTTP buffers, task state, strings/metadata, video/player/decoder або OS runtime**. `size_of(RenderImage)` — оцінка decoded dimensions × frames × 4, не повний облік GPU/allocator memory.
- Немає доказу, що саме image cache є джерелом 4.56 GB Private Bytes. Це лише перша підозра через відтворюваний image-heavy сценарій.

### Обов'язковий план розслідування для наступного агента

1. **Не закривати incident.** Додати його до активних критичних завдань і зберігати цей розділ у HANDOFF. Не називати playlist memory leak виправленим до повторного stress test користувачем.
2. Звірити точний portable build SHA/version із тим branch commit, який користувач тестував. Не припускати, що portable binary відповідає поточному branch HEAD.
3. Перевірити Windows CI на поточній робочій гілці: тільки Windows Build + Test. Linux CI назавжди ігнорувати. Зараз у верхньому status section HANDOFF може бути застарілий run; завжди перевіряти live GitHub run і SHA, не повторювати старий статус як актуальний.
4. Попросити користувача передати **CSV** і, якщо доступний, **image stats log**. CSV має містити часові ряди Working Set, Private Bytes, Handles, Threads. Для наступного sampler бажано додати `PageFileUsage`/process commit, `VirtualMemorySize64`, `PagedMemorySize64`, `PeakWorkingSet64`, timestamp і автоматичне збереження останнього sample при exit; не записувати тільки min/max.
5. Увімкнути/перевірити Windows LocalDumps для `streamtube.exe` із full dump (DumpType=2), достатньою кількістю копій і user-writable dump folder. HKLM configuration вимагає elevated PowerShell; пояснити це, не просити користувача виконувати неперевірені registry commands. Переконатися, що dump створився після crash і його PID/timestamp збігається з тестовим запуском.
6. Dump може містити приватні дані з пам'яті процесу (cookies, account/session data, URLs, текст). **Не просити публічно викладати повний dump і не додавати його в GitHub repo.** Спочатку попросити WinDbg текстовий звіт `!analyze -v`, `.exr -1`, `.ecxr`, `kv`, `lm`; редагувати чутливі шляхи/імена. Full dump передавати лише через приватний безпечний канал за усвідомленою згодою користувача.
7. У коді дослідити всі allocations/lifetimes під час швидкого scrollbar scrubbing: virtualization rerenders, visible/resident rows, `Arc<RenderImage>` clones, `cx.drop_image` behavior, GPUI image cache ownership, GPU texture lifecycle, image decode buffers, cancelled/evicted queue requests, futures/tasks, response buffers, video/player background tasks, metadata hydration, layout/element retention. Перевірити, чи canceled request ще тримає URL/buffer/task і чи eviction реально звільняє ресурс.
8. Перевірити, чи `maintain_resident_window` викликається достатньо часто при scrollbar drag і чи GPUI scroll/render lifecycle справді перестворює/від'єднує off-screen elements. Перевірити `shown`/metadata backing: компактні 1,500 metadata entries очікувані; 1,500 повних VideoItem/RenderImage/element trees — ні.
9. Додати/використати структуровані low-overhead діагностичні логи з timestamp + scenario/event counters (scroll range, resident rows, cache entries/bytes, in-flight/queue length, decode/network completion, trim count/freed bytes, active image tasks). Не логувати URLs, tokens, cookies, user/account/channel identifiers. Додати ротацію/ліміт файлу та opt-in env var, як у наявному image stats. Для Windows crash capture розглянути контрольований minidump handler / panic hook лише після перевірки, що він не заважає fail-fast/SEH і не створює небезпечного false sense of safety.
10. Порівняти Private Bytes, Working Set і system commit у Task Manager/Performance Monitor; якщо Private Bytes зростає, а image cache metrics залишаються в межах 48 MiB, розширити пошук за межі image cache. Не трактувати невеликий приріст Working Set як доказ відсутності memory leak.
11. Після змін — окремий commit з HANDOFF update в тому самому commit, Windows Build + Test, потім portable artifact/package (якщо workflow підтримує) і user-run повторення того самого сценарію: playlist ~1,500 items, scrollbar thumb scrubbing up/down кілька хвилин, потім idle/leave page і перевірка, чи Private Bytes/Working Set стабілізуються/спадають, і чи немає crash. Не змінювати main/не merge PR без явного дозволу користувача.

### Примітка для пояснення метрик користувачу

- `Working Set` (`WorkingSet64`) — фізичні сторінки процесу, які зараз resident у RAM.
- `Private Bytes` (`PrivateMemorySize64`) — committed private virtual memory процесу; не дорівнює фізичній RAM і не є «пам'яттю, що ховається». Може бути resident або nonresident/pagefile-backed; збільшує системний commit charge.
- `Virtual Bytes` — reserved/committed address space; не дорівнює реально використаній RAM.
- Не додавати ці показники один до одного: це різні/перекривні види обліку.
- Різниця Working Set 523.8 MB vs Private Bytes 4,560.1 MB не дає змоги визначити, де саме розміщені всі nonresident сторінки; для цього потрібен системний commit/pagefile context і профілювання.

## АКТУАЛЬНИЙ ПРОГРЕС — COM lifetime + active-window image eviction fix

- Робоча гілка: provenance-session-diagnostics; PR #3 залишається Draft до main. main не змінювали; PR не зливали.
- COM lifetime patch: commit 7b9bf5c72f931aaeb1ece2a9d5794920acee96de плюс follow-up df78ad4217665d9956015eb565a7c5a52a460b73. Windows #407 (run 50547872915, SHA df78ad) завершився Build FAILURE до Test через E0507: глобальний Subscription переміщувався з FnMut on_app_quit closure. Наступний follow-up зберігає Subscription у Rc<RefCell<Option<Subscription>>> та забирає його через take(), що безпечно для повторного виклику FnMut. Не зараховувати #403 як validation цих змін.
- Windows #407 compile failure root cause: E0507 на drop(global_binding), бо on_app_quit потребує FnMut. Follow-up e7210c використовує Rc<RefCell<Option<Subscription>>>; окремий static review наступного follow-up закрив зайву дужку nested Rc/RefCell/Some/observe_global expression до нового Windows run. on_app_quit викликає borrow_mut().take(), тому callback може повторюватися й subscription знімається не більше одного разу.
- Новий confirmed image-cache bug: під час synchronous eviction у LruImageCache::load не передавали поточне Window до cx.drop_image. Patch тепер передає Some(window) у LRU і avatar eviction; async trims з None залишаються окремими й правильними для App-only context.
- Новий HEAD після цього виправлення потребує власного Windows Build + Test; run #407 таргетить попередній code SHA df78 і не валідує цей commit.
- Memory incident лишається відкритим до повторного 1500-item scrollbar stress test на новій portable build. Потрібно порівняти Private Bytes, Working Set і image stats; не збільшувати кеш ліміти.
- Windows-only. Linux CI назавжди ігнорувати. Не змінювати main і не merge PR #3 без прямого дозволу. HANDOFF оновлювати в кожному code/doc commit.

---

Оновлено: 19.12.2026

## АКТУАЛЬНА РОБОТА — після злиття PR #2

- Основна гілка: `main`, її HEAD наразі `4c52cc3bf11c6046c551a1c6caa8c3d2d7ac4acb`. У цій роботі `main` не змінювали.
- PR #2 уже merged. Поточна робота ізольована в `provenance-session-diagnostics`, PR #3 Draft до `main`; не зливати без прямого дозволу користувача.
- **Resolved dependencies:** Cargo.lock додано окремим автоматичним commit `53b128a96191a8be2e80e35b916d534030bca115` з Windows runner. Він містить `sigstore-verify 0.18.0`, `snap 1.1` та повний transitive graph. Більше немає потреби в незаблокованому bootstrap.
- **Windows #400** (run `50502181942`, tested code SHA `bea1f7fd2520869f9e65eee77b680a21661dd8c0`): Build SUCCESS, Test SUCCESS, resolved Cargo.lock artifact upload SUCCESS і commit to PR branch SUCCESS. У логах раніше зафіксовано `360 passed; 0 failed; 41 ignored`. Це підтверджує compile/unit tests, але не package/release installer.
- Windows #401 на bot-generated lockfile commit `53b128a...` має висновок `action_required`; він не є результатом Build/Test. Це автоматичний повторний PR workflow після commit від `github-actions[bot]`; перевірити approval/status після наступного звичайного PR commit.
- Cleanup в цьому commit: повернуто `cargo build --release --locked` і `cargo test --locked`; видалено тимчасові artifact-upload та lock-push кроки; прибрано тимчасовий `contents: write` з Windows reusable workflow і release caller. Windows знову працює з мінімальними read permissions.
- **Updater provenance:** updater запитує GitHub attestation за computed SHA-256 з bounded 1 MiB redirect-free GitHub API request, завантажує raw-Snappy bundle лише з HTTPS `*.blob.core.windows.net` без редиректів і з 16 MiB cap. Перевіряє Sigstore Public Good trust root (бо репозиторій публічний), SCT/Rekor transparency evidence, точну ідентичність `release.yml@refs/tags/{tag}`, issuer `https://token.actions.githubusercontent.com`, in-toto Statement v1, SLSA provenance v1, ім'я asset і SHA-256. При відсутності/невідповідності provenance видаляє інсталятор і не запускає його. Є unit tests для identity/predicate/filename/digest. **Потрібен end-to-end тест на першому реальному опублікованому release asset**; на початку роботи Releases API не повертав опублікованих релізів.
- **Browser-session manager:** у YouTube watch history settings є Connect, Switch Google account, Disconnect і Forget saved browser profile. Перемикання відкриває Google AccountChooser в app-owned persistent Chromium profile. Disconnect прибирає активну app-side cookie session, але зберігає профіль і display-only account label; Forget видаляє саме `signin-browser-profile`, відмовляє для symlink/unexpected path/in-use profile і очищає збережене ім'я. Primary Chrome/Edge profile не відкривається/не змінюється; паролі не зберігаються. Нові рядки додані в усі 15 локалей; український текст перекладений.
- **Image diagnostics:** opt-in `STREAMTUBE_IMAGE_STATS=<file>` щочотири секунди записує агреговані cache hit/miss, in-flight/failed reuse, retries, queue submitted/full/evicted/retry, queue wait avg/max, network/decode avg/max, failures та поточний розмір кешу. Немає URL, image keys, user/account/channel identity чи cookies. Лог обрізається після 1 MiB. RAM/cache/queue limits не збільшувались і не змінювались. Потрібне runtime-профілювання.
- Після кожного коду/doc commit оновлювати цей HANDOFF у тому самому commit. Windows-only acceptance; Linux CI назавжди ігнорувати — не запускати, не аналізувати, не виправляти.

---

## **ВАЖЛИВО: ФІНАЛЬНА ЗЕЛЕНА КОНТРОЛЬНА ЗБІРКА ДО ГЛОБАЛЬНОЇ RAM-ОПТИМІЗАЦІЇ**

> **КОНТРОЛЬНА ВЕРСІЯ: `da141fad872b403ffb2dcb750f1abc96268fbc4a`**
>
> Це остання контрольна точка з повністю успішними Windows Build + Test **перед початком глобальної оптимізації пам’яті Home/Subscriptions**. Windows workflow #290, run `50379865101`: Build SUCCESS, Test SUCCESS. Package/Artifact у цьому запуску не перевірялися.
>
> **Не плутати з поточним HEAD і не робити автоматичний reset до цього SHA.** Це незмінний reference/checkpoint для порівняння, регресій та можливого відновлення лише за прямим рішенням користувача.

### Межа між попереднім станом і глобальною оптимізацією

- До цього checkpoint уже були реалізовані ранні оптимізації плейлистів (посторінкове завантаження та віртуалізація) і попередні обмеження кешу зображень. Їх не треба вважати частиною нової глобальної переробки Home/Subscriptions.
- Після checkpoint `0f40a04031ddbe225e7292891af8d4e233fba009` додав окреме розширення каталогу «Можливості» (прямі посилання на Logo, YouTube watch history, App language, tab bar, top-bar controls, autoplay, Playback speed та About). Це UI-навігація, а не RAM-оптимізація.
- **Перший commit глобальної RAM-оптимізації Home/Subscriptions:** `c9d225c838e78a9168cc01043404fbcf1de78ea3` — обмеження повних VideoItem до 500 на стрічку та 120 на channel cache. Саме з нього починається RAM stage 1.
- Важлива точність для відновлення: повний пізніший варіант каталогу «Можливості» (з додатковими групами та прямими переходами до конкретних setting keys) з’явився в наступних commit-ах, зокрема `3d4d2bf93f6c10683ebde802fb0cec472e1465ef`, і був підтверджений Windows #295. Тобто **`da141fa` — остання зелена pre-RAM контрольна збірка, але не snapshot кожної дрібнішої навігаційної доробки, доданої після неї**. Не стверджувати, що в ній є всі пізніші Features rows.
- Ключові функції з ранніх побажань користувача в контрольному стані вже були: wheel-volume behavior для звичайного плеєра/PiP, Fill Window visibility switch, Quick Comments із групами, edit/delete власних коментарів та переклад «Згортати в трей». Користувач окремо підтвердив, що кнопки edit/delete тепер видимі й подобаються; це підтвердження видимості, а не повний end-to-end UI test кожної дії.
- Порівняння контрольного стану з актуальним HEAD: [da141fa...cbc3989](https://github.com/NosochekShkarpetkovych/ShkarpetTube/compare/da141fad872b403ffb2dcb750f1abc96268fbc4a...cbc3989e117418df74b1755c0a17c16812567d99). GitHub показує 33 commits і 17 змінених шляхів (разом із HANDOFF); це кумулятивний diff, а не 33 незадокументовані зміни.

### Актуальний live state — 19.12.2026 (merged into main)

- Repository: `NosochekShkarpetkovych/ShkarpetTube`.
- **PR #2 is MERGED.** Merged 2026-12-19 at `fdbe4f7a74b25b54e9308263a7e80611e6e34793` using a merge commit. [PR #2](https://github.com/NosochekShkarpetkovych/ShkarpetTube/pull/2).
- **Main HEAD at merge:** `fdbe4f7a74b25b54e9308263a7e80611e6e34793`. The five newer user-upload/rename commits already on main were retained as ancestors. The latest uploaded `assets/logo.png`, `assets/brand/old-light.png` and `old-dark.png` are preserved; their final blob SHAs are documented in the merge-session record below.
- **Last fully green Windows code validation:** SHA `8cc55b27ef06379e84ee082a38bda09a1f2d4514`, Windows workflow #377, run `50495776372`: Build SUCCESS, Test SUCCESS; **358 passed, 0 failed, 41 ignored**. [Windows #377](https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50495776372). Package/artifact steps were skipped.
- **Post-merge Windows validation:** workflow #381, run `50497615639`, exact merge SHA `fdbe4f7a74b25b54e9308263a7e80611e6e34793`, was IN PROGRESS at the time of this HANDOFF refresh. Only its Windows job is in scope; do not inspect Linux. [Windows #381](https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50497615639).
- The final PR-only preservation commit `82f951f` copied main's current `assets/logo.png` into the branch before merge. SHA equality verified at merge: `assets/logo.png` = `d90d569d7a33d338c881d743e660c5141f272485`; `assets/brand/old-light.png` = `c926daee4c73f6c5ae965713e66603525b998e1b`; `assets/brand/old-dark.png` = `8932f192f821b1a431ec291387024f3f4c090db2`.
- **Inactive-window flicker fix:** cache activity follows GPUI `observe_window_activation`; active-page off-screen eviction only runs while active; background cleanup avoids forced `refresh_all_pages`. Existing hard image limits unchanged.
- **Features page:** only StopRU, Quick Comments/comment confirmation, top-bar/player button visibility, Logo/App icon. Other settings remain in their normal sections.
- **Persistent Google login:** app-owned persistent Chromium profile `signin-browser-profile`; subsequent connections open signed-in YouTube directly when the Google session remains valid. The app does not inspect the user's normal browser profile or store Google passwords; Unix profile directory mode 0700.
- **Image/memory:** 8 workers, 64 pending priority queue, 256 global image entries, 48 MiB decoded-image budget, max 64 avatars; Home overdraw 420 px; bounded warm navigation generations. User confirmed smooth Home scrolling and about 380 MB peak in stress tests (anecdotal, not a controlled benchmark).
- **Ukrainian UI:** collapsed sidebar translated, `You` = `Ви`; Features catalogue shortened; locale key counts equal (1,126).
- **Logo task:** the latest user-supplied logo assets are now preserved in main; no further logo changes unless requested.
- **Linux CI повністю ігнорувати:** не запускати, не аналізувати, не виправляти і не включати у критерії готовності.
- **Next recommended focus:** verify the final merged Windows app manually for (1) inactive-window thumbnail stability, (2) repeat Google browser sign-in using the persistent profile, and (3) shortened Features page. Then prioritize independent updater provenance verification and targeted runtime diagnostics for image-cache hit rate/queue wait, without raising RAM ceilings.
- Update HANDOFF in every future code/doc commit. PR #2 no longer needs merging; all its work is in main. Never force-push.

### Оцінка готовності глобальної RAM-оптимізації

**Загальна оцінка: основна архітектура вже значною мірою реалізована (орієнтовно 70–80% саме implementation work), але оптимізацію ще НЕ можна оголошувати завершеною.** Відсоток — інженерна оцінка обсягу реалізації, не вимір RAM і не release-readiness score.

| Напрям | Поточний стан |
|---|---|
| Home + Subscriptions | Stage 2 реалізований: compact metadata у page state, SQLite backing для повних моделей, hydration лише видимих rows, resident LRU 64, namespace isolation, TTL 3 дні, глобальний backing cap 20,000. Windows #302–#307 Build/Test успішні; #307 підтвердив compact per-channel cache migration. |
| Shared image cache | Реалізовані обмежена черга (8 workers + 64 waiting), hard LRU cap 256, cooldown failed loads, response/decode byte caps і потокова обробка GIF/WebP. Раніші Windows перевірки зафіксовані в історії нижче; не робити висновок про фактичний user-visible RAM без вимірювання. |
| Playlists | Віртуалізація, compact metadata, visible-window hydration, SQLite/remote backing із глобальним cap 20,000 та TTL 3 дні, compact player queue, compact stubs для Download all, streamed Remove watched, resident bounds для Incognito/fallback paths. Додатково WatchPage більше не дублює локальний playlist Vec; ordinary queue і tab snapshots зберігають compact stubs; автоматична Watch history має cap 40. Нові зміни після #319 очікують Windows #324. |
| Download manager | Fixed 3-worker scheduler, compact Job metadata та history cap 500 зі збереженням active jobs. Windows #319 перевірив production code scheduler і пройшов 339 тестів; пізніше `Job`/`Saved`/streaming Serde visitor і два memory tests винесені в `src/download_memory.rs`, це очікує повної перевірки #324. |
| Життєвий цикл сторінок/вкладок | Частково закрито: локальний playlist Vec не дублюється в WatchPage; queue/tab snapshots compact; automatic Watch history capped at 40. Залишився повний аудит page/entity retention після переходів, закриття вкладок, зміни акаунта та виходу з Incognito. |
| Вимірювання фактичної RAM | **Не завершене.** Немає порівнюваного before/after benchmark на однаковій Windows-машині для startup/idle, Home, Subscriptions, Watch, Shorts, великих плейлистів, тривалого scroll і закриття вкладок. Немає підтвердження, що пам’ять повертається до базового рівня після закриття сторінок. Не вигадувати цифри економії RAM. |

### Обов’язковий порядок продовження

1. Дочекатися Windows #324 (`50413011060`) для поточного code HEAD `cbc3989...`: Build in progress, Test pending. Останній зелений контрольний commit — `57401d7` / #319 (339 passed, 0 failed, 41 ignored); якщо #324 впаде, аналізувати лише Windows логи exact SHA, без збільшення recursion/stack.
2. Після зеленого Build/Test завершити аудит власників пам’яті та lifecycle: сторінки, вкладки, playback queue, download queue/history, resident LRU, SQLite snapshots, Incognito та cache fallback.
3. Переконатися, що всі великі колекції мають явні верхні межі, а тимчасові повні моделі звільняються після bulk actions і переходів.
4. Провести Windows RAM/performance measurements на однакових сценаріях до/після: startup/idle; Home; Subscriptions; Watch/player; Shorts; playlist 1k/10k+ items; довгий scroll; переключення і закриття tabs; повернення на попередні сторінки. Записувати метод, build SHA, повтори, idle settling time, process memory і пікові значення. Не називати «економією» різницю між непорівнюваними запусками.
5. Ручну перевірку UI/player/scroll може виконати тільки користувач. Записати його фактичний результат, не підміняти CI.
6. Окремо завершити Windows packaging: у `.github/workflows/windows.yml` є `workflow_dispatch` input `package=true`. Installer і portable ZIP не вважати готовими, доки реальний artifact не зібраний і не оглянутий.
7. Після кожного логічного коду/конфігураційного/doc change оновлювати HANDOFF у тому самому commit. Не зливати PR і не змінювати `main` без прямого дозволу.

### Відновлення роботи стороннім ШІ лише з GitHub

**Жодна ChatGPT Library, вкладений у чат файл або приватна пам’ять не потрібні для відновлення source work.** Репозиторій публічний; source, assets, workflow, `Cargo.toml`, `Cargo.lock`, vendored code, README, CONTRIBUTING, цей HANDOFF та `docs/UPSTREAM_SYNC.md` лежать у GitHub. Повний перелік tracked files отримується через `git ls-files`. Не покладатися на текст старого PR description чи на попередній чат.

Recovery procedure:
```sh
git clone https://github.com/NosochekShkarpetkovych/ShkarpetTube.git
cd ShkarpetTube
git fetch origin --prune
git switch --track origin/ChatGPT-RustTube
git status --short --branch
git rev-parse HEAD
git log --oneline --decorate -40
git ls-files
```

Після clone:
- Спочатку прочитати цей `HANDOFF.md`, потім `README.md` (особливо Building), `CONTRIBUTING.md`, `docs/UPSTREAM_SYNC.md`, `Cargo.toml`, `Cargo.lock` і `.github/workflows/windows.yml`.
- Перевірити live branch ref та PR #2 через GitHub перед будь-якою зміною; наведений тут SHA є checkpoint, а не заміна live verification.
- Для RAM роботи початкові точки читання: `src/api/types.rs`, `src/feed.rs`, `src/store.rs`, `src/downloads.rs`, `src/ui/image_cache.rs`, `src/ui/pages/home.rs`, `src/ui/pages/home_cache.rs`, `src/ui/pages/subscriptions.rs`, `src/ui/pages/playlist.rs`, `src/player/controller.rs`, `src/ui/pages/watch.rs`.
- Точна контрольна база: `da141fad872b403ffb2dcb750f1abc96268fbc4a`. Для read-only порівняння: `git diff da141fad872b403ffb2dcb750f1abc96268fbc4a...origin/ChatGPT-RustTube`. Не reset/rebase/cherry-pick до неї без дозволу користувача.
- Локальний Windows build/test setup і prerequisites описані у README та workflow. Орієнтир локальних команд з CONTRIBUTING/README: `cargo build --release`, `cargo test --release`; PR CI використовує `cargo test --locked`. На Windows може знадобитися `libmpv-2.dll` у `third_party/mpv/`; workflow містить власні кроки отримання build prerequisites.
- **Лише Windows Build/Test є критерієм CI. Linux CI повністю ігнорувати:** не запускати, не аналізувати, не виправляти і не змінювати Linux workflow.
- Після кожної зміни — окремий зрозумілий commit разом з оновленням HANDOFF. Не змінювати `main`, не merge PR #2, не робити release, не виконувати force push або destructive rewrite без прямого дозволу.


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
- **Live branch/code HEAD на 19.12.2026:** `cbc3989e117418df74b1755c0a17c16812567d99`; PR #2 OPEN, Draft, base `main`, not merged. Під час наступного resume обов’язково звірити branch і PR head ще раз.
- **Останній зелений Windows code commit:** `57401d7e916ef9f9100e495d50a074a755f949d8`, run #319 (`50411912181`): Build/Test SUCCESS, 339 passed, 0 failed, 41 ignored.
- **Run для поточного HEAD:** Windows #324 (`50413011060`) in progress на Build, Test pending. Старий #318 — pre-fix SHA `4f7aeba...`, а не перевірка `57401d7`; пакетування в PR workflow пропущене.
- Windows #293 (`50381686002`), #294 (`50383205788`), #295 (`50384376141`), #296 (`50385908033`), #302 (`50393652707`), #303 (`50396216633`), #304 (`50396752115`), #305 (`50397896216`), #306 (`50398313742`) і #307 (`50399605159`) — Build/Test SUCCESS. #303: 328 passed; #304: 330 passed; #307 (current HEAD `4e4c5ec`): 334 passed, 0 failed, 41 ignored. #305 validates session feedback-token hydration; #306 validates the central continuation boundary; #307 validates compact per-channel feed-cache migration.
- RAM stage 2 уже реалізований у Home і Subscriptions: compact metadata, SQLite backing, 3-day TTL, глобальний disk cap 20,000 full models, per-page resident LRU 64; UI гідратує повну модель лише для видимої картки. Home cache v5 відсікає старі v4 до читання повного списку. Windows #297/#298/#302 green; #299/#300 були test-only fixture/import failures, виправлені у #302.
- Винесення comment-owner predicate/tests у `src/comment_owner.rs` усунуло rustc `STATUS_STACK_OVERFLOW`. Ownership fail-closed: channel ID authoritative; без ID дозволений лише literal @handle-to-handle match. `recursion_limit` лишається 1024.
- Windows #291 E0502 у Features navigation виправлений і перевірений; #293 і #295 green.
- Workflow `.github/workflows/windows.yml` має `workflow_dispatch` input `package=true`. Звичайний PR CI пропускає Package/Upload Artifact. Доступні GitHub actions у цій сесії не мають workflow-dispatch операції, тому фактичний installer/portable ZIP ще не перевірений.
- **Linux CI повністю ігнорувати:** не аналізувати його результати, не запускати, не виправляти й не змінювати Linux workflow.
- Не змінювати `main`, не зливати PR і не створювати release без прямого дозволу користувача.

## Реалізовано (не переписувати без знайденого дефекту)
- StopRU: фільтрація feed paths і YouTube feedback queue; евристика за літерами може давати хибні спрацювання.
- Quick Comments: групи, коментарі, Quick Like + Comment, Watch/Shorts, edit/delete та локалізації.
- Власні коментарі: channel ID є авторитетним ідентифікатором; без ID дозволяється лише literal @handle-to-handle fallback. Display name / Google account name не використовуються як доказ ownership, щоб не відкривати редагування чужих коментарів.
- Playlist paging і UI virtualization; compact metadata для всіх записів; повні `VideoItem` лише для visible window + overscan у normal та Incognito. Local playlist починається з `playlist_item_metadata`; remote first/continuation pages зберігають compact entries навіть без persistent backing. Metadata містить `channel_avatar`, тож картки не втрачають avatar при fallback. Resident window відновлює моделі лише для видимих записів; Incognito не читає і не пише remote persistent cache. `rehydrate_all` відсутній, player queue compact. Remote backing: 20,000 rows + 3-day TTL; `Remove watched` streaming; `Download all` compact stubs.
- Home cache: freshness 45 хв, persisted max age 3 дні, continuation, incognito bypass, expired cache не показується; повторний Home/F5 примусово оновлює.
- Channel page: локалізовані subscriber/video counts, повний опис і посилання, About metadata (views/country/joined/external links), один додатковий About запит при першому завантаженні; tab switches не повторюють його. Cache schema v3, старі snapshots сумісні.
- Channel/tab first-page cache: повторне використання знімків вкладок, захист від запису застарілих даних після зміни налаштувань.
- Settings: Features catalog із групами Player, Content filters, Subscriptions, Privacy, Import/export; прямі переходи до налаштувань швидкості, captions, аудіо/background, tab playback, content filters, feed grouping, history та backup. Також independent top-bar controls, language selector, Fill Window, autoplay controls та інші fork features.
- Features catalogue використовує наявні переклади; усі додані setting/title keys перевірені у всіх 15 locale catalogs.
- Home/Subscriptions RAM stage 2: page state тримає compact metadata (`FeedVideoMetadata` / `HomeFeedEntry`), повні `VideoItem` лежать у SQLite і гідратуються лише для видимого ListState-вікна. Resident LRU — 64 моделі на сторінку; SQLite backing — namespace isolation, TTL 3 дні, global cap 20,000 rows. Legacy per-channel `feed_cache` now stores compact metadata only; full descriptions live in the shared 20k backing table. Home metadata list — до 20,000; Subscriptions aggregate/account pagination — також 20,000. Home cache v6 uses browser session history_key. Старий stage-1 cap 500 більше не зупиняє continuation. Windows #307 Build/Test green on current HEAD.
- Shared image cache: черга HTTP обмежена (8 workers + 64 waiting), hard 256-entry LRU cap із синхронним eviction, failed-load cooldown, response/decode byte caps і streaming GIF/WebP scaling.
- About: build identity (commit/ref/Actions run).
- Локалізація: статичний аудит усіх 70 Rust-модулів завершено. Усі 15 locale catalogs мають однакові 1,119 ключів; перевірено missing/empty keys, placeholder mismatch і застарілий `Stream Tube`. Manual UI verification лишається за користувачем.
- Fork-owned updater: приймає оновлення лише з `NosochekShkarpetkovych/ShkarpetTube`, ігнорує draft releases, перевіряє SHA-256. Завантаження має ліміт 2 GiB, перевірку заявленого/фактичного розміру та Content-Length; asset без коректного SHA-256 не пропонується. Часткові файли прибираються після помилок.
- Release workflow підписує артефакти GitHub build provenance; README має інструкцію ручної перевірки. **In-app updater НЕ перевіряє Sigstore provenance** — лише SHA-256.
- Брендинг ShkarpetTube у desktop UI, tray, protocol display name, userscript, docs та downloadable asset names. Збережені compatibility-sensitive ідентичності: `streamtube.exe`, `streamtube://`, Linux desktop/AppStream/package IDs, data/database paths, `STREAMTUBE_*`, portable marker та userscript identifiers.
- `docs/UPSTREAM_SYNC.md`: процедура безпечної source-only синхронізації. Android APK та unofficial macOS build позначені як upstream.

## Наступні кроки (актуальний порядок)

1. **RAM/performance follow-up — пріоритет №1.** Windows test-binary overflow уже усунуто: #319 для `57401d7` пройшов Build/Test (339 passed, 0 failed, 41 ignored) без stack/recursion workaround. Зараз підтвердити на повнішому поточному HEAD `cbc3989` за #324; далі завершити lifecycle audit і порівнювані RAM/performance measurements, які ще не виконані.
2. **Windows packaging/artifact:** workflow потребує `workflow_dispatch package=true`. Installer та portable ZIP ще не перевірені реальним artifact. Не позначати packaging як done, поки артефакти не зібрані й не оглянуті.
3. **Manual UI tests (pending-user-test):** великі плейлисти та довге гортання/RAM/queue; Home cache між вкладками й після restart, F5/incognito; channel About/links/cache; Quick Comments; player speed/subtitles/seeking/next; top bar/sidebar visibility; language selector; Features direct links. Це може виконати лише користувач; CI не замінює ручну перевірку. Користувач уже підтвердив, що кнопки edit/delete власного коментаря тепер видно; не вважати цим підтвердженим повний end-to-end тест редагування та видалення.
4. **Updater provenance — відкладено.** Залишити SHA-256 verification. Повернутися до `attestation-verify` лише після незалежного security review, плану оновлення/відкоту trust root, безпечного bounded fetch/decompression для GitHub `bundle_url` та тесту на реальному ShkarpetTube release fixture.
5. **Merge/release — тільки за прямим дозволом користувача.** PR #2 лишається Draft; не змінювати `main`, не зливати PR і не створювати реліз самостійно.
6. Перед upstream sync повторити ancestry/merge-base check; переносити лише окремі перевірені source changes, ніколи upstream release binaries.


## Останній запис
- 19.12.2026: Applied `SHORTS_COMMENTS_KEEP = 200` to the first `open_comments` response as well as subsequent pages; the initial response previously bypassed the pagination cap. The 200-item limit now applies from the first network result.
- 19.12.2026: Shorts feed residency — Shorts previously appended every reel/search continuation to `list`, and retained `WatchInfo`/votes for every Short visited. The list is capped at 300 and prunes consumed items after slide animation while retaining the previous 30 for backward swipes. Pagination now triggers when the *forward window* (`list.len() - idx`) falls to 40, not by absolute index (which is rebased to 30 after pruning); it also rechecks after slide completion. This preserves continuous feed loading while bounding the window. Full `WatchInfo` is retained only for the current and next Short; stale metadata/vote responses are discarded. Shorts comments are capped at 200 top-level items and reply state uses a 12-thread LRU with 100 replies/thread plus request generations. Windows Build/Test required; check swipe-back, autoplay, next preload, and comment panel manually.
- 19.12.2026: Bound Watch top-level comments in every mode — normal infinite-scroll pagination previously bypassed the 400-item limit used only by timed-comment discovery. `WATCH_COMMENTS_KEEP = 400` is now applied to initial pages, appended pages, timed loading and normal scroll; the final page is truncated exactly at the cap and continuation is cleared. This bounds per-WatchPage top-level comment retention without touching server-side comments. Windows Build/Test required.
- 19.12.2026: Watch reply request generation — added monotonically increasing per-request IDs so a late response cannot repopulate a collapsed/evicted thread or overwrite a newer page request after the same thread is reopened. Request IDs are removed with LRU eviction and top-level comment reload. Thread/page caps remain 20 × 100.
- 19.12.2026: Watch comment-reply memory bounds — expanded reply threads previously accumulated in an unbounded `HashMap`, and each “show more” page appended indefinitely. Added a 20-thread LRU (`VecDeque`) and a 100-reply cap per thread; late fetches for a collapsed/evicted thread are discarded. Reloading/switching the top-level comment sort clears replies from the previous ordering. This does not truncate top-level comments or edit server data. Windows Build/Test required.
- 19.12.2026: Watch Up Next memory bound — `WatchInfo.related` previously kept appending full related `VideoItem`s for every scroll continuation. WatchPage now compacts related video entries to the queue-card fields and stops continuation at `RELATED_KEEP = 500` entries. This cap applies only to recommendations/Up Next, not Home, subscriptions, or saved playlists; related playlist/channel cards remain intact. The existing playlist queue stub regression covers the preserved video-card fields. Windows Build/Test required.
- 19.12.2026: Download history serializer isolation — moved `Saved` and the streaming `BoundedSavedHistory` Serde visitor into `src/download_memory.rs` alongside the compact `Job` model and its unit tests. `downloads.rs` now imports/re-exports those types without carrying the custom generic visitor in the GPUI-heavy module. The persisted JSON shape and 500-entry streaming retention policy are unchanged; validate this structural split with Windows Test.
- 19.12.2026: Bound automatic Watch-route history — the ordinary navigation history already retained at most 40 page views, but `pending_watch_sync` added a new WatchPage each time playback advanced without applying that cap. It now uses the same `MAX_PAGE_HISTORY = 40` bound, so long continuous playback cannot accumulate unbounded old WatchPage entities. Back/forward movement remains unchanged; no numeric RAM savings are claimed without measurement.
- 19.12.2026: Compact ordinary playback queues and tab snapshots — `enqueue` now stores compact queue stubs for both newly queued videos and the current-video placeholder, while the active `Player.video` remains full. All three tab-playback snapshot paths (`remember_tab_video`, tab switch and background-player engine release) now save compact queue entries instead of cloning full `VideoItem` descriptions. Card/playback fields and session feedback tokens are preserved by the existing tested `playlist_queue_stub`; this bounds duplicate retained payloads but does not cap the number of items a user intentionally queues.
- 19.12.2026: WatchPage local-playlist retention audit — the page now retains only `(playlist_id, name)` for its header. The playlist `Vec<VideoItem>` is temporary and moved into the Player queue rather than cloned and held a second time by WatchPage. Normal mode still builds compact metadata models; Incognito still loads full local playlist models and keeps its existing all-resident playback behaviour. This removes a duplicate in-memory owner, but no numeric RAM saving is claimed without a measured Windows comparison.
- 19.12.2026: Windows test-binary stack-overflow resolution and follow-up isolation — #318 (`50411133035`, SHA `4f7aeba...`) was pre-fix and failed Test with `STATUS_STACK_OVERFLOW`. #319 (`50411912181`, SHA `57401d7e916ef9f9100e495d50a074a755f949d8`) included explicit imports in `download_memory_tests` instead of `use super::*` and passed Windows Build + Test: 339 passed, 0 failed, 41 ignored. This confirms the import-scope change fixed the compiler overflow without altering `recursion_limit=1024`, stack size or `RUST_MIN_STACK`. Subsequent source commits then extracted Job/Saved/history logic and tests into sibling `src/download_memory.rs`; those later changes are not covered by #319 and are being checked by Windows #324 for SHA `cbc3989...`.
- 19.12.2026: Incognito playlist resident-window bound + Windows #314 compile repairs — local playlists now start from compact `playlist_item_metadata` in every mode; remote first/continuation pages always use evicted entries; visible/overscan rows are the only ones hydrated. Incognito does not read/write remote persistent cache. `channel_avatar` is included in compact playlist metadata so fallback rows preserve appearance. Added regressions for evicted fallback metadata and metadata-only rows. Fixed #314 E0282 by annotating the queue as `Vec<VideoItem>` and E0631/E0599 by moving WatchInfo playlist items with `mem::take(...).into_iter()` into the consuming queue-stub mapper. Windows Build/Test pending.
- 19.12.2026: Compact playlist playback queues across all modes — `PlaylistPage::play` always builds a compact queue and removes `rehydrate_all`; continuation pages are converted to stubs even when backing persistence fails. `playlist_queue_stub` consumes by value and moves only ID/card/playback fields. Windows #314 Build FAILED before Test due E0282/E0631/E0599 at playlist and WatchInfo callsites; this commit fixes them. #314 test was skipped.

- 19.12.2026: Playlist remote-cache cap and streamed Remove watched — `playlist_remote_items` global cap 20,000 across accounts/playlists plus 3-day TTL; expired/future and oldest rows pruned on write and DB startup. SQLite regressions cover global ordering and expiry. `Remove watched` appends continuation pages immediately and reuses one ID vector plus HashSet for remote/local deletion. Windows #313 Build SUCCESS, Test FAILED with `STATUS_STACK_OVERFLOW` during test-binary link; #312 has the same linker stack failure. No stack/recursion-limit changes.
- 19.12.2026: Playlist remote-cache cap and streamed Remove watched — staged (not yet committed): global 20,000-row limit across accounts/playlists, three-day TTL/future timestamp cleanup at write and database startup, SQLite tests for keeping newest rows; `Remove watched` appends each continuation page as it arrives and reuses a single ID vector + HashSet for remote/local removal. Commit only after Windows #312 Build/Test result; expected next run #313.
- 19.12.2026: Windows #312 (`50405346395`) test compiler reduction — removed an extra test-only bulk serde_json serialization/deserialization instantiation; Build has remained `in_progress`, Test `pending`, no update since 22:52:22 UTC. Inconclusive/stalled, not a pass. The next cumulative Windows run is #313.
- 19.12.2026: Windows #311 (`50404201192`) — Build SUCCESS; Test FAILED during compilation of `streamtube` test binary: rustc test thread overflowed its stack (`STATUS_STACK_OVERFLOW`), so test functions did not execute. No `recursion_limit` or stack-size increase. Next commit removes a redundant test-only serde_json serialization/deserialization instantiation to isolate the compiler-stack issue.
- 19.12.2026: Bounded download scheduler and compact history — initial Windows #310 (`50403516830`) Build FAILED with E0502 (mutable `cx` borrow held across `cx.spawn`) and E0507 (moving `path` out of an `Fn` callback); Test skipped. The subsequent compile repair scopes the global borrow before spawn and clones only the output path string inside the update callback. A new Windows run is required. The corrected code compiled in #311.
- 19.12.2026: Playlist bulk-download RAM slice — кнопка Download all формує lightweight `VideoItem` stubs із card metadata через `PlaylistVideoEntry::fallback_video()` замість `rehydrate_all()`. Це уникає масового відновлення повних моделей/описів із SQLite перед передачею списку до download manager. Уточнення до старого запису: поточний `src/downloads.rs` уже використовує спільний пул із `MAX_DOWNLOAD_WORKERS = 3` worker threads і `VecDeque<DownloadTask>`; окремий потік на кожне відео НЕ створюється. Job і компактний task створюються для кожного явного запиту. Черга очікування наразі не має count cap, щоб мовчки не відкидати запитані користувачем завантаження; майбутній захист від дуже великих черг має бути через durable disk spool/backpressure із явним повідомленням, а не втратою завдань. Windows Build/Test pending.
- 19.12.2026: Windows #305, #306 і #307 перевірені: усі Build/Test SUCCESS. #307 на current HEAD `4e4c5ec75d50d7137f923349300d85ae655c66dc`: 334 passed, 0 failed, 41 ignored. #305 перевіряє session feedback-token hydration; #306 — спільну continuation boundary; #307 — compact per-channel feed cache migration. Package/Artifact кроки у звичайному PR workflow skipped, це не перевірка пакування.
- 18.12.2026: Compact per-channel feed cache migration — `feed_cache` now stores only `FeedVideoMetadata` instead of a duplicate Vec<VideoItem>; full descriptions/details are written to the shared namespace-scoped `feed_video_items` table with its global 20,000-row/3-day bounds. Legacy full-model JSON remains readable as metadata; full callers hydrate from the global table and fall back to card metadata if a row was pruned. Incognito skips feed-cache reads/writes. Added tests for compact serialization, full-model restoration and fallback behavior. Windows #307 Build/Test SUCCESS.
- 18.12.2026: Centralized the Subscriptions account-feed continuation boundary. Loading a cached snapshot, persisting it, receiving initial data and appending an older page all use the same helper; continuation is always disabled at 20,000 metadata rows, including after restart. Added exact below/at/above-cap regression coverage. Windows Build/Test required.
- 18.12.2026: Subscription row hydration now reattaches the live metadata feedback token after restoring a full VideoItem from SQLite. The token remains Serde-skipped and memory-only; LRU rebinding also clears tokens when the current metadata has none, preventing reuse across sessions. Added regression coverage and clarified the bounded aggregate feed comment. Windows Build/Test required.
- 18.12.2026: Subscriptions metadata hard bound — compact feed metadata now has a global 20,000-row cap for local aggregation and signed-in account pagination. The aggregate prunes intermediate growth at 40,000 rows, retains the newest unique entries, disables continuation at the cap, and persists only bounded snapshots. Bumped account-feed cache v3→v4 so older unbounded metadata snapshots are rejected from the small header before parsing their Vec. Added bound/newest-first tests. Windows Build/Test required.
- 18.12.2026: Home browser-cache privacy fix — replace the non-cryptographic FNV hash of stored Google account name with the already persisted random browser-session history key. This avoids dictionary-reversible account-derived cache namespaces and prevents two accounts with the same display name from sharing Home backing data. Bump Home cache schema v5→v6 and reject the previous identity namespace before deserializing metadata. Windows Build/Test required.
- 18.12.2026: LRU fixture ownership fix — clone the test video ID when constructing the VideoItem passed to FeedVideoResidentCache::remember, avoiding E0505 while the same ID is borrowed as the LRU key. The previous Arc import fix is retained. Windows Build/Test required.
- 18.12.2026: RAM stage 2 Home migration — Home state/cache now stores `HomeFeedEntry` metadata for video cards while preserving Channel and Playlist cards. Full VideoItems from initial and continuation pages are persisted in an identity/locale/chip-scoped SQLite namespace and restored only from the visible virtualized row through the 64-entry LRU. Home cache v5 uses a hashed browser identity, TV account key, region/language and chip namespace; Incognito bypasses disk and clears resident models. Continuation is no longer stopped at 500; metadata is bounded at 20,000. Session feedback tokens are reattached from live metadata after hydration. Windows Build/Test required.
- 18.12.2026: LRU regression-test compile fix — explicitly import `std::sync::Arc` inside the `feed_video_cache_tests` module; Windows #299 validates the prior test commit, next Windows run validates this import-only correction.
- 18.12.2026: RAM stage 2 safeguards — added a regression test proving the 64-model LRU stays bounded and promotes recently used entries; added a parser test proving legacy per-channel full-model JSON can be read as compact metadata without retaining long descriptions. Updated the account-cache migration comment to v3. Windows Build/Test required.
- 18.12.2026: RAM stage 2 Subscriptions migration — FeedPage snapshots now hold `FeedVideoMetadata` instead of full `VideoItem`; per-channel and account full models are backed by SQLite namespaces, and a 64-entry resident LRU hydrates visible card rows. Local feed aggregation reads compact metadata directly from the existing per-channel JSON; account cache v3 stores metadata and continues beyond the 500 full-model stage-1 cap. Home remains stage-1 capped pending its separate migration. Windows Build/Test required.
- 18.12.2026: RAM stage 2 foundation — added compact `FeedVideoMetadata` (omits long description snippets; session feedback tokens remain memory-only), SQLite full-model backing table with account/channel namespace isolation, 3-day TTL, global 20,000-row cap, and a 64-entry per-page resident LRU. Added tests for metadata reduction, backing round-trip, namespace isolation, expiry and global pruning. UI is not switched yet; next step converts Subscriptions snapshots/rendering and bulk actions to metadata + visible-window hydration. Validate Windows Build/Test.
- 18.12.2026: Windows #295 (`50384376141`, code HEAD `3d4d2bf`) — Build SUCCESS, Test SUCCESS: 318 passed, 0 failed, 41 ignored. Перевірено grouped Features links і попередні comment-owner/RAM-stage-1 зміни.
- 18.12.2026: Windows #294 (`50383205788`, `f3f8388`) — Build SUCCESS, Test SUCCESS: 318 passed, 0 failed, 41 ignored. Підтверджено fail-closed comment ownership fallback.
- 18.12.2026: Windows #293 (`50381686002`, `8ab0c6b`) — Build SUCCESS, Test SUCCESS: 316 passed, 0 failed, 41 ignored. Підтверджено E0502 fix і RAM feed stage 1.
- 18.12.2026: Features catalogue expansion 2 — added grouped direct links for speed defaults/persistence, audio/background playback, independent tabs, caption defaults/language/size, content filters, subscription feed inclusion/grouping, watch/search history and full backup export. All setting keys and group headings were checked in all 15 locale catalogs. Windows #294 validates the previous conservative comment-owner fix; this Features expansion needs its own Windows Build/Test.
- 18.12.2026: Ownership safety hardening — comment ownership now requires exact channel ID when present; without ID, fallback accepts only a literal `@handle` matching the active channel handle. It no longer compares a display name or Google account name to a handle. Added tests for ID precedence, literal handle matching, separator boundaries and fail-closed empty/display-name cases. Windows #293 is still validating the prior Features/RAM commit; this ownership change needs its own Windows Build/Test.
- 18.12.2026: RAM feed safety-bound stage 1 — Home and Subscriptions previously retained every loaded VideoItem despite row virtualization, while the local aggregate cache accumulated each followed channel's full cache. Added aggregate limit 500 full models per Home/Subscriptions feed and 120 per channel cache. Limits apply on cache read/write, initial response, paging, and aggregate local feed; the newest entries are retained and continuation stops at 500. Home cache version bumped to 4 and account Subscriptions snapshot to v2; small headers reject old unbounded versions before deserializing the item Vec. This is an interim RAM safeguard: users can currently reach only the newest 500; next step must implement SQLite-backed compact metadata + on-demand visible-window hydration, following Playlist, so older videos remain scrollable. #290 and #291 are still validating their independent previous commits; this feed cap receives its own Windows Build/Test.
- 18.12.2026: Features catalogue expansion — added direct links to Logo, YouTube watch history, App language (Russian UI language unavailable), Always show tab bar, all 8 independent topbar controls, player/related autoplay buttons. Playback speed is marked Built in; About opens build identity. Rows are built in short sequential statements. All keys already exist in all 15 locales. No per-item sidebar visibility settings exist in code. Windows #291 initially failed Build with E0502 because a helper closure captured `cx` immutably while the setting link needed a mutable borrow. Fix: capture `pal(cx).text2` before creating the closure, so it no longer captures `cx`; rerun Windows.
- 18.12.2026: Windows #289 result — Build SUCCESS; Test binary successfully compiled and ran 312 tests (311 passed, 1 failed). No `STATUS_STACK_OVERFLOW`. The only failure was `comment_owner::tests::legacy_account_identity_falls_back_to_normalized_handle_or_name`: the display name `My public channel` did not match the handle `@My-Public-Channel` because normalization retained spaces and hyphens. Normalize by removing all non-alphanumeric separators after stripping `@`, then re-run Windows Build/Test.
- 18.12.2026: Windows #288 diagnosis — Build SUCCESS, Test FAILURE з тим самим rustc `STATUS_STACK_OVERFLOW` під час компіляції test harness. Checkout спочатку мав короткий connection reset, retry успішний; не є причиною падіння. Raw JSON fixture fix не усунув stack overflow. Винести comment ownership helper/tests із великого `watch.rs` у root `src/comment_owner.rs`, застосувати явні imports замість `use super::*`; у `web.rs` теж залишити лише конкретні imports. Не змінювати `recursion_limit=1024`.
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

## Історична контрольна точка (18.12.2026; НЕ поточний HEAD)
- PR #2 open Draft, base `main`, not merged. Code HEAD before compact per-channel feed-cache migration: `ea7da4fe16b5c78445c249f80aaf1aebeb7b96de`.
- Windows #302 (`50393652707`) Build/Test SUCCESS: 328 passed. #303 (`50396216633`) Build/Test SUCCESS: 328 passed, 0 failed, 41 ignored. #304 (`50396752115`) Build/Test SUCCESS: 330 passed, 0 failed, 41 ignored. #305 (`50397896216`) tests session feedback-token hydration; #306 (`50398313742`) tests continuation boundary; both were still in progress at last check.
- RAM stage 2: Home + Subscriptions keep compact metadata in UI state; full VideoItems in SQLite; visible rows hydrate through per-page LRU64. Full-model DB TTL 3 days/global cap 20k; metadata cap 20k. Legacy per-channel `feed_cache` now stores compact metadata only; full models live in the shared 20k backing table. Legacy full JSON remains readable as metadata and falls back when backing rows are evicted.
- Home cache v6 uses persisted random browser-session key; account Subscriptions cache v4; continuation consistently stops at 20k even when restoring a cached account snapshot.
- Session-only feedback tokens are rebound from live Subscriptions metadata after SQLite restore and cleared when absent; Serde skips them.
- Comment ownership fail-closed; Features catalog grouped/localized; recursion_limit=1024.
- Windows packaging/installer/ZIP and manual UI/peak-RAM tests pending. Do not merge PR or modify main. Ignore Linux CI completely.
- Update HANDOFF in the same commit after each code/config/docs change.

- 18.12.2026: RAM follow-up — кеш зображень тепер синхронно витісняє найдавніший LRU-запис перед новою вставкою, тому кількість записів фізично не може перевищити 256 під час швидкого гортання. Додано regression-тест пріоритету старих сторінок і найстарішого запису поточної сторінки. Windows Build/Test для цього коміту очікуються окремо.

- 18.12.2026: Image decode peak-memory hardening — `src/api/http.rs` додає limited-response reader із жорстким byte cap (8 MiB для зображень, включно з chunked-відповідями); `src/ui/image_cache.rs` перевіряє розміри до повного decode, задає decoder allocation limits та обробляє GIF/WebP двома проходами: перший рахує до 150 кадрів без збереження, другий масштабує кожен кадр одразу. Це прибирає накопичення до 150 повнорозмірних кадрів у RAM. Додано regression-тести для byte cap, обмеження кадрів і streaming scaling. Windows Build/Test pending; одночасно триває перевірка image-cache hard-cap коміту (#281).

- 19.12.2026: **HANDOFF recovery/optimization checkpoint refresh (docs-only).** Зафіксовано `da141fad872b403ffb2dcb750f1abc96268fbc4a` як останню повністю зелену Windows Build/Test контрольну точку перед глобальним RAM stage 1 (Windows #290, run `50379865101`, Build/Test SUCCESS); уточнено, що пізніша деталізація Features catalog була додана окремими commits і не входить повністю до цього pre-RAM SHA. Записано перший RAM commit `c9d225c...`, live HEAD `2348e17d70c904fda968dd8f2db84b3658284868`, PR #2 Draft state і поточний Windows run `50407202539` (Build success, Test rustc stack overflow до запуску тестів). Додано оцінку готовності RAM робіт, залишкові задачі та процедуру відновлення стороннім ШІ лише через public GitHub clone. Code unchanged; no branch/PR/main ref changes.

- 19.12.2026: Follow-up docs-only consistency note — this handoff refresh itself advances the branch/PR head while the last verified source-code snapshot remains `2348e17d70c904fda968dd8f2db84b3658284868`. Always resolve the actual branch/PR head live; do not use an older documentation commit SHA as a source-code baseline.


## Синхронізація Windows CI (19.12.2026)

Цей запис уточнює застарілі статуси вище. Windows #324 (run 50413011060, SHA cbc3989e117418df74b1755c0a17c16812567d99) завершився SUCCESS; у журналі тестів 339 passed, 0 failed, 41 ignored. Windows #332 (run 50415249333) для code/branch HEAD 2aa2ce7a843914d007a843c502042c192a086775 завершився Build SUCCESS і Test SUCCESS. Package, upload artifact і перевірка libmpv пропущені, не перевірені. PR #2 OPEN Draft, main не змінювався цією синхронізацією. Наступний крок: перевірити актуальний HEAD і продовжити аудит життєвого циклу та вимірювання RAM за планом вище. Ця зміна лише документаційна; новий HEAD потребує власної перевірки Windows CI. Linux CI ігнорувати.

- 19.12.2026: RAM lifecycle follow-up: bounded session-only tab title cache in `src/ui/app.rs` to 512 entries with FIFO eviction, replacing the unbounded global map. Existing IDs update in place; missing titles use existing fallback. Added isolated regression test for capacity, eviction and invalid input. This is a count bound, not a measured RAM saving. Windows Build/Test pending for this commit; no Linux CI. Continue audit of tab/page retention and measure peak RAM on Windows.


## RAM lifecycle follow-up (19.12.2026)

- Fixed tab-switch ownership in `src/ui/app.rs`: switching to a background tab now moves its cached page, Back history, Forward history, and playback snapshot into the active `AppView` using `Option::take` / `mem::take`, instead of cloning the entire `Tab`.
- Removed the now-unneeded `Clone` implementation from `Tab` so future code cannot accidentally duplicate all retained navigation handles.
- This prevents the inactive-tab copy from keeping pages alive after the active tab prunes them from Back/Forward history. The configured 40-entry combined history limit and navigation behavior are unchanged. This is a lifecycle/ownership correction; RAM savings are not yet measured.
- Windows #335 (run `50459850523`, HEAD `8020dc529fb6085b98d4741fadbc4985cac976ff`) Build and Test SUCCESS. Packaging and libmpv validation were skipped. The new lifecycle change requires its own Windows Build/Test. Linux CI remains explicitly excluded.


- 19.12.2026: Windows #336 (run `50465981143`, commit `acaa89ba3ae9ef26b00e25f4c11a15cf23a2aee8`) Build and Test SUCCESS. Package, libmpv and artifact upload steps were skipped; do not claim packaging validation from this run.
- 19.12.2026: Bounded navigation page residency: tab Back/Forward histories now keep all route entries (up to the existing 40-entry history limit) but retain full `AnyView` page handles only for the three nearest entries in each direction. Older entries keep their `Route` and rebuild the page when revisited, using the existing page/feed/data caches. Added regression tests for recent-page retention, zero cache budget and route preservation. This is a count-based lifecycle bound, not a measured RAM saving. Validate with Windows Build/Test; Linux CI remains excluded.
 

- 19.12.2026: Navigation page-cache audit follow-up — applied the same three-page resident-view cap to the automatic watch-next route synchronization path in `AppView::render`. This closes the last unbounded-by-cache-limit history insertion found in `src/ui/app.rs`; all history/forward pushes now trim cached `AnyView` handles while preserving route entries. The previous Windows #337 run targets the parent commit and is not validation of this follow-up; run fresh Windows Build/Test. Linux remains excluded.


- 19.12.2026: Downloads-page RAM/UI pass — replaced per-render cloning of the full `Vec<Job>` with compact display-only row snapshots (no cancellation-token clone), and switched the job list to `ListState` virtualization with fixed-height rows. The completed history cap remains 500; all queued/running jobs remain visible and cancellable. This reduces UI allocations and retained row elements for large queues without dropping requested downloads. Validate with Windows Build/Test; Linux CI remains excluded.


## Користувацький базовий орієнтир RAM (до глобальної оптимізації)

Це оцінки користувача з попереднього використання, а не лабораторний benchmark; тип лічильника Windows (Working Set / Private Bytes), точний сценарій і метод зняття показників не зафіксовані. Використовувати лише як орієнтир для майбутнього порівнюваного тесту:

- Перший запуск: приблизно **50 МБ**.
- Гортання та перемикання сторінок: приблизно **100 МБ**.
- Перегляд відео: приблизно **150–200 МБ**.
- Часті пікові стрибки під час відео: приблизно **300–400 МБ**.

Не подавати ці оцінки як точні вимірювання або як підтверджену економію після змін. Для before/after треба однаковий Windows-лічильник, машина, збірка-сценарій і час стабілізації.

- 19.12.2026: Windows #337 (run 50467329673, commit 0cad0989abaecbb754f1d42a46b9cbbbfe855965) Build FAILED before Test: pending_watch_sync still pushed AnyView directly after the history type changed to Option<AnyView>. Corrected immediately in bb0545bb0292c5433759696203ebc9232543586c by wrapping it in Some and applying the history-page trim. Windows #338 (run `50467396921`, SHA `bb0545bb0292c5433759696203ebc9232543586c`) Build and Test SUCCESS; Package/libmpv/artifact steps skipped. Do not count #337 as current-HEAD validation.
- 19.12.2026: Background-tab lifecycle bound — when a tab is parked, keep its current page handle for fast tab restoration but release every cached page handle in its Back/Forward histories. Route entries remain intact and older pages rebuild on navigation. This prevents up to six historical page entities per each of 11 inactive tabs from accumulating alongside the active tab's own bounded history. Windows Build/Test required for this change; Linux remains excluded.


- 19.12.2026: Windows #339 (run 50467641213, commit 2ef7850ba56ed7d956c50de22eae6ad06b9cdba1) Build FAILED before Test: downloads-row helper declared the thumbnail corner radius as Pixels while the existing rem-based helper returns Rems. Corrected the helper parameter type in the next commit; the virtualized list logic itself was not implicated. New Windows Build/Test required.


- 19.12.2026: Player previous-history compaction — `played_before` now stores only video ID strings instead of up to 50 full `VideoItem` models. The only consumer used the stored ID to reopen the Watch route, so descriptions, thumbnails and other model fields were not needed. Previous/Next queue logic and the 50-entry retention order remain unchanged. Added tests for the limit and duplicate promotion. This reduces retained data, but no numeric RAM saving is claimed without Windows measurement.


- 19.12.2026: Windows #340 (run 50467895031, SHA fba87364803adb08fd2ac2cd9481e0f8ac81f05c) Build FAILED before Test with the same `Pixels` versus `Rems` mismatch in `DownloadsPage::render_download_row` as #339. The fix is in `7e50f9f`; #341 validates that fix, while later HEADs must be checked by their own Windows run.


## Windows RAM measurement helper

- Added `scripts/measure-memory.ps1`. It samples the selected process once per second by default and writes timestamped CSV rows with Working Set and Private Bytes (plus the process lifetime peak Working Set).
- Find the app PID with `Get-Process streamtube | Select-Object Id, ProcessName`.
- Example: `.scripts\measure-memory.ps1 -ProcessId 12345 -Scenario "large-playlist-scroll" -Seconds 180`.
- Run separate captures for startup/idle, Home, Subscriptions, Watch/video, Shorts, large playlist scrolling, tab switching/closing and post-close settling. Use the same Windows machine/build/counter and similar settling periods for before/after. The CSV supports min/average/max comparison.
- The helper does not run the UI scenario or measure GPU memory; the user performs the scenario while sampling. Do not infer measured savings from the historical user-provided baseline estimates alone.


- 19.12.2026: RAM measurement helper static review — fixed its console wording so it no longer advises Ctrl+C (which could interrupt before CSV export). The helper is committed, but has not yet been executed under Windows PowerShell in this session; first user smoke test should use a 5-second capture before collecting scenario data.


- 19.12.2026: Windows CI now includes a PowerShell Parser syntax check for `scripts/measure-memory.ps1` before Rust Build/Test. This validates script grammar on the Windows runner; it does not execute a real process capture or replace the user's manual RAM scenarios.


- 19.12.2026: Search-page memory bound — Search results are compacted on arrival (video descriptions and channel descriptions capped at 400 characters; unused Channel About links/facts dropped from search-row data) and the page retains at most 5,000 unique results across all continuation pages. Once the cap is reached, continuation stops and a localized footer explains why. Existing result order, card metadata, session feedback tokens and virtualized scrolling are preserved. Added tests for the result cap and text compaction; added the new message to all 15 locale catalogs and a Ukrainian regression assertion. This is a deliberate per-tab result cap, not a measured RAM saving.


- 19.12.2026: Branding refresh — the existing Classic/old horizontal lockup now uses the standard YouTube red play-button mark in both `assets/brand/old-dark.png` and `assets/brand/old-light.png`, retaining the `ShkarpetTube` wordmark with white/ dark text for the matching app theme. `assets/logo.png` is now the same YouTube play mark for the README header; the `ShkarpetTube` H1 remains directly below it. `Settings::default().logo` now selects `old` (Classic) for fresh settings, with a regression assertion. An explicitly saved logo preference is intentionally preserved on upgrade; this does not force-overwrite users' existing choices. Windows CI required on this HEAD; Linux CI remains excluded.


- 19.12.2026: Channel-page memory bound and continuation lifecycle hardening — channel tabs and channel-search results now retain at most 5,000 unique items per active result set; video/channel descriptions retained by those rows are capped at 400 Unicode characters, and redundant Channel About links/facts are discarded because the full About panel is fetched separately. Continuations stop at the cap; the existing translated result-limit notice is shown at the boundary. Switching tabs/search/sort invalidates outstanding continuation responses, so late responses cannot append old-tab items into a new result set; duplicate continuation items are ignored and repeated tokens stop pagination. Added regression tests for the item cap/deduplication and Unicode-safe text compaction. This is a deterministic per-result-set memory ceiling, not a measured RAM saving. Windows Build/Test required for this commit; the previous Windows #347 targets the branding parent commit and is not validation of this change. Linux CI remains excluded.


- 19.12.2026: Channel paging follow-up — applied the same 5,000-item cap and description compaction to the Latest/Popular/Oldest sort path, and reset the in-flight loading flag when changing sort so the new result set can continue normally. The limit indicator now reflects the retained raw result count, even when content filters hide some cards. This is a correctness follow-up to the channel bound; validate this exact commit with Windows Build/Test. Linux CI remains excluded.


- 19.12.2026: Channel continuation ownership compile-safety follow-up — preserve the requested continuation token separately from the moved network-request token so the stale/repeated-token guard can compare it after the request completes. Windows Build/Test must validate this exact revision; Linux CI remains excluded.


- 19.12.2026: Channel load-more trigger integration — aligned ChannelPage::load_more with the shared maybe_load_more helper, which sets the loading flag before invoking the callback. The page no longer rejects its own deferred request or redundantly sets that flag; it still clears it on completion and when no continuation exists. This prevents a pagination deadlock. Windows Build/Test must validate the final combined channel changes; Linux CI remains excluded.


- 19.12.2026: Persistent channel-cache bound — live channel pages may retain up to 5,000 unique items, but a persisted snapshot now stores at most 120 items; if a larger result set is snapshotted, its continuation is dropped because the original continuation points past the full page and would skip rows after truncation. Channel cache keys are globally bounded to the 40 most recently written entries across all versions of the channel-cache namespace. Replacing an entry refreshes recency; unrelated KV settings are untouched. Cache schema version bumped to 4. Added SQLite regression coverage for recency, prefix isolation, and value replacement, plus snapshot-size coverage. This is a deterministic storage/cache bound, not a measured RAM saving. Windows Build/Test required on this exact commit; Linux CI remains excluded.


- 19.12.2026: Persistent channel-cache helper cleanup — extracted one shared bounded-snapshot helper used by both save and load paths, with a regression test for both truncated and complete pages. Kept the KV write guard explicit while holding the SQLite connection lock. This follow-up is part of the persistent channel-cache bound; validate the combined exact HEAD with Windows Build/Test. Linux remains excluded.


- 19.12.2026: HANDOFF live-state refresh — updated the authoritative current HEAD to `d032dff5b5fe61006c9a073d4ecdce0ab3cb10f7`, distinguished the last green Windows #352 from in-progress #353 on its parent commit, recorded the persistent channel cache limits, and clarified that the current HEAD still requires its own Windows Build/Test run. Linux remains excluded.


- 19.12.2026: Background tab page retention bound — inactive tabs now retain at most the 3 most recently active page entities. Older background tabs keep their route and compact playback snapshot, but release the page entity and rebuild it when selected. The active page is never evicted; tab count remains capped at 12; Back/Forward route history and its existing three-page cache budget are unchanged. Tab recency is updated for shared-player and independent-player modes. Added a deterministic MRU eviction regression test. This is a bounded page-entity retention policy, not a measured RAM saving; verify watch/player restore and tab switching in manual UI tests. Windows Build/Test required; Linux CI remains excluded.


- 19.12.2026: HANDOFF live-state refresh — recorded the background-tab page entity budget (3 inactive MRU pages), the exact code HEAD `9c2dfae54a62792b3347087e914983ba66acb6e1`, and the in-progress Windows #356 validation. Manual restoration checks for evicted Watch/Shorts/Playlist pages and RAM measurements remain outstanding. Linux stays excluded.


- 19.12.2026: Account/session cache invalidation — on Google account switch, sign-in, sign-out, and browser-session disconnect, all inactive tab page entities and cached Back/Forward page entities are released. Route entries remain, so returning to a background tab/history entry rebuilds it under the currently active identity instead of retaining the previous account's personalized page models. The active Watch page/player is not forcibly rebuilt or stopped; current feed pages still use the existing reload path. Incognito already clears all tab/history page entities and remains unchanged. Windows Build/Test and manual account-switch/tab-return checks required; Linux remains excluded.


- 19.12.2026: Windows #353 (run `50472336210`, SHA `2ff6a4431fab7f0f4c4dea68fd87d0ae77b14cb2`) and #354 (run `50472381776`, SHA `d032dff5b5fe61006c9a073d4ecdce0ab3cb10f7`) both failed at Build with E0382 in `ChannelPage::load_more`: `tok` was moved into the blocking request closure and then borrowed by the repeated-continuation guard. The prior attempted follow-up did not actually reach the branch source. This commit fixes the exact source by cloning `requested_token` before moving `tok`; it also removes the redundant `loading_more` early-return/set because the shared `maybe_load_more` helper sets that flag before invoking the callback. The no-token path clears the flag. Re-run Windows Build/Test on the exact fixed HEAD; do not treat #353/#354 as green. Linux remains excluded.


- 19.12.2026: HANDOFF live-state refresh — current HEAD is `c6c7e9f382e0716c38495bc8bf574f03b43dae2a`; documented the E0382 failure across #353/#354/#356, the exact token-ownership fix, and that older in-progress runs do not validate this HEAD. Recorded the three-page inactive-tab cap and account/session cache invalidation. Await fresh Windows Build/Test for this exact SHA. Linux remains excluded.


- 19.12.2026: HANDOFF branch/code SHA clarification — the PR branch HEAD `0710ee2e3aa8ee52d7b8598a350c296115ad2809` is a documentation-only commit on top of code HEAD `c6c7e9f382e0716c38495bc8bf574f03b43dae2a`. Windows #359 validates the code commit; it is in progress and Build has not started at the last check. Do not confuse the code SHA with the latest PR branch SHA.


- 19.12.2026: Visible-image priority queue + Windows test fixture repair — replaced FIFO image admission with a bounded 64-job priority queue; each request's priority is refreshed when GPUI asks to draw it again, workers select the most recently requested image first, and a new high-priority visible image may displace a lower-priority waiting request. Displaced/full requests retry after 50 ms as transient queue pressure rather than entering the 10-second failed-image cooldown. Active network/decode work is not interrupted. The existing 8 workers, 256-entry image cache, 48 MiB decoded-image budget, response/decode caps and true-failure cooldown remain unchanged. Added tests for recency promotion, queue displacement and transient failure classification. Corrected the bounded-KV test fixture: unrelated settings are seeded directly instead of being passed to the prefix-restricted helper. Windows #359 had Build SUCCESS but Test FAILED (350 passed, 1 failed, 41 ignored); this combined change requires fresh Windows Build/Test. User rapid-jump UI stress test is still pending; no measured latency or RAM claim is made. Linux CI remains excluded.


- 19.12.2026: Windows #362 green for image-priority implementation `01242a277a669957a1bb6da62ef36154e617dd7a`: Build SUCCESS; Test SUCCESS (354 passed, 0 failed, 41 ignored). Package/artifact steps were skipped. #359/#360/#361 each had Build SUCCESS/Test FAILED on the same erroneous KV test fixture; the unrelated settings row is now inserted directly in the test while production prefix validation remains strict.
- 19.12.2026: HANDOFF live-state refresh — records the verified image priority queue behavior, unchanged RAM ceilings (8 workers, 64 waiting, 256 entries, 48 MiB decoded budget), exact Windows #362 results, and the remaining manual rapid-jump UI/RAM retest. This documentation-only commit does not change code; query the live branch ref for its resulting SHA. Linux CI remains excluded.


- 19.12.2026: Home image prefetch + warm avatar cache — Home ListState now uses 420 px leading/trailing overdraw instead of 0 to request images before rows enter the viewport. The global image cache now identifies YouTube avatar URLs on exact `yt3.ggpht.com` / `yt3.googleusercontent.com` hosts, retains up to 64 recent avatar entries, and evicts normal thumbnails first. Total cache remains 256 entries / 48 MiB; 8 workers / 64 waiting requests unchanged. Added tests for host matching and avatar-aware LRU behavior. Requires fresh Windows Build/Test and user scroll/back-navigation validation. Logo work intentionally paused per user request. Linux CI remains excluded.


- 19.12.2026: Cross-page image retention — retain current + two recent navigation generations during ordinary cache trimming; off-screen cleanup only targets active-page offscreen entries plus generations older than the warm window. Existing hard limits remain 48 MiB / 256 entries; LRU still removes oldest generations first under hard pressure. Added generation-window regression test. Collapsed sidebar now localizes labels through `t(label)`; Ukrainian `You` key is explicitly `Ви`. Windows #371 was green for the parent SHA and included Build/Test/Package/artifact upload; current code #372 is still pending. Linux CI remains excluded.


- 19.12.2026: Inactive-window image stability — new `WINDOW_ACTIVE` state is driven by GPUI activation observer. Current-generation offscreen entries are not evicted while inactive and background trim avoids `refresh_all_pages`; pages older than the warm cache window remain eligible for cleanup. Added eligibility regression tests.
- 19.12.2026: Features overview reduced to StopRU, Quick Comments, top-bar button visibility, player button visibility, and logo/app icon; removed the unrelated feature catalogue groups from that overview.
- 19.12.2026: Browser sign-in now reuses a dedicated persistent app-owned Chromium profile at `signin-browser-profile`. Existing YouTube sessions open directly to YouTube instead of the Google login form; only current-channel confirmation (or account/channel switching in the YouTube UI) is normally needed. The app does not save Google passwords or inspect the user's default browser profile. Unix profile directory mode 0700; Windows browser cookie encryption remains OS-protected. Added stable-path/start-URL tests and updated Ukrainian copy.
- This combined change requires fresh Windows Build/Test. Linux CI remains explicitly excluded.


- 19.12.2026: Windows #375 exact result — Build passed, Test failed only because the Ukrainian catalog had 1,130 keys vs 1,126 in the Russian reference. Corrective patch reuses already-existing catalog keys in the Features UI and restores the stable login-description source key; Ukrainian text is updated as the value for that key. The i18n test remains strict and catalog key count is asserted at 1,126 during preparation. Fresh Windows Build/Test required before authorized PR #2 merge.


- 19.12.2026: Validation complete for the final code SHA `8cc55b27ef06379e84ee082a38bda09a1f2d4514`: Windows #377 Build/Test SUCCESS, 358 passed, 0 failed, 41 ignored. Package/artifact steps skipped. The prior #375 i18n mismatch is corrected without weakening tests; all catalogs have equal key counts. PR #2 was moved from Draft to Ready for Review after the explicit user authorization to merge. This docs-only update records exact green SHA and merge instructions. Linux remains excluded.


- 19.12.2026: Preserved the latest main-only README logo upload (`assets/logo.png`, blob `d90d569d7a33d338c881d743e660c5141f272485`) in the PR branch before merge. The two theme logo files `assets/brand/old-light.png` and `old-dark.png` were verified identical between main and PR and are not changed by this preservation commit. Main had five newer user upload/rename commits beyond the PR merge base; merge with a normal merge commit to retain both histories. Final code SHA `8cc55b2` is Windows #377 Build/Test green (358 passed, 0 failed, 41 ignored); this preservation commit changes only the README image and this HANDOFF record.


- 19.12.2026: PR #2 merged to main with merge commit `fdbe4f7a74b25b54e9308263a7e80611e6e34793`. Main retained its five newer user logo upload/rename commits; logo blob SHAs were aligned before merge. Final code SHA `8cc55b2` is Windows #377 Build/Test green (358 passed, 0 failed, 41 ignored); #381 is the post-merge Windows-only validation on the merge commit. Linux CI remains excluded.

- 20.12.2026: Windows #410 exact HEAD `0050b867a959be9610f0c784c316f879a713da99` — Build SUCCESS; Test SUCCESS (360 passed, 0 failed, 41 ignored). Package/artifact steps were skipped because `inputs.package` is false on ordinary `pull_request` events. To make a user-testable portable build available from this draft PR, `.github/workflows/windows.yml` now runs all five package-related steps when `inputs.package` is true OR the event is `pull_request`. That includes downloading checksum-pinned libmpv, building/checking the Vulkan loader, creating installer + portable ZIP, and uploading `windows-x64` artifact. This workflow adjustment itself requires a new exact-SHA Windows Build/Test/Package validation; do not treat #410 as package validation and do not ask user to run the older binary. Linux remains excluded; `main` remains untouched and PR #3 remains Draft.

- 20.12.2026: Follow-up memory review after portable build #50549754347 — found that Player::stop released the visible frame but left the one-frame transition-retention buffer (old_frames, capped at one item) alive until another frame/reset. Stop now drops every retained old frame as well as the current frame; this avoids keeping a potentially large decoded video frame after playback ends. The PowerShell memory sampler now also records HandleCount and ThreadCount per sample and reports min/average/max for both, so a future stress run captures the process-object trends seen in the user's earlier manual sample. This is a targeted resource-retention/diagnostics improvement, not proof of the prior crash root cause. Requires fresh Windows Build/Test/Package on this exact commit; do not ask for manual stress feedback until the next portable ZIP is available. Linux remains excluded; main remains untouched and PR #3 remains Draft.


## 20.12.2026 — Share links with playback timestamp
- Watch page Share button now opens a small menu with **Copy link** and **Copy link with timestamp** instead of immediately copying the plain link. The Watch page three-dots menu also includes **Copy link with timestamp**.
- Timestamp is read at the moment the menu action is selected (not when the menu is opened), floored to whole seconds, and encoded as a standard YouTube short URL query, e.g. `https://youtu.be/VIDEO_ID?t=125`. If the selected video is no longer the active player item, the safe fallback is 0 seconds.
- The new source string is translated in all 15 locale catalogs; existing `Copy link` key is reused. No player playback state or navigation behavior is changed.
- Requires fresh Windows Build + Test + Package on this exact branch HEAD. Manual acceptance: Share menu copies plain link; timestamp option copies current position accurately (including while paused); three-dots menu offers the same timestamp option; copied link opens the same video at the requested time. Linux CI remains explicitly excluded; `main` remains untouched; PR #3 remains Draft.


- 20.12.2026: Timestamp-link format preference — Settings > Player now includes a persistent **Readable timestamp links** toggle. Default is OFF, preserving numeric seconds (for example `?t=125`). When enabled, copied timestamp links use compact notation (`?t=2m05s`; hours use `1h02m05s`). Both Watch-page timestamp-copy actions use the same preference. Added formatting unit tests. Locale catalog translations are being added in the follow-up commits below. Readable notation remains opt-in because YouTube may normalize it inconsistently on some clients. Requires fresh Windows Build + Test + Package on the final exact branch HEAD. Linux CI remains explicitly excluded; `main` remains untouched; PR #3 remains Draft.

- 20.12.2026: Added the readable timestamp preference label and explanation to locale catalogs: ar, az, de, es-419, fr. All locale catalogs must retain matching key counts; remaining locales are updated in subsequent commits.

- 20.12.2026: Added the readable timestamp preference label and explanation to locale catalogs: ja, kk, pl, pt, ru. Locale key-count parity is maintained as the remaining catalogs are updated.

- 20.12.2026: Completed readable timestamp preference translations in all 15 locale catalogs. Every locale now contains both setting strings; Windows Build/Test/Package must validate the exact final branch HEAD before a portable build is offered. Linux CI remains excluded.


## 21.12.2026 — Watch metadata, language restrictions and README follow-up (in progress)

- New working branch: `watch-cache-feed-ui-translation`, based on main `49e6d33f346d6dac0af0b68adcfb4cb9ce58f8f2`. Application changes are kept off main until Windows validation and PR review.
- Watch recommendation parsing now checks additional nested aliases for view counts and publication dates. Channel IDs are recovered from any UC browse endpoint in the card instead of assuming the first byline run contains the link. Lockup metadata rows are traversed recursively, and missing row metadata falls back to the renderer's nested fields without per-card network requests.
- Added deterministic regression coverage for compact renderer cards containing nested view/date metadata and a channel link in a later byline run.
- Russian is visibly struck through and strongly dimmed in the interface-language dropdown. The only detail beside the locked Russian item is `нє.`; translator handles are removed from every other interface language. Russian is disabled in YouTube language and region dropdowns too. Caption-language options remain unchanged because the request specifically concerns YouTube content language and region.
- README fork summary is shorter and now explicitly names StopRU, SponsorBlock, DeArrow, Return YouTube Dislike, timestamped links, Ukrainian localization and performance work. The inherited upstream feature catalogue is retained in a collapsed section; the upstream credit remains.
- This branch has not yet been validated. Require Windows Build, Test, native PiP geometry tests, Package and artifact upload on the exact PR HEAD. Linux CI remains excluded.


## 21.12.2026 — Watch-page warm cache and Ukrainian comment translation (in progress)

- Added an in-memory Watch snapshot keyed by the hashed account/session + YouTube language/region identity captured when the page is created, plus video ID and playlist context. Incognito bypasses the cache; page teardown skips saving if the active identity has changed, so old-account comments can never be stored under a newly selected account.
- On Watch-page teardown, retain only the display metadata, RYD counts, up to 80 top-level comments (comment text capped at 2,000 Unicode characters), and translations for those comments. The existing Up Next SQLite cache remains the only retained copy of the related list. Playlist item models are not duplicated.
- Cached comments have continuation, reply, reaction, create-comment and account-action tokens stripped; the session-scoped initial comments token is retained in memory for at most 60 seconds so the cached panel can still open before the fresh Watch response arrives. The next live response restores fresh interactive tokens. A single lightweight expiry worker removes Watch snapshots after 60 seconds; at most four snapshots are retained.
- Re-entering Watch immediately displays a matching snapshot while fresh video details/comments are requested in the background. A refresh no longer blanks cached comments; the latest response replaces them when available.
- Added per-comment and per-reply **Translate to Ukrainian** action using YouTube InnerTube operation 22. The translated text toggles with the original. Emoji/symbol characters that YouTube rejects are stripped before encoding; translation state is bounded to 160 entries and follows the same 60-second cache lifetime.
- Added focused translation encoder and UI localization tests. New UI strings are provided through a built-in 15-language override table to preserve exact JSON catalog key parity.
- This code is not yet validated. Require Windows Build/Test, native PiP geometry tests, Package and artifact upload on the exact final PR HEAD. Linux CI remains excluded.


## 21.12.2026 — End-of-feed UX (in progress)

- Added one shared, subdued end-of-feed footer: “That's all for now. Take a little break from YouTube.” It is shown only after a non-empty result list has no usable continuation (or the page has reached its explicit result bound), not while loading and not for an empty/error state.
- Integrated it into Home (including local recommendation/category feeds), Search, Channel tabs, Subscriptions, and remote/local Playlists. Existing continuation-based auto-loading and retry controls remain unchanged.
- This is an honest finite-source state, not a fake infinite-scroll implementation. When YouTube provides a continuation, the pages keep loading it; when a source is local/finite, YouTube gives no next token, or the protective result cap is reached, the footer explains that the current list has ended.
- End-of-feed wording has a localized override for all 15 interface languages without changing locale JSON key parity.
- Still require exact-HEAD Windows Build/Test + native PiP geometry tests + Package + uploaded portable ZIP/installer artifacts. Linux CI remains excluded.


## 21.12.2026 — Cache lifetime and legacy Russian settings follow-up

- The one-minute Watch warm-cache lifetime is now measured from explicit mini-player stop when a matching snapshot exists. Closing the player resets that snapshot's expiry; the single cleaner thread releases it after 60 seconds. If the Watch page is still active at stop, its later teardown saves the already compacted snapshot and starts the same 60-second retention window.
- Watch warm snapshots now strip old Watch/comments/live-chat request tokens and trim description links to the retained text boundary, preventing stale commands or invalid rich-text ranges while still showing title, description, channel, view/date/like metadata and cached comments.
- Settings normalization also migrates pre-existing `app_language=Russian`, YouTube `language=ru`, and `region=RU` values to Ukrainian (`uk` / `UA`), so a previous selection cannot remain active after updating.
- Added regression tests for the 60-second expiry boundary and legacy Russian preference migration. Exact Windows Build/Test/PiP/Package/artifact validation remains required; Linux CI stays excluded.


## 21.12.2026 — README ordering and cache refresh resilience

- The Ukrainian fork summary links directly to HANDOFF.md for the full technical change history, while remaining a short overview. The original Stream Tube Desktop feature description is preserved verbatim in a collapsed section at the bottom, immediately before Credits; the original author and upstream contributors remain credited.
- If refreshing the first comments page fails, an already displayed cached comments page stays visible instead of being replaced by a blank/error state. Fresh tokens still replace the display-only cache whenever YouTube responds successfully.
- Corrected the compact renderer regression fixture to use nested `videoViewCountText` and `publishedAtText` aliases actually consumed by the parser.
- The current full PR head must still pass Windows Build/Test, native PiP geometry and Package/artifact upload before it is considered ready.


## 21.12.2026 — Shorts comment translation parity

- Added the same on-demand Ukrainian translation to the Shorts comments panel and all reply levels, using the shared InnerTube translation function. Original/translated text toggles per comment; translation state is capped at 160 entries per Shorts page.
- This keeps the comment translation action consistent between standard Watch pages and Shorts. Windows validation on the latest PR SHA remains required; Linux CI remains excluded.


## 21.12.2026 — Warm comment panel token continuity

- Retain only the short-lived, identity-scoped comments-page request token in the in-memory Watch snapshot. It is needed to open the cached comments panel immediately while Watch details refresh; cached reply, reaction, sort, create-comment and account action tokens remain stripped. The fresh Watch response replaces this token and restores current actions.


## 21.12.2026 — Watch cache identity isolation

- Capture the Watch page's hashed session identity at construction. Cached page restore and teardown use that identity; teardown refuses to save when the active identity differs. This prevents account-switch/sign-out paths from storing previously loaded comments under another user's identity.
- The cached initial comments request token is retained only when there is no cached comments page to display. Once comments themselves are cached, the request token is discarded; reply/reaction/sort/create tokens are always stripped.


## 21.12.2026 — Feed footer test exhaustiveness

- Updated the Subscriptions row-group regression helper to explicitly ignore the new end-of-feed footer row. This keeps grouping assertions focused on content rows and makes the test match exhaustive.


## 21.12.2026 — Windows build fix: Subscriptions end row ownership

- Windows Build #455 on SHA `d505db28f46025fb4b7f91ae8106f574415f346d` reported E0596 and E0521 in `subscriptions.rs`: `SubscriptionRow` lacked `Clone`, so cloning the row vector cloned only its borrowed reference; that borrowed reference then escaped into the `'static` list renderer closure.
- Added `Clone` to `SubscriptionRow`. Now `self.rows.as_ref().clone()` owns the vector and the lazy list closure captures owned rows, avoiding both errors. The previous `unused_mut` warning is resolved by the same type-bound correction.
- The next exact-HEAD Windows workflow must complete Build, Test, native PiP geometry tests, Package and upload of both installer EXE and portable ZIP. Linux CI is ignored per user instruction.


## 21.12.2026 — Windows validation and packaged build completed

- This entry supersedes the earlier “in progress / not yet validated” status notes in the sections immediately above. The implementation is complete; it is not awaiting validation.
- Windows workflow #456 (run `50853417006`) completed SUCCESS on application commit `8b81e90fa46dbdebe84c81ce87b7c659bd3d124c`. Build succeeded; root tests: **385 passed, 0 failed, 41 ignored**; native Windows PiP resize geometry: **2 passed, 0 failed**.
- Runtime packaging checks also succeeded: checksum-pinned libmpv download, Vulkan loader build, bundled-loader/libmpv load check, Inno Setup installer creation, portable ZIP creation and artifact upload.
- Exact package outputs: `ShkarpetTube-1.0.7-setup.exe` (48,768,044 bytes) and `ShkarpetTube-1.0.7-windows-x64.zip` (69,254,415 bytes).
- Combined GitHub artifact: `windows-x64`, ID `17460718029`, size 117,412,113 bytes, SHA-256 `aff3ebc161c621772aad0532b441d6ba95cfbae592aa4994a726befee1a4a356`. Download page: https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50853417006/artifacts/17460718029
- The application code is unchanged by this documentation-only validation note. Still run Windows Build/Test on the final PR HEAD before merge; Linux CI is intentionally ignored per the user's standing instruction.


## 21.12.2026 — PR #4 merged into main

- PR #4, **Improve Watch caching, comments and feed endings**, was merged into `main` with merge commit `22d1f12bdab37f2b3b76f20c691fdad43886bb4d` (20:12 Europe/Kyiv). All 16 changed files are now part of the main branch.
- The original `HANDOFF.md` from `main` was preserved verbatim as the prefix of this file. The PR's implementation notes and this validation/merge record were appended; no existing main handoff text was discarded.
- Windows workflow #456 passed on application SHA `8b81e90fa46dbdebe84c81ce87b7c659bd3d124c`: Build; **385 passed, 0 failed, 41 ignored** root tests; **2 passed** native Windows PiP geometry tests; libmpv/Vulkan runtime checks; installer and portable ZIP packaging; artifact upload.
- Verified package names: `ShkarpetTube-1.0.7-setup.exe` and `ShkarpetTube-1.0.7-windows-x64.zip`. Artifact `windows-x64`, ID `17460718029`, SHA-256 `aff3ebc161c621772aad0532b441d6ba95cfbae592aa4994a726befee1a4a356`. Download page: https://github.com/NosochekShkarpetkovych/ShkarpetTube/actions/runs/50853417006/artifacts/17460718029
- Windows workflow #458 was triggered by the push of merge commit `22d1f12bdab37f2b3b76f20c691fdad43886bb4d`. At the time of this note it is still running; check the exact run before claiming post-merge main CI is green. Its event is `push`, so package steps are skipped by workflow design; the successful PR artifact above is the already-created installer/portable package for the same application source tree.
- This section supersedes older statements in the appended PR notes saying merge or final validation is still pending. Linux CI remains intentionally excluded per the user's standing instruction.
