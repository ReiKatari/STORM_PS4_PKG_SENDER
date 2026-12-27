<p align="center">
  <img src="assets/icon.png" alt="STORM PS4 PKG SENDER" width="128" height="128"/>
</p>

<h1 align="center">STORM PS4 PKG SENDER</h1>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows_%7C_Android-8b5cf6?style=for-the-badge" alt="Platform Windows | Android"/>
  <img src="https://img.shields.io/badge/Core-Rust_%2B_Tokio_%2B_Axum-06b6d4?style=for-the-badge&logo=rust&logoColor=white" alt="Core Rust + Tokio + Axum"/>
  <img src="https://img.shields.io/badge/UI-STORM_HYPER_VELVET_2.0.0-10b981?style=for-the-badge" alt="UI STORM HYPER VELVET 2.0.0"/>
  <img src="https://img.shields.io/badge/Target-PlayStation_4-3b82f6?style=for-the-badge" alt="Target PlayStation 4"/>
  <img src="https://img.shields.io/badge/Locales-16_Languages-f59e0b?style=for-the-badge" alt="Locales 16 Languages"/>
  <img src="https://img.shields.io/badge/Protocols-RPI_%7C_PackageFlow_%7C_GoldHEN_FTP-6366f1?style=for-the-badge" alt="Protocols RPI | PackageFlow | GoldHEN FTP"/>
</p>

## Описание

**STORM PS4 PKG SENDER** - высокоскоростной комбайн на Rust для передачи, потоковой установки, распаковки, бэкпорта, проверки патчей, управления экосистемой GoldHEN и установки пакетов PKG на PlayStation 4 (Windows и Android) с двухпанельным FTP-проводником, живым журналом ядра и менеджером сохранений.

<details>
<summary><strong>Скриншоты интерфейса</strong></summary>

<p align="center">
  <img src="assets/screenshots/backport.png" alt="Бэкпорт на 61 прошивку и интерактивный редактор param.sfo" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/goldhen.png" alt="Официальный загрузчик GoldHEN с Ko-fi SiSTR0 и GitHub" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/guide.png" alt="Интерактивная инструкция с главами и калиброванной подсветкой" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/portals.png" alt="Каталог игровых порталов PS4 и FPKGi" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/rutracker.png" alt="RuTracker PS4 в режиме обложек с адаптивной пагинацией" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/saves.png" alt="Менеджер сохранений PS4 с проверкой keystone" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/sender.png" alt="Очередь отправки PKG с температурами, томами, PRO/HDR и статусами" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/settings.png" alt="Настройки оформления STORM HYPER VELVET 2.0.0 с 9 темами и 11 шрифтами" width="900"/>
</p>
<p align="center">
  <img src="assets/screenshots/tour.png" alt="Интерактивный 10-шаговый тур по интерфейсу приложения" width="900"/>
</p>

</details>

## Происхождение и форки

Оригинальная высокопроизводительная разработка экосистемы **STORM SOFT**, созданная на базе асинхронного ядра Rust и утвержденного дизайна **STORM HYPER VELVET 2.0.0** (WebView2 на Windows и нативный Android WebView + JNI). Объединяет поддержку протоколов Remote Package Installer, PackageFlowService, DirectPackageInstaller Payload, встроенного FTP-клиента для GoldHEN, TCP-потока `klog` и многопоточного распаковщика архивов.

## Описание технологического стека

- **Ядро и сеть**: Rust, Tokio, Axum с заголовками безопасности, `TCP_NODELAY`, HTTP Range Streaming (до 4 МБ на буфер), виртуальные источники (`Split PKG`, `ZIP Store`, `Proxy URL`), эндпоинт `/api/catalog`, UDP-обнаружение консоли, URI-обработчик `storm://` и чистый Rust FTP-клиент.
- **Архивы и скорость**: Memmap2, Rayon, Libdeflater (SIMD), Sevenz-rust2, Zip, Tar, Zstd, LZ4, Bzip2, XZ и Unrar (`RAR` на Windows).
- **Интерфейс**: Tao, Wry, Microsoft WebView2 (Windows с памятью позиции и размеров окна и нативной поддержкой Windows 11 Snap Layouts), Android NDK / Kotlin / Gradle (Android с поддержкой внешнего OTG через SAF), дизайн-система **STORM HYPER VELVET 2.0.0** (плотность `HYPER COMPACT PRO`, бархатное выделение `VELVET NEUMORPH`, тонкая 1px огранка полей, жирные названия полей и столбцов, гармоничные кнопки с белым текстом `#ffffff`, плитки иконок до 3 строк с автоподстройкой размера, единая синхронизация оформления `%AppData%\STORM\ecosystem_profile.json`, 9 тем, 13 акцентов, 11 встроенных шрифтов с `Century Gothic` по умолчанию, цветные векторные иконки с палитрой `DAY` по WCAG AA и 16 языков с поддержкой RTL).
- **Данные и метаданные**: Бинарный парсер Sony Orbis PKG (строгий `is_fpkg`, `PRO`, `HDR`, `VR`, `keystone`), интерактивный редактор `param.sfo` без полной пересборки, `playgo-chunk.dat`, `PUBTOOLINFO`, Rusqlite (`app.db`), HMAC-SHA256 проверка официальных обновлений Sony с `changeinfo.xml`, встроенный оффлайн-индекс RuTracker PS4, обход блокировок DoH и TLS SNI Split и SHA-256 контроль сборок GoldHEN.

