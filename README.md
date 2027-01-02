<h1 align="center">STORM PS4 PKG SENDER</h1>

<p align="center">
  <img src="logo.png" alt="STORM PS4 PKG SENDER" width="180" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Android-8B5CF6?style=for-the-badge" alt="Platform" />
  <img src="https://img.shields.io/badge/Core-Rust%20%2B%20Tokio%20%2B%20Axum-06B6D4?style=for-the-badge" alt="Rust" />
  <img src="https://img.shields.io/badge/UI-STORM%20PRISM-10B981?style=for-the-badge" alt="UI" />
  <img src="https://img.shields.io/badge/Target-PlayStation%204-3B82F6?style=for-the-badge" alt="PS4" />
  <img src="https://img.shields.io/badge/Locales-16%20Languages-F59E0B?style=for-the-badge" alt="Languages" />
</p>

<p align="center">
  Высокоскоростной комбайн на Rust для передачи, потоковой установки, распаковки, бэкпорта, проверки патчей, управления экосистемой GoldHEN, удаленной игры PS4 и PS4 Pro Remote Play и установки пакетов PKG на PlayStation 4 (Windows и Android) с двухпанельным FTP-проводником, живым журналом ядра и менеджером сохранений.
</p>

---

## **Происхождение и архитектура**

Оригинальная высокопроизводительная разработка экосистемы **STORM SOFT**, созданная на базе асинхронного ядра Rust и утвержденного дизайна **STORM PRISM** (WebView2 на Windows и нативный Android WebView + JNI). Объединяет поддержку протоколов Remote Package Installer, PackageFlowService, DirectPackageInstaller Payload, встроенного FTP-клиента для GoldHEN, TCP-потока `klog` и многопоточного распаковщика архивов.

## **Технологический стек**

- **Ядро и сеть**: Rust, Tokio, Axum с заголовками безопасности и бинарным WebSocket, `TCP_NODELAY`, HTTP Range Streaming (до 4 МБ на буфер), виртуальные источники (`Split PKG`, `ZIP Store`, `Proxy URL`), эндпоинт `/api/catalog`, UDP-обнаружение консоли, URI-обработчик `storm://`, стек PS4 Remote Play (`UDP 987`, `TCP 9295`, `Takion v9` `UDP 9296`, `k256` ECDH `secp256k1`, `AES-128-CFB128`, `AES-128-GMAC`) и чистый Rust FTP-клиент.
- **Архивы и скорость**: Memmap2, Rayon, Libdeflater (SIMD), Sevenz-rust2, Zip, Tar, Zstd, LZ4, Bzip2, XZ и Unrar (`RAR` на Windows).
- **Интерфейс**: Tao, Wry, Microsoft WebView2 (Windows с памятью позиции и размеров окна и нативной поддержкой Windows 11 Snap Layouts), Android NDK / Kotlin / Gradle (Android с поддержкой внешнего OTG через SAF и встроенный файловый браузер, альбомным режимом трансляции с удержанием экрана и нижней 5-кнопочной навигацией), аппаратное декодирование `WebCodecs` `H.264` и `Opus` + `WebAudio`, `Gamepad API`, оптимизация отрисовки длинных таблиц и сеток (`content-visibility`, адаптивная сетка карточек на всю высоту, кэширование состояния вкладок и debounced-поиск), дизайн-система **STORM PRISM** (тема по умолчанию `STORM MIDNIGHT`, размытие матового стекла и оптическая сетка точек, 5 структур навигации, 4 режима компоновки, 10 четких комплектов иконок **STORM PRISM** без огранки с `sculpted_toy_hd` («Точеная 3D-Миниатюра HD») по умолчанию, живой предпросмотр оформления при наведении, быстрый поиск `Ctrl+K`, двойной клик для открытия и мгновенной отправки на PS4, изменяемый сайдбар с иконками при сворачивании, тонкая 1px огранка полей, жирные названия полей и столбцов, гармоничные кнопки с белым текстом `#ffffff`, плитки иконок до 3 строк с автоподстройкой размера, единая синхронизация оформления `%AppData%\STORM\ecosystem_profile.json`, 13 тем, 13 акцентов, 11 встроенных шрифтов с `Century Gothic` по умолчанию, цветные векторные иконки с палитрой `DAY` по WCAG AA и 16 языков с поддержкой RTL).
- **Данные и метаданные**: Бинарный парсер Sony Orbis PKG (строгий `is_fpkg`, `PRO`, `HDR`, `VR`, `keystone`), интерактивный редактор `param.sfo` без полной пересборки, `playgo-chunk.dat`, `PUBTOOLINFO`, Rusqlite (`app.db`), HMAC-SHA256 проверка официальных обновлений Sony с `changeinfo.xml`, справочник названий игр Sony PS4 TMDB2, встроенный оффлайн-индекс RuTracker PS4, DoH и TLS SNI Split и SHA-256 контроль сборок GoldHEN.

