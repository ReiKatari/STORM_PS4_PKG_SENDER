> **Релиз 2.3.4** - *Масштабное укрепление безопасности, стабильности и архитектуры по итогам полного аудита 36-профильного инженерного консилиума: закрытие обходов авторизации и SSRF, верификация обновлений SHA-256 и Authenticode, защита парсера PKG и архивов от переполнений и zip-бомб, строгое соблюдение RFC 9110 Range Streaming и синхронное отслеживание BGFT на всех транспортах, ускорение DOM и тема `STORM MATRIX`, а также полная санитария Android JNI, StormInstaller и конвейера сборки.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Sicherheit, Auth und Updates**: Auth-Prüfung für `/`, `/api/img-proxy` und `/api/title-cover` gehärtet (`HttpOnly`-Cookie, strikte SSRF-Blockliste für IPv4/IPv6/CGNAT/ULA und Domain-Bindung von Site-Cookies); DPAPI-Schutz und Maskierung für `storm_torrent_pin` und `torznab_api_key`; SHA-256- und Authenticode-Signaturprüfung vor der Übernahme von Updates sowie gepinnter SHA-256 für `ps4-pkg-installer.bin`.
- **PKG, Backport, Archive und Streaming**: Overflow-Prüfung in der PKG-Eintragstabelle, präziser `PT_NOTE`-Patch und RAII-Cleanup beim Backport, harter `base_keystone`-Check bei Remarry, Archivbomben-Limits und Streaming-CRC32 für große ZIP-Dateien, USB-Speicher- und FAT32-4-GiB-Prüfung, striktes RFC-9110-Range-Streaming (`416 Range Not Satisfiable`) sowie gepooltes Proxy-Streaming und `task_id`-Persistierung vor der Polling-Schleife.
- **Netzwerk, Portale, FTP und GoldHEN**: Vollständige `TlsSplitStream`-Weiterleitung und Timeout-Härtung, behobener `usize::MAX`-Indexfehler und UTF-8-Sicherheit bei Portalen, striktes HTTP-206-Segmentladen, zeilenbasierter RuTracker-Parser mit atomarem Delta-Cache, `OPTS UTF8 ON` und Fehlerprüfung im FTP-Client, Account-ID-Schutz bei Save-Transfers, Pfad-Whitelist (`/data/GoldHEN/`) und Lüfter-Clamp (60-79 C).
- **UI, Plattformen und Build**: Neues Thema `STORM MATRIX` (`#00FF66`), WCAG-Kontrastberechnung, rAF-DOM-Batching ohne Überschreiben aktiver Eingabefelder, einheitliches Datumsformat `dd.MM.yyyy HH:mm` (24h) und arabische Pluralregeln; CLI-Arg-Handoff bei Single-Instance, Android-Import im Hintergrundthread ohne ANR, abbrechbarer `StormInstaller` mit Single-Instance-Mutex und getrennter Zertifikats-Konfiguration.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Security, authentication, and verified updates**: Hardened token verification on `/`, `/api/img-proxy`, and `/api/title-cover` (`HttpOnly` cookie, IPv4/IPv6/CGNAT/ULA SSRF guard, and strict host-bound portal cookies); DPAPI encryption and UI masking for `storm_torrent_pin` and `torznab_api_key`; atomic `.part` update downloads with trusted-host redirect checks, SHA-256 verification, Windows Authenticode (`WinVerifyTrust`), and pinned SHA-256 verification before injecting `ps4-pkg-installer.bin`.
- **PKG, backport, archives, and RFC 9110 streaming**: Added checked PKG entry-table bounds against integer overflow/OOM, tightened `PT_NOTE` patching and RAII temp cleanup in backporting, enforced mandatory `base_keystone` validation in update remarrying, added archive-bomb limits and streaming CRC32 verification for large ZIP entries, added USB free-space and FAT32 4 GiB checks, implemented strict RFC 9110 `parse_range_strict` (suffix ranges + `416`), zero-copy `BytesMut` file streaming, pooled `ProxyUrl` client, and immediate `task_id` persistence plus telemetry wait across all transports.
- **CF bypass, portals, RuTracker, FTP, saves, and GoldHEN**: Fixed `TlsSplitStream::poll_write` payload handling and truncated-body rejection, fixed `merge_portal_catalog` duplicate-batch `usize::MAX` panic and multibyte UTF-8 filename slicing, enforced strict HTTP `206` in segmented downloads, fixed row-scoped RuTracker HTML parsing with atomic delta-cache writes, added `OPTS UTF8 ON` and final reply checks in FTP, fixed save-transfer account-mismatch logic and added `savedata_meta` support, validated `/data/GoldHEN/` remote paths, and clamped fan threshold to 60-79 C.
- **UI, desktop, Android, installer, and pipeline**: Added the canonical `STORM MATRIX` theme (`#00FF66`) and WCAG accent contrast, rAF-batched `applyState` preserving active input focus and queue selection, unified `dd.MM.yyyy HH:mm` (24h) timestamps and Arabic CLDR plurals, CLI argument handoff on Single Instance wake-up, background-thread Android file import (eliminating UI ANR), real cancel support and Single Instance mutex in `StormInstaller`, separated `STORM_KEYSTORE_FILE` vs `STORM_PUBLIC_CER_FILE`, and added pre-flight QA gates plus `SHA256SUMS.txt` generation in `build_release.ps1`.

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Seguridad, autenticación y actualizaciones verificadas**: Validación estricta de token y protección SSRF (IPv4/IPv6/CGNAT/ULA) en `/api/img-proxy` y `/api/title-cover`, cifrado DPAPI para `storm_torrent_pin` y `torznab_api_key`, verificación SHA-256 y Authenticode de actualizaciones y hash SHA-256 fijado para `ps4-pkg-installer.bin`.
- **PKG, backport, archivos y streaming HTTP**: Límites seguros contra desbordamientos en tablas PKG, parches `PT_NOTE` precisos con limpieza RAII, verificación obligatoria de `base_keystone` en remarry, límites antibomba y CRC32 en streaming para ZIP grandes, comprobación FAT32 4 GiB en USB y streaming estricto RFC 9110 (`416`) con telemetría en todos los transportes.
- **Portales, RuTracker, FTP, guardados y GoldHEN**: Corrección de `TlsSplitStream`, eliminación del pánico `usize::MAX` y cortes UTF-8 en portales, descargas segmentadas HTTP 206 estrictas, parser de filas en RuTracker, `OPTS UTF8 ON` y verificación final en FTP, control de Account ID en guardados y lista blanca `/data/GoldHEN/`.
- **Interfaz, Android, instalador y compilación**: Tema `STORM MATRIX` (`#00FF66`), contraste WCAG, renderizado DOM agrupado con rAF, formato `dd.MM.yyyy HH:mm`, importación Android en hilo secundario sin ANR, cancelación real y Single Instance en `StormInstaller`, además de puertas QA y `SHA256SUMS.txt` en `build_release.ps1`.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Sécurité, authentification et mises à jour vérifiées**: Contrôle strict du jeton et protection SSRF (IPv4/IPv6/CGNAT/ULA) sur `/api/img-proxy` et `/api/title-cover`, chiffrement DPAPI pour `storm_torrent_pin` et `torznab_api_key`, vérification SHA-256 et Authenticode des mises à jour et empreinte SHA-256 épinglée pour `ps4-pkg-installer.bin`.
- **PKG, backport, archives et streaming HTTP**: Vérification anti-débordement des tables PKG, patch `PT_NOTE` précis avec nettoyage RAII, contrôle `base_keystone` obligatoire pour le remarry, protection anti-bombe et CRC32 en flux pour les gros ZIP, contrôle espace USB et FAT32 4 Go, et streaming RFC 9110 strict (`416`) sur tous les transports.
- **Portails, RuTracker, FTP, sauvegardes et GoldHEN**: Correction de `TlsSplitStream`, suppression du crash `usize::MAX` et des découpes UTF-8 dans les portails, téléchargement segmenté HTTP 206 strict, analyseur de lignes RuTracker, `OPTS UTF8 ON` et contrôle de fin FTP, contrôle Account ID des sauvegardes et liste blanche `/data/GoldHEN/`.
- **Interface, Android, installateur et build**: Thème `STORM MATRIX` (`#00FF66`), contraste WCAG, mise à jour DOM par rAF sans perte de focus, horodatage `dd.MM.yyyy HH:mm`, import Android hors thread UI (zéro ANR), annulation réelle et Single Instance dans `StormInstaller`, ainsi que contrôles QA et `SHA256SUMS.txt`.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Sicurezza, autenticazione e aggiornamenti verificati**: Autenticazione rafforzata e blocco SSRF (IPv4/IPv6/CGNAT/ULA) su `/api/img-proxy` e `/api/title-cover`, protezione DPAPI per `storm_torrent_pin` e `torznab_api_key`, verifica SHA-256 e Authenticode degli aggiornamenti e SHA-256 fissato per `ps4-pkg-installer.bin`.
- **PKG, backport, archivi e streaming HTTP**: Controlli anti-overflow nella tabella PKG, patch `PT_NOTE` preciso con pulizia RAII, controllo obbligatorio di `base_keystone` nel remarry, limiti anti-bomba e CRC32 in streaming per ZIP grandi, controllo spazio USB/FAT32 4 GiB e streaming RFC 9110 (`416`).
- **Portali, RuTracker, FTP, salvataggi e GoldHEN**: Correzione di `TlsSplitStream`, rimozione del panic `usize::MAX` e slice UTF-8 nei portali, download segmentato HTTP 206 rigoroso, parser RuTracker per riga, `OPTS UTF8 ON` e verifica finale FTP, controllo Account ID sui salvataggi e whitelist `/data/GoldHEN/`.
- **Interfaccia, Android, installer e pipeline**: Tema `STORM MATRIX` (`#00FF66`), contrasto WCAG, batching rAF del DOM, formato `dd.MM.yyyy HH:mm`, import Android su thread separato senza ANR, annullamento reale e Single Instance in `StormInstaller`, gate QA e `SHA256SUMS.txt`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Segurança, autenticação e atualizações verificadas**: Proteção de token e bloqueio SSRF (IPv4/IPv6/CGNAT/ULA) em `/api/img-proxy` e `/api/title-cover`, proteção DPAPI para `storm_torrent_pin` e `torznab_api_key`, validação SHA-256 e Authenticode em atualizações e SHA-256 fixado para `ps4-pkg-installer.bin`.
- **PKG, backport, arquivos e streaming HTTP**: Validação contra overflow na tabela PKG, patch `PT_NOTE` preciso com limpeza RAII, validação obrigatória de `base_keystone` no remarry, limites anti-bomba e CRC32 em streaming para ZIP grandes, checagem USB/FAT32 4 GiB e streaming estrito RFC 9110 (`416`).
- **Portais, RuTracker, FTP, saves e GoldHEN**: Correção do `TlsSplitStream`, eliminação do pânico `usize::MAX` e cortes UTF-8 nos portais, download segmentado HTTP 206 rigoroso, parser RuTracker por linha, `OPTS UTF8 ON` no FTP, validação de Account ID nos saves e whitelist `/data/GoldHEN/`.
- **Interface, Android, instalador e build**: Tema `STORM MATRIX` (`#00FF66`), contraste WCAG, atualização DOM em lote via rAF, data/hora `dd.MM.yyyy HH:mm`, importação Android em background sem ANR, cancelamento real e Single Instance no `StormInstaller`, gate de QA e `SHA256SUMS.txt`.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **Bảo mật, xác thực và cập nhật có kiểm chứng**: Tăng cường xác thực token và chặn SSRF (IPv4/IPv6/CGNAT/ULA) cho `/api/img-proxy` và `/api/title-cover`, mã hóa DPAPI cho `storm_torrent_pin` và `torznab_api_key`, kiểm tra SHA-256 cùng chữ ký Authenticode khi cập nhật và ghim SHA-256 cho `ps4-pkg-installer.bin`.
- **PKG, backport, nén và truyền phát HTTP**: Kiểm tra tràn số bảng PKG, vá `PT_NOTE` chính xác kèm dọn thư mục RAII, bắt buộc kiểm tra `base_keystone` khi remarry, giới hạn chống bom nén và kiểm tra CRC32 cho ZIP lớn, kiểm tra dung lượng USB/FAT32 4 GiB và chuẩn hóa RFC 9110 Range (`416`).
- **Cổng game, RuTracker, FTP, save và GoldHEN**: Sửa `TlsSplitStream`, khắc phục lỗi `usize::MAX` và cắt chuỗi UTF-8 ở cổng game, tải phân đoạn HTTP 206 nghiêm ngặt, phân tích dòng RuTracker chính xác, `OPTS UTF8 ON` cho FTP, kiểm tra Account ID cho save và danh sách trắng `/data/GoldHEN/`.
- **Giao diện, Android, bộ cài và build**: Thêm chủ đề `STORM MATRIX` (`#00FF66`), tính tương phản WCAG, gom cập nhật DOM bằng rAF, định dạng ngày giờ `dd.MM.yyyy HH:mm`, nhập tệp Android trên luồng nền tránh ANR, hỗ trợ hủy thật và Single Instance trong `StormInstaller`, cùng cổng kiểm thử QA và `SHA256SUMS.txt`.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Бяспека, аўтарызацыя і праверка абнаўленняў**: Узмоцнена праверка токена і SSRF-абарона (IPv4/IPv6/CGNAT/ULA) для `/api/img-proxy` і `/api/title-cover`, шыфраванне DPAPI для `storm_torrent_pin` і `torznab_api_key`, праверка SHA-256 і лічбавага подпісу Authenticode для абнаўленняў і замацаваны SHA-256 для `ps4-pkg-installer.bin`.
- **PKG, бэкпорт, архівы і струменевая перадача**: Абарона табліцы PKG ад перапаўненняў, дакладны патч `PT_NOTE` з RAII-ачысткай, абавязковая праверка `base_keystone` пры remarry, ліміты супраць архіўных бомб і струменевы CRC32 для вялікіх ZIP, праверка вольнага месца USB і FAT32 4 ГБ, строгі RFC 9110 Range (`416`).
- **Парталы, RuTracker, FTP, захаванні і GoldHEN**: Выпраўлены `TlsSplitStream`, ліквідаваны збой `usize::MAX` і зрэзы UTF-8 на парталах, строгі HTTP 206 для сегментнай загрузкі, парсер радкоў RuTracker, `OPTS UTF8 ON` у FTP, праверка Account ID захаванняў і белы спіс `/data/GoldHEN/`.
- **Інтэрфейс, Android, усталёўшчык і зборка**: Тэма `STORM MATRIX` (`#00FF66`), кантраст WCAG, пакетнае абнаўленне DOM праз rAF, фармат `dd.MM.yyyy HH:mm`, фонавы імпарт файлаў на Android без ANR, рэальная адмена і Single Instance у `StormInstaller`, перадзборачныя QA-праверкі і `SHA256SUMS.txt`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Безопасность, авторизация и верификация обновлений**: Усилена проверка токена и защита от SSRF (IPv4/IPv6/CGNAT/ULA и привязка cookies порталов строго к целевому домену) на `/`, `/api/img-proxy` и `/api/title-cover`; добавлено шифрование DPAPI и маскирование в интерфейсе для `storm_torrent_pin` и `torznab_api_key`; атомарная загрузка обновлений с проверкой доверенных хостов, SHA-256 и подписи Windows Authenticode (`WinVerifyTrust`), а также проверка эталонного SHA-256 перед отправкой `ps4-pkg-installer.bin`.
- **PKG, бэкпорт, архивы и потоковая передача RFC 9110**: Добавлена защита таблицы записей PKG от целочисленных переполнений и OOM, точечный патчинг `PT_NOTE` с RAII-очисткой временных каталогов, строгая проверка `base_keystone` при привязке патчей (remarry), лимиты против архивных бомб и потоковая проверка CRC32 для ZIP свыше 256 МБ, проверка свободного места и ограничения FAT32 4 ГБ на USB, строгий разбор `Range` по RFC 9110 (суффиксные диапазоны и `416 Range Not Satisfiable`), zero-copy потоковая передача `BytesMut` и немедленное сохранение `task_id` с ожиданием телеметрии на всех транспортах.
- **Обход Cloudflare, порталы, RuTracker, FTP, сохранения и GoldHEN**: Исправлена потеря буфера в `TlsSplitStream::poll_write` и отсев обрезанных ответов, устранена паника `usize::MAX` при дубликатах и небезопасные UTF-8 срезы в порталах, включена строгая проверка HTTP `206` при сегментной загрузке, исправлен постраничный разбор строк `<tr>` RuTracker с атомарной записью дельта-кэша, добавлены `OPTS UTF8 ON` и проверка финального ответа FTP, исправлена проверка несовпадения Account ID и добавлен перенос `savedata_meta`, введена проверка пути `/data/GoldHEN/` и ограничение порога кулера 60-79 C.
- **Интерфейс, Windows, Android, StormInstaller и конвейер сборки**: Добавлена каноническая тема `STORM MATRIX` (`#00FF66`) и расчет контрастности текста по WCAG, пакетное обновление DOM через `requestAnimationFrame` без сброса активного поля ввода и выделения очереди, единый 24-часовой формат `dd.MM.yyyy HH:mm` и правила множественного числа для арабского языка; передача CLI-аргументов при пробуждении второго экземпляра (Закон 68), перенос импорта файлов Android в фоновый поток без ANR, реальная отмена установки и `Mutex` единственного экземпляра в `StormInstaller`, разделение `STORM_KEYSTORE_FILE` и `STORM_PUBLIC_CER_FILE`, а также QA-гейты и генерация `SHA256SUMS.txt` в `build_release.ps1`.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Безпека, авторизація та перевірка оновлень**: Посилено перевірку токена і захист від SSRF (IPv4/IPv6/CGNAT/ULA) для `/api/img-proxy` і `/api/title-cover`, шифрування DPAPI для `storm_torrent_pin` та `torznab_api_key`, перевірка SHA-256 і цифрового підпису Authenticode для оновлень та закріплений SHA-256 для `ps4-pkg-installer.bin`.
- **PKG, бекпорт, архіви та стримінг RFC 9110**: Захист таблиці PKG від переповнень, точний патч `PT_NOTE` з RAII-очищенням, обов'язкова перевірка `base_keystone` при remarry, ліміти проти архівних бомб і потоковий CRC32 для великих ZIP, перевірка місця на USB та обмеження FAT32 4 ГБ, суворий RFC 9110 Range (`416`).
- **Портали, RuTracker, FTP, збереження та GoldHEN**: Виправлено `TlsSplitStream`, усунено збій `usize::MAX` і зрізи UTF-8 на порталах, суворий HTTP 206 для сегментного завантаження, парсер рядків RuTracker, `OPTS UTF8 ON` у FTP, перевірка Account ID збережень і білий список `/data/GoldHEN/`.
- **Інтерфейс, Android, інсталятор і збірка**: Тема `STORM MATRIX` (`#00FF66`), контраст WCAG, пакетне оновлення DOM через rAF, формат `dd.MM.yyyy HH:mm`, фоновий імпорт файлів на Android без ANR, реальне скасування та Single Instance у `StormInstaller`, QA-перевірки й `SHA256SUMS.txt`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **سیکیورٹی، تصدیق اور محفوظ اپ ڈیٹس**: `/api/img-proxy` اور `/api/title-cover` پر ٹوکن اور SSRF تحفظ، `storm_torrent_pin` اور `torznab_api_key` کے لیے DPAPI انکرپشن، اپ ڈیٹس کی SHA-256 و Authenticode جانچ اور `ps4-pkg-installer.bin` کے لیے پن شدہ SHA-256۔
- **PKG، بیک پورٹ، آرکائیو اور اسٹریمنگ**: PKG ٹیبل اوور فلو تحفظ، درست `PT_NOTE` پیچنگ، ریمیری میں لازمی `base_keystone` جانچ، آرکائیو بمب حدود، بڑے ZIP کے لیے CRC32، USB/FAT32 جانچ اور سخت RFC 9110 رینج (`416`)۔
- **پورٹلز، RuTracker، FTP، سیوز اور GoldHEN**: `TlsSplitStream` کی درستگی، پورٹلز میں `usize::MAX` اور UTF-8 خرابیوں کا حل، سخت HTTP 206 سیگمنٹڈ ڈاؤن لوڈ، FTP میں `OPTS UTF8 ON`، سیو Account ID جانچ اور `/data/GoldHEN/` پاتھ تحفظ۔
- **انٹرفیس، اینڈرائیڈ اور انسٹالر**: `STORM MATRIX` تھیم (`#00FF66`)، WCAG کنٹراسٹ، rAF DOM بیچنگ، `dd.MM.yyyy HH:mm` فارمیٹ، اینڈرائیڈ میں بیک گراؤنڈ فائل امپورٹ، اور `StormInstaller` میں حقیقی منسوخی و Single Instance۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **الأمان والتحقق من التحديثات**: تشديد التحقق من الرمز وحماية SSRF (IPv4/IPv6/CGNAT/ULA) على `/api/img-proxy` و`/api/title-cover`، وتشفير DPAPI لـ `storm_torrent_pin` و`torznab_api_key`، والتحقق من SHA-256 وتوقيع Authenticode للتحديثات وبصمة SHA-256 المثبتة لملف `ps4-pkg-installer.bin`.
- **حزم PKG والباكبورت والأرشيفات والبث**: حماية جدول PKG من تجاوز السعة، وتصحيح دقيق لـ `PT_NOTE` مع تنظيف RAII، والتحقق الإلزامي من `base_keystone` عند الدمج، وحدود مكافحة قنابل الأرشيف وCRC32 المتدفق، وفحص مساحة USB وحد FAT32، ودعم RFC 9110 (`416`).
- **البوابات وRuTracker وFTP وملفات الحفظ وGoldHEN**: إصلاح `TlsSplitStream` ومنع خطأ `usize::MAX` وقطع UTF-8، والتحميل المجزأ الصارم HTTP 206، وتحليل صفوف RuTracker، و`OPTS UTF8 ON` في FTP، والتحقق من Account ID وحماية مسار `/data/GoldHEN/`.
- **الواجهة وأندرويد والمثبت والبناء**: إضافة سمة `STORM MATRIX` (`#00FF66`) وتباين WCAG وتحديث DOM عبر rAF وصيغة التاريخ `dd.MM.yyyy HH:mm` وقواعد الجمع العربية، واستيراد ملفات أندرويد بالخلفية دون ANR، وإلغاء حقيقي وSingle Instance في `StormInstaller`، وبوابات QA وملف `SHA256SUMS.txt`.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **सुरक्षा, प्रमाणीकरण और सत्यापित अपडेट**: `/api/img-proxy` और `/api/title-cover` पर टोकन व SSRF सुरक्षा, `storm_torrent_pin` और `torznab_api_key` के लिए DPAPI एन्क्रिप्शन, अपडेट के लिए SHA-256 और Authenticode सत्यापन तथा `ps4-pkg-installer.bin` के लिए पिन किया गया SHA-256।
- **PKG, बैकपोर्ट, आर्काइव और स्ट्रीमिंग**: PKG टेबल ओवरफ्लो सुरक्षा, सटीक `PT_NOTE` पैचिंग व RAII क्लीनअप, रीमैरी में अनिवार्य `base_keystone` जांच, आर्काइव-बम सीमाएं और बड़े ZIP के लिए स्ट्रीमिंग CRC32, USB/FAT32 4 GiB जांच और सख्त RFC 9110 रेंज (`416`)।
- **पोर्टल, RuTracker, FTP, सेव और GoldHEN**: `TlsSplitStream` सुधार, पोर्टल में `usize::MAX` व UTF-8 पैनिक फिक्स, सख्त HTTP 206 डाउनलोड, RuTracker रो-पार्सर, FTP में `OPTS UTF8 ON`, सेव Account ID जांच और `/data/GoldHEN/` पाथ सुरक्षा।
- **UI, Android, इंस्टॉलर और बिल्ड**: `STORM MATRIX` थीम (`#00FF66`), WCAG कंट्रास्ट, rAF DOM बैचिंग, `dd.MM.yyyy HH:mm` फॉर्मेट, Android बैकग्राउंड फाइल इम्पोर्ट (जीरो ANR), `StormInstaller` में वास्तविक कैंसल व Single Instance, QA गेट्स और `SHA256SUMS.txt`।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **নিরাপত্তা, অথেনটিকেশন ও যাচাইকৃত আপডেট**: `/api/img-proxy` ও `/api/title-cover`-এ টোকেন এবং SSRF সুরক্ষা, `storm_torrent_pin` ও `torznab_api_key`-এর জন্য DPAPI এনক্রিপশন, আপডেটে SHA-256 ও Authenticode যাচাই এবং `ps4-pkg-installer.bin`-এর জন্য পিন করা SHA-256।
- **PKG, ব্যাকপোর্ট, আর্কাইভ ও স্ট্রিমিং**: PKG টেবিল ওভারফ্লো সুরক্ষা, নির্ভুল `PT_NOTE` প্যাচিং ও RAII ক্লিনআপ, রিম্যারিতে বাধ্যতামূলক `base_keystone` যাচাই, আর্কাইভ বোমা সীমা ও বড় ZIP-এ CRC32 যাচাই, USB/FAT32 4 GiB পরীক্ষা এবং কঠোর RFC 9110 রেঞ্জ (`416`)।
- **পোর্টাল, RuTracker, FTP, সেভ ও GoldHEN**: `TlsSplitStream` ফিক্স, পোর্টালে `usize::MAX` ও UTF-8 ত্রুটি সমাধান, কঠোর HTTP 206 ডাউনলোড, RuTracker রো-পার্সার, FTP-তে `OPTS UTF8 ON`, সেভ Account ID যাচাই এবং `/data/GoldHEN/` পাথ সুরক্ষা।
- **UI, Android, ইনস্টলার ও বিল্ড**: `STORM MATRIX` থিম (`#00FF66`), WCAG কনট্রাস্ট, rAF DOM ব্যাচিং, `dd.MM.yyyy HH:mm` ফরম্যাট, Android ব্যাকগ্রাউন্ড ইম্পোর্ট (ANR-মুক্ত), `StormInstaller`-এ প্রকৃত বাতিল ও Single Instance, QA গেট এবং `SHA256SUMS.txt`।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **セキュリティ・認証・アップデート検証**: `/api/img-proxy` および `/api/title-cover` のトークン検証と SSRF 対策 (IPv4/IPv6/CGNAT/ULA) を強化。`storm_torrent_pin` と `torznab_api_key` の DPAPI 暗号化、アップデートの SHA-256 および Authenticode 署名検証、`ps4-pkg-installer.bin` の SHA-256 ピン留めを追加。
- **PKG・バックポート・アーカイブ・RFC 9110 ストリーミング**: PKG テーブル境界チェックによるオーバーフロー防止、精密な `PT_NOTE` パッチと RAII クリーンアップ、リマリー時の `base_keystone` 必須検証、アーカイブボム制限と大容量 ZIP のストリーミング CRC32、USB 空き容量/FAT32 4 GiB チェック、厳格な RFC 9110 Range (`416`) 処理と全トランスポートでのテレメトリ待機を実装。
- **CF バイパス・ポータル・RuTracker・FTP・セーブ・GoldHEN**: `TlsSplitStream` 修正、ポータルの `usize::MAX` パニックと UTF-8 スライス修正、厳格な HTTP 206 分割ダウンロード、RuTracker 行ベース解析、FTP の `OPTS UTF8 ON` と終了応答確認、セーブ転送の Account ID 検証、`/data/GoldHEN/` パス制限とファン温度クランプ (60-79 C)。
- **UI・デスクトップ・Android・インストーラー・ビルド**: `STORM MATRIX` テーマ (`#00FF66`) と WCAG コントラスト計算、入力フォーカスを保つ rAF DOM バッチ更新、`dd.MM.yyyy HH:mm` 24 時間形式統一、Single Instance 時の CLI 引数引き継ぎ、Android のバックグラウンド取り込み (ANR 解消)、`StormInstaller` のキャンセル対応と Single Instance Mutex、事前 QA ゲートおよび `SHA256SUMS.txt` 生成を追加。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **安全性、鉴权与更新校验**: 强化 `/`、`/api/img-proxy` 与 `/api/title-cover` 的令牌校验及 SSRF 防护 (IPv4/IPv6/CGNAT/ULA 与站点 Cookie 域名绑定)；为 `storm_torrent_pin` 与 `torznab_api_key` 启用 DPAPI 加密和界面脱敏；更新下载新增可信主机重定向检查、SHA-256 与 Windows Authenticode 签名校验，并在注入 `ps4-pkg-installer.bin` 前校验固定 SHA-256。
- **PKG、降级、解压与 RFC 9110 流式传输**: 增加 PKG 条目表防溢出校验、精确 `PT_NOTE` 修补与 RAII 临时目录清理、更新重配对强制校验 `base_keystone`、压缩包炸弹上限与大体积 ZIP 流式 CRC32 校验、USB 剩余空间与 FAT32 4 GiB 限制检查、严格 RFC 9110 Range (`416`) 处理及全传输通道 `task_id` 持久化与遥测等待。
- **Cloudflare 绕过、门户、RuTracker、FTP、存档与 GoldHEN**: 修复 `TlsSplitStream` 写入丢失与截断响应问题、修复门户 `usize::MAX` 崩溃与多字节 UTF-8 切片、强化 HTTP 206 分段下载、修复 RuTracker 按行解析与原子增量缓存、为 FTP 增加 `OPTS UTF8 ON` 与结束应答校验、修复存档 Account ID 校验并支持 `savedata_meta`、限制 `/data/GoldHEN/` 路径并将风扇阈值限定在 60-79 C。
- **界面、桌面端、Android、安装程序与构建流**: 新增 `STORM MATRIX` 主题 (`#00FF66`) 与 WCAG 对比度计算、采用 rAF 批量更新 DOM 避免打断输入与队列勾选、统一 `dd.MM.yyyy HH:mm` 24 小时制并支持阿拉伯语复数规则、单实例唤醒传递 CLI 参数、Android 后台线程导入文件消除 ANR、`StormInstaller` 支持真正取消与单实例互斥锁，以及构建脚本前置 QA 门禁与 `SHA256SUMS.txt` 生成。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**:
  - `STORM_PS4_PKG_SENDER_2.3.4_Setup.exe` (70.76 МБ) - SHA-256: `09fa3e96d1c8f619ba3554901019c47262982a33355def8daed0eec31d44f1d0`
  - `STORM_PS4_PKG_SENDER_2.3.4_Portable.zip` (19.42 МБ) - SHA-256: `489a26dacda5bfdd8c959cc042b89908533a61d4804688385a66db52526a2ca9`
  - `STORM_PS4_PKG_SENDER_2.3.4.apk` (19.74 МБ) - SHA-256: `c05306ab9e4c769d936403179e7e251948c106d8ae12c8193b457025cf37582d`
  - `SHA256SUMS.txt` - сводный файл контрольных сумм для автоматической проверки целостности.
- **Контроль целостности**: Все исполняемые файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` с меткой времени DigiCert SHA-256 (`Valid`), Android APK подписан релизным ключом `CN=STORM SERTIFICATE` (`apksigner verify` OK).
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
