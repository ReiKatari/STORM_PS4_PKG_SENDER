> 💡 **Релиз 2.7.0** - *Обновление вкладки «Загрузки и торренты» (реальная пауза/возобновление HTTP и встроенного торрент-движка librqbit, исправленная отмена с кооперативным завершением и SVG-иконки в стиле STORM TORRENT), расширение разрешений трансляции PS4 и PS4 Pro (1080p на базовой PS4, 2K/2.5K/3K/4K CAS на PS4 Pro и битрейт до 50 Мбит/с), режимы 90/120/144 FPS с 250 Гц опросом ввода и честной телеметрией, а также полностью переработанный объемный 3D сенсорный геймпад DualShock 4 с аналоговой силой триггеров L2/R2 и нулевым переполнением на экранах 390px.*

---

<details>

<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Downloads und Torrents**: Echte Pause- und Fortsetzen-Funktion für HTTP-Downloads und die integrierte `librqbit`-Engine (auf `queued` und `downloading` begrenzt), korrigiertes Abbrechen und Entfernen mit 1.5s kooperatives Aufräumen vor `abort()`, Schutz vor Race-Conditions bei `job_controls`, neue `STORM TORRENT`-SVG-Aktionssymbole und vollständige 16-Sprachen-Parität (`16 x 695`).
- **PS4 und PS4 Pro Remote Play - Auflösungen**: `1080p` auch auf der Basis-PS4 über clientseitiges WebGL2-CAS-Upscaling auf Basis von nativem `720p@60`, sowie `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` und `4K (2160p)` CAS für PS4 Pro mit Bitrate bis `50 Mbit/s` (einzelner wiederverwendeter WebGL2-Kontext nach T129).
- **Remote Play - 90 / 120 / 144 FPS**: Neue Zielprofile für `90`, `120` und `144 FPS` mit `requestAnimationFrame`-Begrenzer (`1000 / rpFps`), `250 Hz` Eingabeabfrage, ehrlicher Live-Telemetrie (Ziel-FPS und native Konsolen-FPS) sowie fehlerfreier erster Frame-Anzeige ohne Rückwärts-Blending.
- **Volumetrisches 3D-DualShock-4-Touch-Overlay**: Plastische 3D-Tasten mit Welleneffekt und Vibration, analoge Triggerkraft für `L2`/`R2` (`0-100%`), neigbares 3D-Steuerkreuz mit Diagonalen, vektorielle Analogsticks mit Prozentanzeige, Touchpad mit Lichtleiste und Berührungspunkt sowie optimiertes `390px`-Mobillayout ohne Überlauf.

</details>

<details>

<summary><b>English</b></summary>

### Key changes and improvements

- **Downloads and Torrents**: Added real Pause and Resume for HTTP transfers and the built-in `librqbit` engine (scoped to `queued` and `downloading` stages), fixed Cancel and Remove with a 1.5s cooperative cleanup window before `abort()`, closed a `job_controls` insertion race, replaced row buttons with `STORM TORRENT`-style SVG action icons, and kept `16 x 695` localization parity.
- **PS4 and PS4 Pro Remote Play - Resolutions**: Enabled `1080p` on base PS4 via client-side WebGL2 CAS upscaling over native `720p@60`, plus `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)`, and `4K (2160p)` CAS presets on PS4 Pro with bitrate up to `50 Mbps` (single reused WebGL2 context per T129).
- **Remote Play - 90 / 120 / 144 FPS**: Added `90`, `120`, and `144 FPS` pacing profiles with `1000 / rpFps` `requestAnimationFrame` throttling, `250 Hz` input polling, honest telemetry HUD (`paced (native)` FPS and `<src> -> <dst> CAS`), and eliminated first-frame black flashes and backward-blend ghosting.
- **Volumetric 3D DualShock 4 Touch Overlay**: Redesigned with 3D bevels and shadows, press ripples and haptic feedback, analog force triggers `L2`/`R2` (`0-100%` pressure and drag depth), 3D tilting D-Pad with diagonals, vector analog sticks with active percentage readout, lightbar touchpad with live touch dot and label fade, widened IP input, and zero horizontal overflow at `390px` mobile width.

</details>

<details>