## Ключевые возможности

- **Потоковая установка без временных файлов**: Прямая отправка многотомных Split PKG, нежатых файлов внутри `.zip` (`Store`) и удаленных HTTP/HTTPS-ссылок (`Proxy URL`), а также встроенная раздача `/api/catalog` для консоли STORM PS4 PKG INSTALLER.
- **Кнопка-бутерброд и карточка консоли с температурами**: Сворачиваемый сайдбар, нижняя карточка PS4 с IP, портом, прошивкой, температурами APU и SoC, томами хранения (внутренний и внешний), индикаторами сервисов (`12813`, `12801`, `12800`, `FTP`, `9090`) и кнопками поиска и настройки.
- **Интеллектуальный контроль очереди**: Автоматическая проверка связки Base и Update по хэшу `keystone` (предупреждение о конфликте `CE-36434-0`), детектор дубликатов патчей и несовпадений регионов, бейджи `PRO`, `HDR`, `VR`, глубокий валидатор PKG, кликабельная расшифровка кодов ошибок PS4 и действия после завершения очереди (уведомление на ТВ, режим покоя PS4, сон ПК).
- **Интеграция со STORM TORRENT**: Живая панель состояния и управления загрузками внутри раздела загрузок со строгой изоляцией именно файлов PS4 и PS4 Pro (автоисключение сторонних торрентов), автоматическая передача magnet-ссылок и торрентов из RuTracker и игровых порталов, фоновый автоимпорт завершенных загрузок и быстрые кнопки отправки.
- **Экостема GoldHEN и сервисные утилиты**: Загрузчик официальных релизов SiSTR0 с Ko-fi (включая встроенное окно загрузки и импорт локальных архивов) и архив релизов GitHub с проверкой SHA-256, патчи 60 FPS и читы, редактор `config.ini` (включая порог кулера 60-79 C), менеджер плагинов и `plugins.ini`, живой просмотр `klog` (`TCP 3232`), бэкап и восстановление баз данных (`app.db`, `addcont.db`), проверка и установка блокера обновлений, дамп установленных игр на ПК и управление питанием консоли.
- **Бэкпорт, редактор SFO, remarry, keystone и USB**: Поддержка всех 61 прошивок PlayStation 4 (расширенный пресет `Популярные HEN` на 24 прошивки и широкая сетка выбора в 3 колонки), патчинг Fake SELF и `PT_NOTE` в памяти (`PT_SCE_PROCPARAM`, `PT_SCE_MODULE_PARAM`) с резервным вызовом `unfself` для Retail/сжатых SELF и обработкой `.elf`, одиночный и пакетный бэкпорт с однократной распаковкой и живым прогресс-баром, интерактивное редактирование `param.sfo` прямо внутри PKG, рекурсивное сохранение `keystone` и `right.sprx`, генерация проектов через `gengp4_app` и `gengp4_patch`, извлечение passcode из Base PKG, привязка обновлений к базе и помощник подготовки USB/exFAT-дисков.
- **RuTracker PS4, 5 порталов и FPKGi JSON**: Мгновенный поиск по встроенному оффлайн-индексу RuTracker PS4, режим обложек (`Обложки / Список`) и адаптивная пагинация с закрепленной нижней панелью навигации, живое обновление с обходом Cloudflare (DoH и TLS SNI Split), разделы PlayStation 4 на `dlpsgame.com`, `catorrent.net`, `ps4torrent.net`, `torfiles.ru` и `pshome.org` (с авторизацией и подкатегориями), группировка источников и зеркал, пакетная загрузка и распаковка многотомных архивов, а также загрузчик JSON-лент `FPKGi` с прямой потоковой постановкой в очередь.
- **Сохранения, трофеи и перенос**: Отображение наличия `keystone`, опциональное включение трофеев в ZIP-копии, одиночный и массовый бэкпорт/бэкап, восстановление и перенос на другую консоль с Apollo Save Tool и проверкой риска `CE-33116-4`.
- **Двухпанельный FTP-проводник**: ПК слева и PlayStation 4 справа, диски (включая USB OTG на Android), быстрые пути, рекурсивный поиск, предпросмотр изображений и отправка PKG в очередь.
- **Интерактивное руководство и канонические настройки**: Встроенный раздел «Инструкция» с главами, полноразмерными скриншотами, калиброванной подсветкой и живым 10-шаговым туром, локализованное контекстное меню трея, 4 канонические вкладки настроек с живым предпросмотром (9 тем, 13 акцентов, 11 шрифтов с `Century Gothic` по умолчанию, автосинхронизация `%AppData%\STORM\ecosystem_profile.json`), 16 языков, масштаб 75%-200%, память позиции окна и Windows 11 Snap Layouts, а также двойное зеркало обновлений (GitHub и STORM GAMES WORLD) с проверкой SHA-256 и цифровой подписи Authenticode.

