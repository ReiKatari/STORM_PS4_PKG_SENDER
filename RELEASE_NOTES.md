> **Релиз 2.2.0** - *Крупное обновление: виртуальная потоковая передача Split PKG, ZIP-Store (0% распаковки) и каталог `/api/catalog`, глубокая проверка FPKG/Retail/PRO/HDR/Keystone, FSELF-бэкпорт и перепривязка обновлений (`Remarry`), хаб GoldHEN (плагины, патчи, `config.ini`), менеджер сохранений (трофеи и Keystone), 5-вкладочный центр управления PS4 с живым `klog`, интерфейс и инсталлятор по единому стандарту оформления, 438 ключей x 16 языков и Android `versionCode=20200`.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Virtuelles Streaming, Split PKG und Katalog-API**: HTTP-Range-Streaming für geteilte PKG-Dateien (`.pkg.001`/`.part`), direktes Streaming unkomprimierter `ZIP-Store`-Archive ohne Entpacken und `/api/catalog`-Endpunkt für `STORM PS4 PKG INSTALLER 2.1.0`.
- **Tiefe PKG-Prüfung, Backport und Remarry**: Validierung von `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `VR`, `Keystone`, `PT_SCE_MODULE_PARAM`- und Fake-SELF-Patching (`4F 15 3D 1D`), `Remarry Update to Base` gegen `CE-36434-0` sowie Sony-Changelog-Abruf.
- **GoldHEN-Hub, Save-Tools und 5-Tab-Konsole**: Verwaltung von GoldHEN-Plugins, Patches und `config.ini`, Trophäen-/Keystone-Werkzeuge für Spielstände (`CE-33116-4`), `FPKGi`-JSON-Export sowie Live-`klog`-SSE-Stream, APU/SoC-Temperaturen und getrennte Laufwerkszeilen.
- **Oberfläche, Installer und Android**: 438 übersetzte Schlüssel in 16 Sprachen, 9 kanonische Designs, 10 Schriftarten, Live-Design-Vorschau, interaktive Tour und Guide (`F1`), aktualisierter `StormInstaller` (alle Themes inklusive `DAY`) und Android-Build (`versionCode=20200`) mit OTG-SAF-Unterstützung.

### Vollständige Änderungsliste

- `Cargo.toml`, `src/models.rs`, `src/storage.rs`: Version `2.2.0` und neue Datenmodelle für Virtual Streaming, GoldHEN-Hub, Saves und Konsole.
- `src/services/{http_pkg_server,pkg,backport,patches,ps4_client,saves,goldhen_hub,ps4_tools}.rs`: Split/ZIP-Streaming, `/api/catalog`, tiefe PKG-Prüfung, FSELF-Backport, Remarry, GoldHEN-Hub, Konsolensteuerung und Saves.
- `src/{ipc,web,main,android}.rs`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `tests/integration_tests.rs`: 16-sprachige UI, Offline-Screenshots, korrigiertes Theme-Matching im Installer und 11 bestandene Integrationstests.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Virtual PKG streaming and catalog API**: Seamless HTTP Range streaming across split PKG parts (`.pkg.001`/`.part`), zero-extract streaming inside `ZIP-Store` archives, and the `/api/catalog` endpoint paired with `STORM PS4 PKG INSTALLER 2.1.0`.
- **Deep PKG validation, FSELF backport, and Remarry**: Strict `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `VR`, and `Keystone` checks, `PT_SCE_MODULE_PARAM` and Fake SELF (`4F 15 3D 1D`) SDK patching, `Remarry Update to Base` to resolve `CE-36434-0`, and Sony patch changelog fetching.
- **GoldHEN Hub, saves suite, and 5-tab Console**: Manage GoldHEN plugins, patches, and `config.ini`, inspect save trophies and `Keystone` (`CE-33116-4`), generate `FPKGi` JSON feeds, and monitor live APU/SoC temperatures, separate internal/external volume rows, and the `klog` SSE ring buffer.
- **Unified UI, StormInstaller, and Android**: 438 keys across 16 languages, 9 canonical ALL CAPS themes, 10 fonts, live appearance preview, 6-chapter visual guide (`F1`) and localized tour, custom dropdown scale picker, `StormInstaller` case-insensitive theme fix (`DAY`/`MIDNIGHT`/`FANTASY`), and Android `versionCode=20200` with OTG SAF roots.

