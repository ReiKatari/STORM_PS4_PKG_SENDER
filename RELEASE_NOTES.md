> **Релиз 2.1.0** - *Масштабное обновление функционала: кнопка-бутерброд сворачиваемого сайдбара, улучшенная карточка PS4 (IP, порт, ПО, место и сервисы), ручной порт, языки/версии/коды/паспорт игр, проверка установленных игр и официальных патчей Sony, загрузчик официальных релизов GoldHEN (SiSTR0), двухпанельный FTP-проводник, полный паритет возможностей прежней версии, единый 3-зонный футер и канонические настройки.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Einklappbare Seitenleiste und Konsolenkarte**: Hamburger-Schalter oben links, erweiterte PS4-Karte (IP, aktiver/manueller Port, Firmware, freier Speicher, Dienste) und einheitliche 3-Zonen-Statusleiste.
- **Spieleinformationen, Sprachen und Patch-Prüfung**: Anzeige von Title ID, Region, FPKG/Retail, Version, Mindest-FW, SDK, VR und Sprachen (`RUS` usw.) sowie Abgleich mit installierten PS4-Spielen, offiziellen Sony-Orbis-Patches und Backport-Hinweisen.
- **Offizieller GoldHEN-Downloader**: Schnelles Laden und Entpacken ausschließlich von `github.com/GoldHEN/GoldHEN` mit SHA-256-Prüfung, Firmware-Filter und 1-Klick-Versand an Port 9090.
- **Funktionen aus früheren Versionen**: Überschreiben-Schalter, angepinnte Elemente ausblenden, Spaltenauswahl, Spiel starten, Passcode aus Base PKG, Batch-Backport, Dual-Panel-FTP, Bildvorschau, automatisches Save-Backup und 20-Sekunden-Range-Watchdog.

### Vollständige Änderungsliste

- `src/models.rs`, `src/services/pkg.rs`, `src/services/backport.rs`: Sony Orbis BCD-Kodierung, Sprachenerkennung (`TITLE_00..30`, `playgo-chunk.dat`), `PUBTOOLINFO`-Metadaten, Passcode-Extraktion und Batch-Backport.
- `src/services/patches.rs`, `src/services/goldhen.rs`: HMAC-SHA256 Sony-Patch-Prüfung (24h Cache) und strenges Allowlist-Downloadmodul für GoldHEN.
- `src/services/ps4_client.rs`, `src/services/updater.rs`, `src/ipc.rs`, `src/tray.rs`, `src/main.rs`: Manueller Port, Spielstart, HTTP/FTP-Bestandsscan, Dual-Mirror-Updater (GitHub und SGW), dynamisches Tray-Menü (9 Themen, 16 Sprachen) und Beenden-Dialog.
- `ui/*`, `android/*`, `installer/*`: Einheitliche Einstellungen, About-Tab, 10-Schritte-Tour, Game-Booster-Metadaten, `versionCode=20100`, aktualisierte Screenshots und Dokumentation.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Hamburger sidebar, console card, and unified footer**: Added collapsible left navigation rail, upgraded bottom PS4 card (IP, active/manual port, firmware, free space, live port badges, Find and Configure buttons), and 3-zone telemetry footer.
- **Rich game metadata, manual port, and advisories**: Displays Title ID, region, FPKG/Retail badge, version, min FW, SDK, VR, and detected languages (`RUS`, `EN`, `DE`, etc.), plus PS4 installed-state checks, official Sony Orbis patch comparison, and backport recommendations.
- **Official GoldHEN downloader**: Browse, download, verify (SHA-256), and extract official releases strictly from `github.com/GoldHEN/GoldHEN`, filter by firmware, inject payloads over BinLoader (9090), or export `goldhen.bin`.
- **Original feature parity and canonical UI**: Restored overwrite toggle, hide pinned, column visibility, launch installed app, Base PKG passcode extraction, multi-FW batch backport, dual-panel FTP explorer with image preview, scheduled save auto-backup, 20s Range stall watchdog, canonical Settings/About/Update modal, and dynamically themed 16-language tray menu.

