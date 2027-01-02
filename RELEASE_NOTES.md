> 💡 **Релиз 2.8.0** - *Полный переход на STORM PRISM 5.0.0 с темой STORM MIDNIGHT по умолчанию, иконка sculpted_toy_hd и 10 наборов иконок интерфейса, мульти-источниковые обложки и полная пагинация RuTracker PS4, просмотрщик медиа 90%x90%, встроенный каталог FPKGi JSON, плавная низколатентная трансляция PS4 Remote Play, полноценный двухпанельный FTP-проводник и расширенный набор инструментов Бэкпорт/PKG/SELF/SFO.*

---

### 🚀 Ключевые изменения и улучшения
- 🌟 **STORM PRISM 5.0.0 и иконки sculpted_toy_hd**: Тема по умолчанию `STORM MIDNIGHT`, перенос бейджа `STORM PRISM` в «Настройки», чистая версия `2.8.0` рядом с названием, 10 четких комплектов иконок без огранки (`sculpted_toy_hd` по умолчанию), обязательный футер Law 84 (в том числе в левом нижнем углу `StormInstaller`), `StormLivePreview` и строгий LIFO `Escape`.
- 🌟 **RuTracker PS4: точная пагинация, обложки и кэш**: Убрана заглушка на 210 страниц (индекс синхронизирован с реальной выдачей: 143 темы, 8 страниц, 4 192 всего), добавлено фоновое полное сканирование при Cloudflare-авторизации, расширено обогащение CUSA (`86/143`) и обложек через PlayStation Store Chihiro, Sony TMDB2, OrbisPatches и Steam Store с дисковым и LRU-кэшированием.
- 🌟 **Просмотр обложек 90%x90% и встроенный каталог FPKGi**: Лайтбокс расширен до `90vw x 90vh` (`DEF-030`) с зумом `100%`/`Вписать`, лентой миниатюр и индикатором разрешения; во вкладку FPKGi JSON встроен каталог `STORM Homebrew` (16 реальных PS4 homebrew-пакетов с автозагрузкой, 8 фильтрами категорий, поиском и кэшем на 6 часов).
- 🌟 **Плавная трансляция PS4, FTP-проводник и инструменты Бэкпорт/SFO**: Увеличены UDP-буферы (4 МБ прием / 1 МБ отправка), добавлены `GF(2^8)` Reed-Solomon + XOR FEC, 15-байтные `PKT_CONGESTION` GMAC-пакеты, мгновенный `input_notify` для DualShock 4 и WebGL `texSubImage2D` в `requestAnimationFrame`; двухпанельный FTP-проводник получил вырезание/копирование/вставку, переименование, создание папок, мультивыбор, drag-and-drop и собственное контекстное меню; добавлен полный набор PKG/SELF/SFO утилит (`unfself`, извлечение, сборка, замена файлов, динамический редактор `param.sfo`).

<details>

<summary><b>📋 Полный список изменений (нажмите, чтобы развернуть)</b></summary>

- 🔹 **STORM PRISM 5.0.0 (`DEF-038`, `DEF-043`, `DEF-045..DEF-049`)**: Тема `STORM MIDNIGHT` по умолчанию, 13 тем, 13 акцентов, 5 структур, шрифт `Century Gothic`, оптическая сетка `22x22 px`, `StormCookieConsent` (двойное сохранение `localStorage` + `document.cookie`), `StormModalStack` (LIFO `Escape`), `StormLivePreview` и футер Law 84 в приложении и `StormInstaller`.
- 🔹 **RuTracker PS4 и обложки**: Обновлен `assets/rutracker_ps4_index.json.gz` (скрипт `tools/build_rt_ps4_index.py --enrich-cusa`), многоисточниковый поиск обложек (PlayStation Store Chihiro US/RU, Sony TMDB2, OrbisPatches, Steam Store), дисковые кэши `cover_lookup_cache.json` (7 дней) и `game_details_cache.json` (24 часа) и LRU-кэш в памяти `gameDetailCache`.
- 🔹 **Лайтбокс 90%x90% и FPKGi JSON**: Единый полноразмерный просмотрщик для обложек, скриншотов и FTP-изображений; встроенный каталог `STORM Homebrew` с автообогащением ссылок `.pkg` через GitHub, 8 фильтрами категорий, поиском и 6-часовым кэшем `fpkgi_builtin_cache.json`; исправлено наложение toast-уведомлений на пагинацию и обрезка кнопки `Поток`.
- 🔹 **Трансляция PS4 (Remote Play)**: Буферы UDP-сокета `4 MB / 1 MB`, `ws_tx` увеличен до 1024, `GF(2^8)` Cauchy Reed-Solomon + быстрый XOR FEC, 15-байтный `PKT_CONGESTION` с GMAC каждые 200 мс, `input_notify` без задержки, WebGL `texSubImage2D` без `preserveDrawingBuffer`, выбор самого свежего кадра в `requestAnimationFrame`, восстановление при потере WebGL-контекста и `audioCtx.suspend()`.
- 🔹 **Двухпанельный FTP-проводник**: Создание папок, удаление, переименование, вырезание/копирование/вставка (внутри ПК, внутри PS4 и между ПК и PS4), защита от рекурсивного перемещения и перезаписи, мультивыбор (`Click`/`Ctrl`/`Shift`/`Ctrl+A`), drag-and-drop, горячие клавиши (`F2`, `F5`, `F7`, `Delete`, `Backspace`, `Enter`, `Ctrl+X/C/V/A`), выделенное контекстное меню `#ftpCtxMenu` и проверка изображений по расширению и сигнатуре байтов.
- 🔹 **Бэкпорт, PKG, SELF и SFO**: Панель статуса 8 инструментов (`#bpToolsBar`), просмотр и извлечение содержимого PKG, полная распаковка, сборка PKG из каталога, замена файлов внутри PKG, распаковка `SELF -> ELF` (`unfself.exe`), выбор файла Keystone, динамический редактор `param.sfo` (типы, добавление/удаление ключей, строгая валидация целых значений, экспорт).
- 🔹 **Безопасность и надежность**: Защита от path traversal в `pkg_replace_asset` и `ftp_copy`, уникальные временные каталоги `FTP_COPY_SEQ`/`GP4_SEQ`, исправлена сборка под разные ОС (`#[cfg(target_os = "windows")]`), пройдены `59/59` Rust-тестов, `node --check` 6/6, `storm_ui_runtime_audit.py --strict`, Playwright 2x и независимые проверки Visual + Red-Team.

