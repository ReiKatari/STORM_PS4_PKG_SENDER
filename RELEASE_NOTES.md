> **Релиз 2.5.0** - *Внедрение штатного клиента PS4 и PS4 Pro Remote Play по локальной сети (обнаружение, пробуждение, сопряжение по PIN, аппаратное декодирование H.264/Opus через WebCodecs, геймпад 125 Гц и настраиваемый мобильный сенсорный оверлей DualShock 4), отображение реальных названий игр в разделе GoldHEN Hub, адаптивное заполнение сетки обложек и нижней панели пагинации, устранение дублирующих кнопок и обновление дизайн-системы до STORM HYPERION 2026 (3.0.0) с 13 темами, изменяемым сайдбаром и 16-язычной локализацией.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **PS4 und PS4 Pro Remote Play (LAN)**: Lokale Konsolensuche und Aufwecken aus dem Ruhemodus (`UDP 987`), Standard-PIN-Kopplung mit deiner PSN Account ID (`UDP/TCP 9295`, DPAPI-Schutz und Maskierung in Snapshots), verschlüsselte `Takion v9`-Übertragung (`UDP 9296`, RP-Crypt AES-128-CFB128, GKCrypt AES-128-ECB + 16B-IV AES-128-GMAC, secp256k1 ECDH), WebCodecs `H.264`/`Opus` + `WebAudio`, Live-Telemetrie-HUD, Screenshots, 125-Hz-Gamepad mit Vibration, Tastatursteuerung und konfigurierbares DualShock-4-Touch-Overlay samt Android-Querformat- und Bildschirmschutzmodus.
- **GoldHEN Hub mit echten Spieltiteln**: Die Spalte für den Spielnamen zeigt nun vollständige Spieletitel statt doppelter Disc-Codes (`CUSA`), geladen aus `json.txt`/`shn.txt`, Patch-XML `<Metadata Title>` (auch ohne `CUSA` im Dateinamen) und dem offiziellen Sony-PS4-TMDB2-Dienst.
- **UI/UX, Adaptive Raster und Lokalisierung**: Dynamische Berechnung der Cover-Höhe (`--grid-cover-h`), verbesserte 3-Zonen-Paginierungsleiste, entfernte doppelte Anmelde-Schaltfläche (`#btnRtAuth`), einheitliche Abstände `>= 6px` (Gesetz 73), mehrfarbige `--ico-*`-SVG-Icons (Gesetz 61), 61 neue Remote-Play-Keys, ungekürzte Paginierungsbeschriftungen und Upgrade auf `STORM HYPERION 2026 (3.0.0)` mit 13 Themes, größenveränderbarer Seitenleiste und kompakter Mobilansicht.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **PS4 and PS4 Pro Remote Play (LAN)**: Added pure-Rust local console discovery and Rest Mode wakeup (`UDP 987`), standard 8-digit PIN pairing with user-supplied PSN Account ID (`UDP/TCP 9295`, DPAPI encrypted storage and masked snapshots), `Takion v9` streaming (`UDP 9296`, `k256` secp256k1 ECDH, RP-Crypt AES-128-CFB128, GKCrypt AES-128-ECB + 16B-IV AES-128-GMAC), authenticated binary WebSocket `/api/remoteplay/ws`, hardware WebCodecs `H.264`/`Opus` + `WebAudio` playback, live HUD (FPS/bitrate/resolution/loss), screenshots, 125 Hz Gamepad API + dual-rumble + keyboard input, and an LTR-locked customizable DualShock 4 multi-touch overlay with Android WebView landscape/keep-screen-on and gamepad-B guards.
- **Readable Game Titles in GoldHEN Hub**: Replaced repeated `CUSA` IDs with full game titles resolved concurrently via GoldHEN Cheat Repository indices (`json.txt`, `shn.txt`), Patch XML `<Metadata Title>` tags (including filenames without `CUSA`), queue titles, and cached Sony PS4 TMDB2 lookups.
- **UI/UX, Adaptive Grids, and 16-Language Parity**: Dynamic `--grid-cover-h` cover grid sizing with `ResizeObserver`, upgraded 3-zone `.pagination-bar`, removed duplicate `#btnRtAuth` toolbar button, enforced Law 73 sibling gaps `>= 6px`, upgraded all UI SVGs to multi-color `--ico-*` tokens (Law 61/74), added 61 Remote Play translation keys across all 16 languages (583 keys per pack), and fixed remaining `pg_jump_lbl` abbreviations (`it`, `pt-BR`, `be`, `uk`).

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **PS4 y PS4 Pro Remote Play (LAN)**: Búsqueda y activación local (`UDP 987`), vinculación estándar por PIN de 8 dígitos con tu PSN Account ID (`UDP/TCP 9295`, cifrado DPAPI), transmisión `Takion v9` (`UDP 9296`), decodificación por hardware `H.264`/`Opus` con `WebCodecs` + `WebAudio`, telemetría en vivo, capturas, mando a 125 Hz con vibración, teclado y panel táctil DualShock 4 configurable con modo horizontal en Android.
- **GoldHEN Hub con títulos reales**: La columna de juego muestra ahora nombres completos mediante índices de GoldHEN (`json.txt`/`shn.txt`), etiquetas XML `<Metadata Title>` (incluidos parches sin `CUSA` en el nombre) y consultas en caché a Sony PS4 TMDB2.
- **UI/UX, cuadrícula adaptativa y 16 idiomas**: Altura de carátulas dinámica `--grid-cover-h`, barra de paginación mejorada, eliminación del botón duplicado `#btnRtAuth`, espaciado Ley 73 `>= 6px`, iconos SVG multicolor `--ico-*` y 61 claves nuevas en los 16 idiomas.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Lecture à distance PS4 et PS4 Pro (LAN)**: Découverte locale et réveil (`UDP 987`), association standard par code PIN avec votre PSN Account ID (`UDP/TCP 9295`, protection DPAPI), flux `Takion v9` (`UDP 9296`), décodage matériel WebCodecs `H.264`/`Opus` + `WebAudio`, HUD télémétrie, captures d'écran, manette 125 Hz avec vibrations, clavier et superposition tactile DualShock 4 adaptée à Android.
- **Titres complets dans GoldHEN Hub**: Remplacement des codes `CUSA` répétés par les vrais titres issus de `json.txt`/`shn.txt`, du XML `<Metadata Title>` (y compris les fichiers sans `CUSA`) et de Sony PS4 TMDB2.
- **Interface, grille adaptative et 16 langues**: Ajustement dynamique `--grid-cover-h`, barre de pagination repensée, suppression du bouton doublon `#btnRtAuth`, espacements Loi 73 `>= 6px`, icônes SVG `--ico-*` multicolores et 61 nouvelles clés sur les 16 langues.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Riproduzione remota PS4 e PS4 Pro (LAN)**: Ricerca locale e risveglio (`UDP 987`), associazione standard con PIN a 8 cifre e PSN Account ID (`UDP/TCP 9295`, protezione DPAPI), streaming `Takion v9` (`UDP 9296`), decodifica hardware `WebCodecs` `H.264`/`Opus` + `WebAudio`, HUD telemetria, istantanee, controller 125 Hz con vibrazione, tastiera e comandi touch DualShock 4 con orientamento orizzontale su Android.
- **Titoli completi in GoldHEN Hub**: La colonna del gioco ora mostra i titoli completi tramite `json.txt`/`shn.txt`, `<Metadata Title>` XML e Sony PS4 TMDB2.
- **UI/UX, griglia adattiva e 16 lingue**: Altezza copertine dinamica `--grid-cover-h`, barra di paginazione aggiornata, rimosso pulsante duplicato `#btnRtAuth`, spaziatura `>= 6px`, icone SVG `--ico-*`, 61 nuove chiavi e rimozione dell'abbreviazione `Pag.` -> `Pagina`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Uso remoto PS4 e PS4 Pro (LAN)**: Descoberta e ativação local (`UDP 987`), pareamento padrão por PIN de 8 dígitos com PSN Account ID (`UDP/TCP 9295`, proteção DPAPI), transmissão `Takion v9` (`UDP 9296`), decodificação por hardware `WebCodecs` `H.264`/`Opus` + `WebAudio`, HUD ao vivo, capturas, controle a 125 Hz com vibração, teclado e controles táteis DualShock 4 com suporte paisagem no Android.
- **Nomes reais no GoldHEN Hub**: A coluna do jogo exibe agora títulos completos via `json.txt`/`shn.txt`, XML `<Metadata Title>` e consulta Sony PS4 TMDB2.
- **UI/UX, grade adaptativa e 16 idiomas**: Altura dinâmica `--grid-cover-h`, paginação aprimorada, remoção do botão duplicado `#btnRtAuth`, espaçamento `>= 6px`, ícones SVG `--ico-*`, 61 novas chaves e correção de `Pág.` para `Página`.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **PS4 và PS4 Pro Remote Play (LAN)**: Tìm kiếm và đánh thức qua mạng nội bộ (`UDP 987`), ghép nối mã PIN tiêu chuẩn với PSN Account ID (`UDP/TCP 9295`, bảo vệ DPAPI), truyền phát `Takion v9` (`UDP 9296`), giải mã phần cứng `WebCodecs` `H.264`/`Opus` + `WebAudio`, HUD thông số, chụp màn hình, tay cầm 125 Hz, bàn phím và phím cảm ứng DualShock 4 cho Android.
- **Hiển thị tên game thực trong GoldHEN Hub**: Cột tên game dùng tên đầy đủ từ `json.txt`/`shn.txt`, XML `<Metadata Title>` và Sony PS4 TMDB2 thay cho mã `CUSA` lặp lại.
- **Giao diện, lưới thích ứng và 16 ngôn ngữ**: Tỷ lệ ảnh bìa `--grid-cover-h`, thanh phân trang mới, gỡ nút trùng `#btnRtAuth`, khoảng cách `>= 6px`, biểu tượng SVG đa sắc `--ico-*` và bổ sung 61 khóa dịch trên cả 16 ngôn ngữ.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Дыстанцыйная гульня PS4 і PS4 Pro Remote Play (LAN)**: Пошук і абуджэнне кансолі ў лакальнай сетцы (`UDP 987`), штатнае спалучэнне па 8-значнаму PIN-коду з PSN Account ID (`UDP/TCP 9295`, абарона DPAPI), трансляцыя `Takion v9` (`UDP 9296`), апаратнае дэкадаванне `WebCodecs` `H.264`/`Opus` + `WebAudio`, тэлеметрыя, здымкі экрана, геймпад 125 Гц з вібрацыяй, клавіятура і наладжвальны сэнсарны оверлей DualShock 4.
- **Назвы гульняў у GoldHEN Hub**: У слупку гульні замест дублявання кода `CUSA` выводзяцца поўныя назвы праз `json.txt`/`shn.txt`, XML `<Metadata Title>` (уключаючы файлы без `CUSA`) і афіцыйны даведнік Sony PS4 TMDB2.
- **Інтэрфейс, адаптыўная сетка і 16 моў**: Дынамічная вышыня вокладак `--grid-cover-h`, абноўленая пагінацыя, выдалена дублюючая кнопка `#btnRtAuth`, водступы `>= 6px`, шматколерныя SVG-іконкі `--ico-*`, 61 новы ключ і выпраўлена скарачэнне `Стар.` на `Старонка`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Штатный клиент PS4 и PS4 Pro Remote Play (локальная сеть)**:
  - Реализован чистый Rust-стек стандартного протокола PS4 Remote Play: поиск и пробуждение консоли из режима покоя (`UDP 987`), штатное 8-значное сопряжение по PIN-коду с вашим `PSN Account ID` (`UDP/TCP 9295`, автофолбэк `PS4_10 -> PS4_9`), хранение ключей профилей под защитой DPAPI и их маскировка в снимках состояния.
  - Реализован потоковый движок `Takion v9` (`UDP 9296`) с ECDH `secp256k1` (`k256`), RP-Crypt AES-128-CFB128, GKCrypt AES-128-ECB и 16-байтным IV AES-128-GMAC, сборкой видеопотока H.264 с автовосстановлением кадров (`CORRUPTFRAME` / `IDRREQUEST`) и аудиопотока Opus, а также защищенным бинарным WebSocket `/api/remoteplay/ws`.
  - В интерфейсе добавлена вкладка **Трансляция PS4** с аппаратным декодированием `WebCodecs` (`VideoDecoder` с `prefer-hardware` и `optimizeForLatency` + `AudioDecoder` через `WebAudio`), живым HUD телеметрии (FPS, битрейт, разрешение, потери), снимками экрана, управлением с геймпада (125 Гц и виброотдача) и клавиатуры, а также настраиваемым мобильным сенсорным оверлеем DualShock 4 (включая тачпад `1920x942`, фиксацию физического LTR-расположения в RTL-языках, удержание экрана и альбомный режим Android).
