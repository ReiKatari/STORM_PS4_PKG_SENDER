<h1 align="center">STORM PS4 PKG SENDER</h1>

<p align="center">
  <img src="logo.png" alt="STORM PS4 PKG SENDER" width="180" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Android-8B5CF6?style=for-the-badge" alt="Platform" />
  <img src="https://img.shields.io/badge/Core-Rust%20%2B%20Tokio%20%2B%20Axum-06B6D4?style=for-the-badge" alt="Rust" />
  <img src="https://img.shields.io/badge/UI-STORM%20AURORA%20FLUID-10B981?style=for-the-badge" alt="UI" />
  <img src="https://img.shields.io/badge/Target-PlayStation%204-3B82F6?style=for-the-badge" alt="PS4" />
  <img src="https://img.shields.io/badge/Locales-16%20Languages-F59E0B?style=for-the-badge" alt="Languages" />
</p>

<p align="center">
  Высокоскоростной комбайн на Rust для передачи, распаковки, бэкпорта, проверки патчей, загрузки официальных сборок GoldHEN и установки пакетов PKG на PlayStation 4 (Windows и Android) с двухпанельным FTP-проводником и менеджером сохранений.
</p>

---

## **Происхождение и архитектура**

Оригинальная высокопроизводительная разработка экосистемы **STORM SOFT**, созданная на базе асинхронного ядра Rust и графической оболочки **STORM AURORA FLUID** (WebView2 на Windows и нативный Android WebView + JNI). Объединяет поддержку протоколов Remote Package Installer, PackageFlowService, DirectPackageInstaller Payload, встроенного FTP-клиента для GoldHEN и многопоточного распаковщика архивов.

## **Технологический стек**

- **Ядро и сеть**: Rust, Tokio, Axum, Reqwest (rustls), HTTP Range Streaming с 4 МБ буферами, UDP-обнаружение консоли и чистый Rust FTP-клиент.
- **Архивы и скорость**: Memmap2, Rayon, Libdeflater (SIMD), Sevenz-rust2, Zip, Tar, Zstd, LZ4, Bzip2, XZ и Unrar.
- **Интерфейс**: Tao, Wry, Microsoft WebView2 (Windows), Android NDK / Kotlin / Gradle (Android), динамические графики, 9 тем, 13 акцентов, 10 шрифтов и 16 языков (включая RTL).
- **Данные и метаданные**: Бинарный парсер Sony Orbis PKG, param.sfo, playgo-chunk.dat, PUBTOOLINFO, Rusqlite (app.db и savedata.db), HMAC-SHA256 проверка официальных обновлений Sony и SHA-256 контроль сборок GoldHEN.

## **Ключевые возможности**

- **Кнопка-бутерброд и улучшенная карточка консоли**: Сворачиваемый боковой сайдбар, расширенная нижняя карточка с IP-адресом, активным или ручным портом, версией ПО, свободным местом, индикаторами сервисов (`12813`, `12801`, `12800`, `FTP`, `9090`) и кнопками поиска и настройки.
- **Единый 3-зонный футер**: Живая телеметрия локального HTTP-сервера, сводка очереди (файлы, объем, установленные, патчи, бэкпорты), ОЗУ процесса, потоки ЦП и режим работы (портативная или установленная).
- **Автоопределение и ручной порт**: Мгновенный поиск PS4 по UDP-маяку и HTTP-сканеру подсети с возможностью задать любой ручной порт прямо на панели отправки, в карточке PS4, на вкладке консоли или в настройках.
- **Версии, коды, языки и паспорт игры**: Отображение кода игры (`Title ID`), региона, типа (`FPKG` или `Retail`), версии, минимального ПО, SDK, даты сборки, VR-признака и обнаруженных языков (`RUS`, `EN`, `DE`, `FR` и др.) из `TITLE_XX` и `playgo-chunk.dat`.
- **Проверка установленных игр, патчей и бэкпортов**: Синхронизация списка установленных игр и DLC через HTTP или GoldHEN FTP, сверка с официальной базой обновлений Sony Orbis XML, отметки `Установлена`, `Та же версия`, `Новее`, `Старее`, `Нет базы`, `Актуальный патч`, `Есть патч`, `Совместима`, `Автобэкпорт`, `Нужен бэкпорт`.
- **Официальный загрузчик GoldHEN**: Просмотр, скачивание и распаковка любых официальных релизов строго из репозитория `GoldHEN/GoldHEN` от SiSTR0 с жестким allowlist хостов, проверкой SHA-256, фильтром под прошивку консоли, отправкой `goldhen.bin` на порт BinLoader (`9090`), экспортом и прямой ссылкой на официальную страницу Ko-fi автора для новейших бета-сборок.
- **Полный паритет функций**: Переключатель перезаписи, скрытие закрепленных записей, настройка видимости столбцов, запуск установленных игр на PS4, извлечение passcode из Base PKG, пакетный бэкпорт по своему списку прошивок, переименование файла на диске, сохранение `icon0.png`, контроль зависаний Range (20 с), автобэкпорт маленьких файлов и расписание автобэкапа сохранений.
- **Двухпанельный FTP-проводник**: Локальный ПК слева и PlayStation 4 справа, диски, быстрые переходы, рекурсивный поиск, загрузка и скачивание, предпросмотр изображений и добавление PKG прямо в очередь.
- **RuTracker PS4 и 5 порталов**: Поддержка разделов только PlayStation 4 на `RuTracker`, `dlpsgame.com`, `catorrent.net`, `ps4torrent.net`, `torfiles.ru` и `pshome.org` (с обязательной авторизацией), а также qBittorrent и Torznab.
- **Сохранения PS4 и перенос**: Реальные обложки, имена пользователей и `Account ID`, одиночный и массовый бэкап, восстановление и прямой перенос на другую консоль с поддержкой Apollo Save Tool.
- **Интерактивное обучение и канонические настройки**: Пошаговый 10-этапный гид, 9 тем, 13 акцентов, 10 шрифтов, 16 языков, зеркала обновлений GitHub и STORM GAMES WORLD и динамическое меню системного трея.