## **Ключевые возможности**

- **Потоковая установка без временных файлов**: Прямая отправка многотомных Split PKG, нежатых файлов внутри `.zip` (`Store`) и удаленных HTTP/HTTPS-ссылок (`Proxy URL`), а также встроенная раздача `/api/catalog` для консоли `STORM PS4 PKG INSTALLER`.
- **Кнопка-бутерброд и карточка консоли с температурами**: Сворачиваемый сайдбар, нижняя карточка PS4 с IP, портом, прошивкой, температурами APU и SoC, томами хранения (внутренний и внешний), индикаторами сервисов (`12813`, `12801`, `12800`, `FTP`, `9090`) и кнопками поиска и настройки.
- **Интеллектуальный контроль очереди**: Автоматическая проверка связки Base и Update по хэшу `keystone` (предупреждение о конфликте `CE-36434-0`), детектор дубликатов патчей и несовпадений регионов, бейджи `PRO`, `HDR`, `VR`, глубокий валидатор PKG, кликабельная расшифровка кодов ошибок PS4 и действия после завершения очереди (уведомление на ТВ, режим покоя PS4, сон ПК).
- **Интеграция со STORM TORRENT**: Живая панель состояния и управления загрузками внутри раздела загрузок со строгой изоляцией именно файлов PS4 и PS4 Pro (автоисключение сторонних торрентов), автоматическая передача magnet-ссылок и торрентов из RuTracker и игровых порталов, фоновый автоимпорт завершенных загрузок и быстрые кнопки отправки.
- **PS4 и PS4 Pro Remote Play (локальная сеть)**: Поиск и пробуждение консоли по локальной сети (`UDP 987`), штатное сопряжение по 8-значному PIN-коду из настроек PS4 с указанием вашего `PSN Account ID` (защита ключей профилей через Windows DPAPI на Windows и локальную обфускацию в изолированном хранилище на Android), потоковая трансляция по протоколу `Takion v9` (`UDP 9296`), аппаратное декодирование видео `H.264` и звука `Opus` через `WebCodecs` + `WebAudio`, переключение полноэкранного режима по `Alt+Enter`, живой HUD телеметрии (FPS, битрейт, разрешение, потери), снимки экрана, поддержка геймпада (125 Гц с виброотдачей), клавиатуры и настраиваемый мобильный сенсорный оверлей `DualShock 4` (включая мультитач-панель `1920x942`, полноэкранный альбомный режим Android и защиту кнопки B от возврата).
- **Двойной клик для открытия и отправки**: Быстрое взаимодействие по всему интерфейсу - двойной клик (и двойной тап на Android) по PKG в очереди или локальном FTP-проводнике сразу отправляет пакет на PS4, по обложке - открывает паспорт игры, по папкам и порталам - открывает каталог, по установленной игре - запускает ее на консоли, по профилю Remote Play - подключает трансляцию.
- **Экосистема GoldHEN и сервисные утилиты**: Загрузчик официальных релизов SiSTR0 с Ko-fi (включая встроенное окно загрузки и импорт локальных архивов) и архив релизов GitHub с проверкой SHA-256, патчи 60 FPS и читы с отображением читаемых названий игр (по индексам `json.txt` и `shn.txt`, XML `<Metadata Title>` и справочнику Sony PS4 TMDB2) и TTL-кэшированием каталога GoldHEN Hub, редактор `config.ini` (включая порог кулера 60-79 °C), менеджер в 1 клик фонового демона `storm_bg_daemon.prx` (установка, обновление, включение и выключение в `plugins.ini` под секциями `[NPXS20001]` `SceShellUI` или `[default]` для приема PKG по порту `12813` прямо во время запущенной игры), расширенный каталог 11+ официальных плагинов GoldHEN (`game_patch`, `afr`, `gamepad_helper`, `fliprate_remover`, `no_share_watermark`, `button_swap`, `frame_limit`, `force_1080p_display`, `force_30_fps`, `frametime_logger`, `plugin_loader`) с автоматической регистрацией в `plugins.ini`, живой просмотр `klog` (`TCP 3232`), бэкап и восстановление баз данных (`app.db`, `addcont.db`), проверка и установка блокера обновлений, дамп установленных игр на ПК и управление питанием консоли.
- **Бэкпорт, редактор SFO, remarry, keystone и USB**: Поддержка всех 61 прошивок PlayStation 4 (от ранних до актуальных, расширенный пресет `Популярные HEN` на 24 прошивки и широкая сетка выбора в 3 колонки), патчинг Fake SELF и `PT_NOTE` в памяти (`PT_SCE_PROCPARAM`, `PT_SCE_MODULE_PARAM`) с резервным вызовом `unfself` для Retail/сжатых SELF и обработкой `.elf`, одиночный и пакетный бэкпорт с однократной распаковкой и живым прогресс-баром, интерактивное редактирование `param.sfo` прямо внутри PKG, рекурсивное сохранение `keystone` и `right.sprx`, генерация проектов через `gengp4_app` и `gengp4_patch`, извлечение passcode из Base PKG, привязка обновлений к базе (с кнопками обзора) и помощник подготовки USB/exFAT-дисков.
- **RuTracker PS4, 5 порталов и FPKGi JSON**: Поиск по встроенному оффлайн-индексу RuTracker PS4 с debounced-фильтрацией, режим обложек (`Обложки / Список`) с адаптивной сеткой карточек на всю высоту окна, многовкладочным кэшированием без повторной загрузки и `content-visibility` оптимизацией, разделы PlayStation 4 на `dlpsgame.com`, `catorrent.net`, `ps4torrent.net`, `torfiles.ru` и `pshome.org`, группировка нескольких источников/зеркал и пакетная загрузка/распаковка многотомных архивов и нескольких PKG из одного источника, а также загрузчик JSON-лент `FPKGi` с прямой потоковой постановкой в очередь.
- **Сохранения, трофеи и перенос**: Отображение наличия `keystone`, опциональное включение трофеев в ZIP-копии, одиночный и массовый бэкап, восстановление и перенос на другую консоль с Apollo Save Tool и проверкой риска `CE-33116-4`.
- **Двухпанельный FTP-проводник**: ПК слева и PlayStation 4 справа, диски (включая USB OTG на Android), быстрые пути, рекурсивный поиск, предпросмотр изображений и отправка PKG в очередь.
- **Интерактивное руководство и канонические настройки**: Встроенный раздел «Инструкция» с главами, полноразмерными скриншотами без обрезки, калиброванной подсветкой и живым 10-шаговым туром, локализованное контекстное меню трея, 4 канонические вкладки настроек с живым предпросмотром оформления (13 тем, 13 акцентов, 11 встроенных шрифтов с `Century Gothic` по умолчанию, автосинхронизация `%AppData%\STORM\ecosystem_profile.json`), 16 языков с автоопределением, масштаб 75%-200%, память позиции окна и Windows 11 Snap Layouts, а также двойное зеркало обновлений (GitHub и STORM GAMES WORLD) с проверкой SHA-256 и цифровой подписи Authenticode.