### Full changelog

- `src/models.rs`, `src/services/pkg.rs`, `src/services/backport.rs`: Genuine Sony Orbis BCD firmware math, `TITLE_00..30` and `playgo-chunk.dat` language extraction, `PUBTOOLINFO` `c_date`/`sdk_ver`, disk rename, Base PKG passcode extraction, and batch backport.
- `src/services/patches.rs`, `src/services/goldhen.rs`: Cached HMAC-SHA256 Sony Orbis patch checker and strict official-host GoldHEN downloader.
- `src/services/ps4_client.rs`, `src/services/updater.rs`, `src/ipc.rs`, `src/tray.rs`, `src/main.rs`: Manual port support, `/api/launch`, HTTP/FTP installed-apps sync, GitHub/SGW dual-mirror updater, dynamic 9-theme/16-language tray menu, and Exit Confirmation modal.
- `ui/*`, `android/*`, `installer/*`: Canonical Law 57/58 UI, 10-step interactive tour, dual FTP explorer, Samsung Game Booster metadata, Android `versionCode=20100`, dynamic installer assembly version, and refreshed screenshots.

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Barra lateral plegable y tarjeta de PS4**: Botón de menú hamburguesa, tarjeta inferior mejorada (IP, puerto activo o manual, firmware, espacio libre, servicios) y barra inferior de 3 zonas.
- **Metadatos, idiomas y avisos de parches**: Muestra código, región, FPKG/Retail, versión, FW mínimo, SDK, idiomas, estado instalado en PS4, parches oficiales de Sony y sugerencias de backport.
- **Descargador oficial de GoldHEN**: Descarga y extracción verificada con SHA-256 solo desde `github.com/GoldHEN/GoldHEN` con envío directo al puerto 9090.
- **Paridad total**: Sobrescritura, ocultar fijados, visibilidad de columnas, iniciar juegos, passcode desde Base PKG, FTP de doble panel y copia de seguridad automática de partidas.

### Lista completa de cambios

- Actualización completa de `src/models.rs`, `src/services/{pkg,backport,patches,goldhen,ps4_client,updater}.rs`, `src/ipc.rs`, `src/tray.rs`, `src/main.rs`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*` y capturas de pantalla.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Barre latérale rétractable et carte PS4**: Bouton hamburger, carte PS4 enrichie (IP, port manuel/auto, firmware, espace libre, services) et pied de page unifié en 3 zones.
- **Informations de jeu, langues et correctifs Sony**: Code, région, FPKG/Retail, version, FW minimal, SDK, langues, état installé sur PS4, comparaison des patchs Sony et conseils de backport.
- **Téléchargeur officiel GoldHEN**: Versions officielles uniquement depuis `github.com/GoldHEN/GoldHEN` avec contrôle SHA-256 et envoi direct sur le port 9090.
- **Parité fonctionnelle**: Écrasement, masquer épinglés, colonnes configurables, lancement de jeu, extraction de passcode, FTP double panneau et sauvegarde auto des saves.

### Liste complète des modifications

- Mise à jour complète de `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, tests et captures d'écran.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Barra laterale richiudibile e scheda PS4**: Pulsante hamburger, scheda PS4 migliorata (IP, porta manuale/auto, firmware, spazio libero, servizi) e footer a 3 zone.
- **Versioni, codici, lingue e patch Sony**: Visualizzazione completa dei metadati PKG, controllo giochi installati, patch ufficiali Sony e suggerimenti backport.
- **Downloader ufficiale GoldHEN**: Solo release ufficiali da `github.com/GoldHEN/GoldHEN` con verifica SHA-256 e invio su porta 9090.
- **Parità completa**: Sovrascrittura, nascondi fissati, visibilità colonne, avvio gioco, passcode da Base PKG, FTP doppio pannello e backup automatico salvataggi.

### Elenco completo delle modifiche