<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Descargas y torrents**: Pausa y reanudación reales para HTTP y el motor integrado `librqbit` (en `queued` y `downloading`), cancelación y eliminación corregidas con ventana cooperativa de 1.5s antes de `abort()`, iconos SVG estilo `STORM TORRENT` y paridad completa en 16 idiomas (`16 x 695`).
- **Remote Play PS4 y PS4 Pro - resoluciones**: `1080p` en PS4 base mediante escalado WebGL2 CAS sobre `720p@60`, y modos `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` y `4K (2160p)` CAS para PS4 Pro con tasa de bits hasta `50 Mbps`.
- **Remote Play - 90 / 120 / 144 FPS**: Perfiles de ritmo de fotogramas `90`, `120` y `144 FPS` con limitador `requestAnimationFrame`, sondeo de entrada a `250 Hz`, telemetría honesta y sin parpadeo del primer fotograma ni mezcla inversa.
- **Mando táctil 3D DualShock 4**: Relieves y sombras 3D, ondas y vibración al pulsar, gatillos analógicos `L2`/`R2` (`0-100%`), cruceta 3D con diagonales, sticks vectoriales, panel táctil con barra de luz y vista móvil de `390px` sin desbordamiento.

</details>

<details>

<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Téléchargements et torrents**: Pause et reprise réelles pour HTTP et le moteur intégré `librqbit` (`queued` et `downloading`), annulation et suppression corrigées avec arrêt coopératif de 1.5s avant `abort()`, icônes SVG de style `STORM TORRENT` et parité sur 16 langues (`16 x 695`).
- **Lecture à distance PS4 et PS4 Pro - résolutions**: `1080p` sur PS4 standard via mise à l'échelle WebGL2 CAS au-dessus de `720p@60`, et modes `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` et `4K (2160p)` CAS sur PS4 Pro avec débit jusqu'à `50 Mbit/s`.
- **Lecture à distance - 90 / 120 / 144 FPS**: Profils `90`, `120` et `144 FPS` avec régulateur `requestAnimationFrame`, lecture des entrées à `250 Hz`, télémétrie honnête et affichage propre dès la première image.
- **Manette tactile 3D DualShock 4**: Géométrie 3D avec ondulations et vibrations, gâchettes analogiques `L2`/`R2` (`0-100%`), croix directionnelle inclinable avec diagonales, sticks vectoriels, pavé tactile avec barre lumineuse et mise en page mobile `390px` sans débordement.

</details>

<details>

<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Download e torrent**: Pausa e ripresa reali per HTTP e motore integrato `librqbit` (`queued` e `downloading`), annullamento e rimozione corretti con chiusura cooperativa di 1.5s prima di `abort()`, icone SVG in stile `STORM TORRENT` e parità completa in 16 lingue (`16 x 695`).
- **Remote Play PS4 e PS4 Pro - risoluzioni**: `1080p` su PS4 base tramite upscaling WebGL2 CAS su `720p@60`, e preset `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` e `4K (2160p)` CAS su PS4 Pro con bitrate fino a `50 Mbps`.
- **Remote Play - 90 / 120 / 144 FPS**: Profili `90`, `120` e `144 FPS` con limitatore `requestAnimationFrame`, polling input a `250 Hz`, telemetria trasparente e resa pulita fin dal primo fotogramma.
- **Controller touch 3D DualShock 4**: Rilievi e ombre 3D, animazioni e vibrazione alla pressione, grilletti analogici `L2`/`R2` (`0-100%`), croce 3D con diagonali, stick vettoriali, touchpad con barra luminosa e layout mobile `390px` senza overflow.

</details>

<details>

<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Downloads e torrents**: Pausa e retomada reais para HTTP e motor integrado `librqbit` (`queued` e `downloading`), cancelamento e remoção corrigidos com encerramento cooperativo de 1.5s antes de `abort()`, ícones SVG no estilo `STORM TORRENT` e paridade em 16 idiomas (`16 x 695`).
- **Remote Play PS4 e PS4 Pro - resoluções**: `1080p` no PS4 base via upscaling WebGL2 CAS sobre `720p@60`, além de `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` e `4K (2160p)` CAS no PS4 Pro com bitrate de até `50 Mbps`.
- **Remote Play - 90 / 120 / 144 FPS**: Perfis de `90`, `120` e `144 FPS` com limitador `requestAnimationFrame`, leitura de entrada a `250 Hz`, telemetria precisa e sem falhas no primeiro quadro.
- **Controle tátil 3D DualShock 4**: Visual 3D com ondulação e vibração, gatilhos analógicos `L2`/`R2` (`0-100%`), direcional 3D com diagonais, analógicos vetoriais, touchpad com barra de luz e layout mobile `390px` sem estouro horizontal.

