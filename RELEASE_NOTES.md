> **Релиз 2.4.0** - *Полный переход на утвержденный дизайн экосистемы STORM HYPER VELVET 2.0.0, внедрение Закона 70 (память позиции окна и Windows 11 Snap Layouts), межпроектная синхронизация оформления `%AppData%\STORM\ecosystem_profile.json`, поддержка URI `storm://`, усиление безопасности локального веб-сервера и Android WebView, а также обновление инсталлятора StormInstaller и очистка зависимостей по итогам полного аудита 35-профильного совета STORM TEAM v7.0.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **STORM HYPER VELVET 2.0.0 (0 Drift)**: Einheitliche Dichte `HYPER COMPACT PRO` (204px Seitenleiste, 28px Statusleiste, 30px Steuerelemente), `VELVET NEUMORPH`-Hervorhebung, feine 1px-Facettenrahmen (`--f-width: 1px`), durchgängig fette Feld-/Spalten-/KPI-Beschriftungen, harmonisierte Jewel-Buttons strikt mit weißem Text (`#ffffff`, >= 4.5:1), GPU-Ripple-Effekt, `prefers-reduced-motion`, 9 kanonische Themen, 13 Akzente, 11 Offline-Schriften (`Century Gothic` Standard, inklusive `Orbitron` und `Fira Code`), 11 WCAG-AA-`DAY`-Icon-Farben sowie einheitliche 3-zeilige Icon-Kacheln (`StormUniformIconGrid`) ohne Abkürzungen.
- **Gesetz 70, Ökosystem-Sync und `storm://`**: Dauerhafte Fensterposition/-größe mit Multi-Monitor-`rcWork`-Clamping, native Windows-11-Snap-Layouts (`WS_THICKFRAME | WS_MAXIMIZEBOX`, `WM_NCHITTEST` `HTMAXBUTTON`), 4 kanonische Einstellungs-Tabs, automatische verlustfreie Synchronisierung über `%AppData%\STORM\ecosystem_profile.json` und `storm://`-URI-Verarbeitung.
- **Sicherheit, Android und StormInstaller**: Token-Prüfung auf `/api/pkg-icon/{id}` und `/api/save-icon/{tid}`, striktes `MIXED_CONTENT_NEVER_ALLOW` und Host-Validierung im Android-Auth-Browser, einmalige Speicherberechtigungs-Abfrage, 4 ungenutzte Cargo-Crates entfernt sowie `StormInstaller 2.4.0` mit 9 Themen, 13 Akzenten, `#ffffff`-Jewel-Buttons, 1px-Rahmen und `ecosystem_profile.json`-Sync.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Approved Unified Design `STORM HYPER VELVET 2.0.0` (0 cross-project drift)**: Applied `HYPER COMPACT PRO` density (`204px` sidebar, `28px` statusbar, `30px` controls), `VELVET NEUMORPH` highlights, thin `1px` directional faceted bevels (`--f-width: 1px`, zero glare overlays), bold field/column/KPI/sidebar-status labels (`font-weight: 700`), harmonized jewel semantic buttons strictly using `#ffffff` text (`>= 4.5:1`), GPU Radial Energy Ripple with `prefers-reduced-motion` support, 9 canonical themes (`MIDNIGHT`, `NIGHT`, `DARK`, `DAY`, `FANTASY`, `CYBERPUNK`, `WARHAMMER 40K`, `ELEMENTAL`, `STORM`) with automatic legacy migration, 13 accents, 11 offline fonts (`Century Gothic` default, adding `Orbitron` and `Fira Code`), 11 WCAG AA `DAY` icon tokens, and uniform 3-line full-word auto-sizing tiles (`StormUniformIconGrid`) with zero abbreviations across all 16 languages.
- **Law 70 Window Placement & Win11 Snap Layouts + Ecosystem Synergy**: Added persistent window position, size, and maximized state restoration clamped to active monitor work area (`rcWork`), native Windows 11 Snap Layouts (`WS_THICKFRAME | WS_MAXIMIZEBOX` + `WM_NCHITTEST` `HTMAXBUTTON`), 4 canonical Settings tabs with Law 66 `3x2` About KPI grid, non-clobbering `%AppData%\STORM\ecosystem_profile.json` appearance sync (desktop + installer), and `storm://` URI argument dispatch.
- **Security, Android, StormInstaller, and Supply Chain**: Enforced `check_auth` on `/api/pkg-icon/{id}` and `/api/save-icon/{tid}`; hardened Android WebView with `MIXED_CONTENT_NEVER_ALLOW`, auth-browser host allowlist validation, and one-time all-files permission prompt; pruned 4 unused Cargo dependencies (`qrcode`, `brotli`, `blake3`, `md-5`); updated `StormInstaller 2.4.0` to 9 themes, 13 accents, harmonized `#ffffff` jewel buttons, `1px` borders, and ecosystem profile sync.

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **STORM HYPER VELVET 2.0.0 (0 desviación)**: Densidad `HYPER COMPACT PRO`, resaltado `VELVET NEUMORPH`, biseles finos de 1px, etiquetas en negrita, botones armonizados con texto `#ffffff` (>= 4.5:1), 9 temas, 13 acentos, 11 fuentes integradas (`Century Gothic` por defecto), iconos WCAG AA para `DAY` y cuadrícula uniforme `StormUniformIconGrid` sin abreviaturas.
- **Ley 70, sincronización y `storm://`**: Memoria de posición y tamaño con límites `rcWork` multimonitor, soporte nativo Windows 11 Snap Layouts (`HTMAXBUTTON`), 4 pestañas canónicas de ajustes, sincronización `%AppData%\STORM\ecosystem_profile.json` y soporte URI `storm://`.
- **Seguridad, Android y StormInstaller**: Autenticación en `/api/pkg-icon` y `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` y lista blanca de hosts en Android, limpieza de 4 dependencias Cargo y `StormInstaller 2.4.0` actualizado.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **STORM HYPER VELVET 2.0.0 (0 dérive)**: Densité `HYPER COMPACT PRO`, surbrillance `VELVET NEUMORPH`, biseaux fins 1px, libellés en gras, boutons harmonisés à texte `#ffffff` (>= 4.5:1), 9 thèmes, 13 accents, 11 polices hors ligne (`Century Gothic` par défaut), icônes `DAY` WCAG AA et grille uniforme `StormUniformIconGrid` sans abréviations.
- **Loi 70, synchronisation et `storm://`**: Persistance de la position et taille de fenêtre bornée à `rcWork`, Snap Layouts natif Windows 11 (`HTMAXBUTTON`), 4 onglets canoniques dans Paramètres, synchronisation `%AppData%\STORM\ecosystem_profile.json` et gestion des URI `storm://`.
- **Sécurité, Android et StormInstaller**: Contrôle de jeton sur `/api/pkg-icon` et `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` et validation des hôtes sur Android, suppression de 4 crates inutilisés et `StormInstaller 2.4.0` aligné.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **STORM HYPER VELVET 2.0.0 (0 drift)**: Densità `HYPER COMPACT PRO`, evidenziazione `VELVET NEUMORPH`, bordi sfaccettati da 1px, etichette in grassetto, pulsanti armonizzati con testo `#ffffff` (>= 4.5:1), 9 temi, 13 accenti, 11 font integrati (`Century Gothic` predefinito), icone `DAY` WCAG AA e griglia uniforme `StormUniformIconGrid` senza abbreviazioni.
- **Legge 70, sincronizzazione e `storm://`**: Persistenza posizione/dimensione finestra con clamp `rcWork`, Windows 11 Snap Layouts nativo (`HTMAXBUTTON`), 4 schede Impostazioni canoniche, sincronizzazione `%AppData%\STORM\ecosystem_profile.json` e URI `storm://`.
- **Sicurezza, Android e StormInstaller**: Autenticazione su `/api/pkg-icon` e `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` e controllo host su Android, rimozione di 4 crate inutilizzati e `StormInstaller 2.4.0`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **STORM HYPER VELVET 2.0.0 (0 desvio)**: Densidade `HYPER COMPACT PRO`, realce `VELVET NEUMORPH`, bordas finas de 1px, rótulos em negrito, botões harmonizados com texto `#ffffff` (>= 4.5:1), 9 temas, 13 cores de destaque, 11 fontes offline (`Century Gothic` padrão), ícones `DAY` WCAG AA e grade uniforme `StormUniformIconGrid` sem abreviações.
- **Lei 70, sincronização e `storm://`**: Memória de posição e tamanho da janela com clamp `rcWork`, Windows 11 Snap Layouts nativo (`HTMAXBUTTON`), 4 abas canônicas de Configurações, sincronização `%AppData%\STORM\ecosystem_profile.json` e suporte a URI `storm://`.
- **Segurança, Android e StormInstaller**: Autenticação em `/api/pkg-icon` e `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` e validação de host no Android, remoção de 4 crates não usados e `StormInstaller 2.4.0`.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **STORM HYPER VELVET 2.0.0 (0 sai lệch)**: Mật độ `HYPER COMPACT PRO`, nổi bật `VELVET NEUMORPH`, viền 1px mảnh, nhãn in đậm, nút hài hòa chữ trắng `#ffffff` (>= 4.5:1), 9 chủ đề, 13 màu nhấn, 11 phông offline (`Century Gothic` mặc định), biểu tượng `DAY` chuẩn WCAG AA và lưới đồng bộ `StormUniformIconGrid` không viết tắt.
- **Luật 70, đồng bộ hệ sinh thái và `storm://`**: Ghi nhớ vị trí và kích thước cửa sổ theo `rcWork`, hỗ trợ Windows 11 Snap Layouts gốc (`HTMAXBUTTON`), 4 tab Cài đặt chuẩn, đồng bộ `%AppData%\STORM\ecosystem_profile.json` và xử lý URI `storm://`.
- **Bảo mật, Android và StormInstaller**: Kiểm tra token trên `/api/pkg-icon` và `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` và kiểm tra máy chủ trên Android, gỡ 4 crate thừa và nâng cấp `StormInstaller 2.4.0`.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **STORM HYPER VELVET 2.0.0 (0 разыходжанняў)**: Шчыльнасць `HYPER COMPACT PRO`, вылучэнне `VELVET NEUMORPH`, тонкая 1px агранка, паўтлустыя подпісы палёў і слупкоў, гарманічныя кнопкі з белым тэкстам `#ffffff` (>= 4.5:1), 9 тэм, 13 акцэнтаў, 11 шрыфтоў (`Century Gothic` па змаўчанні), палітра іконак `DAY` па WCAG AA і адзіная сетка плітак `StormUniformIconGrid` без скарачэнняў.
- **Закон 70, сінхранізацыя і `storm://`**: Памяць пазіцыі і памеру акна з абмежаваннем па `rcWork`, натыўны Windows 11 Snap Layouts (`HTMAXBUTTON`), 4 кананічныя ўкладкі налад, сінхранізацыя `%AppData%\STORM\ecosystem_profile.json` і падтрымка URI `storm://`.
- **Бяспека, Android і StormInstaller**: Праверка токена на `/api/pkg-icon` і `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` і праверка даменаў на Android, выдаленне 4 лішніх Cargo-крэйтаў і абнаўленне `StormInstaller 2.4.0`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Утвержденный дизайн экосистемы STORM HYPER VELVET 2.0.0 (`0 DRIFT`)**: Внедрена компактная сетка `HYPER COMPACT PRO` (сайдбар `204px`, статусбар `28px`, элементы `30px`), бархатное выделение `VELVET NEUMORPH`, тонкая 1px направленная огранка полей и карточек (`--f-width: 1px`, без бликовых перекрытий), жирные названия всех полей, столбцов, карточек показателей и нижней карточки консоли (`font-weight: 700`), гармоничные кнопки действий строго с белым текстом `#ffffff` (контраст >= 4.5:1), GPU Radial Energy Ripple с поддержкой `prefers-reduced-motion`, 9 канонических тем (`MIDNIGHT`, `NIGHT`, `DARK`, `DAY`, `FANTASY`, `CYBERPUNK`, `WARHAMMER 40K`, `ELEMENTAL`, `STORM`) с автоматической миграцией старых настроек, 13 акцентов, 11 встроенных шрифтов (`Century Gothic` по умолчанию, добавлены `Orbitron` и `Fira Code`), 11 WCAG AA цветов иконок для светлой темы `DAY`, а также автоматическое выравнивание 3-строчных плиток без сокращений (`StormUniformIconGrid`) на всех 16 языках.
- **Закон 70 (память окна и Windows 11 Snap Layouts) и синергия экосистемы**: Реализовано сохранение и восстановление координат, размеров и состояния развертывания окна с проверкой рабочей области мониторов (`MonitorFromRect` / `MonitorFromWindow` / `rcWork`), нативная поддержка Windows 11 Snap Layouts (`WS_THICKFRAME | WS_MAXIMIZEBOX`, `WM_NCHITTEST` -> `HTMAXBUTTON`), 4 канонические вкладки настроек с сеткой 3x2 в разделе «О программе» (Закон 66), неразрушающая синхронизация оформления через `%AppData%\STORM\ecosystem_profile.json` (приложение + установщик) и обработка URI `storm://`.
- **Безопасность, Android, StormInstaller и чистота зависимостей**: Добавлена обязательная проверка токена (`check_auth`) на `/api/pkg-icon/{id}` и `/api/save-icon/{tid}`; в Android WebView включен режим `MIXED_CONTENT_NEVER_ALLOW`, добавлена проверка разрешенных доменов в окне авторизации и одноразовый запрос разрешения на доступ к файлам; удалены 4 неиспользуемые Cargo-зависимости (`qrcode`, `brotli`, `blake3`, `md-5`); установщик `StormInstaller 2.4.0` переведен на 9 тем, 13 акцентов, гармоничные кнопки с `#ffffff` текстом, 1px рамки и синхронизацию `ecosystem_profile.json`.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **STORM HYPER VELVET 2.0.0 (`0 DRIFT`)**: Щільність `HYPER COMPACT PRO`, виділення `VELVET NEUMORPH`, тонка 1px огранка, жирні назви полів і стовпців, гармонійні кнопки з білим текстом `#ffffff` (>= 4.5:1), 9 тем, 13 акцентів, 11 шрифтів (`Century Gothic` за замовчуванням), палітра іконок `DAY` за WCAG AA та сітка плиток `StormUniformIconGrid` без скорочень.
- **Закон 70, синхронізація та `storm://`**: Пам'ять позиції та розміру вікна з перевіркою `rcWork`, нативний Windows 11 Snap Layouts (`HTMAXBUTTON`), 4 канонічні вкладки налаштувань, синхронізація `%AppData%\STORM\ecosystem_profile.json` і підтримка URI `storm://`.
- **Безпека, Android та StormInstaller**: Перевірка токена на `/api/pkg-icon` та `/api/save-icon`, `MIXED_CONTENT_NEVER_ALLOW` і перевірка хостів на Android, видалення 4 зайвих Cargo-залежностей та оновлення `StormInstaller 2.4.0`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **STORM HYPER VELVET 2.0.0**: `HYPER COMPACT PRO` لے آؤٹ، باریک 1px بارڈرز، بولڈ فیلڈ لیبلز، سفید متن `#ffffff` والے بٹن، 9 تھیمز، 13 ایکسنٹس، 11 آف لائن فونٹس اور مخففات کے بغیر `StormUniformIconGrid`۔
- **قانون 70 اور ایکو سسٹم سنک**: ونڈو پوزیشن/سائز کی بحالی (`rcWork`)، Windows 11 Snap Layouts (`HTMAXBUTTON`)، `%AppData%\STORM\ecosystem_profile.json` سنک اور `storm://` URI سپورٹ۔
- **سیکیورٹی، اینڈرائیڈ اور انسٹالر**: `/api/pkg-icon` و `/api/save-icon` پر ٹوکن جانچ، اینڈرائیڈ میں `MIXED_CONTENT_NEVER_ALLOW` اور `StormInstaller 2.4.0` اپ ڈیٹ۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **تصميم STORM HYPER VELVET 2.0.0 الموحد**: كثافة `HYPER COMPACT PRO`، حواف دقيقة 1px، عناوين حقول عريضة، أزرار بنص أبيض `#ffffff` (>= 4.5:1)، 9 سمات، 13 لون تمييز، 11 خطا مدمجا، أيقونات `DAY` بمعيار WCAG AA وشبكة `StormUniformIconGrid` بلا اختصارات.
- **القانون 70 ومزامنة المنظومة و`storm://`**: حفظ واستعادة موضع وحجم النافذة مع حدود `rcWork`، دعم Windows 11 Snap Layouts (`HTMAXBUTTON`)، 4 تبويبات إعدادات، مزامنة `%AppData%\STORM\ecosystem_profile.json` ودعم `storm://`.
- **الأمان وأندرويد والمثبت**: التحقق من الرمز في `/api/pkg-icon` و`/api/save-icon`، وتفعيل `MIXED_CONTENT_NEVER_ALLOW` والتحقق من النطاقات في أندرويد، وإزالة 4 حزم غير مستخدمة وتحديث `StormInstaller 2.4.0`.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **STORM HYPER VELVET 2.0.0 डिज़ाइन**: `HYPER COMPACT PRO` डेंसिटी, पतले 1px बॉर्डर, बोल्ड फ़ील्ड लेबल, `#ffffff` टेक्स्ट वाले बटन, 9 थीम, 13 एक्सेंट, 11 ऑफ़लाइन फ़ॉन्ट, WCAG AA `DAY` आइकन और बिना संक्षिप्त रूपों के `StormUniformIconGrid`।
- **नियम 70, इकोसिस्टम सिंक और `storm://`**: मल्टी-मॉनिटर `rcWork` क्लैम्प के साथ विंडो स्थिति/आकार मेमोरी, Windows 11 Snap Layouts (`HTMAXBUTTON`), 4 सेटिंग्स टैब, `%AppData%\STORM\ecosystem_profile.json` सिंक और `storm://` URI सपोर्ट।
- **सुरक्षा, Android और StormInstaller**: `/api/pkg-icon` व `/api/save-icon` पर टोकन जांच, Android में `MIXED_CONTENT_NEVER_ALLOW` व होस्ट जांच, 4 अनुपयोगी क्रेट हटाए गए और `StormInstaller 2.4.0` अपडेट।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **STORM HYPER VELVET 2.0.0 ডিজাইন**: `HYPER COMPACT PRO` ডেনসিটি, 1px বর্ডার, বোল্ড ফিল্ড লেবেল, `#ffffff` টেক্সটযুক্ত বাটন, ৯টি থিম, ১৩টি অ্যাকসেন্ট, ১১টি অফলাইন ফন্ট, WCAG AA `DAY` আইকন এবং সংক্ষিপ্ত রূপবিহীন `StormUniformIconGrid`।
- **আইন ৭০, ইকোসিস্টেম সিঙ্ক ও `storm://`**: `rcWork` ক্ল্যাম্পসহ উইন্ডো পজিশন/সাইজ মেমোরি, Windows 11 Snap Layouts (`HTMAXBUTTON`), ৪টি সেটিংস ট্যাব, `%AppData%\STORM\ecosystem_profile.json` সিঙ্ক ও `storm://` URI সাপোর্ট।
- **নিরাপত্তা, Android ও StormInstaller**: `/api/pkg-icon` ও `/api/save-icon`-এ টোকেন যাচাই, Android-এ `MIXED_CONTENT_NEVER_ALLOW` ও হোস্ট যাচাই, ৪টি অব্যবহৃত ক্রেট অপসারণ এবং `StormInstaller 2.4.0`।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **統一デザイン STORM HYPER VELVET 2.0.0 (ドリフト 0)**: `HYPER COMPACT PRO` 密度 (サイドバー 204px / ステータスバー 28px)、`VELVET NEUMORPH`、1px の繊細なファセット枠、太字の項目・列ラベル、`#ffffff` 統一文字のジュエルボタン、9 テーマ、13 アクセント、11 オフラインフォント (`Century Gothic` 標準・`Orbitron`/`Fira Code` 追加)、`DAY` 向け WCAG AA アイコン色および略語なしの `StormUniformIconGrid` を実装。
- **Law 70 ウィンドウ記憶・Windows 11 Snap Layouts・エコシステム同期**: マルチモニター `rcWork` クランプ対応のウィンドウ位置/サイズ復元、Windows 11 Snap Layouts (`HTMAXBUTTON`)、4 つの標準設定タブ、`%AppData%\STORM\ecosystem_profile.json` 同期および `storm://` URI 処理を追加。
- **セキュリティ・Android・StormInstaller**: `/api/pkg-icon` と `/api/save-icon` のトークン検証、Android WebView の `MIXED_CONTENT_NEVER_ALLOW` と認証ホスト検証、未使用クレート 4 件の削除、および `StormInstaller 2.4.0` の全面刷新を実施。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **统一生态设计 STORM HYPER VELVET 2.0.0 (零漂移)**: 全面应用 `HYPER COMPACT PRO` 紧凑密度（侧栏 204px / 状态栏 28px / 控件 30px）、`VELVET NEUMORPH` 丝绒高亮、1px 精致切面边框、全部字段/列名/指标卡粗体标签、统一 `#ffffff` 白色文字的宝石色调按钮、GPU 涟漪与 `prefers-reduced-motion`、9 套规范主题（含旧配置自动迁移）、13 种强调色、11 款离线字体（默认 `Century Gothic`，新增 `Orbitron` 与 `Fira Code`）、`DAY` 浅色主题 WCAG AA 图标色板及无缩写的 `StormUniformIconGrid` 统一图标网格。
- **第 70 号准则窗口记忆、Windows 11 Snap Layouts 与生态同步**: 实现多屏 `rcWork` 边界裁剪的窗口位置与尺寸记忆、原生 Windows 11 Snap Layouts (`HTMAXBUTTON`)、4 个规范设置标签页、`%AppData%\STORM\ecosystem_profile.json` 非破坏式外观同步以及 `storm://` URI 协议参数分发。
- **安全加固、Android 与 StormInstaller**: 为 `/api/pkg-icon/{id}` 与 `/api/save-icon/{tid}` 增加强制令牌校验；Android 端启用 `MIXED_CONTENT_NEVER_ALLOW`、登录浏览器域名白名单与一次性存储权限弹窗；清理 4 个未使用的 Cargo 依赖；同步更新 `StormInstaller 2.4.0` 为 9 主题、13 强调色、`#ffffff` 宝石按钮、1px 边框与生态配置同步。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**:
  - `STORM_PS4_PKG_SENDER_2.4.0_Setup.exe` (70.94 МБ) - SHA-256: `e2f745410ce5e9fb860a85784dd0b933d4785d85bf1bf24e3aaf6976215c867b`
  - `STORM_PS4_PKG_SENDER_2.4.0_Portable.zip` (19.60 МБ) - SHA-256: `35fe9b0821ff1f8835d6ae64166403fb0b4ef7be11ca9fd6978a857287648a04`
  - `STORM_PS4_PKG_SENDER_2.4.0.apk` (20.10 МБ) - SHA-256: `9af8c79f25fff1d5c804c80fd16fb37639000b250477d1ebd7a3f71b021630d8`
  - `SHA256SUMS.txt` - сводный файл контрольных сумм для автоматической проверки целостности.
- **Контроль целостности**: Все исполняемые файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` с меткой времени DigiCert SHA-256 (`Valid`), Android APK подписан релизным ключом `CN=STORM SERTIFICATE` (`apksigner verify` OK).
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
