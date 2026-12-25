> **Релиз 2.3.0** - *Полная унификация интерфейса и установщика в стиле экосистемы STORM SOFT, 11 встроенных шрифтов (`Century Gothic` по умолчанию), локализация контекстного меню трея, переход на официальный GoldHEN `2.4b19.2` с Ko-fi SiSTRo, все 61 прошивки PS4 (`1.76 - 14.05`) с пакетным бэкпортом и интерактивным редактором `param.sfo`, рекурсивным слиянием `Image0`/`Sc0` и `gengp4`, исправленный гид без обрезки, полная интеграция со `STORM TORRENT`, оффлайн-индекс RuTracker PS4 с DoH/Cloudflare-обходом, 492 ключа x 16 языков и Android `versionCode=20300`.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Oberfläche, Schriften und Installer**: 1-zu-1-Angleichung von Einstellungen, Vorschau, Mehrfarben-SVG-Icons und `StormInstaller` (inkl. Firewall-Regeln), 11 eingebettete Schriften mit `Century Gothic` als Standard sowie lokalisiertes Tray-Menü.
- **GoldHEN von Ko-fi SiSTRo**: Offizielles GoldHEN `2.4b19.2` direkt über SiSTRo Ko-fi mit integriertem Download-Fenster, lokalem Archiv-Import und GitHub-Archiv (`<= 2.4b18`).
- **61 PS4-Firmwares, Backport und SFO-Editor**: Unterstützung für `1.76 - 14.05`, Extract-once-Stapel-Backport mit Fortschrittsbalken, interaktiver `param.sfo`-In-Place-Editor, rekursive Zusammenführung von `Image0`/`Sc0` (`keystone` bleibt erhalten) und `gengp4`-Projektgenerator.
- **STORM TORRENT, RuTracker und Portale**: Live-Panel und Auto-Routing für `STORM TORRENT`, eingebetteter RuTracker-PS4-Index (`f=973`) mit DoH/TLS-SNI-Split-Bypass, gefilterte Guides auf `torfiles.ru`, lokalisierte Fehlermeldungen und unbeschnittene Anleitung (`guide.png` / `backport.png`).

### Vollständige Änderungsliste

- `src/*`, `embedded_fonts.rs`, `assets/fonts/*`, `assets/rutracker_ps4_index.json.gz`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` und `README.md`.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Unified UI, fonts, and StormInstaller**: 1-to-1 parity for Appearance settings with live `#appearancePreview`, multi-color SVG icons, centered dropdowns, 3-block About tab, `StormInstaller` with Century Gothic and firewall rules, 11 embedded WOFF2/TTF fonts (`Century Gothic` default), and OS-resolved tray context menu.
- **Official GoldHEN from SiSTRo Ko-fi**: Switched latest GoldHEN source to official SiSTRo Ko-fi (`2.4b19.2`) with built-in WebView2 download popup, local archive import, and archival GitHub releases (`<= 2.4b18`).
- **All 61 PS4 firmwares, batch backport, and SFO editor**: Expanded to `1.76 - 14.05`, added extract-once batch backport with live progress bar and `PUBTOOLINFO` `sdk_ver` patching, interactive `param.sfo` in-place editor, recursive `Image0`/`Sc0` merge preserving `keystone` and `right.sprx`, `FORMAT=obs`/`DD.DD` normalization, and `gengp4_app`/`gengp4_patch` integration.
- **STORM TORRENT, RuTracker PS4, portals, and Guide**: Integrated live `STORM TORRENT` panel and auto-routing pipeline, embedded authentic RuTracker PS4 offline index (`f=973`, 79 verified topics) with DoH and Cloudflare TLS-SNI-Split bypass, fixed Unicode Cyrillic guide filtering on `torfiles.ru`, localized error messages (`492` keys x `16` languages), fixed non-cropped interactive Guide with DOM-measured overlays, and shipped Android `versionCode=20300`.

### Full changelog

