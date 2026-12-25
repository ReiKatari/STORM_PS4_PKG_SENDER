> 💡 **Релиз 2.0.0** - *Полный перевод STORM PS4 PKG SENDER на Rust для Windows и Android с ультрабыстрой распаковкой, поддержкой 5 игровых порталов PS4, RuTracker, редактором внутреннего имени игры, автобэкпортом малых файлов и обновленным менеджером сохранений.*

---

### 🚀 Ключевые изменения и улучшения

- 🌟 **[Новый движок на Rust (Windows и Android APK)]**: Высокопроизводительное ядро на `tokio` + `axum` + `tao` + `wry` WebView2 с нативной мобильной версией для Android (`arm64-v8a` и `x86_64`, фоновая служба с `MulticastLock` и `WifiLock`).
- 🌟 **[Интерфейс STORM AURORA FLUID и 100% локализация]**: 9 тем оформления, 13 цветов акцента, 10 шрифтов, 16 языков в алфавитном порядке (включая RTL), видимые вертикальные разделители и центрированные шапки во всех таблицах, а также 8-этапное интерактивное обучение с подсветкой элементов.
- 🌟 **[Группировка, управление очередью и автобэкпорт]**: Объединение всех файлов одной игры (`Игра`, `Обновление`, `Дополнение`, `Тема`) под общей строкой с обложкой, живой поиск, сортировка по любым столбцам, массовые и отдельные кнопки запуска, паузы и отмены, а также автоматический бэкпорт маленьких файлов (настраиваемый порог, по умолчанию 25 МБ).
- 🌟 **[Гарантированные обложки игр]**: Чтение незашифрованной записи `0x1200`, резервный байтовый скан первых 16 МБ PKG (PNG/JPEG), переиспользование обложек внутри группы, онлайн-подгрузка официальных иконок `orbispatches.com` с локальным кэшированием и встроенный прокси `/api/img-proxy` для порталов.
- 🌟 **[Ультрабыстрая распаковка архивов]**: Многопоточный движок на Rust (`memmap2` + `rayon` + SIMD `libdeflater` + буферы 4 МБ). На тестовом 80 МБ архиве (8 файлов): **1 107.8 - 1 148.5 МБ/с** (69.7 - 72.2 мс) против **114.6 - 177.9 МБ/с** (449.6 - 698.3 мс) у `7z.exe` (ускорение в 6 - 10 раз при побайтово идентичных SHA-256).
- 🌟 **[RuTracker PS4 и 5 профильных порталов]**: Встроенный поиск только по играм PS4 на `RuTracker`, `dlpsgame.com` (WordPress REST API + декодирование `data-payload` + 16-поточная загрузка), `catorrent.net`, `ps4torrent.net`, `torfiles.ru` и `pshome.org` (с обязательным окном авторизации до открытия каталога).
- 🌟 **[Редактор внутреннего имени игры и бэкпорт 3.55 - 14.05]**: Изменение `TITLE` и `TITLE_00..TITLE_29` в `param.sfo` мгновенно (In-Place с пересчетом SHA-256), через полную пересборку GP4 или прямо на консоли по FTP. Полный бэкпорт для всех прошивок PS4 от 3.55 до 14.05.
- 🌟 **[Менеджер сохранений и умная связка с PS4]**: Одиночный и массовый бэкап сохранений с реальными названиями, обложками и `Account ID`, прямой перенос между консолями (совместимость с Apollo Save Tool), UDP-маяк `12814` и автовыбор оптимального порта (`12813`/`12801`/`12800`/`9090`/`2121`).

<details>
<summary><b>📋 Полный список изменений (нажмите, чтобы развернуть)</b></summary>

- 🔹 **HTTP Range 206 сервер**: Асинхронная отдача пакетов с буферами по 4 МБ, телеметрией скорости и защитой от зависаний.
- 🔹 **Умная очередь и группировка**: Сортировка `Игра` -> `Обновление` -> `Дополнение` -> `Тема` (`_1` перед `_2`), пауза/возобновление/отмена отдельных файлов, целой группы и всей очереди.
- 🔹 **Встроенный BitTorrent и интеграции**: Нативный BitTorrent на Windows (`librqbit`), интеграция с `qBittorrent Web UI API v2` и индексаторами `Torznab`.
- 🔹 **Файловый FTP-проводник**: Чистая реализация FTP на Rust с буфером 1 МБ для обзора и управления разделами PS4.
- 🔹 **Новый установщик StormInstaller**: 840x620 в стиле `MIDNIGHT`, 16 языков, 9 тем, 13 акцентов, стандартная установка в `Program Files` без номера версии и портативный режим, правила Брандмауэра Windows (HTTP и UDP `12814`), снятие ограничения длины пути `MAX_PATH` и ассоциация `.pkg`.
- 🔹 **Новая фирменная иконка и чистый репозиторий**: Удалены устаревшие скрипты, обновлены иконки для Windows и Android, добавлены 5 актуальных скриншотов в `README.md`.