## **Скриншоты интерфейса**

<details>
<summary><b>Показать скриншоты интерфейса (нажмите, чтобы развернуть)</b></summary>

<p align="center">
  <img src="assets/screenshots/sender.png" alt="Очередь отправки PKG с температурами, томами, PRO/HDR и статусами" width="49%" />
  <img src="assets/screenshots/rutracker.png" alt="RuTracker PS4 в режиме обложек с адаптивной пагинацией" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/portals.png" alt="Каталог игровых порталов PS4 и FPKGi" width="49%" />
  <img src="assets/screenshots/goldhen.png" alt="Официальный загрузчик GoldHEN с Ko-fi SiSTR0 и GitHub" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/backport.png" alt="Бэкпорт на 61 прошивку и интерактивный редактор param.sfo" width="49%" />
  <img src="assets/screenshots/guide.png" alt="Интерактивная инструкция с главами и калиброванной подсветкой" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/saves.png" alt="Менеджер сохранений PS4 с проверкой keystone" width="49%" />
  <img src="assets/screenshots/settings.png" alt="Настройки оформления STORM PRISM с 13 темами, 5 наборами иконок и 11 шрифтами" width="49%" />
</p>

</details>

## **Поддерживаемые платформы и форматы**

- **Операционные системы**: Windows (x64, установщик и портативный архив) и Android (ARM64 и x86_64, полноэкранный режим с поддержкой внешнего USB OTG). Встроенный клиент `librqbit` и распаковка `RAR` (`unrar`) доступны на Windows; на Android поддерживаются удаленное управление **STORM TORRENT** / **qBittorrent**, потоковая передача `HTTP`/`FPKGi` и архивы `ZIP`, `7Z`, `TAR`, `ZST`, `GZ`, `BZ2`, `XZ`.
- **Пакеты и образы**: `PKG`, `FPKG`, многотомные Split PKG, `ZIP` (`Store`), прямые `HTTP/HTTPS` URL, `FPKGi JSON`, `BIN` и `ELF` payload.
- **Архивы**: `ZIP`, `7Z`, `RAR`, `TAR`, `TAR.ZST`, `TAR.GZ`, `TAR.BZ2`, `TAR.XZ` и многотомные `.001`.
- **Протоколы PS4**: `STORM` (`12813`), `PackageFlow` (`12801`), `RPI` (`12800`), `DirectPackageInstaller Payload` (`9090`), `GoldHEN FTP` (`2121`), `klog` (`3232`), `UDP Discovery` (`12814`) и произвольный ручной порт.

