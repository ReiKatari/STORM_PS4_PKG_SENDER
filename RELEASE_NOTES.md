> 💡 **Релиз 2.8.0** - *Полный переход на дизайн-систему STORM PRISM 5.0.0 с темной темой STORM MIDNIGHT по умолчанию, новая 3D PBR-иконка приложения, 8 объемных наборов иконок интерфейса (prism_crystal_3d по умолчанию), живой предпросмотр всех 8 осей оформления, LIFO-стек Escape, двойное сохранение согласия cookies и масштабное усиление стабильности и безопасности Rust/WebView2/StormInstaller.*

---

### 🚀 Ключевые изменения и улучшения
- 🌟 **Новый интерфейс STORM PRISM 5.0.0**: Переход на каноническую тему по умолчанию `STORM MIDNIGHT`, перенос бейджа `STORM PRISM` строго в раздел «Настройки», чистый номер версии `2.8.0` рядом с заголовком, оптическая сетка фона `22x22 px` в приложении и `StormInstaller` (с RTL-зеркалированием).
- 🌟 **Новая 3D PBR-иконка и 8 наборов объемных иконок**: Создана новая иконка приложения в стиле `pbr_miniature_3d` для Windows, `AppIcon.ico`, `logo.png` и адаптивных ресурсов Android; навигация и предпросмотр переведены на `StormPrismIcons` с 8 утвержденными объемными наборами иконок (`prism_crystal_3d` по умолчанию) и живыми мини-превью.
- 🌟 **Живой предпросмотр и LIFO Escape**: Подключены `StormLivePreview` (предпросмотр при наведении и фокусе по темам, акцентам, шрифтам, масштабу, структурам, макетам, наборам иконок и языкам) и `StormModalStack` для строгого пошагового закрытия окон по `Escape`.
- 🌟 **Надежность Rust-бэкенда и защита архивов**: Исправлены граничные условия в `cf_bypass.rs` и `http_pkg_server.rs`, добавлена привязка cookies и очистка неполных загрузок в `portals.rs`, защита активных задач очереди в `ipc/portals.rs`, проверка `sha256` обновлений, санитизация `title_id` и защита от архивных бомб в ZIP/7Z/TAR/RAR.

<details>

<summary><b>📋 Полный список изменений (нажмите, чтобы развернуть)</b></summary>

- 🔹 **STORM PRISM 5.0.0 (`DEF-038`, `DEF-043`, `DEF-045..DEF-047`)**: Тема по умолчанию `STORM MIDNIGHT`, `StormCookieConsent` с двойной записью в `localStorage` и `document.cookie` (`Max-Age=31536000; SameSite=Lax`) и самовосстановлением, `StormModalStack` и `StormLivePreview`, `105/105` иконок на токенах `--ico-*` без встроенных `<linearGradient id=...>`.
- 🔹 **Новые иконки приложения и интерфейса**: Обновлены `assets/icon.png`, `assets/icon_128.png`, `assets/AppIcon.ico`, `logo.png`, `Files/AppIcon.ico`, `Files/app.ico`, `Files/logo.png` и все Android `drawable`/`mipmap-*` с безопасной зоной адаптивной иконки; подключены объемные 3D-иконки `StormPrismIcons` в боковой панели и карточках выбора наборов иконок.
- 🔹 **Ядро Rust и сеть**: Ограниченные кэши и строгая проверка усеченных chunked-ответов в `cf_bypass.rs`, корректная обработка `HEAD`/200 против 206/`CONTENT_RANGE` и удаление `.unwrap()` в `http_pkg_server.rs`, асинхронный `tokio::fs` и очистка временных файлов в `portals.rs`, кэширование регулярного выражения `sdk_ver` и `checked_add` в `backport.rs`, лимиты от zip/7z/tar/rar-бомб в `fast_extract.rs`.
- 🔹 **Очередь, IPC и Remote Play**: Фоновое добавление пакетов без удержания блокировок, санитизация `title_id`, проверка `sha256` в `download_update`, добавлен регрессионный тест `test_270_storm_prism_audit_regressions`, обработчики `webglcontextlost`/`webglcontextrestored` и `audioCtx.suspend()` в `remote_play.js`.
- 🔹 **Локализация и интерфейс**: Обновлены подписи на всех 16 языках, исправлено отображение мобильных карточек на `390px`/`430px`, выпадающие списки инициализируются сразу при старте, очищены оставшиеся упоминания прежнего названия дизайн-системы.
- 🔹 **StormInstaller**: Оптическая сетка `PaintOpticalDotGrid` (`22px`), тема `STORM MIDNIGHT` по умолчанию, RTL-зеркалирование заголовка и подвала, корректное освобождение `_installCts`.

</details>

<details>

<summary><b>🌐 English Changelog (click to expand)</b></summary>

- 🔸 **STORM PRISM 5.0.0 (`DEF-038`, `DEF-043`, `DEF-045..DEF-047`)**: Switched default theme to `STORM MIDNIGHT`, moved the `STORM PRISM` badge strictly inside Settings with clean semver `2.8.0` beside the title, added dual `localStorage` + `document.cookie` consent persistence (`StormCookieConsent`), LIFO `Escape` unwinding (`StormModalStack`), real-time multi-axis hover/focus preview (`StormLivePreview`), and `105/105` `--ico-*` semantic icons with zero inline `<linearGradient id=...>`.
- 🔸 **New PBR 3D App Icon & Volumetric In-App Icons**: Generated and deployed a new `pbr_miniature_3d` app icon across Windows EXE/ICO, `logo.png`, and all Android adaptive/legacy mipmaps (with 66% safe-zone foreground scaling), and wired `StormPrismIcons` across all 8 approved volumetric icon packs (`prism_crystal_3d` default) with live preview swatches.
- 🔸 **Rust Backend & Security Hardening**: Fixed chunked body validation and removed warnings in `cf_bypass.rs`, hardened `http_pkg_server.rs` (`HEAD`/200 vs 206/`CONTENT_RANGE`, zero `.unwrap()` on `Response::builder()`), added async `tokio::fs` cleanup and cookie binding in `portals.rs`, protected active queue downloads in `ipc/portals.rs`, sanitized `title_id`, added `sha256` verification in `download_update`, added overflow guards in `backport.rs`, and enforced bomb limits in ZIP/7Z/TAR/RAR extraction.
- 🔸 **Remote Play, UI & StormInstaller**: Added WebGL context-loss recovery and `audioCtx.suspend()`, fixed mobile card borders at `<=680px`, updated all 16 locales, and upgraded `StormInstaller` with the phase-aligned 22px `PaintOpticalDotGrid`, `STORM MIDNIGHT` default, RTL mirroring, and `_installCts` disposal.

</details>

<details>

<summary><b>📦 Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- 📁 **Прикреплённые файлы**: Исполняемые файлы, инсталляторы и архивы доступны в секции **Assets** ниже (`STORM_PS4_PKG_SENDER_2.8.0_Setup.exe`, `STORM_PS4_PKG_SENDER_2.8.0_Portable.zip`, `STORM_PS4_PKG_SENDER_2.8.0.apk`, `SHA256SUMS.txt`).
- 🛡️ **Контроль целостности**: Все бинарные файлы собраны из официального исходного кода и проверены перед публикацией.
- 💻 **Установка**: Скачайте соответствующий архив/инсталлятор из списка Assets и следуйте стандартным инструкциям.

</details>