## Поддерживаемые платформы и форматы

- **Операционные системы**: Windows (x64, установщик и портативный архив) и Android (ARM64 и x86_64, полноэкранный режим с поддержкой внешнего USB OTG). Встроенный клиент `librqbit` и распаковка `RAR` (`unrar`) доступны на Windows; на Android поддерживаются удаленное управление **STORM TORRENT** / **qBittorrent**, потоковая передача `HTTP`/`FPKGi` и архивы `ZIP`, `7Z`, `TAR`, `ZST`, `GZ`, `BZ2`, `XZ`.
- **Пакеты и образы**: `PKG`, `FPKG`, многотомные Split PKG, `ZIP` (`Store`), прямые `HTTP/HTTPS` URL, `FPKGi JSON`, `BIN` и `ELF` payload.
- **Архивы**: `ZIP`, `7Z`, `RAR`, `TAR`, `TAR.ZST`, `TAR.GZ`, `TAR.BZ2`, `TAR.XZ` и многотомные `.001`.
- **Протоколы PS4**: `STORM` (`12813`), `PackageFlow` (`12801`), `RPI` (`12800`), `DirectPackageInstaller Payload` (`9090`), `GoldHEN FTP` (`2121`), `klog` (`3232`), `UDP Discovery` (`12814`) и произвольный ручной порт.

## Установка и запуск

- **Установщик Windows (`Setup.exe`)**: Скачайте инсталлятор `Setup.exe` со страницы релизов и запустите мастер установки (стандартная установка в `Program Files`, портативный режим, правила Брандмауэра Windows, `LongPathsEnabled` и ассоциация `.pkg`).
- **Портативная сборка Windows (`Portable.zip`)**: Скачайте архив `Portable.zip`, распакуйте его в любую удобную папку и запустите `STORM PS4 PKG SENDER.exe`.
- **Мобильное приложение Android (`.apk`)**: Скачайте `.apk`, установите пакет на устройство Android и выдайте разрешения на доступ к файлам и уведомлениям.
- **Сборка из исходного кода**: При наличии установленного инструментария Rust (`cargo`) и Android NDK/Gradle (для мобильной сборки) выполните `cargo build --release` в корне репозитория.

## Благодарности

- **Программы и утилиты**: Системные и консольные инструменты экосистемы PS4 (GoldHEN от SiSTR0, Apollo Save Tool, unfself, gengp4_app, gengp4_patch, STORM PS4 PKG INSTALLER, STORM TORRENT, qBittorrent).
- **Технологии и библиотеки**: Rust, Tokio, Axum, Tower-HTTP, Reqwest, Memmap2, Rayon, Libdeflater, Sevenz-rust2, Zip, Tar, Zstd, LZ4, Bzip2, XZ, Unrar, Rusqlite, Tao, Wry, Microsoft WebView2, Android NDK, Kotlin и Gradle.
- **Форматы и сервисы**: Sony Orbis PKG/FPKG, FPKGi JSON, RuTracker PS4, dlpsgame.com, catorrent.net, ps4torrent.net, torfiles.ru, pshome.org, Ko-fi и GitHub Releases.
- **Дизайн-система и экосистема**: Дизайн-система STORM HYPER VELVET 2.0.0, синхронизация профиля оформления STORM и двойное зеркало обновлений GitHub / STORM GAMES WORLD.

## Локализация и описание на 16 языках

<details>
<summary><strong>Deutsch</strong></summary>

<div>

**Schnelle Rust-Suite für PS4-PKG-Streaming, FSELF-Backporting, Remarry/Keystone-Tools, offiziellen GoldHEN-Hub, Live-klog, DB-Backup, duales FTP und Spielstand-Transfer unter Windows und Android.**

