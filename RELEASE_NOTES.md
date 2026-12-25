> **Релиз 2.3.1** - *Закрепленная пагинация по 20 игр в RuTracker PS4, Порталах PS4 и FPKGi, очистка шапки окна, шрифт `Century Gothic` по умолчанию с автомиграцией со старых версий, широкая сетка выбора прошивки в 3 колонки, строгая изоляция `STORM TORRENT` только для PS4 и PS4 Pro с фоновым автоимпортом, расширенный бэкпорт (`PT_NOTE`, Retail `SCE`, `.elf`, пресет `Популярные HEN` на 24 прошивки), группировка нескольких источников/зеркал и пакетная загрузка многотомных архивов и PKG из одного источника, интерактивные окна qBittorrent/Torznab, модульное разбиение `src/ipc/`, очистка лишних утилит и обновление `StormInstaller`.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Seitenumbruch und UI-Bereinigung**: Feste untere Seitenleiste mit 20 Einträgen pro Seite in RuTracker PS4, PS4-Portalen und FPKGi; Entfernen der oberen rechten Schaltflächen `PS4 suchen` und `Anleitung`; `Century Gothic` als Standard inklusive Migration von `2.2.0` (`Inter`).
- **3-spaltige Firmware-Auswahl und Backport**: Breitere Firmware-Dialoge (`560px`, 3 Spalten) für `Meine PS4-Firmware` und `Ziel-Firmware`, `PT_NOTE`- und `.elf`-Patching plus `unfself`-Fallback für Retail-SELF sowie `Beliebte HEN` mit 24 Firmwares.
- **Strikte PS4/PS4 Pro-Isolation in STORM TORRENT**: Live-Abgleich filtert fremde Torrents (MAME, No-Intro, Redump, RetroAchievements, Switch, PS3 usw.), fügt `boost_trackers`, Zähler-Badge und 10s-Auto-Import abgeschlossener PS4-Torrents hinzu.
- **Multi-Quellen-Portale und Refactoring**: Gruppierung nach Quelle/Spiegel mit Batch-Download mehrteiliger Archive und mehrerer PKG-Dateien (`Content-Disposition`, Magic-Bytes-Erkennung, verschachtelte Entpackung), interaktive qBittorrent/Torznab-Dialoge, `src/ipc/`-Aufteilung, Entfernen ungenutzter Tools und `StormInstaller`-Update (`LongPathsEnabled`, `.pkg`-Zuordnung, 16 Sprachen, Version-Evaluation korrigiert).

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Pinned 20-per-page pagination and cleaner titlebar**: Fixed bottom pagination bar with 20 games per page across RuTracker PS4 (index limit raised to 5000), all 5 PS4 portals (with `pshome.org` subcategories), and FPKGi JSON; removed top-right `Find PS4` and `Guide` buttons; confirmed `Century Gothic` default with automatic migration from legacy `2.2.0` `Inter`.
- **Wide 3-column firmware picker and upgraded backport**: Widened `My PS4 Firmware` and `Target Firmware` dropdown modals to 3 columns (`560px`) with auto-scroll; added `PT_NOTE` and `.elf` patching plus `unfself.exe` fallback for Retail/compressed SELF; expanded `Popular HEN` preset from 6 to 24 firmwares; added Remarry Browse buttons.
- **Strict PS4 / PS4 Pro isolation in STORM TORRENT**: Live state parser aligned to `STORM TORRENT 3.0.1` (`dl_speed_bps`, `up_speed_bps`, `eta_secs`, `completed_on`), excludes non-PS4 torrents (MAME, No-Intro, Redump, RetroAchievements, TeknoParrot, Switch, PS3, etc.), fixes `boost_trackers`, adds `PS4 / PS4 Pro` scope badge, mislabeled auth string fix, and 10s background auto-import of newly completed PS4 torrents.
- **Multi-source portals, modular IPC, and installer parity**: Grouped portal links by mirror/source with batch download (`Download whole source` / `Download selected`), multi-file cloud folder resolvers (PixelDrain `/l/`, Yandex.Disk dirs, GoFile), `Content-Disposition` and magic-byte sniffing (`\x7FCNT`), nested archive extraction (`depth <= 3`), interactive qBittorrent/Torznab modals, `src/ipc/` domain split, cleanup of unused tools, untracked `Files/` icons, and updated `StormInstaller` (`LongPathsEnabled`, `.pkg` association, `$(Version)` evaluation order fix, 16 languages).

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Paginación fija de 20 elementos y cabecera limpia**: Barra inferior fija en RuTracker PS4, Portales PS4 y FPKGi; eliminación de botones superiores derechos; `Century Gothic` predeterminado con migración desde `2.2.0`.
- **Selector de firmware en 3 columnas y backport**: Diálogos anchos de 3 columnas para firmware de PS4 y objetivo, parcheo `PT_NOTE` / `.elf` y respaldo `unfself.exe`, preset `HEN populares` con 24 firmwares y botones Examinar en Remarry.
- **Aislamiento PS4 / PS4 Pro en STORM TORRENT**: Filtrado estricto de torrents ajenos (MAME, Redump, RetroAchievements, Switch, PS3), `boost_trackers`, indicador de alcance y autoimportación en segundo plano.
- **Portales multifuente y arquitectura modular**: Agrupación por fuente/espejo, descarga por lotes de archivos divididos y múltiples PKG, modales interactivos de qBittorrent/Torznab, división modular de `src/ipc/`, limpieza de herramientas sin usar y actualización de `StormInstaller`.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Pagination fixe (20 par page) et barre de titre épurée**: Barre inférieure fixe dans RuTracker PS4, Portails PS4 et FPKGi; retrait des boutons en haut à droite; `Century Gothic` par défaut avec migration depuis `2.2.0`.
- **Sélecteur de firmware 3 colonnes et backport**: Fenêtres élargies en 3 colonnes, correctifs `PT_NOTE` / `.elf` et secours `unfself.exe`, préréglage `HEN populaires` à 24 firmwares et boutons Parcourir pour Remarry.
- **Isolation PS4 / PS4 Pro dans STORM TORRENT**: Exclusion stricte des torrents non-PS4, action `boost_trackers`, badge de périmètre et import automatique en arrière-plan.
- **Portails multi-sources et IPC modulaire**: Regroupement par source/miroir, téléchargement groupé d'archives multi-parties et de plusieurs PKG, modales qBittorrent/Torznab, découpage de `src/ipc/`, nettoyage d'outils inutilisés et mise à jour de `StormInstaller`.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Paginazione fissa da 20 voci e barra titolo pulita**: Barra inferiore fissa in RuTracker PS4, Portali PS4 e FPKGi; rimozione dei pulsanti in alto a destra; `Century Gothic` predefinito con migrazione da `2.2.0`.
- **Selettore firmware a 3 colonne e backport**: Modali ampi a 3 colonne, patching `PT_NOTE` / `.elf` con fallback `unfself.exe`, preset `HEN popolari` a 24 firmware e pulsanti Sfoglia in Remarry.
- **Isolamento PS4 / PS4 Pro in STORM TORRENT**: Esclusione dei torrent non-PS4, `boost_trackers`, badge ambito e importazione automatica dei download PS4 completati.
- **Portali multi-fonte e IPC modulare**: Raggruppamento per sorgente/mirror, download batch di archivi divisi e più PKG, modali qBittorrent/Torznab, suddivisione di `src/ipc/` e aggiornamento di `StormInstaller`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Paginação fixa de 20 itens e barra superior limpa**: Barra inferior fixa em RuTracker PS4, Portais PS4 e FPKGi; remoção dos botões superiores direitos; `Century Gothic` padrão com migração automática da `2.2.0`.
- **Seletor de firmware em 3 colunas e backport**: Janelas mais largas em 3 colunas, patch `PT_NOTE` / `.elf` e fallback `unfself.exe`, preset `HEN populares` com 24 firmwares e botões Procurar no Remarry.
- **Isolamento PS4 / PS4 Pro no STORM TORRENT**: Bloqueio estrito de torrents não-PS4, `boost_trackers`, selo de escopo e autoimportação em segundo plano.
- **Portais multifonte e IPC modular**: Agrupamento por fonte/espelho, download em lote de arquivos divididos e múltiplos PKG, modais qBittorrent/Torznab, modularização de `src/ipc/` e `StormInstaller` atualizado.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **Phân trang cố định 20 mục/trang**: Thanh phân trang gắn cố định ở đáy cho RuTracker PS4, Cổng PS4 và FPKGi; gỡ 2 nút góc trên phải; mặc định `Century Gothic` kèm tự chuyển đổi từ `2.2.0`.
- **Chọn firmware 3 cột và nâng cấp backport**: Hộp chọn rộng 3 cột, vá `PT_NOTE` / `.elf` và dự phòng `unfself.exe`, gói `HEN phổ biến` 24 firmware và nút duyệt file Remarry.
- **Cô lập PS4 / PS4 Pro trong STORM TORRENT**: Loại bỏ torrent không phải PS4, sửa `boost_trackers`, thêm huy hiệu phạm vi và tự động nhập nền.
- **Cổng đa nguồn và IPC theo mô-đun**: Nhóm liên kết theo nguồn/mirror, tải hàng loạt nhiều phần nén và nhiều PKG, hộp thoại qBittorrent/Torznab, tách `src/ipc/` và nâng cấp `StormInstaller`.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Замацаваная пагінацыя па 20 гульняў і чысты загаловак**: Ніжняя панэль навігацыі ў RuTracker PS4, Парталах PS4 і FPKGi; прыбраны кнопкі справа ўверсе; `Century Gothic` па змаўчанні з аўтаміграцыяй з `2.2.0`.
- **Сетка прашывак у 3 калонкі і бэкпорт**: Шырокія вокны выбару прашыўкі, патчынг `PT_NOTE` і `.elf` плюс `unfself.exe`, набор `Папулярныя HEN` на 24 прашыўкі і кнопкі агляду ў Remarry.
- **Ізаляцыя PS4 і PS4 Pro у STORM TORRENT**: Фільтрацыя старонніх торэнтаў, `boost_trackers`, індыкатар колькасці і фонавы аўтаімпарт.
- **Мультыкрынічныя парталы і модульны IPC**: Групоўка крыніц і люстэркаў, пакетная загрузка шматтомных архіваў і некалькіх PKG, вокны qBittorrent/Torznab, разбіццё `src/ipc/` і абноўлены `StormInstaller`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Пагинация по 20 игр и очистка шапки**: Закрепленная нижняя панель пагинации в `RuTracker PS4` (лимит индекса расширен до 5000), `Порталы PS4` (с подкатегориями `pshome.org`) и `FPKGi JSON`; убраны кнопки «Найти PS4» и «Инструкция» из правого верхнего угла; шрифт `Century Gothic` установлен по умолчанию с автомиграцией с `2.2.0` (`Inter`).
- **Выбор прошивки в 3 колонки и усиленный бэкпорт**: Широкое окно (`560px`, 3 колонки) с автопрокруткой для «Прошивка моей PS4» и «Целевая прошивка (1.76 - 14.05)»; добавлен патчинг `PT_NOTE` и `.elf`, резервный вызов `unfself.exe` для Retail/сжатых SELF; пресет «Популярные HEN» расширен с 6 до 24 прошивок; добавлены кнопки обзора в блоке `Remarry`.
- **Строгая изоляция PS4 и PS4 Pro в STORM TORRENT**: Разбор полей синхронизирован со `STORM TORRENT 3.0.1` (`dl_speed_bps`, `up_speed_bps`, `eta_secs`, `completed_on`), сторонние торренты (MAME, No-Intro, Redump, RetroAchievements, TeknoParrot, Switch, PS3 и др.) исключены; исправлено действие `boost_trackers`, поправлена подпись авторизации, добавлен индикатор `PS4 / PS4 Pro` и фоновый автоимпорт каждые 10 секунд.
- **Несколько источников, архивы и PKG на порталах**: Группировка ссылок по источникам и зеркалам, пакетная загрузка всего источника или выбранных частей, поддержка папок PixelDrain `/l/`, Яндекс.Диска и GoFile, определение имени через `Content-Disposition` и проверку сигнатур (`\x7FCNT`), многоуровневая распаковка вложенных архивов, интерактивные модальные окна `qBittorrent` и `Torznab`, модульная структура `src/ipc/`, удаление неиспользуемых утилит и исправленный `StormInstaller` (`LongPathsEnabled`, ассоциация `.pkg`, порядок оценки `$(Version)` и 16 языков).

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Закріплена пагінація по 20 ігор і чистий заголовок**: Нижня панель у RuTracker PS4, Порталах PS4 і FPKGi; прибрано кнопки праворуч зверху; `Century Gothic` за замовчуванням з автоміграцією з `2.2.0`.
- **Сітка прошивок у 3 колонки і бекпорт**: Широкі вікна вибору прошивки, патчі `PT_NOTE` та `.elf` плюс `unfself.exe`, пресет `Популярні HEN` на 24 прошивки і кнопки огляду в Remarry.
- **Ізоляція PS4 і PS4 Pro у STORM TORRENT**: Відсіювання сторонніх торентів, `boost_trackers`, бейдж охоплення та фоновий автоімпорт.
- **Мультиджерельні портали та модульний IPC**: Групування за джерелами/дзеркалами, пакетне завантаження багатотомних архівів і кількох PKG, вікна qBittorrent/Torznab, поділ `src/ipc/` та оновлений `StormInstaller`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **20 آئٹمز فی صفحہ مستقل پیجینیشن**: RuTracker PS4، PS4 پورٹلز اور FPKGi کے لیے نیچے چپکی ہوئی پیجینیشن بار؛ اوپر دائیں بٹن ہٹائے گئے؛ `Century Gothic` بطور ڈیفالٹ `2.2.0` سے خودکار مائیگریشن کے ساتھ۔
- **3 کالم فرم ویئر سیلیکٹر اور بیک پورٹ**: چوڑے 3 کالم ونڈوز، `PT_NOTE` اور `.elf` پیچنگ مع `unfself.exe` فال بیک، اور `24` فرم ویئرز کا مقبول HEN پری سیٹ۔
- **STORM TORRENT میں صرف PS4 / PS4 Pro**: غیر PS4 ٹورینٹس کی سخت فلٹرنگ، `boost_trackers`، اسکوپ بیج اور پس منظر میں آٹو امپورٹ۔
- **ملٹی سورس پورٹلز اور ماڈیولر IPC**: متعدد ذرائع/مررز کی گروپنگ، کثیر حصوں والے آرکائیوز اور متعدد PKG کا بیچ ڈاؤن لوڈ، `qBittorrent`/`Torznab` ڈائیلاگز اور اپ ڈیٹ شدہ `StormInstaller`۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **ترقيم صفحات ثابت (20 لكل صفحة) وتنظيف الشريط العلوي**: شريط سفلي ثابت في RuTracker PS4 وبوابات PS4 وFPKGi؛ إزالة الأزرار العلوية اليمنى؛ اعتماد `Century Gothic` افتراضياً مع ترحيل تلقائي من `2.2.0`.
- **منتقي Firmware من 3 أعمدة وترقية Backport**: نوافذ أعرض بـ 3 أعمدة، دعم ترقيع `PT_NOTE` و`.elf` مع احتياطي `unfself.exe`، وتوسيع قائمة `HEN` الشائعة إلى 24 إصداراً.
- **عزل PS4 وPS4 Pro داخل STORM TORRENT**: تصفية صارمة للتورنت غير المخصص لـ PS4، إصلاح `boost_trackers`، شارة النطاق والاستيراد التلقائي في الخلفية.
- **بوابات متعددة المصادر وبنية IPC معيارية**: تجميع الروابط حسب المصدر/المرآة، تحميل دفعي للأرشيفات المجزأة وملفات PKG المتعددة، نوافذ `qBittorrent`/`Torznab`، تقسيم `src/ipc/` وتحديث `StormInstaller`.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **20 प्रति पृष्ठ स्थिर पेजिनेशन और साफ हेडर**: RuTracker PS4, PS4 पोर्टल्स और FPKGi के लिए नीचे स्थिर बार; ऊपर दाईं ओर के बटन हटाए गए; `Century Gothic` डिफॉल्ट और `2.2.0` से स्वतः माइग्रेशन।
- **3-कॉलम फर्मवेयर चयन और बैकपोर्ट**: चौड़े 3-कॉलम डायलॉग, `PT_NOTE` व `.elf` पैचिंग और `unfself.exe` फॉलबैक, `24` फर्मवेयर वाला लोकप्रिय HEN प्रीसेट।
- **STORM TORRENT में PS4 / PS4 Pro अलगाव**: गैर-PS4 टोरेंट का सख्त फिल्टर, `boost_trackers`, स्कोप बैज और बैकग्राउंड ऑटो-इम्पोर्ट।
- **मल्टी-सोर्स पोर्टल्स और मॉड्यूलर IPC**: स्रोत/मिरर ग्रुपिंग, मल्टी-पार्ट आर्काइव और कई PKG का बैच डाउनलोड, `qBittorrent`/`Torznab` विंडो, `src/ipc/` विभाजन और अपडेटेड `StormInstaller`।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **প্রতি পৃষ্ঠায় ২০টি গেমের স্থির পেজিনেশন**: RuTracker PS4, PS4 পোর্টাল ও FPKGi-তে নিচে স্থির বার; উপরের ডানদিকের বোতাম অপসারণ; `Century Gothic` ডিফল্ট ও `2.2.0` থেকে স্বয়ংক্রিয় মাইগ্রেশন।
- **৩-কলাম ফার্মওয়্যার পিকার ও ব্যাকপোর্ট**: চওড়া ৩-কলাম ডায়ালগ, `PT_NOTE` ও `.elf` প্যাচিং এবং `unfself.exe` ফলব্যাক, `24` ফার্মওয়্যারের জনপ্রিয় HEN প্রিসেট।
- **STORM TORRENT-এ PS4 / PS4 Pro আইসোলেশন**: অ-PS4 টরেন্ট বাদ দেওয়া, `boost_trackers`, স্কোপ ব্যাজ ও ব্যাকগ্রাউন্ড অটো-ইমপোর্ট।
- **মাল্টি-সোর্স পোর্টাল ও মডুলার IPC**: সোর্স/মিরর গ্রুপিং, মাল্টি-পার্ট আর্কাইভ ও একাধিক PKG ব্যাচ ডাউনলোড, `qBittorrent`/`Torznab` মডাল এবং হালনাগাদ `StormInstaller`।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **固定20件ページネーションとヘッダー整理**: RuTracker PS4、PS4ポータル、FPKGiに下部固定ページネーションを追加し、右上ボタンを削除。`Century Gothic`を既定フォントとし、`2.2.0`からの自動移行を実装。
- **3列ファームウェア選択とBackport強化**: ワイドな3列モーダル、`PT_NOTE`/`.elf`パッチと`unfself.exe`フォールバック、`24`種対応の人気HENプリセット、Remarry参照ボタンを追加。
- **STORM TORRENTのPS4 / PS4 Pro完全分離**: 非PS4トレントを厳格除外し、`boost_trackers`修正、範囲バッジ、10秒間隔のバックグラウンド自動取り込みを追加。
- **マルチソース対応とIPCモジュール化**: ミラー/ソース別グループ化、分割アーカイブと複数PKGの一括取得、`qBittorrent`/`Torznab`モーダル、`src/ipc/`分割、`StormInstaller`更新を実施。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **固定每页20条分页与精简标题栏**: 为 RuTracker PS4、PS4 门户和 FPKGi 添加底部固定分页栏; 移除右上角按钮; 默认使用 `Century Gothic` 并自动迁移 `2.2.0` 的 `Inter`。
- **3列固件选择器与 Backport 增强**: 拓宽 3 列固件弹窗，新增 `PT_NOTE`/`.elf` 修补与 `unfself.exe` 回退，常用 HEN 预设扩展至 `24` 个固件并添加 Remarry 浏览按钮。
- **STORM TORRENT 严格隔离 PS4 / PS4 Pro**: 过滤非 PS4 种子，修复 `boost_trackers`，新增范围徽章和 10 秒后台自动导入。
- **多源门户与模块化 IPC**: 按来源/镜像分组并支持批量下载多卷压缩包和多个 PKG，新增 `qBittorrent`/`Torznab` 交互窗口，拆分 `src/ipc/` 并升级 `StormInstaller`。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**: Подписанные сборки доступны в секции **Assets** ниже:
  - `STORM_PS4_PKG_SENDER_2.3.1_Setup.exe` (`72 046 128` байт) - SHA-256: `2E41C0020073BEE8802E822EFDA6F38FE83E57350BAEFAA203D700A20B8D6A3C`
  - `STORM_PS4_PKG_SENDER_2.3.1_Portable.zip` (`18 220 799` байт) - SHA-256: `D4A93A695F4E1C922C40A767B515F8321E3018989E92464278CC2C4F223FD5DD`
  - `STORM_PS4_PKG_SENDER_2.3.1.apk` (`18 430 049` байт) - SHA-256: `11454194585C04F0032AD01D152D799F60AEABEB014578807BBDF284C5D6F2A0`
- **Контроль целостности**: Все бинарные файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` (`Valid`), Android APK подписан релизным ключом.
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