- **Читаемые названия игр в GoldHEN Hub**:
  - В таблице «Патчи, config и плагины» столбец «ИГРА» больше не дублирует код диска `CUSA`: названия игр определяются из индексов `json.txt` и `shn.txt`, тегов `<Metadata Title>` в XML (включая патчи без `CUSA` в имени файла), локальной очереди и кэшируемого справочника Sony PS4 TMDB2.
- **Общие улучшения интерфейса, адаптивности и дизайна `STORM HYPERION 2026 (3.0.0)`**:
  - Адаптивное заполнение сетки обложек (`--grid-cover-h`, обновленный `getGridPageSize()` и `ResizeObserver`) и 3-зонная панель пагинации `.pagination-bar` у нижнего края; устранена дублирующая кнопка `#btnRtAuth` на панели инструментов.
  - Внедрена дизайн-система **STORM HYPERION 2026 (3.0.0)**: 13 канонических тем оформления (`STORM DAY` - `STORM CITY`) с синхронизацией палитры в нативном трее Windows, плавно изменяемая ширина сайдбара (`224-420px`) со сбросом по двойному клику и компактным режимом иконок, мобильные карточные таблицы без горизонтальной прокрутки (`390x844`) и строгие радиусы `<= 6px / <= 8px`.
  - Закрыты все замечания независимых аудиторов совета STORM TEAM: отступы между соседними элементами приведены к `>= 6px` (Закон 73), все иконки заголовка и интерфейса переведены на многоцветные токены `--ico-*` (Закон 61/74), добавлен 61 ключ локализации во все 16 языков (583 ключа в каждом), исправлены сокращения `pg_jump_lbl` и усилены проверки переполнения парсеров пакетов.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Дистанційна гра PS4 та PS4 Pro Remote Play (LAN)**: Пошук і пробудження консолі (`UDP 987`), штатне сполучення за 8-значним PIN-кодом і PSN Account ID (`UDP/TCP 9295`, захист DPAPI), трансляція `Takion v9` (`UDP 9296`), апаратне декодування `WebCodecs` `H.264`/`Opus` + `WebAudio`, живий HUD, знімки екрана, геймпад 125 Гц із вібрацією, клавіатура і мобільний сенсорний оверлей DualShock 4.