- Direktes PS4-PKG-Streaming ohne temporäre Dateien aus Split-PKG, Store-ZIP und HTTP/HTTPS-URLs inklusive `/api/catalog`.
- FSELF-Backporting für alle 61 PS4-Firmwares, interaktiver `param.sfo`-Editor, Update-Remarry, `keystone`-Extraktion und USB/exFAT-Helfer.
- Offizieller GoldHEN-Hub mit SHA-256-Prüfung, 60-FPS-Patches, Cheats, `config.ini`- und `plugins.ini`-Editor, Live-`klog` und DB-Backup.
- Offline-RuTracker-PS4-Index, 5 Spieleportale, FPKGi-JSON-Feeds, Cloudflare-Umgehung (DoH/TLS SNI Split) und STORM-TORRENT-Integration.
- Dual-Pane-FTP-Explorer (inklusive USB OTG unter Android) sowie Spielstand- und Trophäen-Manager mit `keystone`-Prüfung.

Laden Sie `Setup.exe` oder `Portable.zip` für Windows bzw. das `.apk`-Paket für Android herunter und starten Sie die Anwendung.

</div>

</details>

<details>
<summary><strong>English</strong></summary>

<div>

**High-speed Rust suite for PS4 PKG streaming, FSELF backporting, remarry and keystone tools, official GoldHEN hub, live klog, DB backup, dual FTP, and saves/trophies management on Windows and Android.**

- Direct zero-temp-file PKG streaming from multi-part Split PKG, Store ZIP archives, and HTTP/HTTPS proxy URLs with `/api/catalog`.
- FSELF backporting across all 61 PS4 firmwares, interactive `param.sfo` editor, update remarry, `keystone` preservation, and USB/exFAT preparation.
- Official GoldHEN hub with SHA-256 verification, 60 FPS patches, cheats, `config.ini` and `plugins.ini` editors, live `klog`, and database backup/restore.
- Offline RuTracker PS4 index, 5 gaming portals, FPKGi JSON feeds, Cloudflare bypass (DoH and TLS SNI Split), and isolated STORM TORRENT integration.
- Dual-pane FTP explorer (with Android USB OTG support) and saves/trophies manager with `keystone` and `CE-33116-4` risk checks.

Download `Setup.exe` or `Portable.zip` for Windows, or the `.apk` package for Android from the releases page and launch the app.

</div>

</details>

<details>
<summary><strong>Español</strong></summary>

<div>

**Suite rápida en Rust para envío y streaming PKG de PS4, backport FSELF, remarry y keystone, centro oficial GoldHEN, klog en vivo, respaldo de BD, FTP doble y gestión de guardados en Windows y Android.**

- Instalación por streaming directo sin archivos temporales desde Split PKG, ZIP Store y URLs HTTP/HTTPS con `/api/catalog`.
- Backport FSELF para los 61 firmwares de PS4, editor interactivo de `param.sfo`, remarry de parches, extracción de `keystone` y preparación USB/exFAT.
- Centro oficial GoldHEN con verificación SHA-256, parches de 60 FPS, trucos, editores de `config.ini` y `plugins.ini`, `klog` en vivo y respaldo de BD.
- Índice offline de RuTracker PS4, 5 portales de juegos, feeds FPKGi JSON, evasión de Cloudflare e integración aislada con STORM TORRENT.
- Explorador FTP de doble panel (con soporte USB OTG en Android) y gestor de guardados y trofeos con verificación de `keystone`.

Descarga `Setup.exe` o `Portable.zip` para Windows, o el archivo `.apk` para Android desde la página de lanzamientos y ejecuta la aplicación.

</div>

</details>

<details>
<summary><strong>Français</strong></summary>

<div>

**Suite rapide en Rust pour l'envoi et le streaming PKG PS4, le backport FSELF, les outils remarry et keystone, le hub officiel GoldHEN, le klog en direct, la sauvegarde BD, le FTP double et les sauvegardes sur Windows et Android.**

- Installation en streaming direct sans fichiers temporaires depuis Split PKG, ZIP Store et URLs HTTP/HTTPS avec `/api/catalog`.
- Backport FSELF pour les 61 firmwares PS4, éditeur interactif `param.sfo`, remarry de mises à jour, préservation `keystone` et assistant USB/exFAT.
- Hub officiel GoldHEN avec vérification SHA-256, patchs 60 FPS, cheats, éditeurs `config.ini` et `plugins.ini`, `klog` en direct et sauvegarde BD.
- Index hors ligne RuTracker PS4, 5 portails PS4, flux FPKGi JSON, contournement Cloudflare (DoH et TLS SNI Split) et intégration STORM TORRENT.
- Explorateur FTP double panneau (avec support USB OTG sur Android) et gestionnaire de sauvegardes et trophées avec contrôle `keystone`.

