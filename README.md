<h1 align="center">STORM PS4 PKG SENDER</h1>

<p align="center">
  <img src="logo.png" alt="STORM PS4 PKG SENDER" width="180" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Android-8B5CF6?style=for-the-badge" alt="Platform" />
  <img src="https://img.shields.io/badge/Core-Rust%20%2B%20Tokio%20%2B%20Axum-06B6D4?style=for-the-badge" alt="Rust" />
  <img src="https://img.shields.io/badge/UI-STORM%20HYPER%20VELVET-10B981?style=for-the-badge" alt="UI" />
  <img src="https://img.shields.io/badge/Target-PlayStation%204-3B82F6?style=for-the-badge" alt="PS4" />
  <img src="https://img.shields.io/badge/Locales-16%20Languages-F59E0B?style=for-the-badge" alt="Languages" />
</p>

<p align="center">
  Высокоскоростной комбайн на Rust для передачи, потоковой установки, распаковки, бэкпорта, проверки патчей, управления экосистемой GoldHEN и установки пакетов PKG на PlayStation 4 (Windows и Android) с двухпанельным FTP-проводником, живым журналом ядра и менеджером сохранений.
</p>

---

## **Происхождение и архитектура**

Оригинальная высокопроизводительная разработка экосистемы **STORM SOFT**, созданная на базе асинхронного ядра Rust и утвержденного дизайна **STORM HYPER VELVET** (WebView2 на Windows и нативный Android WebView + JNI). Объединяет поддержку протоколов Remote Package Installer, PackageFlowService, DirectPackageInstaller Payload, встроенного FTP-клиента для GoldHEN, TCP-потока `klog` и многопоточного распаковщика архивов.

## **Технологический стек**

- **Ядро и сеть**: Rust, Tokio, Axum с заголовками безопасности, `TCP_NODELAY`, HTTP Range Streaming (до 4 МБ на буфер), виртуальные источники (`Split PKG`, `ZIP Store`, `Proxy URL`), эндпоинт `/api/catalog`, UDP-обнаружение консоли, URI-обработчик `storm://` и чистый Rust FTP-клиент.
- **Архивы и скорость**: Memmap2, Rayon, Libdeflater (SIMD), Sevenz-rust2, Zip, Tar, Zstd, LZ4, Bzip2, XZ и Unrar (`RAR` на Windows).
- **Интерфейс**: Tao, Wry, Microsoft WebView2 (Windows с памятью позиции и размеров окна и нативной поддержкой Windows 11 Snap Layouts), Android NDK / Kotlin / Gradle (Android с поддержкой внешнего OTG через SAF), дизайн-система **STORM HYPER VELVET** (плотность `HYPER COMPACT PRO`, бархатное выделение `VELVET NEUMORPH`, тонкая 1px огранка полей, жирные названия полей и столбцов, гармоничные кнопки с белым текстом `#ffffff`, плитки иконок до 3 строк с автоподстройкой размера, единая синхронизация оформления `%AppData%\STORM\ecosystem_profile.json`, 9 тем, 13 акцентов, 11 встроенных шрифтов с `Century Gothic` по умолчанию, цветные векторные иконки с палитрой `DAY` по WCAG AA и 16 языков с поддержкой RTL).
- **Данные и метаданные**: Бинарный парсер Sony Orbis PKG (строгий `is_fpkg`, `PRO`, `HDR`, `VR`, `keystone`), интерактивный редактор `param.sfo` без полной пересборки, `playgo-chunk.dat`, `PUBTOOLINFO`, Rusqlite (`app.db`), HMAC-SHA256 проверка официальных обновлений Sony с `changeinfo.xml`, встроенный оффлайн-индекс RuTracker PS4, обход блокировок DoH и TLS SNI Split и SHA-256 контроль сборок GoldHEN.

## **Ключевые возможности**