- Aggiornamenti in `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, test e screenshot.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais mudanças e melhorias

- **Barra lateral recolhível e cartão PS4**: Botão hambúrguer, cartão inferior aprimorado (IP, porta manual/automática, firmware, espaço livre, serviços) e rodapé de 3 zonas.
- **Metadados, idiomas e verificação de patches**: Exibe Title ID, região, FPKG/Retail, versão, FW mínimo, SDK, idiomas, status instalado no PS4, patches oficiais da Sony e dicas de backport.
- **Downloader oficial do GoldHEN**: Exclusivamente de `github.com/GoldHEN/GoldHEN` com SHA-256 e envio para a porta 9090.
- **Paridade completa**: Sobrescrita, ocultar fixados, colunas configuráveis, iniciar jogo, passcode do Base PKG, FTP duplo e backup automático de saves.

### Lista completa de alterações

- Atualizações em `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, testes e capturas de tela.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi chính và cải tiến

- **Thanh bên thu gọn và thẻ PS4**: Nút menu hamburger, thẻ PS4 nâng cấp (IP, cổng thủ công/tự động, firmware, dung lượng trống, dịch vụ) và thanh trạng thái 3 vùng.
- **Thông tin trò chơi, ngôn ngữ và kiểm tra bản vá**: Hiển thị Title ID, khu vực, FPKG/Retail, phiên bản, FW tối thiểu, SDK, ngôn ngữ, trạng thái đã cài trên PS4, bản vá Sony chính thức và gợi ý backport.
- **Tải GoldHEN chính thức**: Chỉ tải từ `github.com/GoldHEN/GoldHEN` với kiểm tra SHA-256 và gửi payload tới cổng 9090.
- **Đầy đủ tính năng gốc**: Ghi đè, ẩn mục đã ghim, tùy chỉnh cột, khởi chạy game, trích xuất passcode, FTP hai bảng và tự động sao lưu save.

### Danh sách thay đổi đầy đủ

- Cập nhật `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, kiểm thử và ảnh chụp màn hình.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Кнопка-бутэрброд і картка PS4**: Згортвальны сайдбар, палепшаная картка кансолі (IP, актыўны/ручны порт, версія ПЗ, вольнае месца, сэрвісы) і адзіны 3-зонны футар.
- **Версіі, коды, мовы і праверка патчаў**: Паказ `Title ID`, рэгіёну, тыпу `FPKG`/`Retail`, версій, ПЗ, SDK, моў, праверка ўсталяваных гульняў, афіцыйных патчаў Sony і парады па бэкпорце.
- **Афіцыйны загрузчык GoldHEN**: Толькі з `github.com/GoldHEN/GoldHEN` з праверкай SHA-256 і адпраўкай на порт 9090.
- **Поўны парытэт функцый**: Перазапіс, схаваць замацаваныя, бачнасць слупкоў, запуск гульні, passcode з Base PKG, двухпанельны FTP і аўтабэкап захаванняў.

### Поўны спіс зменаў

- Абноўлены `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, тэсты і скрыншоты.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Кнопка-бутерброд и улучшенная карточка PS4**: Добавлено сворачивание левого сайдбара с сохранением состояния, расширена нижняя карточка консоли (IP-адрес, активный или ручной порт, версия ПО, свободное место, индикаторы `12813`/`12801`/`12800`/`FTP`/`9090`, кнопки поиска и настройки) и добавлен единый 3-зонный футер с живой телеметрией.
- **Ручной порт и полный паритет функций**: Реализовано ручное указание порта на панели отправки, в карточке PS4, на вкладке консоли и в настройках; возвращены переключатель перезаписи, скрытие закрепленных, настройка видимости столбцов, запуск установленных игр (`/api/launch`), извлечение passcode из Base PKG, пакетный бэкпорт по своему списку прошивок, переименование файла на диске, сохранение `icon0.png`, контроль зависаний Range (20 с), двухпанельный FTP-проводник (ПК и PS4) с предпросмотром изображений и расписание автобэкапа сохранений.
- **Версии, коды, языки, проверка установленных игр и патчей**: Извлечение языков из `TITLE_00..30` и `playgo-chunk.dat` (`RUS` и др.), `PUBTOOLINFO` (`sdk_ver`, `c_date`), VR и FPKG; полный паспорт игры; синхронизация установленных игр и DLC (HTTP + GoldHEN FTP), сверка с официальной базой Sony Orbis XML и подсказки по актуальности версий и бэкпортов.
- **Официальный загрузчик GoldHEN**: Скачивание и распаковка любых официальных релизов строго из репозитория `github.com/GoldHEN/GoldHEN` от SiSTR0 с жестким allowlist хостов, проверкой SHA-256, фильтром под прошивку, отправкой payload на порт `9090`, экспортом `goldhen.bin` и прямой ссылкой на официальную страницу Ko-fi автора для сборок `2.4b18.x`.
- **Канонические настройки, трей и Android**: Вкладка оформления (9 тем, 13 акцентов, 10 шрифтов, 16 языков), вкладка «О программе», окно обновлений с зеркалами GitHub и STORM GAMES WORLD, динамическое меню системного трея, окно подтверждения выхода, послойная кнопка «Назад» и поддержка Android Game Booster (`versionCode=20100`).