Téléchargez `Setup.exe` ou `Portable.zip` pour Windows, ou le paquet `.apk` pour Android depuis les releases et lancez l'application.

</div>

</details>

<details>
<summary><strong>Italiano</strong></summary>

<div>

**Suite veloce in Rust per streaming PKG PS4, backport FSELF, strumenti remarry/keystone, hub ufficiale GoldHEN, klog live, backup DB, FTP doppio e gestione salvataggi su Windows e Android.**

- Streaming PKG diretto senza file temporanei da Split PKG, ZIP Store e URL HTTP/HTTPS con catalogo `/api/catalog` integrato.
- Backport FSELF per tutti i 61 firmware PS4, editor interattivo `param.sfo`, remarry aggiornamenti, gestione `keystone` e preparazione USB/exFAT.
- Hub ufficiale GoldHEN con verifica SHA-256, patch 60 FPS, cheat, editor `config.ini` e `plugins.ini`, `klog` dal vivo e backup database.
- Indice offline RuTracker PS4, 5 portali di gioco, feed FPKGi JSON, bypass Cloudflare (DoH e TLS SNI Split) e integrazione STORM TORRENT.
- Esplora FTP a doppio pannello (con supporto USB OTG su Android) e gestore salvataggi e trofei con verifica `keystone`.

Scarica `Setup.exe` o `Portable.zip` per Windows oppure il pacchetto `.apk` per Android dalla pagina delle release e avvia l'app.

</div>

</details>

<details>
<summary><strong>Português (Brasil)</strong></summary>

<div>

**Suíte rápida em Rust para streaming PKG de PS4, backport FSELF, ferramentas remarry e keystone, hub oficial GoldHEN, klog ao vivo, backup de BD, FTP duplo e gerenciamento de saves no Windows e Android.**

- Streaming direto de PKG sem arquivos temporários a partir de Split PKG, ZIP Store e URLs HTTP/HTTPS com `/api/catalog`.
- Backport FSELF para todos os 61 firmwares de PS4, editor interativo de `param.sfo`, remarry de atualizações, preservação de `keystone` e preparo USB/exFAT.
- Hub oficial GoldHEN com verificação SHA-256, patches de 60 FPS, cheats, editores `config.ini` e `plugins.ini`, `klog` ao vivo e backup de banco de dados.
- Índice offline do RuTracker PS4, 5 portais de jogos, feeds FPKGi JSON, contorno de Cloudflare (DoH e TLS SNI Split) e integração STORM TORRENT.
- Explorador FTP de painel duplo (com suporte a USB OTG no Android) e gerenciador de saves e troféus com verificação de `keystone`.

Baixe `Setup.exe` ou `Portable.zip` para Windows, ou o arquivo `.apk` para Android na página de lançamentos e execute o aplicativo.

</div>

</details>

<details>
<summary><strong>Tiếng Việt</strong></summary>

<div>

**Bộ công cụ Rust tốc độ cao để truyền trực tiếp PKG PS4, backport FSELF, công cụ remarry/keystone, trung tâm GoldHEN chính thức, klog trực tiếp, sao lưu CSDL, FTP hai bảng và quản lý save trên Windows và Android.**

- Truyền phát trực tiếp PKG không cần tệp tạm từ Split PKG, ZIP Store và liên kết HTTP/HTTPS kèm `/api/catalog`.
- Backport FSELF cho toàn bộ 61 firmware PS4, trình sửa `param.sfo` trực quan, ghép nối bản vá remarry, giữ `keystone` và chuẩn bị USB/exFAT.
- Trung tâm GoldHEN chính thức có kiểm tra SHA-256, bản vá 60 FPS, cheat, trình sửa `config.ini` và `plugins.ini`, `klog` trực tiếp và sao lưu CSDL.
- Chỉ mục RuTracker PS4 ngoại tuyến, 5 cổng game, nguồn FPKGi JSON, vượt Cloudflare (DoH và TLS SNI Split) và tích hợp STORM TORRENT.
- Trình quản lý FTP hai bảng (hỗ trợ USB OTG trên Android) và trình quản lý save/cúp có kiểm tra `keystone`.

Tải xuống `Setup.exe` hoặc `Portable.zip` cho Windows, hoặc tệp `.apk` cho Android từ trang phát hành rồi khởi chạy ứng dụng.

</div>

</details>

<details>
<summary><strong>Беларуская</strong></summary>

<div>