</details>

<details>

<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **Tải xuống và torrent**: Tạm dừng và tiếp tục thực tế cho HTTP và `librqbit` (`queued` và `downloading`), sửa lỗi hủy và xóa với cửa sổ dừng hợp tác 1.5s trước `abort()`, biểu tượng SVG phong cách `STORM TORRENT` và đồng bộ 16 ngôn ngữ (`16 x 695`).
- **Remote Play PS4 và PS4 Pro - độ phân giải**: Hỗ trợ `1080p` trên PS4 thường qua WebGL2 CAS từ `720p@60`, cùng `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` và `4K (2160p)` CAS trên PS4 Pro với bitrate tối đa `50 Mbps`.
- **Remote Play - 90 / 120 / 144 FPS**: Bổ sung chế độ `90`, `120` và `144 FPS` với bộ giới hạn `requestAnimationFrame`, lấy mẫu phím `250 Hz`, HUD thông số trung thực và loại bỏ nhấp nháy khung hình đầu.
- **Tay cầm cảm ứng 3D DualShock 4**: Hiệu ứng 3D nổi, sóng nhấn và rung, cò `L2`/`R2` cảm ứng lực (`0-100%`), D-Pad nghiêng 3D có hướng chéo, cần analog hiển thị phần trăm, touchpad có dải đèn và bố cục di động `390px` không tràn.

</details>

<details>

<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Загрузкі і торэнты**: Рэальная паўза і аднаўленне для HTTP і ўбудаванага рухавіка `librqbit` (`queued` і `downloading`), выпраўленая адмена і выдаленне з 1.5s кааператыўным завяршэннем перад `abort()`, SVG-іконкі ў стылі `STORM TORRENT` і парытэт 16 моў (`16 x 695`).
- **Трансляцыя PS4 і PS4 Pro - разрозненні**: `1080p` на базавай PS4 праз кліенцкі WebGL2 CAS-апскейлінг паверх `720p@60`, а для PS4 Pro рэжымы `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` і `4K (2160p)` CAS з бітрэйтам да `50 Мбіт/с`.
- **Трансляцыя PS4 - 90 / 120 / 144 FPS**: Профілі `90`, `120` і `144 FPS` з абмежавальнікам `requestAnimationFrame`, апытаннем уводу `250 Гц`, сумленнай тэлеметрыяй і без міргання першага кадра.
- **Аб'ёмны 3D сэнсарны геймпад DualShock 4**: 3D-грані, хваля і вібраводгук пры націску, аналагавая сіла `L2`/`R2` (`0-100%`), крыжавіна 3D з дыяганалямі, вектарныя стыкі, сэнсарная панэль са светлавой паласой і мабільная вёрстка `390px` без перапаўнення.

</details>

<details>

<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Загрузки и торренты**:
  - Исправлена отмена активных и удаление завершенных и отмененных задач; добавлено 1.5s окно кооперативного завершения (`session.stop().await` и удаление неполного HTTP-файла) перед принудительным `abort()` и защита от перезаписи статуса `cancelled`.
  - Добавлена реальная пауза и возобновление для HTTP-загрузок и встроенного торрент-движка `librqbit` (ограничена этапами `queued` и `downloading`; во время распаковки и установки доступна только отмена), закрыта гонка вставки в `job_controls`.
  - Кнопки действий переведены на SVG-иконки в стиле `STORM TORRENT` (`pause`, `play`, `stop`, `folder`, `trash`), добавлены ключи `stage_paused`, `tip_resume` и `tip_open_folder` во все 16 языков (`16 x 695`).
- **Трансляция PS4 и PS4 Pro - разрешения**:
  - Реализована работа `1080p` на базовой PS4 через клиентский WebGL2 CAS-апскейлинг поверх нативного `720p@60`.
  - Для PS4 Pro добавлены пресеты `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` и `4K (2160p)` CAS, битрейт расширен до `50 Мбит/с`, используется один переиспользуемый WebGL2-контекст (T129).