## **Установка и запуск**

- **Установщик Windows**: Скачайте `STORM_PS4_PKG_SENDER_<версия>_Setup.exe` и запустите мастер установки (стандартная установка в `Program Files`, портативный режим, правила Брандмауэра Windows, `LongPathsEnabled` и ассоциация `.pkg`).
- **Портативная версия Windows**: Скачайте `STORM_PS4_PKG_SENDER_<версия>_Portable.zip`, распакуйте в любую папку и запустите `STORM PS4 PKG SENDER.exe`.
- **Мобильная версия Android**: Скачайте `STORM_PS4_PKG_SENDER_<версия>.apk`, установите на устройство и выдайте разрешения на доступ к файлам и уведомлениям.

## **Краткое описание на 16 языках**

<details>
<summary><b>Deutsch / English / Español / Français / Italiano / Português (Brasil) / Tiếng Việt / Беларуская / Русский / Українська / اردو / العربية / हिन्दी / বাংলা / 日本語 / 简体中文</b></summary>

- **Deutsch**: Schnelle Rust-Suite für PS4-PKG-Streaming (Split, ZIP, URL), PS4/PS4 Pro Remote Play (WebCodecs H.264/Opus, Touch-Overlay), FSELF-Backporting, Remarry/Keystone-Tools, offiziellen GoldHEN-Hub (Releases, Patches mit Spieltiteln, Cheats, config.ini, Plugins), Live-klog, Datenbank-Backup, duales FTP und Save-Transfer unter Windows und Android.
- **English**: High-speed Rust suite for PS4 PKG streaming (Split, Store ZIP, URL), PS4 and PS4 Pro Remote Play (WebCodecs H.264/Opus, gamepad, DualShock 4 touch overlay), FSELF backporting, remarry and keystone tools, official GoldHEN hub (releases, titled patches, cheats, config.ini, plugins), live klog, database backup, dual FTP, and saves/trophies manager on Windows and Android.
- **Español**: Suite rápida en Rust para envío y streaming PKG de PS4 (Split, ZIP, URL), PS4/PS4 Pro Remote Play (WebCodecs H.264/Opus, panel táctil), backport FSELF, remarry y keystone, centro oficial GoldHEN (parches con títulos reales, trucos, config.ini, plugins), klog en vivo, respaldo de base de datos, FTP doble y guardados en Windows y Android.
- **Français**: Suite rapide en Rust pour l'envoi et le streaming PKG PS4 (Split, ZIP, URL), Lecture à distance PS4/PS4 Pro (WebCodecs H.264/Opus, tactile DualShock 4), backport FSELF, remarry et keystone, hub officiel GoldHEN (patchs avec titres, cheats, config.ini, plugins), klog en direct, sauvegarde de base de données, FTP double et sauvegardes sur Windows et Android.
- **Italiano**: Suite veloce in Rust per streaming PKG PS4 (Split, ZIP, URL), Riproduzione remota PS4/PS4 Pro (WebCodecs H.264/Opus, touch DualShock 4), backport FSELF, strumenti remarry/keystone, hub ufficiale GoldHEN (patch con titoli reali, cheat, config.ini, plugin), klog live, backup database, FTP doppio e salvataggi su Windows e Android.
- **Português (Brasil)**: Suíte rápida em Rust para streaming PKG PS4 (Split, ZIP, URL), Uso remoto PS4/PS4 Pro (WebCodecs H.264/Opus, controles táteis DualShock 4), backport FSELF, remarry e keystone, hub oficial GoldHEN (patches com títulos, cheats, config.ini, plugins), klog ao vivo, backup de banco de dados, FTP duplo e saves em Windows e Android.
- **Tiếng Việt**: Bộ công cụ Rust tốc độ cao để truyền trực tiếp PKG PS4 (Split, ZIP, URL), PS4/PS4 Pro Remote Play (WebCodecs H.264/Opus, phím cảm ứng DualShock 4), backport FSELF, remarry/keystone, trung tâm GoldHEN chính thức (patch kèm tên game, cheat, config.ini, plugin), klog trực tiếp, sao lưu cơ sở dữ liệu, FTP hai bảng và save trên Windows và Android.
- **Беларуская**: Хуткасны камбайн на Rust для патокавай адпраўкі PKG на PS4 (Split, ZIP, URL), дыстанцыйнай гульні PS4/PS4 Pro Remote Play (WebCodecs H.264/Opus, сэнсарны пульт), бэкпорту FSELF, remarry і keystone, афіцыйнага хаба GoldHEN (патчы з назвамі гульняў, чыты, config.ini, плагіны), жывога klog, рэзервовага капіравання базы даных, двухпанельнага FTP і захаванняў.
- **Русский**: Высокоскоростной комбайн на Rust для потоковой отправки PKG на PS4 (Split, ZIP, URL), трансляции PS4 и PS4 Pro Remote Play (WebCodecs H.264/Opus, геймпад, сенсорный оверлей DualShock 4), бэкпорта FSELF, remarry и keystone, официального хаба GoldHEN (патчи с названиями игр, читы, config.ini, плагины), живого klog, резервного копирования базы данных, двухпанельного FTP и сохранений с трофеями.
- **Українська**: Швидкісний комбайн на Rust для потокової відправки PKG на PS4 (Split, ZIP, URL), дистанційної гри PS4/PS4 Pro Remote Play (WebCodecs H.264/Opus, сенсорний DualShock 4), бекпорту FSELF, remarry і keystone, офіційного хаба GoldHEN (патчі з назвами ігор, чити, config.ini, плагіни), живого klog, резервного копіювання бази даних, двопанельного FTP і збережень.
- **اردو**: ونڈوز اور اینڈرائیڈ پر PS4 PKG اسٹریمنگ، PS4/PS4 Pro ریموٹ پلے (WebCodecs H.264/Opus، ٹچ DualShock 4)، FSELF بیک پورٹ، keystone ٹولز، آفیشل GoldHEN ہب، لائیو klog، ڈیٹا بیس بیک اپ، ڈوئل FTP اور سیو مینیجر کے لیے تیز رفتار Rust سوٹ۔
- **العربية**: أداة سريعة بلغة Rust لبث حزم PKG لـ PS4 واللعب عن بعد PS4/PS4 Pro (فك تشفير عتادي WebCodecs H.264/Opus ولمس DualShock 4) وعمل backport و FSELF وأدوات remarry و keystone ومركز GoldHEN الرسمي مع أسماء الألعاب الكاملة و klog المباشر ومستكشف FTP المزدوج ومدير الحفظ.
- **हिन्दी**: Windows और Android पर PS4 PKG स्ट्रीमिंग, PS4/PS4 Pro रिमोट प्ले (WebCodecs H.264/Opus, DualShock 4 टच ओवरले), FSELF बैकपोर्ट, keystone टूल, आधिकारिक GoldHEN हब, लाइव klog, डेटाबेस बैकअप, डुअल FTP और सेव मैनेजर के लिए तेज़ Rust सूट।
- **বাংলা**: Windows ও Android-এ PS4 PKG স্ট্রিমিং, PS4/PS4 Pro রিমোট প্লে (WebCodecs H.264/Opus, DualShock 4 টাচ ওভারলে), FSELF ব্যাকপোর্ট, keystone টুল, অফিসিয়াল GoldHEN হাব, লাইভ klog, ডেটাবেস ব্যাকআপ, ডুয়াল FTP ও সেভ ম্যানেজারের জন্য দ্রুত Rust স্যুট।
- **日本語**: Windows と Android 向けの高速 Rust 製 PS4 PKG ツール。分割/ZIP/URL ストリーム送信、PS4/PS4 Pro リモートプレイ (WebCodecs H.264/Opus、DualShock 4 タッチ操作)、FSELF バックポート、結合/keystone 管理、公式 GoldHEN ハブ、ライブ klog、データベース保存、2 ペイン FTP を搭載。
- **简体中文**: 面向 Windows 与 Android 的高速 Rust PS4 PKG 套件，支持分卷/ZIP/URL 直链推流、PS4 与 PS4 Pro 远程游玩 (WebCodecs H.264/Opus、DualShock 4 触控界面)、FSELF 降级、重配对与 keystone、带真实游戏名称的官方 GoldHEN 生态中心、实时 klog、双栏 FTP 及存档奖杯管理。