</details>

<details>

<summary><b>🌐 English Changelog (click to expand)</b></summary>

- 🔸 **STORM PRISM 5.0.0 & `sculpted_toy_hd` Icons**: Default `STORM MIDNIGHT` theme, `STORM PRISM` badge scoped strictly inside Settings, clean `2.8.0` version beside the title, 10 crisp unboxed UI icon packs (`sculpted_toy_hd` default), Law 84 footer (including `StormInstaller` lower-left status footer), `StormLivePreview`, dual `StormCookieConsent`, and LIFO `StormModalStack`.
- 🔸 **RuTracker PS4 Pagination & Multi-Source Covers**: Removed mock 210-page cap (synced index: 143 topics, 8 pages, 4 192 total), added single-flight full crawl on CF auth, enriched CUSA IDs (`86/143`) and HD covers via PlayStation Store Chihiro, Sony TMDB2, OrbisPatches, and Steam Store with persistent disk and in-memory LRU caches.
- 🔸 **90%x90% Lightbox & Built-In FPKGi Catalog**: Full `90vw x 90vh` media viewer (`DEF-030`) with zoom, resolution badge, thumbnail strip, and FTP image preview; built-in `STORM Homebrew` FPKGi JSON catalog (16 real packages, GitHub `.pkg` enrichment, 8 category chips, search, 6h cache).
- 🔸 **Low-Latency PS4 Remote Play**: 4 MB / 1 MB UDP socket buffers, `ws_tx` 1024, `GF(2^8)` Cauchy Reed-Solomon + XOR FEC, 15-byte GMAC `PKT_CONGESTION` packets, zero-wait `input_notify`, WebGL `texSubImage2D` newest-frame-wins `requestAnimationFrame` loop, WebGL context-loss recovery, and `audioCtx.suspend()`.
- 🔸 **Full Dual-Panel FTP Manager**: Cut/copy/paste (Local<->Local, PS4<->PS4, Local<->PS4), rename, mkdir, delete, multi-select, drag-and-drop, hotkeys, dedicated `#ftpCtxMenu` closed first on `Escape`, canonical self-descendant guards, and magic-byte image validation.
- 🔸 **Backport, PKG, SELF & SFO Toolkit**: 8-tool status strip, PKG list/extract/full-extract/build/replace, `SELF -> ELF` unwrap, Keystone browser, and dynamic `param.sfo` editor (add/delete/validate/export).

</details>

<details>

<summary><b>📦 Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- 📁 **Прикреплённые файлы**: Исполняемые файлы, инсталляторы и архивы доступны в секции **Assets** ниже (`STORM_PS4_PKG_SENDER_2.8.0_Setup.exe`, `STORM_PS4_PKG_SENDER_2.8.0_Portable.zip`, `STORM_PS4_PKG_SENDER_2.8.0.apk`, `SHA256SUMS.txt`).
- 🛡️ **Контроль целостности**: Все бинарные файлы собраны из официального исходного кода и проверены перед публикацией.
- 💻 **Установка**: Скачайте соответствующий архив/инсталлятор из списка Assets и следуйте стандартным инструкциям.

</details>