### Full changelog

- `Cargo.toml`, `src/models.rs`, `src/storage.rs`: Bumped to `2.2.0` with models for streaming, console telemetry, GoldHEN Hub, and saves.
- `src/services/{http_pkg_server,pkg,backport,patches,ps4_client,saves,goldhen_hub,ps4_tools}.rs`: Split/ZIP Range server, `/api/catalog`, deep PKG checks, FSELF patching, Remarry, GoldHEN Hub, PS4 tools, and Sony changelogs.
- `src/{ipc,web,main,android}.rs`, `ui/{index.html,styles.css,i18n.js,guide.js,app.js}`: Full 16-language rewrite, explicit `DD.MM.YYYY` date parser, embedded offline screenshots, and 438-key i18n dictionary.
- `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs`, `README.md`: Case-insensitive `ApplyTheme`, OTG SAF support, refreshed compressed PNG screenshots, and 11 passing integration tests (including `STORM=86.7 ms` vs `7z=202.1 ms` extraction benchmark).

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Streaming virtual y API de catálogo**: Lectura HTTP Range para PKG divididos, streaming directo desde archivos `ZIP-Store` sin extraer y endpoint `/api/catalog` para `STORM PS4 PKG INSTALLER 2.1.0`.
- **Validación profunda, FSELF backport y Remarry**: Detección `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, parcheo `PT_SCE_MODULE_PARAM` y Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) y notas de cambios de Sony.
- **GoldHEN Hub, partidas y consola de 5 pestañas**: Plugins, parches y `config.ini` de GoldHEN, trofeos y `Keystone` de partidas (`CE-33116-4`), exportación JSON `FPKGi`, temperaturas APU/SoC, volúmenes separados y `klog` en vivo.
- **Interfaz, instalador y Android**: 438 claves en 16 idiomas, 9 temas, 10 fuentes, vista previa en vivo, guía visual (`F1`), corrección de tema en `StormInstaller` y Android `versionCode=20200` con OTG SAF.

### Lista completa de cambios

- Actualización completa de `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` y `README.md`.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Streaming virtuel et API catalogue**: HTTP Range pour PKG découpés, diffusion directe depuis `ZIP-Store` sans extraction et route `/api/catalog` pour `STORM PS4 PKG INSTALLER 2.1.0`.
- **Vérification approfondie, backport FSELF et Remarry**: Détection `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, patch `PT_SCE_MODULE_PARAM` et Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) et journaux Sony.
- **GoldHEN Hub, sauvegardes et console 5 onglets**: Plugins, patchs et `config.ini` GoldHEN, trophées et `Keystone` (`CE-33116-4`), export JSON `FPKGi`, températures APU/SoC, volumes séparés et flux `klog` en direct.
- **Interface, installateur et Android**: 438 clés dans 16 langues, 9 thèmes, 10 polices, aperçu en direct, guide visuel (`F1`), correctif thème `StormInstaller` et Android `versionCode=20200` avec OTG SAF.

### Liste complète des modifications