- **Трансляция PS4 - 90 / 120 / 144 FPS**:
  - Добавлены профили `90`, `120` и `144 FPS` с ограничителем `requestAnimationFrame` (`1000 / rpFps`), опросом ввода `250 Гц` и честной телеметрией (`<измеренный FPS> (<нативный FPS консоли>)` и `<исходное> -> <целевое> CAS`).
  - Устранены обратное смешивание кадров и вспышка неинициализированной текстуры на первом кадре.
- **Объемный 3D сенсорный геймпад DualShock 4**:
  - Переработан оверлей с 3D-гранями и тенями, анимациями нажатия с рябью и виброоткликом, аналоговой силой триггеров `L2`/`R2` (`0-100%` по давлению и глубине свайпа), 3D-крестовиной с наклоном и диагоналями, векторными стиками с процентом отклонения (скрытым в покое) и сенсорной панелью со световой полосой и приглушением подписи при касании.
  - Расширено поле IP консоли до `200px`, увеличена высота `L2`/`R2` до `48px` и выполнена адаптация под экраны `390px` с нулевым переполнением по всем осям.

</details>

<details>

<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Завантаження та торенти**: Реальна пауза та відновлення для HTTP і вбудованого рушія `librqbit` (`queued` і `downloading`), виправлене скасування й видалення з 1.5s кооперативним завершенням перед `abort()`, SVG-іконки у стилі `STORM TORRENT` і паритет 16 мов (`16 x 695`).
- **Трансляція PS4 та PS4 Pro - роздільна здатність**: `1080p` на базовій PS4 через клієнтський WebGL2 CAS-апскейлінг поверх `720p@60`, а для PS4 Pro режими `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` та `4K (2160p)` CAS із бітрейтом до `50 Мбіт/с`.
- **Трансляція PS4 - 90 / 120 / 144 FPS**: Профілі `90`, `120` та `144 FPS` з обмежувачем `requestAnimationFrame`, опитуванням вводу `250 Гц`, чесною телеметрією та без мерехтіння першого кадру.
- **Об'ємний 3D сенсорний геймпад DualShock 4**: 3D-грані, хвиля та вібровідгук при натисканні, аналогова сила `L2`/`R2` (`0-100%`), хрестовина 3D з діагоналями, векторні стіки, сенсорна панель зі світловою смугою та мобільна верстка `390px` без переповнення.

</details>

<details>

<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **ڈاؤن لوڈز اور ٹورینٹس**: HTTP اور بلٹ ان `librqbit` انجن کے لیے حقیقی پاز اور ریزیوم (`queued` اور `downloading`)، `abort()` سے پہلے 1.5s کوآپریٹو کلین اپ کے ساتھ درست کینسل اور ڈیلیٹ، `STORM TORRENT` طرز کے SVG آئیکونز اور 16 زبانوں کی مطابقت (`16 x 695`)۔
- **PS4 اور PS4 Pro ریموٹ پلے - ریزولوشنز**: بنیادی PS4 پر `720p@60` کے اوپر WebGL2 CAS اپ اسکیلنگ کے ساتھ `1080p`، اور PS4 Pro کے لیے `50 Mbps` تک بٹ ریٹ کے ساتھ `2K (1440p)`، `2.5K (1600p)`، `3K (1800p)` اور `4K (2160p)` CAS۔
- **ریموٹ پلے - 90 / 120 / 144 FPS**: `requestAnimationFrame` لمٹر، `250 Hz` ان پٹ پولنگ، درست ٹیلی میٹری اور پہلے فریم کے بلینک کے بغیر `90`، `120` اور `144 FPS` پروفائلز۔
- **3D ٹچ گیم پیڈ DualShock 4**: 3D بیولز، رپل اور وائبریشن فیڈبیک، `L2`/`R2` اینالاگ فورس (`0-100%`)، ڈائیگنلز کے ساتھ 3D ڈی پیڈ، ویکٹر اسٹکس، لائٹ بار ٹچ پیڈ اور `390px` موبائل پر صفر اوور فلو۔

</details>

<details>