- **Потоковая установка без временных файлов**: Прямая отправка многотомных Split PKG, нежатых файлов внутри `.zip` (`Store`) и удаленных HTTP/HTTPS-ссылок (`Proxy URL`), а также встроенная раздача `/api/catalog` для консоли `STORM PS4 PKG INSTALLER`.
- **Кнопка-бутерброд и карточка консоли с температурами**: Сворачиваемый сайдбар, нижняя карточка PS4 с IP, портом, прошивкой, температурами APU и SoC, томами хранения (внутренний и внешний), индикаторами сервисов (`12813`, `12801`, `12800`, `FTP`, `9090`) и кнопками поиска и настройки.
- **Интеллектуальный контроль очереди**: Автоматическая проверка связки Base и Update по хэшу `keystone` (предупреждение о конфликте `CE-36434-0`), детектор дубликатов патчей и несовпадений регионов, бейджи `PRO`, `HDR`, `VR`, глубокий валидатор PKG, кликабельная расшифровка кодов ошибок PS4 и действия после завершения очереди (уведомление на ТВ, режим покоя PS4, сон ПК).
- **Интеграция со STORM TORRENT**: Живая панель состояния и управления загрузками внутри раздела загрузок со строгой изоляцией именно файлов PS4 и PS4 Pro (автоисключение сторонних торрентов), автоматическая передача magnet-ссылок и торрентов из RuTracker и игровых порталов, фоновый автоимпорт завершенных загрузок и быстрые кнопки отправки.
- **Экосистема GoldHEN и сервисные утилиты**: Загрузчик официальных релизов SiSTR0 с Ko-fi (включая встроенное окно загрузки и импорт локальных архивов) и архив релизов GitHub с проверкой SHA-256, патчи 60 FPS и читы, редактор `config.ini` (включая порог кулера 60-79 C), менеджер плагинов и `plugins.ini`, живой просмотр `klog` (`TCP 3232`), бэкап и восстановление баз данных (`app.db`, `addcont.db`), проверка и установка блокера обновлений, дамп установленных игр на ПК и управление питанием консоли.
- **Бэкпорт, редактор SFO, remarry, keystone и USB**: Поддержка всех 61 прошивок PlayStation 4 (от ранних до актуальных, расширенный пресет `Популярные HEN` на 24 прошивки и широкая сетка выбора в 3 колонки), патчинг Fake SELF и `PT_NOTE` в памяти (`PT_SCE_PROCPARAM`, `PT_SCE_MODULE_PARAM`) с резервным вызовом `unfself` для Retail/сжатых SELF и обработкой `.elf`, одиночный и пакетный бэкпорт с однократной распаковкой и живым прогресс-баром, интерактивное редактирование `param.sfo` прямо внутри PKG, рекурсивное сохранение `keystone` и `right.sprx`, генерация проектов через `gengp4_app` и `gengp4_patch`, извлечение passcode из Base PKG, привязка обновлений к базе (с кнопками обзора) и помощник подготовки USB/exFAT-дисков.
- **RuTracker PS4, 5 порталов и FPKGi JSON**: Мгновенный поиск по встроенному оффлайн-индексу RuTracker PS4, режим обложек (`Обложки / Список`) и адаптивная пагинация под размер окна с закрепленной нижней панелью навигации, живое обновление с обходом Cloudflare (DoH и TLS SNI Split), разделы только PlayStation 4 на `dlpsgame.com`, `catorrent.net`, `ps4torrent.net`, `torfiles.ru` (с фильтрацией инструкций) и `pshome.org` (с авторизацией и подкатегориями), группировка нескольких источников/зеркал и пакетная загрузка/распаковка многотомных архивов и нескольких PKG из одного источника, а также загрузчик JSON-лент `FPKGi` с прямой потоковой постановкой в очередь и адаптивной пагинацией.
- **Сохранения, трофеи и перенос**: Отображение наличия `keystone`, опциональное включение трофеев в ZIP-копии, одиночный и массовый бэкап, восстановление и перенос на другую консоль с Apollo Save Tool и проверкой риска `CE-33116-4`.
- **Двухпанельный FTP-проводник**: ПК слева и PlayStation 4 справа, диски (включая USB OTG на Android), быстрые пути, рекурсивный поиск, предпросмотр изображений и отправка PKG в очередь.
- **Интерактивное руководство и канонические настройки**: Встроенный раздел «Инструкция» с главами, полноразмерными скриншотами без обрезки, калиброванной подсветкой и живым 10-шаговым туром, локализованное контекстное меню трея, 4 канонические вкладки настроек с живым предпросмотром оформления (9 тем, 13 акцентов, 11 встроенных шрифтов с `Century Gothic` по умолчанию, автосинхронизация `%AppData%\STORM\ecosystem_profile.json`), 16 языков с автоопределением, масштаб 75%-200%, память позиции окна и Windows 11 Snap Layouts, а также двойное зеркало обновлений (GitHub и STORM GAMES WORLD) с проверкой SHA-256 и цифровой подписи Authenticode.