- Mise à jour complète de `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` et `README.md`.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Streaming virtuale e API catalogo**: HTTP Range per PKG suddivisi, streaming diretto da archivi `ZIP-Store` senza estrazione ed endpoint `/api/catalog` per `STORM PS4 PKG INSTALLER 2.1.0`.
- **Verifica PKG, backport FSELF e Remarry**: Controlli `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, patch `PT_SCE_MODULE_PARAM` e Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) e changelog Sony.
- **GoldHEN Hub, salvataggi e console a 5 schede**: Plugin, patch e `config.ini` GoldHEN, trofei e `Keystone` (`CE-33116-4`), JSON `FPKGi`, temperature APU/SoC, volumi separati e stream `klog` live.
- **UI, installer e Android**: 438 chiavi in 16 lingue, 9 temi, 10 font, anteprima live, guida visiva (`F1`), fix tema `StormInstaller` e Android `versionCode=20200` con OTG SAF.

### Elenco completo delle modifiche

- Aggiornamenti in `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` e `README.md`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais mudanças e melhorias

- **Streaming virtual e API de catálogo**: HTTP Range para PKG divididos, streaming direto de `ZIP-Store` sem extrair e endpoint `/api/catalog` para `STORM PS4 PKG INSTALLER 2.1.0`.
- **Validação profunda, backport FSELF e Remarry**: Checagens `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, patch `PT_SCE_MODULE_PARAM` e Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) e changelog da Sony.
- **GoldHEN Hub, saves e console de 5 abas**: Plugins, patches e `config.ini`, troféus e `Keystone` (`CE-33116-4`), JSON `FPKGi`, temperaturas APU/SoC, volumes separados e `klog` em tempo real.
- **Interface, instalador e Android**: 438 chaves em 16 idiomas, 9 temas, 10 fontes, prévia ao vivo, guia visual (`F1`), correção de tema no `StormInstaller` e Android `versionCode=20200` com OTG SAF.

### Lista completa de alterações

- Atualizações em `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` e `README.md`.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi chính và cải tiến

- **Truyền phát ảo và API danh mục**: HTTP Range cho PKG chia nhỏ, stream trực tiếp từ `ZIP-Store` không cần giải nén và `/api/catalog` tương thích `STORM PS4 PKG INSTALLER 2.1.0`.
- **Kiểm tra PKG sâu, FSELF backport và Remarry**: Phát hiện `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, vá `PT_SCE_MODULE_PARAM` và Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) và nhật ký cập nhật Sony.
- **GoldHEN Hub, save và Console 5 tab**: Quản lý plugin, patch và `config.ini` GoldHEN, cúp và `Keystone` (`CE-33116-4`), xuất JSON `FPKGi`, nhiệt độ APU/SoC, tách dòng dung lượng và `klog` trực tiếp.
- **Giao diện, trình cài đặt và Android**: 438 khóa trên 16 ngôn ngữ, 9 chủ đề, 10 phông chữ, xem trước trực tiếp, hướng dẫn trực quan (`F1`), sửa chủ đề `StormInstaller` và Android `versionCode=20200` hỗ trợ OTG SAF.

### Danh sách thay đổi đầy đủ

- Cập nhật toàn bộ `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` và `README.md`.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Віртуальны стрымінг і API каталога**: HTTP Range для разбітых PKG, стрымінг непасрэдна з `ZIP-Store` без распакоўкі і эндпоінт `/api/catalog` для `STORM PS4 PKG INSTALLER 2.1.0`.
- **Глыбокая праверка PKG, FSELF-бэкпорт і Remarry**: Вызначэнне `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, патчынг `PT_SCE_MODULE_PARAM` і Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) і спіс зменаў Sony.
- **GoldHEN Hub, захаванні і кансоль з 5 укладкамі**: Плагіны, патчы і `config.ini` GoldHEN, трафеі і `Keystone` (`CE-33116-4`), экспарт `FPKGi` JSON, тэмпературы APU/SoC, асобныя радкі тамоў і жывы `klog`.
- **Інтэрфейс, інсталятар і Android**: 438 ключоў на 16 мовах, 9 тэм, 10 шрыфтоў, жывы перадпрагляд, візуальны гід (`F1`), выпраўленне тэм у `StormInstaller` і Android `versionCode=20200` з OTG SAF.

### Поўны спіс зменаў