**Хуткасны камбайн на Rust для патокавай адпраўкі PKG на PS4, бэкпорту FSELF, інструментаў remarry і keystone, афіцыйнага хаба GoldHEN, жывога klog, бэкапу БД, двухпанельнага FTP і захаванняў.**

- Патокавая ўстаноўка Split PKG, несціснутых ZIP (`Store`) і HTTP/HTTPS-спасылак без часовых файлаў з убудаванай раздачай `/api/catalog`.
- Бэкпорт FSELF на ўсе 61 прашыўку PlayStation 4, інтэрактыўны рэдактар `param.sfo`, remarry, `keystone` і падрыхтоўка USB/exFAT.
- Афіцыйны хаб GoldHEN з праверкай SHA-256, патчамі 60 FPS, чытамі, рэдактарам `config.ini`, плагінамі, жывым `klog` і бэкапам БД.
- Інтэграцыя са STORM TORRENT, афлайн-індэкс RuTracker PS4, 5 гульнявых парталаў і стужкі FPKGi JSON з абыходам Cloudflare.
- Двухпанельны FTP-правадыр (уключаючы USB OTG на Android) і менеджар захаванняў і трафеяў з кантролем `keystone`.

Спампуйце `Setup.exe`, партатыўны архіў `Portable.zip` для Windows або мабільны пакет `.apk` для Android і запусціце праграму.

</div>

</details>

<details>
<summary><strong>Русский</strong></summary>

<div>

**Высокоскоростной комбайн на Rust для потоковой отправки PKG на PS4, бэкпорта FSELF, инструментов remarry и keystone, официального хаба GoldHEN, живого klog, бэкапа БД, двухпанельного FTP и сохранений с трофеями.**

- Потоковая установка Split PKG, нежатых ZIP (`Store`) и HTTP/HTTPS-ссылок без временных файлов с раздачей каталога `/api/catalog`.
- Бэкпорт FSELF на 61 прошивку PlayStation 4, интерактивный редактор `param.sfo`, remarry обновлений, сохранение `keystone` и подготовка USB/exFAT.
- Официальный хаб GoldHEN с проверкой SHA-256, патчами 60 FPS, читами, редактором `config.ini` и `plugins.ini`, живым `klog` и бэкапом баз данных.
- Оффлайн-индекс RuTracker PS4, 5 игровых порталов, ленты FPKGi JSON, обход Cloudflare (DoH и TLS SNI Split) и изолированная интеграция со STORM TORRENT.
- Двухпанельный FTP-проводник (включая USB OTG на Android) и менеджер сохранений и трофеев с проверкой `keystone`.

Скачайте `Setup.exe` или `Portable.zip` для Windows либо пакет `.apk` для Android со страницы релизов и запустите приложение.

</div>

</details>

<details>
<summary><strong>Українська</strong></summary>

<div>

**Швидкісний комбайн на Rust для потокової відправки PKG на PS4, бекпорту FSELF, інструментів remarry і keystone, офіційного хаба GoldHEN, живого klog, бекапу БД, двопанельного FTP і збережень.**

- Потокове встановлення Split PKG, нестиснених ZIP (`Store`) та HTTP/HTTPS-посилань без тимчасових файлів із роздачею каталогу `/api/catalog`.
- Бекпорт FSELF на 61 прошивку PlayStation 4, інтерактивний редактор `param.sfo`, remarry оновлень, збереження `keystone` та підготовка USB/exFAT.
- Офіційний хаб GoldHEN із перевіркою SHA-256, патчами 60 FPS, читами, редактором `config.ini` та `plugins.ini`, живим `klog` і бекапом баз даних.
- Офлайн-індекс RuTracker PS4, 5 ігрових порталів, стрічки FPKGi JSON, обхід Cloudflare (DoH та TLS SNI Split) і інтеграція зі STORM TORRENT.
- Двопанельний FTP-провідник (включно з USB OTG на Android) і менеджер збережень та трофеїв із перевіркою `keystone`.

Завантажте `Setup.exe` або `Portable.zip` для Windows чи пакет `.apk` для Android зі сторінки релізів і запустіть застосунок.

</div>

</details>

<details>
<summary><strong>اردو</strong></summary>

<div dir="rtl">

**ونڈوز اور اینڈرائیڈ پر PS4 PKG اسٹریمنگ، FSELF بیک پورٹ، keystone ٹولز، آفیشل GoldHEN ہب، لائیو klog، ڈیٹا بیس بیک اپ، ڈوئل FTP اور سیو مینیجر کے لیے تیز رفتار Rust سوٹ۔**