<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **التنزيلات والتورنت**: إيقاف مؤقت واستئناف حقيقي لـ HTTP ومحرك `librqbit` المدمج (ضمن `queued` و `downloading`)، وإصلاح الإلغاء والحذف مع مهلة إغلاق تعاوني 1.5s قبل `abort()`، وأيقونات SVG بأسلوب `STORM TORRENT` وتطابق كامل للغات الـ 16 (`16 x 695`).
- **اللعب عن بعد PS4 و PS4 Pro - الدقات**: تشغيل `1080p` على PS4 الأساسي عبر ترقية WebGL2 CAS فوق `720p@60`، وإضافة `2K (1440p)` و `2.5K (1600p)` و `3K (1800p)` و `4K (2160p)` CAS لجهاز PS4 Pro بمعدل بت يصل إلى `50 Mbps`.
- **اللعب عن بعد - 90 / 120 / 144 FPS**: ملفات `90` و `120` و `144 FPS` مع محدد `requestAnimationFrame` واستطلاع إدخال `250 Hz` وقياسات دقيقة دون وميض الإطار الأول.
- **يد لمس DualShock 4 ثلاثية الأبعاد**: حواف وظلال ثلاثية الأبعاد مع تموجات واهتزاز، ومشغلات تناظرية `L2`/`R2` (`0-100%`)، وأزرار اتجاهات ثلاثية الأبعاد مع الأقطار، وعصي تحكم متجهة، ولوحة لمس مضيئة وتنسيق هاتف `390px` دون تجاوز أفقي.

</details>

<details>

<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **डाउनलोड और टॉरेंट**: HTTP और अंतर्निहित `librqbit` इंजन के लिए वास्तविक पॉज़ और रिज्यूम (`queued` और `downloading`), `abort()` से पहले 1.5s कोऑपरेटिव क्लीनअप के साथ सही कैंसल और रिमूव, `STORM TORRENT` शैली के SVG आइकन और 16 भाषाओं की समानता (`16 x 695`)।
- **PS4 और PS4 Pro रिमोट प्ले - रेज़ोल्यूशन**: बेस PS4 पर `720p@60` के ऊपर WebGL2 CAS अपस्केलिंग से `1080p`, और PS4 Pro के लिए `50 Mbps` तक बिटरेट के साथ `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` व `4K (2160p)` CAS।
- **रिमोट प्ले - 90 / 120 / 144 FPS**: `requestAnimationFrame` थ्रॉटलिंग, `250 Hz` इनपुट पोलिंग, सटीक टेलीमेट्री और पहले फ़्रेम फ़्लैश के बिना `90`, `120` और `144 FPS` प्रोफ़ाइल।
- **3D टच गेमपैड DualShock 4**: 3D डिज़ाइन, रिपल और हैप्टिक फीडबैक, `L2`/`R2` एनालॉग प्रेशर (`0-100%`), डायगोनल के साथ 3D डी-पैड, वेक्टर स्टिक्स, लाइटबार टचपैड और `390px` मोबाइल स्क्रीन पर ज़ीरो ओवरफ़्लो।

</details>

<details>

<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **ডাউনলোড ও টরেন্ট**: HTTP এবং বিল্ট-ইন `librqbit` ইঞ্জিনের জন্য প্রকৃত পজ ও রিজিউম (`queued` ও `downloading`), `abort()`-এর আগে 1.5s কো-অপারেটিভ ক্লিনআপসহ সঠিক বাতিল ও মুছে ফেলা, `STORM TORRENT`-শৈলীর SVG আইকন এবং 16 ভাষার সমতা (`16 x 695`)।
- **PS4 ও PS4 Pro রিমোট প্লে - রেজোলিউশন**: বেস PS4-এ `720p@60`-এর ওপর WebGL2 CAS আপস্কেলিংয়ে `1080p`, এবং PS4 Pro-তে `50 Mbps` বিটরেটসহ `2K (1440p)`, `2.5K (1600p)`, `3K (1800p)` ও `4K (2160p)` CAS।
- **রিমোট প্লে - 90 / 120 / 144 FPS**: `requestAnimationFrame` লিমিটার, `250 Hz` ইনপুট পোলিং, সঠিক টেলিমেট্রি ও প্রথম ফ্রেম ফ্ল্যাশমুক্ত `90`, `120` ও `144 FPS` প্রোফাইল।
- **3D টাচ গেমপ্যাড DualShock 4**: 3D শ্যাডো, রিপল ও ভাইব্রেশন, `L2`/`R2` অ্যানালগ ফোর্স (`0-100%`), ডায়াগোনালসহ 3D ডি-প্যাড, ভেক্টর স্টিক, লাইটবার টাচপ্যাড এবং `390px` মোবাইলে শূন্য ওভারফ্লো।