- Абноўлены `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` і `README.md`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Виртуальная потоковая передача Split PKG, ZIP-Store и `/api/catalog`**: Реализовано бесшовное чтение HTTP Range для многотомных PKG (`.pkg.001`/`.part`), потоковая передача несжатых архивов `ZIP-Store` без распаковки на диск и эндпоинт `/api/catalog` для совместной работы с `STORM PS4 PKG INSTALLER 2.1.0`.
- **Глубокая проверка PKG, FSELF-бэкпорт и Remarry**: Добавлена строгая диагностика `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `VR` и `Keystone`, патч SDK-версий `PT_SCE_MODULE_PARAM` и контейнеров Fake SELF (`4F 15 3D 1D`), инструмент `Remarry Update to Base` для устранения ошибки `CE-36434-0`, инъекция/экспорт Keystone и загрузка истории изменений Sony.
- **GoldHEN Hub, менеджер сохранений и 5-вкладочный центр PS4**: Управление плагинами, патчами и `config.ini` GoldHEN, проверка трофеев и Keystone сохранений (`CE-33116-4`), экспорт `FPKGi` JSON, цветовые индикаторы температур APU и SoC, раздельные строки внутреннего и внешнего накопителей без обрезания в сайдбаре и живой кольцевой буфер `klog` по SSE.
- **Единый интерфейс, локализация и надежный инсталлятор**: Обновлены все 438 ключей в 16 языках (7 008 строк), 9 канонических тем, 10 шрифтов, живой предпросмотр оформления, кастомный выпадающий список масштаба, 6-главный визуальный гид (`F1`) и локализованный тур; исправлен разбор дат `DD.MM.YYYY` в `fmtDateTime`, регистронезависимое применение тем в `StormInstaller` (включая `DAY`), а также добавлен Android `versionCode=20200` с поддержкой OTG SAF.

### Полный список изменений

- `Cargo.toml`, `src/models.rs`, `src/storage.rs`: Версия `2.2.0`, расширенные структуры метаданных, телеметрии, GoldHEN Hub и очередей.
- `src/services/http_pkg_server.rs`, `src/services/pkg.rs`, `src/services/backport.rs`, `src/services/patches.rs`: Потоковый Range-сервер Split PKG и ZIP-Store, `/api/catalog`, глубокая валидация PKG, патчер `PT_SCE_MODULE_PARAM`/FSELF, `Remarry Update to Base` и changelog Sony.
- `src/services/goldhen_hub.rs`, `src/services/ps4_tools.rs`, `src/services/ps4_client.rs`, `src/services/saves.rs`: Новые модули GoldHEN Hub и утилит PS4, температуры APU/SoC, живой `klog`, трофеи и Keystone сохранений.
- `src/ipc.rs`, `src/web.rs`, `src/main.rs`, `src/android.rs`: Новые IPC-команды, встроенные офлайн-скриншоты `/assets/screenshots/*.png` и поддержка OTG SAF на Android.
- `ui/{index.html,styles.css,i18n.js,guide.js,app.js}`: Переработанный интерфейс, 438 ключей x 16 языков, явный парсер дат `DD.MM.YYYY`, единицы измерения `ГБ` в предпросмотре и локализованный тур.
- `installer/StormInstaller/{Program.cs,StormInstaller.csproj}`: Нормализация ключа темы в `ApplyTheme`, проверка всех 3 визуальных состояний (`MIDNIGHT`, `FANTASY`, `DAY`) и сборка с 0 предупреждений.
- `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs`, `README.md`: `versionCode=20200`, 6 переснятых и сжатых скриншотов (`oxipng`), обновленный README на 16 языках и 11/11 пройденных интеграционных тестов (включая замер распаковки `STORM=86.7 ms` против `7z=202.1 ms`).

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Віртуальний стрімінг і API каталогу**: HTTP Range для розділених PKG, стрімінг напряму з `ZIP-Store` без розпакування та `/api/catalog` для `STORM PS4 PKG INSTALLER 2.1.0`.
- **Глибока перевірка PKG, FSELF-бекпорт і Remarry**: Виявлення `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone`, патч `PT_SCE_MODULE_PARAM` і Fake SELF (`4F 15 3D 1D`), `Remarry Update to Base` (`CE-36434-0`) і changelog Sony.
- **GoldHEN Hub, збереження і консоль із 5 вкладками**: Плагіни, патчі та `config.ini` GoldHEN, трофеї й `Keystone` (`CE-33116-4`), `FPKGi` JSON, температури APU/SoC, окремі рядки томів і живий `klog`.
- **Інтерфейс, інсталятор і Android**: 438 ключів у 16 мовах, 9 тем, 10 шрифтів, попередній перегляд, візуальний гід (`F1`), виправлення тем у `StormInstaller` і Android `versionCode=20200` з OTG SAF.

### Повний список змін

- Оновлено `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` і `README.md`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتری

- **ورچوئل سٹریمنگ اور کیٹلاگ API**: تقسیم شدہ PKG کے لیے HTTP Range، بغیر ایکسٹریکٹ کیے `ZIP-Store` سٹریمنگ اور `STORM PS4 PKG INSTALLER 2.1.0` کے لیے `/api/catalog`۔
- **گہری PKG جانچ، FSELF بیک پورٹ اور Remarry**: `FPKG`/`Retail`، `PS4 Pro`، `HDR`، `Keystone` کی تشخیص، `PT_SCE_MODULE_PARAM` اور Fake SELF (`4F 15 3D 1D`) پیچنگ، `Remarry Update to Base` (`CE-36434-0`) اور Sony چینج لاگ۔
- **GoldHEN Hub، سیو ٹولز اور 5 ٹیب کنسول**: پلگ انز، پیچز اور `config.ini`، ٹرافی اور `Keystone` (`CE-33116-4`)، `FPKGi` JSON، APU/SoC درجہ حرارت، الگ والیوم قطاریں اور لائیو `klog`۔
- **یو آئی، انسٹالر اور اینڈرائیڈ**: 16 زبانوں میں 438 کلیدیں، 9 تھیمز، 10 فونٹس، لائیو پیش نظارہ، گائیڈ (`F1`)، `StormInstaller` تھیم اصلاح اور OTG SAF کے ساتھ Android `versionCode=20200`۔

### مکمل تبدیلیوں کی فہرست

- `src/*`، `ui/*`، `installer/StormInstaller/*`، `android/*`، `assets/screenshots/*`، `tests/integration_tests.rs` اور `README.md` اپ ڈیٹ کیے گئے۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات الرئيسية والتحسينات

- **البث الافتراضي وواجهة الكتالوج**: دعم HTTP Range لملفات PKG المقسمة، والبث المباشر من أرشيفات `ZIP-Store` دون فك ضغط، والمسار `/api/catalog` المتوافق مع `STORM PS4 PKG INSTALLER 2.1.0`.
- **فحص PKG العميق وFSELF وRemarry**: التحقق من `FPKG`/`Retail` و`PS4 Pro` و`HDR` و`Keystone`، وتعديل `PT_SCE_MODULE_PARAM` وFake SELF (`4F 15 3D 1D`)، وأداة `Remarry Update to Base` (`CE-36434-0`) وسجل تغييرات Sony.
- **GoldHEN Hub وأدوات الحفظ ووحدة تحكم 5 تبويبات**: إدارة إضافات وتحديثات وملف `config.ini`، وفحص الجوائز و`Keystone` (`CE-33116-4`)، وتصدير `FPKGi` JSON، ودرجات حرارة APU/SoC، وسجل `klog` المباشر.
- **الواجهة والمثبت وأندرويد**: 438 مفتاحا في 16 لغة، و9 سمات، و10 خطوط، ومعاينة فورية، ودليل مرئي (`F1`)، وإصلاح سمات `StormInstaller`، وإصدار أندرويد `versionCode=20200` مع دعم OTG SAF.

### قائمة التغييرات الكاملة

- تحديث `src/*` و`ui/*` و`installer/StormInstaller/*` و`android/*` و`assets/screenshots/*` و`tests/integration_tests.rs` و`README.md`.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **वर्चुअल स्ट्रीमिंग और कैटलॉग API**: स्प्लिट PKG के लिए HTTP Range, बिना एक्सट्रैक्ट किए `ZIP-Store` स्ट्रीमिंग और `STORM PS4 PKG INSTALLER 2.1.0` के लिए `/api/catalog`।
- **गहन PKG जांच, FSELF बैकपोर्ट और Remarry**: `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone` जांच, `PT_SCE_MODULE_PARAM` व Fake SELF (`4F 15 3D 1D`) पैचिंग, `Remarry Update to Base` (`CE-36434-0`) और Sony चेंजलॉग।
- **GoldHEN Hub, सेव टूल्स और 5-टैब कंसोल**: प्लगइन्स, पैच और `config.ini`, ट्रॉफी व `Keystone` (`CE-33116-4`), `FPKGi` JSON, APU/SoC तापमान, अलग स्टोरेज पंक्तियां और लाइव `klog`।
- **इंटरफेस, इंस्टॉलर और एंड्रॉयड**: 16 भाषाओं में 438 कीज, 9 थीम, 10 फॉन्ट, लाइव प्रीव्यू, विजुअल गाइड (`F1`), `StormInstaller` थीम सुधार और OTG SAF के साथ Android `versionCode=20200`।

### पूर्ण परिवर्तन सूची

- `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` और `README.md` अपडेट किए गए।

</details>

<details>
<summary><b>বাংলা</b></summary>

### প্রধান পরিবর্তন ও উন্নতি

- **ভার্চুয়াল স্ট্রিমিং ও ক্যাটালগ API**: স্প্লিট PKG-এর জন্য HTTP Range, এক্সট্র্যাক্ট না করেই `ZIP-Store` স্ট্রিমিং এবং `STORM PS4 PKG INSTALLER 2.1.0`-এর জন্য `/api/catalog`।
- **গভীর PKG যাচাই, FSELF ব্যাকপোর্ট ও Remarry**: `FPKG`/`Retail`, `PS4 Pro`, `HDR`, `Keystone` যাচাই, `PT_SCE_MODULE_PARAM` ও Fake SELF (`4F 15 3D 1D`) প্যাচিং, `Remarry Update to Base` (`CE-36434-0`) এবং Sony চেঞ্জলগ।
- **GoldHEN Hub, সেভ টুলস ও 5-ট্যাব কনসোল**: প্লাগইন, প্যাচ ও `config.ini`, ট্রফি ও `Keystone` (`CE-33116-4`), `FPKGi` JSON, APU/SoC তাপমাত্রা, আলাদা ভলিউম সারি ও লাইভ `klog`।
- **ইন্টারফেস, ইনস্টলার ও অ্যান্ড্রয়েড**: 16 ভাষায় 438 কী, 9 থিম, 10 ফন্ট, লাইভ প্রিভিউ, ভিজ্যুয়াল গাইড (`F1`), `StormInstaller` থিম ফিক্স ও OTG SAF সহ Android `versionCode=20200`।

### সম্পূর্ণ পরিবর্তনের তালিকা

- `src/*`, `ui/*`, `installer/StormInstaller/*`, `android/*`, `assets/screenshots/*`, `tests/integration_tests.rs` ও `README.md` আপডেট করা হয়েছে।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更点と改善

- **仮想ストリーミングとカタログ API**: 分割 PKG の HTTP Range 配信、`ZIP-Store` アーカイブの無解凍ストリーミング、`STORM PS4 PKG INSTALLER 2.1.0` 向け `/api/catalog` を追加しました。
- **詳細 PKG 検証・FSELF バックポート・Remarry**: `FPKG`/`Retail`、`PS4 Pro`、`HDR`、`Keystone` 判定、`PT_SCE_MODULE_PARAM` と Fake SELF (`4F 15 3D 1D`) パッチ、`CE-36434-0` 対策の `Remarry Update to Base`、Sony 更新履歴取得を実装しました。
- **GoldHEN Hub・セーブ管理・5タブコンソール**: プラグイン、パッチ、`config.ini` 管理、トロフィー/Keystone (`CE-33116-4`)、`FPKGi` JSON 出力、APU/SoC 温度表示、内蔵/外付け別行表示、ライブ `klog` SSE に対応しました。
- **UI・インストーラー・Android**: 16言語 438 キー、9 テーマ、10 フォント、ライブプレビュー、6章ガイド (`F1`)、`StormInstaller` テーマ判定修正、OTG SAF 対応 Android `versionCode=20200` を収録しました。

### 全変更一覧

- `src/*`、`ui/*`、`installer/StormInstaller/*`、`android/*`、`assets/screenshots/*`、`tests/integration_tests.rs`、`README.md` を更新しました。

</details>

<details>
<summary><b>简体中文</b></summary>

### 核心更新与改进

- **虚拟流式传输与目录 API**: 支持分卷 PKG 的 HTTP Range 流式传输、`ZIP-Store` 归档免解压直传，以及适配 `STORM PS4 PKG INSTALLER 2.1.0` 的 `/api/catalog` 接口。
- **深度 PKG 校验、FSELF 降级与 Remarry**: 支持 `FPKG`/`Retail`、`PS4 Pro`、`HDR`、`Keystone` 检测、`PT_SCE_MODULE_PARAM` 与 Fake SELF (`4F 15 3D 1D`) 补丁、修复 `CE-36434-0` 的 `Remarry Update to Base` 以及 Sony 更新日志获取。
- **GoldHEN Hub、存档工具与 5 标签控制台**: 管理插件、补丁与 `config.ini`，支持奖杯与 `Keystone`（`CE-33116-4`）、`FPKGi` JSON 导出、APU/SoC 温度显示、内置/外置卷分行显示和实时 `klog` SSE 日志流。
- **界面、安装器与 Android**: 完整 16 语言 438 键词库、9 套主题、10 款字体、实时外观预览、6 章可视化指南（`F1`）、修复 `StormInstaller` 主题大小写匹配，并发布支持 OTG SAF 的 Android `versionCode=20200`。

### 完整更新日志

- 更新 `src/*`、`ui/*`、`installer/StormInstaller/*`、`android/*`、`assets/screenshots/*`、`tests/integration_tests.rs` 与 `README.md`。

</details>

---

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы:**
  - `STORM_PS4_PKG_SENDER_2.2.0_Setup.exe` (71614512 байт / 68.30 МБ) - Полный автономный установщик Windows (x64, UAC Administrator, цифровая подпись STORM TEAM).
  - `STORM_PS4_PKG_SENDER_2.2.0_Portable.zip` (19565283 байт / 18.66 МБ) - Портативная версия Windows (`STORM PS4 PKG SENDER.exe` и маркер `.portable`).
  - `STORM_PS4_PKG_SENDER_2.2.0.apk` (16050136 байт / 15.31 МБ) - Мобильная версия Android (`arm64-v8a` и `x86_64`, `versionCode=20200`, подпись STORM SERTIFICATE).

- **Контроль целостности (SHA-256):**
  - `STORM_PS4_PKG_SENDER_2.2.0_Setup.exe`: `bfa3963955c48508095ba07f2b73cd22408884e48648681865a8d189c92395aa`
  - `STORM_PS4_PKG_SENDER_2.2.0_Portable.zip`: `2f3522ce617b0ceb81d68e3365a35d952522b4be3af3e2190d37dd50be0c742e`
  - `STORM_PS4_PKG_SENDER_2.2.0.apk`: `b26f133681131e552d6c3c68e7341e3483f50577eac952caef5d8ae6b675ac50`

- **Установка и запуск:**
  1. Windows (установка): скачайте `STORM_PS4_PKG_SENDER_2.2.0_Setup.exe` и запустите мастер установки.
  2. Windows (портативно): распакуйте `STORM_PS4_PKG_SENDER_2.2.0_Portable.zip` и запустите `STORM PS4 PKG SENDER.exe`.
  3. Android: установите `STORM_PS4_PKG_SENDER_2.2.0.apk` поверх предыдущей версии и выдайте разрешения на файлы и уведомления.

</details>