### Полный список изменений

- `Cargo.toml`, `src/models.rs`: Повышение версии до `2.1.0`, расширение `ConsoleProfile`, `AppSettings`, `PkgItem`, `InstalledAppInfo` и `UpdateInfo`.
- `src/services/backport.rs`: Исправлена кодировка Sony Orbis BCD (`0x05050000`, `0x09000000`, `0x11000000`, `0x14050000`), добавлены `compare_fw`, `compare_app_ver`, `extract_passcode_from_base_pkg` и `backport_pkg_multi`.
- `src/services/pkg.rs`: Добавлены декодирование языков (`TITLE_XX` и `playgo-chunk.dat`), парсинг `PUBTOOLINFO`, `PARENTAL_LEVEL`, VR-флага и `rename_pkg_file_on_disk`.
- `src/services/patches.rs`, `src/services/goldhen.rs`: Новый модуль проверки официальных обновлений Sony Orbis XML (HMAC-SHA256, кэш 24 ч) и модуль официального загрузчика GoldHEN.
- `src/services/ps4_client.rs`, `src/services/updater.rs`, `src/ipc.rs`, `src/tray.rs`, `src/main.rs`: Поддержка ручных портов, `/api/launch`, `scan_installed_apps_full`, зеркал обновлений GitHub и SGW, автобэкапа сохранений, 20-секундного сторожа Range, новых IPC-команд и динамической темизации трея.
- `ui/{index.html,styles.css,i18n.js,guide.js,app.js}`: Обновленный интерфейс, 10-шаговое интерактивное обучение, 16-язычный словарь и 6 новых скриншотов в `assets/screenshots/`.
- `android/*`, `installer/StormInstaller/*`, `tools/build_release.ps1`: `versionCode=20100`, Samsung Game Booster, динамическая версия инсталлятора и архив `STORM_PS4_PKG_SENDER_2.1.0_Portable.zip`.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Кнопка-бутерброд і картка PS4**: Згортальний сайдбар, оновлена картка консолі (IP, порт, версія ПЗ, вільне місце, сервіси) і єдиний 3-зонний футер.
- **Версії, коди, мови і перевірка патчів**: Відображення `Title ID`, регіону, `FPKG`/`Retail`, версій, ПЗ, SDK, мов, перевірка встановлених ігор, офіційних патчів Sony і підказки щодо бекпорту.
- **Офіційний завантажувач GoldHEN**: Завантаження строго з `github.com/GoldHEN/GoldHEN` із перевіркою SHA-256 і відправкою на порт 9090.
- **Повний паритет функцій**: Перезапис, приховування закріплених, видимість стовпців, запуск ігор, passcode з Base PKG, двопанельний FTP і автобекап збережень.

### Повний список змін