</details>

<details>

<summary><b>日本語</b></summary>

### 主な変更と改善点

- **ダウンロードとトレント**: HTTP と内蔵 `librqbit` エンジンの実一時停止/再開 (`queued` と `downloading` 限定)、`abort()` 前に 1.5s の協調クリーンアップを行うキャンセル/削除修正、`STORM TORRENT` 風 SVG アイコン、16 言語パリティ (`16 x 695`) に対応。
- **PS4 / PS4 Pro リモートプレイ解像度**: 通常版 PS4 で `720p@60` ベースの WebGL2 CAS アップスケールによる `1080p` 表示に対応し、PS4 Pro 向けに `2K (1440p)`、`2.5K (1600p)`、`3K (1800p)`、`4K (2160p)` CAS と最大 `50 Mbps` を追加。
- **リモートプレイ 90 / 120 / 144 FPS**: `requestAnimationFrame` 制御、`250 Hz` 入力ポーリング、実測とネイティブ FPS を正確に表示する HUD を備えた `90 / 120 / 144 FPS` モードを実装し、初回フレームの黒点滅を解消。
- **立体 3D タッチ DualShock 4**: 3D 造形・波紋・振動、`L2`/`R2` アナログ押し込み (`0-100%`)、斜め対応の 3D 十字キー、割合表示付きスティック、ライトバー付きタッチパッドを刷新し、`390px` モバイル幅で横はみ出しゼロを実現。

</details>

<details>

<summary><b>简体中文</b></summary>

### 主要更新与改进

- **下载与种子**: 为 HTTP 与内置 `librqbit` 引擎实现真实暂停与继续（限定于 `queued` 与 `downloading` 阶段），修复取消与删除并在 `abort()` 前提供 1.5s 协同清理窗口，采用 `STORM TORRENT` 风格 SVG 图标，并保持 16 种语言键位一致（`16 x 695`）。
- **PS4 与 PS4 Pro 远程游玩分辨率**: 基础版 PS4 通过客户端 WebGL2 CAS 超分（基于原生 `720p@60`）支持 `1080p`；PS4 Pro 新增 `2K (1440p)`、`2.5K (1600p)`、`3K (1800p)` 与 `4K (2160p)` CAS 预设，码率上限提升至 `50 Mbps`。
- **远程游玩 90 / 120 / 144 FPS**: 新增 `90`、`120`、`144 FPS` 节奏档位、`requestAnimationFrame` 限帧、`250 Hz` 输入轮询与如实的遥测 HUD，并消除首帧黑闪与反向混帧重影。
- **立体 3D 触控手柄 DualShock 4**: 全新 3D 立体按键、涟漪动画与震动反馈、`L2`/`R2` 模拟按压力度（`0-100%`）、支持斜向与倾斜的 3D 十字键、矢量摇杆百分比显示、灯条触控板，并完成 `390px` 移动端零溢出适配。

</details>

<details>

<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**:
  - `STORM_PS4_PKG_SENDER_2.7.0_Setup.exe` (72.21 МБ) - SHA-256: `8a736e4edafecf2d269952044b272292532be6f5a64b213a9a21688591264d43`
  - `STORM_PS4_PKG_SENDER_2.7.0_Portable.zip` (20.84 МБ) - SHA-256: `7c1a3f7638777f81e932fb87eed58c7a93e4d92776e09c8c74e9e85cdf4beb31`
  - `STORM_PS4_PKG_SENDER_2.7.0.apk` (21.21 МБ) - SHA-256: `28a25870089954789d6e19a8c1bea3e978d644e5ed5cc1c23f4389deee6b2c91`
  - `SHA256SUMS.txt` - сводный файл контрольных сумм для автоматической проверки целостности.
- **Контроль целостности**: Все исполняемые файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` с меткой времени SHA-256 (`Valid`, DigiCert/Sectigo), Android APK подписан релизным ключом `CN=STORM SERTIFICATE` (`apksigner verify` OK, v1/v2/v3).
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