## **Скриншоты интерфейса**

<details>
<summary><b>Показать скриншоты интерфейса (нажмите, чтобы развернуть)</b></summary>

<p align="center">
  <img src="assets/screenshots/sender.png" alt="Очередь отправки PKG с языками, версиями и подсказками" width="49%" />
  <img src="assets/screenshots/goldhen.png" alt="Официальный загрузчик GoldHEN" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/tour.png" alt="Интерактивное обучение и карточка PS4" width="49%" />
  <img src="assets/screenshots/portals.png" alt="Каталог игровых порталов PS4" width="49%" />
</p>
<p align="center">
  <img src="assets/screenshots/saves.png" alt="Менеджер сохранений PS4" width="49%" />
  <img src="assets/screenshots/settings.png" alt="Настройки оформления и тем" width="49%" />
</p>

</details>

## **Поддерживаемые платформы и форматы**

- **Операционные системы**: Windows (x64, установщик и портативный архив) и Android (ARM64 и x86_64, полноэкранный режим с поддержкой Game Booster).
- **Пакеты и образы**: `PKG`, `FPKG`, `BIN` и `ELF` payload.
- **Архивы**: `ZIP`, `7Z`, `RAR`, `TAR`, `TAR.ZST`, `TAR.GZ`, `TAR.BZ2`, `TAR.XZ` и многотомные `.001`.
- **Протоколы PS4**: `STORM` (`12813`), `PackageFlow` (`12801`), `RPI` (`12800`), `DirectPackageInstaller Payload` (`9090`), `GoldHEN FTP` (`2121`), `UDP Discovery` (`12814`) и произвольный ручной порт.

## **Установка и запуск**

- **Установщик Windows**: Скачайте `STORM_PS4_PKG_SENDER_<версия>_Setup.exe` и запустите мастер установки (поддерживаются стандартная установка в `Program Files`, портативный режим, правила Брандмауэра Windows, `LongPathsEnabled` и ассоциация `.pkg`).
- **Портативная версия Windows**: Скачайте `STORM_PS4_PKG_SENDER_<версия>_Portable.zip`, распакуйте в любую папку и запустите `STORM PS4 PKG SENDER.exe`.
- **Мобильная версия Android**: Скачайте `STORM_PS4_PKG_SENDER_<версия>.apk`, установите на устройство и выдайте разрешения на доступ к файлам и уведомлениям.

## **Краткое описание на 16 языках**

<details>
<summary><b>Deutsch / English / Español / Français / Italiano / Português (Brasil) / Tiếng Việt / Беларуская / Русский / Українська / اردو / العربية / हिन्दी / বাংলা / 日本語 / 简体中文</b></summary>