- Оновлено `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, тести та скриншоти.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتری

- فولڈ ہونے والا سائیڈ بار، بہتر PS4 کارڈ (IP، دستی پورٹ، فرم ویئر، خالی جگہ، سروسز) اور 3 حصوں والا فٹر۔
- گیم کوڈ، علاقہ، ورژن، زبانیں (`RUS` وغیرہ)، انسٹال شدہ گیمز کی جانچ، Sony کے آفیشل پیچ اور بیک پورٹ تجاویز۔
- صرف `github.com/GoldHEN/GoldHEN` سے SHA-256 تصدیق کے ساتھ آفیشل GoldHEN ڈاؤنلوڈر اور پورٹ 9090 پر انجکشن۔
- ڈوئل پینل FTP، گیم لانچ، Passcode نکالنا اور خودکار سیو بیک اپ۔

### مکمل تبدیلیوں کی فہرست

- `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, ٹیسٹ اور اسکرین شاٹس اپ ڈیٹ کیے گئے۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات الرئيسية والتحسينات

- شريط جانبي قابل للطي مع زر القائمة، وبطاقة PS4 مطورة (IP والمنفذ اليدوي أو التلقائي وإصدار النظام والمساحة والخدمات)، وشريط سفلي موحد من 3 مناطق.
- عرض رمز اللعبة والمنطقة والنوع والإصدار واللغات وفحص الألعاب المثبتة وتحديثات Sony الرسمية وتنبيهات backport.
- أداة تنزيل GoldHEN الرسمية حصريا من `github.com/GoldHEN/GoldHEN` مع تحقق SHA-256 وإرسال مباشر عبر المنفذ 9090.
- مستكشف FTP مزدوج، وتشغيل الألعاب، واستخراج passcode، ونسخ احتياطي تلقائي لملفات الحفظ.

### قائمة التغييرات الكاملة

- تحديث شامل لملفات `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, الاختبارات ولقطات الشاشة.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- फोल्डेबल साइडबार, बेहतर PS4 कार्ड (IP, मैनुअल/ऑटो पोर्ट, फर्मवेयर, खाली स्थान, सेवाएं) और 3-जोन फूटर।
- गेम कोड, क्षेत्र, संस्करण, भाषाएं, इंस्टॉल किए गए गेम की जांच, आधिकारिक Sony पैच तुलना और बैकपोर्ट सुझाव।
- SHA-256 जांच के साथ केवल `github.com/GoldHEN/GoldHEN` से आधिकारिक GoldHEN डाउनलोडर और पोर्ट 9090 पर भेजना।
- डुअल-पैनल FTP, गेम लॉन्च, बेस PKG से passcode निकालना और सेव का ऑटो बैकअप।

### पूर्ण परिवर्तन सूची

- `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, टेस्ट और स्क्रीनशॉट अपडेट किए गए।

</details>

<details>
<summary><b>বাংলা</b></summary>

### প্রধান পরিবর্তন ও উন্নতি

- ভাঁজযোগ্য সাইডবার, উন্নত PS4 কার্ড (IP, ম্যানুয়াল/অটো পোর্ট, ফার্মওয়্যার, খালি জায়গা, সার্ভিস) এবং 3-জোন ফুটার।
- গেম কোড, অঞ্চল, সংস্করণ, ভাষা, ইনস্টলকৃত গেম যাচাই, অফিসিয়াল Sony প্যাচ এবং ব্যাকপোর্ট পরামর্শ।
- SHA-256 যাচাইসহ শুধুমাত্র `github.com/GoldHEN/GoldHEN` থেকে অফিসিয়াল GoldHEN ডাউনলোডার এবং পোর্ট 9090-এ পাঠানো।
- ডুয়াল-প্যানেল FTP, গেম লঞ্চ, passcode এক্সট্রাকশন এবং স্বয়ংক্রিয় সেভ ব্যাকআপ।

### সম্পূর্ণ পরিবর্তনের তালিকা