- `Cargo.toml`, `src/{embedded_fonts,models,ipc,web,main,android,tray,storage}.rs`, `src/services/{cf_bypass,goldhen,rutracker,portals,torrent_engine,backport,pkg,ps4_tools}.rs`.
- `ui/{index.html,styles.css,fonts.css,i18n.js,guide.js,app.js}`, `assets/{fonts,screenshots,rutracker_ps4_index.json.gz}`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs`, `README.md`.

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Interfaz, fuentes e instalador**: Paridad 1 a 1 en Apariencia con vista previa en vivo, iconos SVG multicolor, 11 fuentes integradas (`Century Gothic` por defecto), menú de bandeja localizado y `StormInstaller` actualizado.
- **GoldHEN oficial en Ko-fi SiSTRo**: Última versión GoldHEN `2.4b19.2` desde Ko-fi de SiSTRo con ventana de descarga integrada, importación de archivos locales y archivo en GitHub (`<= 2.4b18`).
- **61 firmwares PS4, backport y editor SFO**: Soporte completo `1.76 - 14.05`, backport por lotes con progreso en vivo, editor interactivo `param.sfo`, fusión recursiva `Image0`/`Sc0` (conserva `keystone`) y `gengp4`.
- **STORM TORRENT, RuTracker y portales**: Panel en vivo y enrutamiento automático a `STORM TORRENT`, índice offline RuTracker PS4 con bypass DoH/Cloudflare, filtro cirílico en `torfiles.ru`, guía sin recorte y Android `versionCode=20300`.

### Lista completa de cambios

- Actualización de `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` y `README.md`.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Interface, polices et installateur**: Parité 1 pour 1 de l'Apparence avec aperçu en direct, icônes SVG multicolores, 11 polices intégrées (`Century Gothic` par défaut), menu système localisé et `StormInstaller` mis à jour.
- **GoldHEN officiel sur Ko-fi SiSTRo**: Passage à GoldHEN `2.4b19.2` sur Ko-fi SiSTRo avec fenêtre de téléchargement intégrée, import d'archive locale et archives GitHub (`<= 2.4b18`).
- **61 firmwares PS4, backport et éditeur SFO**: Prise en charge de `1.76 - 14.05`, backport par lot avec barre de progression, éditeur interactif `param.sfo`, fusion récursive `Image0`/`Sc0` (`keystone` préservé) et `gengp4`.
- **STORM TORRENT, RuTracker et portails**: Panneau en direct et routage `STORM TORRENT`, index hors ligne RuTracker PS4 avec contournement DoH/Cloudflare, filtrage des guides sur `torfiles.ru`, guide non recadré et Android `versionCode=20300`.

### Liste complète des modifications

- Mise à jour de `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` et `README.md`.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Interfaccia, font e installer**: Parità 1 a 1 per Aspetto con anteprima live, icone SVG multicolore, 11 font integrati (`Century Gothic` predefinito), menu tray localizzato e `StormInstaller` aggiornato.
- **GoldHEN ufficiale su Ko-fi SiSTRo**: Ultima versione GoldHEN `2.4b19.2` da Ko-fi SiSTRo con popup di download integrato, importazione archivio locale e archivio GitHub (`<= 2.4b18`).
- **61 firmware PS4, backport ed editor SFO**: Supporto `1.76 - 14.05`, backport multiplo con barra di avanzamento, editor interattivo `param.sfo`, merge ricorsivo `Image0`/`Sc0` (`keystone` preservato) e `gengp4`.
- **STORM TORRENT, RuTracker e portali**: Pannello live e instradamento `STORM TORRENT`, indice offline RuTracker PS4 con bypass DoH/Cloudflare, filtro guide su `torfiles.ru`, guida non ritagliata e Android `versionCode=20300`.

### Elenco completo delle modifiche

- Aggiornamenti in `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` e `README.md`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais mudanças e melhorias

- **Interface, fontes e instalador**: Paridade 1 para 1 na Aparência com prévia ao vivo, ícones SVG coloridos, 11 fontes embutidas (`Century Gothic` padrão), menu da bandeja localizado e `StormInstaller` atualizado.
- **GoldHEN oficial no Ko-fi SiSTRo**: GoldHEN `2.4b19.2` direto do Ko-fi SiSTRo com janela de download integrada, importação local de arquivo e histórico no GitHub (`<= 2.4b18`).
- **61 firmwares PS4, backport e editor SFO**: Suporte completo `1.76 - 14.05`, backport em lote com progresso ao vivo, editor interativo `param.sfo`, mesclagem recursiva `Image0`/`Sc0` (mantém `keystone`) e `gengp4`.
- **STORM TORRENT, RuTracker e portais**: Painel ao vivo e roteamento `STORM TORRENT`, índice offline RuTracker PS4 com bypass DoH/Cloudflare, filtro de guias no `torfiles.ru`, guia sem corte e Android `versionCode=20300`.

### Lista completa de alterações

- Atualizações em `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` e `README.md`.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi chính và cải tiến

- **Giao diện, phông chữ và trình cài đặt**: Đồng bộ 1-1 giao diện Cài đặt với xem trước trực tiếp, biểu tượng SVG đa sắc, 11 phông chữ tích hợp (`Century Gothic` mặc định), menu khay hệ thống bản địa hóa và `StormInstaller` mới.
- **GoldHEN chính thức từ Ko-fi SiSTRo**: Chuyển sang GoldHEN `2.4b19.2` trên Ko-fi SiSTRo kèm cửa sổ tải tích hợp, nhập tệp lưu trữ cục bộ và kho lưu trữ GitHub (`<= 2.4b18`).
- **61 firmware PS4, backport và trình sửa SFO**: Hỗ trợ `1.76 - 14.05`, backport hàng loạt có thanh tiến trình, trình sửa `param.sfo` trực tiếp, gộp đệ quy `Image0`/`Sc0` giữ nguyên `keystone` và `gengp4`.
- **STORM TORRENT, RuTracker và cổng game**: Bảng điều khiển trực tiếp `STORM TORRENT`, chỉ mục ngoại tuyến RuTracker PS4 kèm vượt chặn DoH/Cloudflare, lọc bài hướng dẫn trên `torfiles.ru`, hướng dẫn không cắt ảnh và Android `versionCode=20300`.

### Danh sách thay đổi đầy đủ

- Cập nhật `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` và `README.md`.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Галоўныя змены і паляпшэнні

- **Інтэрфейс, шрыфты і ўсталёўшчык**: Поўная адпаведнасць адзінаму стылю афармлення з жывым праглядам, шматколернымі SVG-іконкамі, 11 убудаванымі шрыфтамі (`Century Gothic` па змаўчанні), лакалізаваным меню трэя і абноўленым `StormInstaller`.
- **Афіцыйны GoldHEN з Ko-fi SiSTRo**: Актуальная версія GoldHEN `2.4b19.2` з Ko-fi SiSTRo, убудаванае акно спампоўкі, імпарт лакальнага архіва і архіў GitHub (`<= 2.4b18`).
- **61 прашыўка PS4, бэкпорт і рэдактар SFO**: Падтрымка `1.76 - 14.05`, пакетны бэкпорт з жывым прагрэсам, інтэрактыўны рэдактар `param.sfo`, рэкурсіўнае зліццё `Image0`/`Sc0` (з захаваннем `keystone`) і `gengp4`.
- **STORM TORRENT, RuTracker і парталы**: Жывая панэль `STORM TORRENT`, афлайн-індэкс RuTracker PS4 з абыходам DoH/Cloudflare, фільтрацыя інструкцый на `torfiles.ru`, выпраўленая інструкцыя без абрэзкі і Android `versionCode=20300`.

### Поўны спіс змен

- Абноўлены `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` і `README.md`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Единый интерфейс, шрифты и установщик**: Приведено оформление настроек, живого предпросмотра (`#appearancePreview`), многоцветных векторных SVG-иконок, выпадающих списков, раздела «О программе» и установщика `StormInstaller` (с правилами Брандмауэра). Встроены 11 шрифтов с `Century Gothic` по умолчанию, исправлена локализация контекстного меню трея.
- **Официальный GoldHEN с Ko-fi SiSTRo**: Добавлен источник SiSTRo Ko-fi с актуальной версией GoldHEN `2.4b19.2`, встроенным окном загрузки WebView2, автоматическим импортом скачанного архива, ручным импортом локальных архивов и архивом старых версий на GitHub (`<= 2.4b18`).
- **Все 61 прошивки PS4, пакетный бэкпорт и редактор SFO**: Расширен список до `1.76 - 14.05`, добавлен быстрый пакетный бэкпорт с однократной распаковкой и живым прогресс-баром, правка `sdk_ver` в `PUBTOOLINFO`, интерактивный редактор `param.sfo` прямо внутри PKG, рекурсивное слияние `Image0`/`Sc0` (сохраняет `keystone` и `right.sprx`), нормализация `FORMAT=obs` / `DD.DD` и генерация проектов через `gengp4_app`/`gengp4_patch`.
- **STORM TORRENT, RuTracker PS4, порталы и инструкция**: Добавлена живая панель управления `STORM TORRENT` с автомаршрутизацией magnet и торрентов, встроенный оффлайн-индекс RuTracker PS4 (`f=973`, 79 проверенных релизов) с обходом Cloudflare (DoH и TLS SNI Split), вход и обновление ленты, исправлена кириллическая фильтрация гайдов на `torfiles.ru`, локализованы сообщения об ошибках (`492` ключа x `16` языков), исправлено отображение инструкции без обрезки со скриншотами `backport.png` и `guide.png`, обновлена сборка Android (`versionCode=20300`).