</details>

<details>
<summary><b>🌐 English Changelog (click to expand)</b></summary>

- 🔸 **Full Rust Rewrite (Windows and Android APK)**: High-speed core built on `tokio`, `axum`, `tao`, and `wry` WebView2 plus a native Android companion (`arm64-v8a` and `x86_64`, foreground service with `MulticastLock` and `WifiLock`).
- 🔸 **STORM AURORA FLUID UI and 100% Localization**: 9 themes, 13 accents, 10 fonts, 16 alphabetical native languages (with RTL), visible vertical table dividers, centered column headers, and an 8-step interactive spotlight tutorial.
- 🔸 **Grouping, Queue Controls, and Auto-Backport**: Collapsible game grouping (base + updates + DLC + themes), live search, column sorting, bulk and per-row/per-group start/pause/resume/cancel, and automatic backporting of small packages (configurable threshold, default 25 MB).
- 🔸 **Guaranteed Game Covers**: Unencrypted `0x1200` extraction, 16 MB brute-force PNG/JPEG fallback scan, sibling icon sharing, online `orbispatches.com` cover fetch with caching, and `/api/img-proxy` for portal artwork.
- 🔸 **Ultra-Fast Extraction Engine**: Multi-threaded Rust extractor (`memmap2` + `rayon` + SIMD `libdeflater` + 4 MB buffers). Measured **1,107.8 - 1,148.5 MB/s** (69.7 - 72.2 ms) vs `7z.exe` **114.6 - 177.9 MB/s** (449.6 - 698.3 ms) on an 80 MB / 8-file benchmark with byte-identical SHA-256 verification.
- 🔸 **RuTracker PS4 and 5 Portals**: PS4-only browsing on `RuTracker`, `dlpsgame.com` (WordPress REST API + base64 `data-payload` decoding + 16-connection segmented downloader), `catorrent.net`, `ps4torrent.net`, `torfiles.ru`, and `pshome.org` (auth modal gate).
- 🔸 **Internal Game Name Editor and Backport (3.55 - 14.05)**: Rename `TITLE` and `TITLE_00..TITLE_29` in `param.sfo` via fast In-Place patch (with SHA-256 digest update), full GP4 rebuild, or live FTP rename on PS4. Backport support across all firmwares `3.55 - 14.05`.
- 🔸 **PS4 Saves Manager and Auto-Discovery**: Real titles, icons, usernames, `Account ID`, single and bulk backups, direct console-to-console transfer with Apollo Save Tool layout, UDP `12814` discovery beacon, and smart transport selection (`12813`/`12801`/`12800`/`9090`/`2121`).

</details>

<details>
<summary><b>📦 Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

| Файл | Размер (байт) | SHA-256 |
| --- | --- | --- |
| `STORM_PS4_PKG_SENDER_2.0.0_Setup.exe` | 69 643 824 | `f6c66c174fd06ba719384b89713d81ac23d3272959bb3f2ce927ed1adcc0bd30` |
| `STORM_PS4_PKG_SENDER_2.0.0.zip` | 17 598 530 | `e030fe26df76a83172661717994f38476e85a234ccac90f499b5f58c16552d97` |
| `STORM_PS4_PKG_SENDER_2.0.0.apk` | 12 094 080 | `fd6ed4c41151384c2ec0d4bd5bed14ab3fb4daebce958aa9f3a438bebf9ee36d` |

- 🛡️ **Цифровая подпись**: `Setup.exe` подписан сертификатом `CN=STORM TEAM` (`Valid`), `APK` подписан сертификатом `CN=STORM SERTIFICATE` (`apksigner verify` OK).
- 💻 **Установка**: Выберите установщик `Setup.exe`, портативный архив `.zip` для Windows или мобильный пакет `.apk` для Android в секции **Assets** ниже.

</details>