- `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, টেস্ট ও স্ক্রিনশট আপডেট করা হয়েছে।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更点と改善

- **折りたたみサイドバーと強化版 PS4 カード**: ハンバーガーボタン、IP/手動ポート/FW/空き容量/サービス状態の表示、3ゾーンのステータスフッターを追加しました。
- **ゲーム情報・言語・パッチ判定**: Title ID、リージョン、FPKG/Retail、バージョン、必要 FW、SDK、対応言語、本体インストール状況、Sony 公式パッチ、バックポート推奨を表示します。
- **公式 GoldHEN ダウンローダー**: `github.com/GoldHEN/GoldHEN` のみから SHA-256 検証付きで取得し、ポート 9090 へ送信できます。
- **既存機能の完全復元**: 上書き切替、ピン留め非表示、列表示設定、ゲーム起動、Base PKG からの passcode 抽出、2ペイン FTP、自動セーブバックアップを追加しました。

### 全変更一覧

- `src/*`, `ui/*`, `android/*` (`versionCode=20100`), `installer/*`, テストおよびスクリーンショットを更新しました。

</details>

<details>
<summary><b>简体中文</b></summary>

### 核心更新与改进

- **可折叠侧边栏与增强版 PS4 卡片**: 新增汉堡菜单按钮、增强的底部 PS4 状态卡片（IP、自动/手动端口、固件、可用空间、服务状态）与三栏统一状态栏。
- **游戏版本、代码、语言与补丁检测**: 显示 Title ID、区域、FPKG/Retail、版本、最低固件、SDK、语言标识，支持检测主机已安装游戏、Sony 官方补丁对比及降级建议。
- **官方 GoldHEN 下载器**: 严格仅从 `github.com/GoldHEN/GoldHEN` 下载并校验 SHA-256，支持按固件筛选与一键推送至 9090 端口。
- **完整功能回归**: 覆盖开关、隐藏置顶、列显示管理、启动游戏、Base PKG 提取 passcode、双栏 FTP 浏览器与存档自动备份。

### 完整更新日志

- 更新了 `src/*`、`ui/*`、`android/*`（`versionCode=20100`）、`installer/*`、集成测试以及界面截图。

</details>

---

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы:**
  - `STORM_PS4_PKG_SENDER_2.1.0_Setup.exe` (66.56 МБ) - Полный автономный установщик Windows (x64, UAC Administrator, цифровая подпись STORM TEAM).
  - `STORM_PS4_PKG_SENDER_2.1.0_Portable.zip` (16.92 МБ) - Портативная версия Windows (`STORM PS4 PKG SENDER.exe` и маркер `.portable`).
  - `STORM_PS4_PKG_SENDER_2.1.0.apk` (11.87 МБ) - Мобильная версия Android (`arm64-v8a` и `x86_64`, `versionCode=20100`, подпись STORM SERTIFICATE).

- **Контроль целостности (SHA-256):**
  - `STORM_PS4_PKG_SENDER_2.1.0_Setup.exe`: `87e2f1adb8c7ad0ee3935c0aa752a270f4f258a52b812c5d61535ae503351fdc`
  - `STORM_PS4_PKG_SENDER_2.1.0_Portable.zip`: `a0f41246805364430b74c8addb768b5027717883f008402648a32dee72a1c18b`
  - `STORM_PS4_PKG_SENDER_2.1.0.apk`: `3fcb8fc6a94ba96bf10aef76d2b2bdc703c9ab040e16fe600994eb5c4a12b7d0`

- **Установка и запуск:**
  1. Windows (установка): скачайте `STORM_PS4_PKG_SENDER_2.1.0_Setup.exe` и запустите мастер установки.
  2. Windows (портативно): распакуйте `STORM_PS4_PKG_SENDER_2.1.0_Portable.zip` и запустите `STORM PS4 PKG SENDER.exe`.
  3. Android: установите `STORM_PS4_PKG_SENDER_2.1.0.apk` поверх предыдущей версии и выдайте разрешения на файлы и уведомления.

</details>