- بغیر عارضی فائلوں کے Split PKG، Store ZIP اور HTTP/HTTPS لنکس سے براہ راست PKG اسٹریمنگ اور `/api/catalog` کی فراہمی۔
- تمام 61 PS4 فرم ویئرز کے لیے FSELF بیک پورٹ، انٹرایکٹو `param.sfo` ایڈیٹر، اپڈیٹ ریمیری، `keystone` محفوظی اور USB/exFAT تیاری۔
- SHA-256 تصدیق کے ساتھ آفیشل GoldHEN ہب، 60 FPS پیچز، چیٹس، `config.ini` و `plugins.ini` ایڈیٹرز، لائیو `klog` اور ڈیٹا بیس بیک اپ۔
- آف لائن RuTracker PS4 انڈیکس، 5 گیمنگ پورٹلز، FPKGi JSON فیڈز، Cloudflare بائی پاس اور STORM TORRENT انضمام۔
- ڈوئل پین FTP ایکسپلورر (Android پر USB OTG سپورٹ کے ساتھ) اور `keystone` جانچ کے ساتھ سیو و ٹرافی مینیجر۔

ریلیز پیج سے Windows کے لیے `Setup.exe` یا `Portable.zip`، یا Android کے لیے `.apk` ڈاؤن لوڈ کریں اور ایپ چلائیں۔

</div>

</details>

<details>
<summary><strong>العربية</strong></summary>

<div dir="rtl">

**أداة سريعة بلغة Rust لبث حزم PKG لـ PS4 وعمل backport و FSELF وأدوات remarry و keystone ومركز GoldHEN الرسمي و klog المباشر ونسخ قواعد البيانات ومستكشف FTP المزدوج ومدير الحفظ.**

- بث مباشر لحزم PKG عبر Split PKG و ZIP غير المضغوط وروابط HTTP/HTTPS دون ملفات مؤقتة مع خدمة فهرس `/api/catalog`.
- أدوات FSELF Backport لجميع إصدارات PS4 (61 نظاما) مع محرر `param.sfo` وربط التحديثات واستخراج `keystone`.
- مركز GoldHEN الرسمي مع تحميل الإصدارات وفحص SHA-256 وتصحيحات 60 FPS والغش وتحرير `config.ini` و `plugins.ini` و `klog` المباشر.
- متصفح RuTracker PS4 غير المتصل و 5 بوابات ألعاب وتغذيات FPKGi JSON وتكامل STORM TORRENT مع تجاوز Cloudflare.
- مدير الحفظ والجوائز مع فحص `keystone` ومستكشف FTP مزدوج اللوحات مع دعم USB OTG على Android.

حمّل حزمة `Setup.exe` أو `Portable.zip` لنظام Windows أو ملف `.apk` لنظام Android من صفحة الإصدارات وشغّل التطبيق مباشرة.

</div>

</details>

<details>
<summary><strong>हिन्दी</strong></summary>

<div>

**Windows और Android पर PS4 PKG स्ट्रीमिंग, FSELF बैकपोर्ट, keystone टूल, आधिकारिक GoldHEN हब, लाइव klog, डेटाबेस बैकअप, डुअल FTP और सेव मैनेजर के लिए तेज़ Rust सूट।**

- बिना अस्थायी फ़ाइलों के Split PKG, Store ZIP और HTTP/HTTPS लिंक से सीधा PKG स्ट्रीमिंग और `/api/catalog` होस्टिंग।
- सभी 61 PS4 फर्मवेयर के लिए FSELF बैकपोर्ट, इंटरैक्टिव `param.sfo` संपादक, पैच रीमैरी, `keystone` सुरक्षा और USB/exFAT तैयारी।
- SHA-256 सत्यापन के साथ आधिकारिक GoldHEN हब, 60 FPS पैच, चीट्स, `config.ini` व `plugins.ini` संपादक, लाइव `klog` और डेटाबेस बैकअप।
- ऑफ़लाइन RuTracker PS4 इंडेक्स, 5 गेमिंग पोर्टल, FPKGi JSON फ़ीड, Cloudflare बाईपास और STORM TORRENT एकीकरण।
- डुअल-पेन FTP एक्सप्लोरर (Android पर USB OTG सपोर्ट सहित) और `keystone` जांच के साथ सेव व ट्रॉफी मैनेजर।

रिलीज़ पेज से Windows के लिए `Setup.exe` या `Portable.zip`, या Android के लिए `.apk` डाउनलोड करें और ऐप चलाएं।

</div>

</details>

<details>
<summary><strong>বাংলা</strong></summary>

<div>