</details>

## **Благодарности**

- **Rust**, **Tokio**, **Axum**, **Rayon**, **Reqwest**, **Rustls**, **k256**, **aes**, **ghash**, **hmac**, **Memmap2**, **Libdeflater**, **Sevenz-rust2**, **Zip**, **Tar**, **Zstd**, **LZ4**, **Bzip2**, **XZ**, **Unrar**, **Rusqlite**, **Sysinfo** и **Librqbit** за высокопроизводительное ядро и работу с архивами, криптографией и сетью.
- **Tao**, **Wry**, **Microsoft WebView2**, **WebCodecs**, **WebAudio**, **Android NDK**, **Kotlin** и **Gradle** за кроссплатформенный интерфейс Windows и Android и аппаратное декодирование трансляции.
- **SiSTR0** и команда **GoldHEN** за официальный homebrew-энэблер (Ko-fi и GitHub), репозитории патчей, читов и плагинов, FTP-сервер, `klog` и BinLoader для PlayStation 4.
- **flatz** (Remote Package Installer), **PackageFlow**, **Apollo Save Tool**, **FPKGi**, **gengp4**, **unfself** и **OpenOrbis** за открытые протоколы и экосистему PlayStation 4.
- **STORM TEAM** за дизайн-систему **STORM PRISM**, интеграцию со **STORM TORRENT**, инфраструктуру сборки и единые стандарты качества.