- **Реальні назви ігор у GoldHEN Hub**: У стовпці гри виводяться повні назви замість повторення `CUSA` через `json.txt`/`shn.txt`, XML `<Metadata Title>` і Sony PS4 TMDB2.
- **Інтерфейс, адаптивна сітка та 16 мов**: Динамічна висота обкладинок `--grid-cover-h`, оновлена пагінація, видалена дублююча кнопка `#btnRtAuth`, відступи `>= 6px`, багатокольорові SVG-іконки `--ico-*`, 61 новий ключ і заміна `Стор.` на `Сторінка`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **PS4 اور PS4 Pro ریموٹ پلے (مقامی نیٹ ورک)**: `UDP 987` تلاش اور جگانا، 8 ہندسوں کے PIN اور PSN Account ID سے جوڑنا (`UDP/TCP 9295`, DPAPI تحفظ)، `Takion v9` اسٹریمنگ (`UDP 9296`), ہارڈویئر `WebCodecs` `H.264`/`Opus` + `WebAudio`, ٹیلی میٹری، اسکرین شاٹس، گیم پیڈ (125 Hz) اور موبائل DualShock 4 ٹچ کنٹرول۔
- **GoldHEN Hub میں کھیلوں کے اصل نام**: ڈپلیکیٹ `CUSA` کوڈ کے بجائے `json.txt`/`shn.txt`, XML `<Metadata Title>` اور Sony PS4 TMDB2 سے مکمل نام۔
- **انٹرفیس اور 16 زبانوں کی مطابقت**: ایڈاپٹیو کور گرڈ، بہتر پیجینیشن، `#btnRtAuth` ڈپلیکیٹ بٹن کا خاتمہ، `>= 6px` فاصلے، `--ico-*` رنگین SVG آئیکنز اور تمام 16 زبانوں میں 61 نئی کلیدیں۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **اللعب عن بعد PS4 و PS4 Pro (الشبكة المحلية)**: البحث والإيقاظ (`UDP 987`)، الاقتران القياسي برمز PIN ومعرف PSN Account ID (`UDP/TCP 9295` بحماية DPAPI)، بث `Takion v9` (`UDP 9296`)، فك التشفير العتادي `WebCodecs` `H.264`/`Opus` + `WebAudio`، لوحة القياسات، اللقطات، يد التحكم بتردد 125 هرتز ولوحة لمس DualShock 4 القابلة للتخصيص.
- **أسماء الألعاب الكاملة في GoldHEN Hub**: عرض أسماء الألعاب الفعلية بدلا من تكرار `CUSA` عبر `json.txt`/`shn.txt` وملفات XML `<Metadata Title>` و Sony PS4 TMDB2.
- **الواجهة والشبكة المتكيفة و 16 لغة**: ضبط ارتفاع الأغلفة `--grid-cover-h`، تحسين شريط الصفحات، إزالة الزر المكرر `#btnRtAuth`، مسافات `>= 6px`، أيقونات SVG متعددة الألوان `--ico-*` و 61 مفتاح ترجمة عبر جميع اللغات الـ 16.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **PS4 और PS4 Pro रिमोट प्ले (LAN)**: लोकल नेटवर्क खोज और वेकअप (`UDP 987`), 8-अंकीय PIN और PSN Account ID पेयरिंग (`UDP/TCP 9295`, DPAPI सुरक्षा), `Takion v9` स्ट्रीमिंग (`UDP 9296`), हार्डवेयर `WebCodecs` `H.264`/`Opus` + `WebAudio`, लाइव टेलीमेट्री HUD, स्क्रीनशॉट, 125 Hz गेमपैड और कस्टमाइज़ेबल DualShock 4 टच ओवरले।
- **GoldHEN Hub में गेम के सही नाम**: `CUSA` दोहराव के बजाय `json.txt`/`shn.txt`, XML `<Metadata Title>` और Sony PS4 TMDB2 से पूरे नाम।
- **UI/UX और 16 भाषाओं की पूर्णता**: एडाप्टिव `--grid-cover-h` ग्रिड, बेहतर पेजिनेशन, डुप्लिकेट `#btnRtAuth` हटाया गया, `>= 6px` अंतराल, बहु-रंगी `--ico-*` SVG आइकन और सभी 16 भाषाओं में 61 नई कुंजियां।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **PS4 এবং PS4 Pro রিমোট প্লে (LAN)**: লোকাল ডিসকভারি ও ওয়েকআপ (`UDP 987`), 8-অঙ্কের PIN ও PSN Account ID পেয়ারিং (`UDP/TCP 9295`, DPAPI সুরক্ষা), `Takion v9` স্ট্রিমিং (`UDP 9296`), হার্ডওয়্যার `WebCodecs` `H.264`/`Opus` + `WebAudio`, টেলিমেট্রি HUD, স্ক্রিনশট, 125 Hz গেমপ্যাড ও মোবাইল DualShock 4 টাচ ওভারলে।
- **GoldHEN Hub-এ প্রকৃত গেমের নাম**: পুনরাবৃত্ত `CUSA` কোডের বদলে `json.txt`/`shn.txt`, XML `<Metadata Title>` এবং Sony PS4 TMDB2 থেকে সম্পূর্ণ নাম প্রদর্শন।
- **UI/UX ও 16 ভাষা**: অ্যাডাপ্টিভ `--grid-cover-h` গ্রিড, উন্নত পেজিনেশন, ডুপ্লিকেট `#btnRtAuth` অপসারণ, `>= 6px` ব্যবধান, বহুবর্ণ `--ico-*` SVG এবং সব 16 ভাষায় 61টি নতুন কী।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **PS4 / PS4 Pro リモートプレイ (LAN)**: ローカル検出と起動 (`UDP 987`)、PSN Account ID と 8 桁 PIN による標準ペアリング (`UDP/TCP 9295`、DPAPI 保護)、`Takion v9` ストリーミング (`UDP 9296`)、`WebCodecs` `H.264`/`Opus` ハードウェアデコード、125 Hz ゲームパッド・振動・キーボード対応および DualShock 4 タッチ操作オーバーレイを搭載。
- **GoldHEN Hub の正式タイトル表示**: `json.txt`/`shn.txt`、XML `<Metadata Title>`、`Sony PS4 TMDB2` を用いて `CUSA` コード重複を実際のゲーム名へ改善。
- **UI/UX・レスポンシブ表示・16 言語対応**: 動的 `--grid-cover-h`、ページネーション改善、重複ボタン `#btnRtAuth` の整理、`>= 6px` 余白、`--ico-*` 多色 SVG アイコンおよび 16 言語への 61 キー追加を実施。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **PS4 与 PS4 Pro 远程游玩 (局域网)**: 新增纯 Rust 本地搜索与唤醒 (`UDP 987`)、使用 PSN Account ID 的标准 8 位 PIN 配对 (`UDP/TCP 9295`，DPAPI 加密保护)、`Takion v9` 串流 (`UDP 9296`)、硬件 `WebCodecs` `H.264`/`Opus` 与 `WebAudio` 解码、实时 HUD、截图、125 Hz 手柄与震动、键盘控制以及可调节 DualShock 4 触控界面与 Android 横屏常亮适配。
- **GoldHEN Hub 显示真实游戏名称**: 游戏列不再重复显示 `CUSA` 编号，而是通过 `json.txt`/`shn.txt`、XML `<Metadata Title>`（支持无 `CUSA` 文件名补丁）与 Sony PS4 TMDB2 缓存解析完整名称。
- **界面优化与 16 种语言一致**: 动态 `--grid-cover-h` 自适应封面网格、升级底部分页栏、移除重复按钮 `#btnRtAuth`、落实 `>= 6px` 间距与 `--ico-*` 多色 SVG 图标，并补齐 16 种语言的 61 个键位。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**:
  - `STORM_PS4_PKG_SENDER_2.5.0_Setup.exe` (71.30 МБ) - SHA-256: `5a7554ed7886f24a6c39acaab54aa4852391c5aabb564238293f38dc38f21d37`
  - `STORM_PS4_PKG_SENDER_2.5.0_Portable.zip` (19.96 МБ) - SHA-256: `c234c86e5552d589bd6ba0e019c24f9114a6a636e0a2e59e68af4a734a1f3ac1`
  - `STORM_PS4_PKG_SENDER_2.5.0.apk` (20.72 МБ) - SHA-256: `72dd9d47c753a2125e952e658e2ac61865d82e4a21898ffd7d935c1c0c254ed6`
  - `SHA256SUMS.txt` - сводный файл контрольных сумм для автоматической проверки целостности.
- **Контроль целостности**: Все исполняемые файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` с меткой времени DigiCert SHA-256 (`Valid`), Android APK подписан релизным ключом `CN=STORM SERTIFICATE` (`apksigner verify` OK).
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