### Полный список изменений

- `Cargo.toml`, `src/{embedded_fonts,models,ipc,web,main,android,tray,storage}.rs`, `src/services/{cf_bypass,goldhen,rutracker,portals,torrent_engine,backport,pkg,ps4_tools}.rs`.
- `ui/{index.html,styles.css,fonts.css,i18n.js,guide.js,app.js}`, `assets/{fonts,screenshots,rutracker_ps4_index.json.gz}`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs`, `README.md`.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Інтерфейс, шрифти та інсталятор**: Єдине оформлення налаштувань із живим попереднім переглядом, кольоровими SVG-іконками, 11 вбудованими шрифтами (`Century Gothic` за замовчуванням), локалізованим меню трея та оновленим `StormInstaller`.
- **Офіційний GoldHEN з Ko-fi SiSTRo**: Актуальна версія GoldHEN `2.4b19.2` із Ko-fi SiSTRo, вбудоване вікно завантаження, імпорт локального архіву та архів GitHub (`<= 2.4b18`).
- **61 прошивка PS4, бекпорт і редактор SFO**: Підтримка `1.76 - 14.05`, пакетний бекпорт із прогрес-баром, інтерактивний редактор `param.sfo`, рекурсивне злиття `Image0`/`Sc0` (зі збереженням `keystone`) та `gengp4`.
- **STORM TORRENT, RuTracker і портали**: Жива панель `STORM TORRENT`, офлайн-індекс RuTracker PS4 з обходом DoH/Cloudflare, кирилична фільтрація інструкцій на `torfiles.ru`, інструкція без обрізання та Android `versionCode=20300`.

### Повний список змін

- Оновлено `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` і `README.md`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتری

- **انٹرفیس، فونٹس اور انسٹالر**: لائیو پیش نظارہ، کثیر رنگ SVG آئیکنز، 11 ایمبیڈڈ فونٹس (`Century Gothic` بطور ڈیفالٹ)، مقامی ٹرے مینو اور اپ ڈیٹ شدہ `StormInstaller`۔
- **سرکاری GoldHEN از Ko-fi SiSTRo**: تازہ ترین GoldHEN `2.4b19.2` براہ راست Ko-fi SiSTRo سے، بلٹ ان ڈاؤن لوڈ ونڈو، لوکل آرکائیو امپورٹ اور GitHub آرکائیو (`<= 2.4b18`)۔
- **61 PS4 فرم ویئرز، بیک پورٹ اور SFO ایڈیٹر**: `1.76 - 14.05` سپورٹ، بیچ بیک پورٹ، انٹرایکٹو `param.sfo` ایڈیٹر، `Image0`/`Sc0` مرج (`keystone` محفوظ) اور `gengp4`۔
- **STORM TORRENT، RuTracker اور پورٹلز**: لائیو `STORM TORRENT` پینل، RuTracker PS4 آف لائن انڈیکس بمعہ DoH/Cloudflare بائی پاس، `torfiles.ru` فلٹر، درست گائیڈ اور Android `versionCode=20300`۔

### مکمل تبدیلیوں کی فہرست

- `src/*`، `ui/*`، `assets/*`، `installer/StormInstaller/*`، `android/*`، `tests/integration_tests.rs` اور `README.md` اپ ڈیٹ کیے گئے۔

</details>

<details>
<summary><b>العربية</b></summary>

### أبرز التغييرات والتحسينات

- **الواجهة والخطوط والمثبت**: توحيد تصميم الإعدادات مع المعاينة المباشرة وأيقونات SVG متعددة الألوان و11 خطا مدمجا (`Century Gothic` افتراضيا) وقائمة صينية النظام المترجمة وتحديث `StormInstaller`.
- **GoldHEN الرسمي من Ko-fi SiSTRo**: الإصدار الأحدث GoldHEN `2.4b19.2` من Ko-fi SiSTRo مع نافذة تنزيل مدمجة واستيراد أرشيف محلي وأرشيف GitHub (`<= 2.4b18`).
- **61 إصدارا لـ PS4 وباكبورت ومحرر SFO**: دعم `1.76 - 14.05` وباكبورت دفعي مع شريط تقدم ومحرر `param.sfo` تفاعلي ودمج متكرر لـ `Image0`/`Sc0` مع حفظ `keystone` و`gengp4`.
- **STORM TORRENT وRuTracker والبوابات**: لوحة تحكم مباشرة لـ `STORM TORRENT` وفهرس RuTracker PS4 دون اتصال مع تجاوز DoH/Cloudflare وتصفية الأدلة في `torfiles.ru` ودليل غير مقصوص وAndroid `versionCode=20300`.

### قائمة التغييرات الكاملة

- تحديث `src/*` و`ui/*` و`assets/*` و`installer/StormInstaller/*` و`android/*` و`tests/integration_tests.rs` و`README.md`.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य परिवर्तन और सुधार

- **इंटरफ़ेस, फ़ॉन्ट और इंस्टॉलर**: लाइव प्रीव्यू, मल्टी-कलर SVG आइकन, 11 एम्बेडेड फ़ॉन्ट (`Century Gothic` डिफ़ॉल्ट), लोकलाइज़्ड ट्रे मेनू और अपडेटेड `StormInstaller`।
- **आधिकारिक GoldHEN (Ko-fi SiSTRo)**: नवीनतम GoldHEN `2.4b19.2` सीधे SiSTRo Ko-fi से, इन-बिल्ट डाउनलोड पॉपअप, लोकल आर्काइव इम्पोर्ट और GitHub आर्काइव (`<= 2.4b18`)।
- **61 PS4 फ़र्मवेयर, बैकपोर्ट और SFO एडिटर**: `1.76 - 14.05` सपोर्ट, प्रोग्रेस बार के साथ बैच बैकपोर्ट, इंटरैक्टिव `param.sfo` एडिटर, `Image0`/`Sc0` रिकर्सिव मर्ज (`keystone` सुरक्षित) और `gengp4`।
- **STORM TORRENT, RuTracker और पोर्टल**: लाइव `STORM TORRENT` पैनल, DoH/Cloudflare बायपास के साथ RuTracker PS4 ऑफ़लाइन इंडेक्स, `torfiles.ru` गाइड फ़िल्टर, सही गाइड डिस्प्ले और Android `versionCode=20300`।

### पूर्ण परिवर्तन सूची

- `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` और `README.md` अपडेट किए गए।

</details>

<details>
<summary><b>বাংলা</b></summary>

### প্রধান পরিবর্তন ও উন্নতি

- **ইন্টারফেস, ফন্ট ও ইনস্টলার**: লাইভ প্রিভিউ, রঙিন SVG আইকন, 11টি এমবেডেড ফন্ট (`Century Gothic` ডিফল্ট), লোকালাইজড ট্রে মেনু এবং আপডেটকৃত `StormInstaller`।
- **অফিসিয়াল GoldHEN (Ko-fi SiSTRo)**: সর্বশেষ GoldHEN `2.4b19.2` সরাসরি SiSTRo Ko-fi থেকে, বিল্ট-ইন ডাউনলোড উইন্ডো, লোকাল আর্কাইভ ইমপোর্ট ও GitHub আর্কাইভ (`<= 2.4b18`)।
- **61টি PS4 ফার্মওয়্যার, ব্যাকপোর্ট ও SFO এডিটর**: `1.76 - 14.05` সাপোর্ট, প্রগ্রেস বারসহ ব্যাচ ব্যাকপোর্ট, ইন্টারেক্টিভ `param.sfo` এডিটর, `Image0`/`Sc0` মার্জ (`keystone` সংরক্ষিত) ও `gengp4`।
- **STORM TORRENT, RuTracker ও পোর্টাল**: লাইভ `STORM TORRENT` প্যানেল, DoH/Cloudflare বাইপাসসহ RuTracker PS4 অফলাইন ইনডেক্স, `torfiles.ru` গাইড ফিল্টার, পূর্ণাঙ্গ গাইড এবং Android `versionCode=20300`।

### সম্পূর্ণ পরিবর্তনের তালিকা

- `src/*`, `ui/*`, `assets/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs` ও `README.md` আপডেট করা হয়েছে।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更点と改善

- **UI・フォント・インストーラー**: ライブプレビュー付き外観設定、マルチカラー SVG アイコン、11 種類の内蔵フォント（既定 `Century Gothic`）、多言語対応トレイメニュー、`StormInstaller` を統一仕様へ更新しました。
- **SiSTRo Ko-fi 公式 GoldHEN**: 最新版 GoldHEN `2.4b19.2` を SiSTRo Ko-fi から取得する内蔵ダウンロード窓、ローカルアーカイブ取込、GitHub 過去版（`<= 2.4b18`）に対応しました。
- **全 61 FW・一括バックポート・SFO エディター**: `1.76 - 14.05` 対応、進捗表示付き一括バックポート、`param.sfo` 直接編集、`keystone` を保持する `Image0`/`Sc0` 再帰マージ、`gengp4` 連携を実装しました。
- **STORM TORRENT・RuTracker・ポータル・ガイド**: `STORM TORRENT` ライブ操作パネルと自動ルーティング、DoH/Cloudflare 回避付き RuTracker PS4 オフライン索引、`torfiles.ru` 解説記事除外、見切れ修正済みガイド、Android `versionCode=20300` を収録しました。

### 全変更一覧

- `src/*`、`ui/*`、`assets/*`、`installer/StormInstaller/*`、`android/*`、`tests/integration_tests.rs`、`README.md` を更新しました。

</details>

<details>
<summary><b>简体中文</b></summary>

### 核心更新与改进

- **界面、字体与安装器**: 统一外观设置与实时预览、多色 SVG 图标、11 款内置字体（默认 `Century Gothic`）、本地化托盘菜单以及全新 `StormInstaller`（含防火墙规则）。
- **SiSTRo Ko-fi 官方 GoldHEN**: 切换至官方 SiSTRo Ko-fi 的最新 GoldHEN `2.4b19.2`，支持内置下载窗口、本地归档导入与 GitHub 历史版本（`<= 2.4b18`）。
- **全部 61 个 PS4 固件、批量降级与 SFO 编辑器**: 扩展至 `1.76 - 14.05`，支持带进度条的单次解包批量降级、交互式 `param.sfo` 原位编辑、保留 `keystone` 的 `Image0`/`Sc0` 递归合并及 `gengp4` 项目生成。
- **STORM TORRENT、RuTracker、门户与指南**: 新增 `STORM TORRENT` 实时面板与自动路由、内嵌 RuTracker PS4 离线索引并支持 DoH/Cloudflare 绕过、修复 `torfiles.ru` 教程过滤、修复未裁剪的交互指南，以及发布 Android `versionCode=20300`。

### 完整更新日志

- 更新 `src/*`、`ui/*`、`assets/*`、`installer/StormInstaller/*`、`android/*`、`tests/integration_tests.rs` 与 `README.md`。

</details>

---

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

| Файл | Размер | SHA-256 | Описание |
| --- | --- | --- | --- |
| `STORM_PS4_PKG_SENDER_2.3.0_Setup.exe` | 74545712 байт (71.09 МБ) | `61219cae637a13d657a4659eeb964c16f67c3ebdf331690ba2b29a342e4bbb45` | Автономный установщик Windows x64 (`StormInstaller`, подпись STORM TEAM) |
| `STORM_PS4_PKG_SENDER_2.3.0_Portable.zip` | 20726449 байт (19.77 МБ) | `1b917cde85da57fd3ca77319d8f58c6b29a2dbb99955b8157c4fc4dca6dfe3b7` | Портативная версия Windows (`STORM PS4 PKG SENDER.exe`, маркер `.portable`) |
| `STORM_PS4_PKG_SENDER_2.3.0.apk` | 18298084 байт (17.45 МБ) | `f900010760fcfadd7c014369316fce91c741b330555060445b0c5eac7aaafd69` | Android APK (`arm64-v8a`, `x86_64`, `versionCode=20300`, подпись STORM SERTIFICATE) |

- **Установка и запуск:**
  1. Windows (установка): скачайте `STORM_PS4_PKG_SENDER_2.3.0_Setup.exe` и запустите мастер установки.
  2. Windows (портативно): распакуйте `STORM_PS4_PKG_SENDER_2.3.0_Portable.zip` и запустите `STORM PS4 PKG SENDER.exe`.
  3. Android: установите `STORM_PS4_PKG_SENDER_2.3.0.apk` поверх предыдущей версии и выдайте разрешения на файлы и уведомления.

</details>