**Windows ও Android-এ PS4 PKG স্ট্রিমিং, FSELF ব্যাকপোর্ট, keystone টুল, অফিসিয়াল GoldHEN হাব, লাইভ klog, ডেটাবেস ব্যাকআপ, ডুয়াল FTP ও সেভ ম্যানেজারের জন্য দ্রুত Rust স্যুট।**

- কোনো অস্থায়ী ফাইল ছাড়াই Split PKG, স্টোর ZIP এবং HTTP/HTTPS লিঙ্ক থেকে সরাসরি PKG স্ট্রিমিং ও `/api/catalog` পরিবেশন।
- ৬১টি PS4 ফার্মওয়্যারের জন্য FSELF ব্যাকপোর্ট, ইন্টারেক্টিভ `param.sfo` এডিটর, remarry, `keystone` এবং USB/exFAT প্রস্তুতি।
- SHA-256 যাচাইকরণসহ অফিসিয়াল GoldHEN হাব, 60 FPS প্যাচ, চিট, `config.ini` ও `plugins.ini` এডিটর, লাইভ `klog` এবং ডেটাবেস ব্যাকআপ।
- অফলাইন RuTracker PS4 সূচক, ৫টি গেম পোর্টাল, FPKGi JSON ফিড, Cloudflare বাইপাস ও STORM TORRENT সংযোগ।
- দ্বৈত-প্যানেল FTP এক্সপ্লোরার (Android-এ USB OTG সমর্থনসহ) এবং `keystone` পরীক্ষাসহ সেভ ও ট্রফি ম্যানেজার।

রিলিজ পাতা থেকে Windows-এর জন্য `Setup.exe` বা `Portable.zip` অথবা Android-এর জন্য `.apk` ডাউনলোড করে চালু করুন।

</div>

</details>

<details>
<summary><strong>日本語</strong></summary>

<div>

**Windows と Android 向けの高速 Rust 製 PS4 PKG ツール。分割・ZIP・URL ストリーム送信、FSELF バックポート、結合・keystone 管理、公式 GoldHEN ハブ、ライブ klog、DB 保存、2 ペイン FTP、セーブ・トロフィー管理を搭載。**

- 一時ファイルなしで Split PKG、非圧縮 ZIP (`Store`)、HTTP/HTTPS URL から直接 PKG をストリーミング送信し、`/api/catalog` 配信にも対応。
- 全 61 バージョンの PS4 ファームウェア向け FSELF バックポート、対話型 `param.sfo` エディタ、アップデート結合、`keystone` 保持、USB/exFAT 準備機能を搭載。
- SHA-256 検証付き公式 GoldHEN ハブ、60 FPS パッチ、チート、`config.ini` と `plugins.ini` 編集、ライブ `klog`、DB バックアップ・復元に対応。
- オフライン RuTracker PS4 索引、5 つのゲームポータル、FPKGi JSON フィード、Cloudflare 回避 (DoH/TLS SNI Split)、STORM TORRENT 連携を実装。
- 2 ペイン FTP エクスプローラー (Android の USB OTG 対応) と `keystone` 検証付きセーブ・トロフィー管理機能を搭載。

リリースページから Windows 用の `Setup.exe` または `Portable.zip`、もしくは Android 用の `.apk` をダウンロードして起動してください。

</div>

</details>

<details>
<summary><strong>简体中文</strong></summary>

<div>

**面向 Windows 与 Android 的高速 Rust PS4 PKG 套件，支持分卷/ZIP/URL 直链推流、FSELF 降级、重配对与 keystone、官方 GoldHEN 生态中心、实时 klog、数据库备份、双栏 FTP 及存档奖杯管理。**

- 支持多卷 Split PKG、未压缩 ZIP (`Store`) 及 HTTP/HTTPS 链接的零临时文件流式推流，并内置 `/api/catalog` 目录分发。
- 覆盖全部 61 个 PS4 固件版本的 FSELF 降级、交互式 `param.sfo` 编辑、补丁重配对、`keystone` 提取保留与 USB/exFAT 磁盘准备。
- 集成 SHA-256 校验的官方 GoldHEN 中心，支持 60 FPS 补丁、金手指、`config.ini` 与 `plugins.ini` 编缉、实时 `klog` 及数据库备份恢复。
- 内置离线 RuTracker PS4 索引、5 大游戏站点、FPKGi JSON 源、Cloudflare 绕过 (DoH 与 TLS SNI Split) 及隔离的 STORM TORRENT 联动。
- 双栏 FTP 文件管理器 (支持 Android 外接 USB OTG) 及带有 `keystone` 风险检测的存档与奖杯管理器。

在发布页面下载适用于 Windows 的 `Setup.exe` 或 `Portable.zip`，或下载适用于 Android 的 `.apk` 安装包并运行即可。

</div>

</details>