## **Скриншоты интерфейса**

<details>
<summary><b>Показать скриншоты интерфейса (нажмите, чтобы развернуть)</b></summary>

<p align="center">
  <img src="assets/screenshots/sender.png" alt="Очередь отправки PKG с температурами, томами, PRO/HDR и статусами" width="49%" />
  <img src="assets/screenshots/rutracker.png" alt="RuTracker PS4 в режиме обложек с адаптивной пагинацией" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/portals.png" alt="Каталог игровых порталов PS4 и FPKGi" width="49%" />
  <img src="assets/screenshots/goldhen.png" alt="Официальный загрузчик GoldHEN с Ko-fi SiSTRo и GitHub" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/backport.png" alt="Бэкпорт на 61 прошивку и интерактивный редактор param.sfo" width="49%" />
  <img src="assets/screenshots/guide.png" alt="Интерактивная инструкция с главами и калиброванной подсветкой" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/saves.png" alt="Менеджер сохранений PS4 с проверкой keystone" width="49%" />
  <img src="assets/screenshots/settings.png" alt="Настройки оформления STORM HYPER VELVET с 9 темами и 11 шрифтами" width="49%" />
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

- **Deutsch**: Schnelle Rust-Suite für PS4-PKG-Streaming (Split, ZIP, URL), FSELF-Backporting, Remarry/Keystone-Tools, offiziellen GoldHEN-Hub (Releases, Patches, Cheats, config.ini, Plugins), Live-klog, DB-Backup, duales FTP und Save-Transfer unter Windows und Android.
- **English**: High-speed Rust suite for PS4 PKG streaming (Split, Store ZIP, URL), FSELF backporting, remarry and keystone tools, official GoldHEN hub (releases, patches, cheats, config.ini, plugins), live klog, DB backup, dual FTP, and saves/trophies manager on Windows and Android.
- **Español**: Suite rápida en Rust para envío y streaming PKG de PS4 (Split, ZIP, URL), backport FSELF, remarry y keystone, centro oficial GoldHEN (parches, trucos, config.ini, plugins), klog en vivo, respaldo de BD, FTP doble y guardados en Windows y Android.
- **Français**: Suite rapide en Rust pour l'envoi et le streaming PKG PS4 (Split, ZIP, URL), backport FSELF, remarry et keystone, hub officiel GoldHEN (patchs, cheats, config.ini, plugins), klog en direct, sauvegarde BD, FTP double et sauvegardes sur Windows et Android.
- **Italiano**: Suite veloce in Rust per streaming PKG PS4 (Split, ZIP, URL), backport FSELF, strumenti remarry/keystone, hub ufficiale GoldHEN (patch, cheat, config.ini, plugin), klog live, backup DB, FTP doppio e salvataggi su Windows e Android.
- **Português (Brasil)**: Suíte rápida em Rust para streaming PKG PS4 (Split, ZIP, URL), backport FSELF, remarry e keystone, hub oficial GoldHEN (patches, cheats, config.ini, plugins), klog ao vivo, backup de BD, FTP duplo e saves em Windows e Android.
- **Tiếng Việt**: Bộ công cụ Rust tốc độ cao để truyền trực tiếp PKG PS4 (Split, ZIP, URL), backport FSELF, remarry/keystone, trung tâm GoldHEN chính thức (patch, cheat, config.ini, plugin), klog trực tiếp, sao lưu CSDL, FTP hai bảng và save trên Windows và Android.
- **Беларуская**: Хуткасны камбайн на Rust для патокавай адпраўкі PKG на PS4 (Split, ZIP, URL), бэкпорту FSELF, remarry і keystone, афіцыйнага хаба GoldHEN (патчы, чыты, config.ini, плагіны), жывога klog, бэкапу БД, двухпанельнага FTP і захаванняў.
- **Русский**: Высокоскоростной комбайн на Rust для потоковой отправки PKG на PS4 (Split, ZIP, URL), бэкпорта FSELF, remarry и keystone, официального хаба GoldHEN (патчи, читы, config.ini, плагины), живого klog, бэкапа БД, двухпанельного FTP и сохранений с трофеями.
- **Українська**: Швидкісний комбайн на Rust для потокової відправки PKG на PS4 (Split, ZIP, URL), бекпорту FSELF, remarry і keystone, офіційного хаба GoldHEN (патчі, чити, config.ini, плагіни), живого klog, бекапу БД, двопанельного FTP і збережень.
- **اردو**: ونڈوز اور اینڈرائیڈ پر PS4 PKG اسٹریمنگ، FSELF بیک پورٹ، keystone ٹولز، آفیشل GoldHEN ہب، لائیو klog، ڈیٹا بیس بیک اپ، ڈوئل FTP اور سیو مینیجر کے لیے تیز رفتار Rust سوٹ۔
- **العربية**: أداة سريعة بلغة Rust لبث حزم PKG لـ PS4 وعمل backport و FSELF وأدوات remarry و keystone ومركز GoldHEN الرسمي و klog المباشر ونسخ قواعد البيانات ومستكشف FTP المزدوج ومدير الحفظ.
- **हिन्दी**: Windows और Android पर PS4 PKG स्ट्रीमिंग, FSELF बैकपोर्ट, keystone टूल, आधिकारिक GoldHEN हब, लाइव klog, डेटाबेस बैकअप, डुअल FTP और सेव मैनेजर के लिए तेज़ Rust सूट।
- **বাংলা**: Windows ও Android-এ PS4 PKG স্ট্রিমিং, FSELF ব্যাকপোর্ট, keystone টুল, অফিসিয়াল GoldHEN হাব, লাইভ klog, ডেটাবেস ব্যাকআপ, ডুয়াল FTP ও সেভ ম্যানেজারের জন্য দ্রুত Rust স্যুট।
- **日本語**: Windows と Android 向けの高速 Rust 製 PS4 PKG ツール。分割/ZIP/URL ストリーム送信、FSELF バックポート、結合/keystone 管理、公式 GoldHEN ハブ、ライブ klog、DB 保存、2 ペイン FTP、セーブ・トロフィー管理を搭載。
- **简体中文**: 面向 Windows 与 Android 的高速 Rust PS4 PKG 套件，支持分卷/ZIP/URL 直链推流、FSELF 降级、重配对与 keystone、官方 GoldHEN 生态中心、实时 klog、数据库备份、双栏 FTP 及存档奖杯管理。

</details>

## **Благодарности**

- **Rust**, **Tokio**, **Axum**, **Rayon**, **Reqwest**, **Rustls**, **Memmap2**, **Libdeflater**, **Sevenz-rust2**, **Zip**, **Tar**, **Zstd**, **LZ4**, **Bzip2**, **XZ**, **Unrar**, **Rusqlite**, **Sysinfo** и **Librqbit** за высокопроизводительное ядро и работу с архивами и сетью.
- **Tao**, **Wry**, **Microsoft WebView2**, **Android NDK**, **Kotlin** и **Gradle** за кроссплатформенный интерфейс Windows и Android.
- **SiSTR0** и команда **GoldHEN** за официальный homebrew-энэблер (Ko-fi и GitHub), репозитории патчей, читов и плагинов, FTP-сервер, `klog` и BinLoader для PlayStation 4.
- **flatz** (Remote Package Installer), **PackageFlow**, **Apollo Save Tool**, **FPKGi**, **gengp4**, **unfself** и **OpenOrbis** за открытые протоколы и экосистему PlayStation 4.
- **STORM TEAM** за дизайн-систему **STORM HYPER VELVET**, интеграцию со **STORM TORRENT**, инфраструктуру сборки и единые стандарты качества.