- **Deutsch**: Hochgeschwindigkeits-Rust-Tool zum Übertragen, Entpacken, Backporten, Prüfen von Sony-Patches, Laden offizieller GoldHEN-Releases und Installieren von PS4-PKG-Paketen unter Windows und Android mit einklappbarer Seitenleiste, manuellem Port, Dual-Panel-FTP und Speicherstandsverwaltung.
- **English**: High-speed Rust suite for transferring, extracting, backporting, checking official Sony patches, downloading official GoldHEN builds from SiSTR0's repository, and installing PS4 PKG packages on Windows and Android with a collapsible sidebar, manual port override, dual-panel FTP explorer, and saves manager.
- **Español**: Herramienta de alta velocidad en Rust para transferir, extraer, realizar backport, comprobar parches oficiales de Sony, descargar compilaciones oficiales de GoldHEN e instalar paquetes PKG de PS4 en Windows y Android con barra lateral plegable, puerto manual, FTP de doble panel y gestor de guardados.
- **Français**: Suite rapide en Rust pour transférer, extraire, effectuer des backports, vérifier les correctifs officiels Sony, télécharger les versions officielles de GoldHEN et installer des paquets PKG PS4 sur Windows et Android avec barre latérale rétractable, port manuel, FTP double panneau et gestionnaire de sauvegardes.
- **Italiano**: Suite ad alta velocità in Rust per trasferire, estrarre, eseguire backport, verificare patch ufficiali Sony, scaricare versioni ufficiali di GoldHEN e installare pacchetti PKG PS4 su Windows e Android con barra laterale comprimibile, porta manuale, FTP a doppio pannello e gestione salvataggi.
- **Português (Brasil)**: Utilitário de alta velocidade em Rust para transferir, extrair, fazer backport, verificar patches oficiais da Sony, baixar versões oficiais do GoldHEN e instalar pacotes PKG no PS4 em Windows e Android com barra lateral recolhível, porta manual, FTP duplo e gerenciador de saves.
- **Tiếng Việt**: Bộ công cụ Rust tốc độ cao để truyền, giải nén, backport, kiểm tra bản vá Sony chính thức, tải GoldHEN chính thức và cài đặt gói PKG PS4 trên Windows và Android với thanh bên thu gọn, cổng thủ công, FTP hai bảng và quản lý save.
- **Беларуская**: Хуткасны камбайн на Rust для перадачы, распакоўкі, бэкпорта, праверкі патчаў Sony, загрузкі афіцыйных зборак GoldHEN і ўсталёўкі PKG на PlayStation 4 (Windows і Android) са згортвальным сайдбарам, ручным портам, двухпанельным FTP і менеджарам захаванняў.
- **Русский**: Высокоскоростной комбайн на Rust для передачи, распаковки, бэкпорта, проверки патчей Sony, загрузки официальных сборок GoldHEN и установки пакетов PKG на PlayStation 4 (Windows и Android) со сворачиваемым сайдбаром, ручным портом, двухпанельным FTP и менеджером сохранений.
- **Українська**: Швидкісний комбайн на Rust для передачі, розпакування, бекпорту, перевірки патчів Sony, завантаження офіційних збірок GoldHEN і встановлення PKG на PlayStation 4 (Windows і Android) зі згортальним сайдбаром, ручним портом, двопанельним FTP і менеджером збережень.
- **اردو**: ونڈوز اور اینڈرائیڈ پر PS4 PKG پیکجز کی تیز رفتار منتقلی، ان پیکنگ، بیک پورٹ، Sony پیچ کی جانچ، آفیشل GoldHEN ڈاؤن لوڈ اور سیو منیجر کے لیے Rust ٹول۔
- **العربية**: أداة سريعة بلغة Rust لنقل واستخراج وعمل backport وفحص تحديثات Sony الرسمية وتنزيل إصدارات GoldHEN الرسمية وتثبيت حزم PKG على PlayStation 4 عبر Windows و Android مع شريط جانبي قابل للطي ومنفذ يدوي ومستكشف FTP مزدوج ومدير حفظ.
- **हिन्दी**: Windows और Android पर PS4 PKG ट्रांसफर, एक्सट्रैक्शन, बैकपोर्ट, आधिकारिक Sony पैच जांच, आधिकारिक GoldHEN डाउनलोड और सेव मैनेजर के लिए तेज़ Rust टूल।
- **বাংলা**: Windows ও Android-এ PS4 PKG স্থানান্তর, এক্সট্রাক্ট, ব্যাকপোর্ট, অফিসিয়াল Sony প্যাচ যাচাই, অফিসিয়াল GoldHEN ডাউনলোড এবং সেভ ম্যানেজারের জন্য দ্রুত Rust টুল।
- **日本語**: 折りたたみサイドバー、手動ポート指定、2ペイン FTP、セーブ管理、公式 Sony パッチ確認、公式 GoldHEN 取得機能を備えた Windows および Android 向け高速 Rust 製 PS4 PKG インストーラーツールです。
- **简体中文**: 面向 Windows 与 Android 的高速 Rust PS4 PKG 工具，支持可折叠侧边栏、手动端口、双栏 FTP、存档管理、官方 Sony 补丁检测与 SiSTR0 官方 GoldHEN 下载。

</details>

## **Благодарности**

- **Rust**, **Tokio**, **Axum**, **Rayon**, **Reqwest**, **Memmap2**, **Libdeflater**, **Sevenz-rust2**, **Zip**, **Tar**, **Zstd**, **LZ4**, **Bzip2**, **XZ**, **Unrar**, **Rusqlite**, **Sysinfo** и **Librqbit** за высокопроизводительное ядро и работу с архивами и сетью.
- **Tao**, **Wry**, **Microsoft WebView2**, **Android NDK**, **Kotlin** и **Gradle** за кроссплатформенный интерфейс Windows и Android.
- **SiSTR0** и команда **GoldHEN** за официальный homebrew-энэблер, FTP-сервер и BinLoader для PlayStation 4.
- **flatz** (Remote Package Installer), **PackageFlow**, **Apollo Save Tool** и **OpenOrbis** за открытые протоколы и экосистему PlayStation 4.
- **STORM TEAM** за дизайн-систему **STORM AURORA FLUID**, инфраструктуру сборки и единые стандарты качества.
