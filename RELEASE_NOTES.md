> **Релиз 2.3.3** - *Адаптивное заполнение страниц под высоту и ширину окна в `RuTracker PS4`, `Порталы PS4` и `FPKGi JSON`, отображение игр `RuTracker PS4` обложками с переключателем «Обложки / Список», резкое ускорение загрузки каталогов, карточек игр и обложек (мгновенное завершение `chunked`-ответов, кэш деталей на 30 минут, отдельный пул сокетов для обложек и фоновый прогрев `dlpsgame`), а также гарантированное мгновенное срабатывание крестика закрытия `[X]` через прямой нативный IPC WebView2.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **Adaptive Seitengröße ohne Leerraum**: Dynamische Berechnung der Einträge pro Seite in `RuTracker PS4`, `PS4-Portale` und `FPKGi JSON` per `ResizeObserver` und beim Einklappen der Seitenleiste, damit der Bereich bis zur unteren Seitenleiste vollständig gefüllt bleibt.
- **Cover-Ansicht in RuTracker PS4**: Neuer Umschalter `Cover / Liste` in allen 16 Sprachen mit Kartenansicht und Spielcovern über den neuen Endpunkt `GET /api/title-cover` (nutzt Portal-Disk-Cache und `orbispatches.com`-Cache).
- **Deutlich schnellere Kataloge, Details und Cover**: Sofortiges Beenden von `Transfer-Encoding: chunked` bei EOF (`is_chunked_body_complete`, keine 10-12s Wartezeiten mehr), 30-Minuten-`DETAIL_CACHE`, Keep-Alive-Cover-Client mit 10-Minuten-Negativcache und `Semaphore(8)`, separater `localhost`-Socketpool für Bilder ohne Blockierung von `/api/cmd` sowie 2s-Start-Warmup für `dlpsgame`.
- **Sofortige Reaktion der Schließen-Schaltfläche `[X]`**: Direkter nativer WebView2-IPC (`with_ipc_handler` / `window.ipc.postMessage`), sofortiges Ausblenden in den Infobereich bei aktiver Option oder sofortiges Beenden bei deaktivierter Option sowie verkleinerte `.resize-grip.ne`-Ecke ohne Überlappung mit `[X]`.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **Adaptive viewport pagination**: Replaced the fixed 20-item page size with live viewport sizing (`getGridPageSize`, `getTablePageSize`, `ResizeObserver`, and sidebar-toggle recalculation) across `RuTracker PS4`, `PS4 Portals`, and `FPKGi JSON` so pages fill the full available space down to the pinned pagination bar.
- **RuTracker PS4 cover-grid view**: Added a `Covers / List` view switcher across all 16 languages and a new `GET /api/title-cover` route serving cached portal covers and `orbispatches.com` box art with disk caching and fast fallback.
- **Major portal, detail, and cover speedups**: Added immediate HTTP chunked EOF completion (`is_chunked_body_complete`) eliminating 10-12s Cloudflare tail stalls, 30-minute `DETAIL_CACHE`, pooled keep-alive cover fetching with 10-minute negative miss cache and `Semaphore(8)`, a separate `localhost` socket pool for images so `/api/cmd` is never starved, and a 2-second background warm-up for `dlpsgame`.
- **Guaranteed instant `[X]` close button (Law 69)**: Added direct native WebView2 IPC (`with_ipc_handler` / `window.ipc.postMessage`), immediate hide to system tray when `close_to_tray` is enabled or immediate clean exit when disabled (zero async `confirm_exit` stalls), and cleared `.resize-grip.ne` from the `[X]` hitbox.

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Paginación adaptativa al tamaño de ventana**: Cálculo dinámico de elementos por página en `RuTracker PS4`, `Portales PS4` y `FPKGi JSON` mediante `ResizeObserver` y al plegar la barra lateral, eliminando espacios vacíos sobre la barra de paginación.
- **Vista de portadas en RuTracker PS4**: Nuevo selector `Portadas / Lista` en los 16 idiomas y nueva ruta `GET /api/title-cover` con caché de portadas de portales y `orbispatches.com`.
- **Carga mucho más rápida de catálogos, fichas y portadas**: Corte inmediato de respuestas `chunked` al detectar EOF (`is_chunked_body_complete`), caché de detalles de 30 minutos (`DETAIL_CACHE`), cliente keep-alive con caché negativo de 10 minutos y `Semaphore(8)`, pool `localhost` separado para imágenes y precarga inicial de `dlpsgame` a los 2 segundos.
- **Cierre inmediato garantizado en `[X]`**: IPC nativo directo en WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), envío instantáneo a la bandeja si la opción está activa o cierre completo inmediato si está desactivada, y `.resize-grip.ne` sin solapar el botón `[X]`.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Pagination adaptative à la fenêtre**: Calcul automatique du nombre d'éléments par page dans `RuTracker PS4`, `Portails PS4` et `FPKGi JSON` via `ResizeObserver` et lors du repli de la barre latérale afin d'éliminer tout espace vide avant la barre de pagination.
- **Affichage en jaquettes dans RuTracker PS4**: Nouveau sélecteur `Jaquettes / Liste` dans les 16 langues et route `GET /api/title-cover` exploitant le cache disque des portails et `orbispatches.com`.
- **Accélération majeure des catalogues, fiches et jaquettes**: Détection immédiate de fin `chunked` (`is_chunked_body_complete`) supprimant les attentes de 10-12 s, `DETAIL_CACHE` de 30 min, client keep-alive avec cache négatif de 10 min et `Semaphore(8)`, pool de sockets `localhost` dédié aux images et préchauffage de `dlpsgame` 2 s après le démarrage.
- **Bouton de fermeture `[X]` instantané et garanti**: IPC natif direct WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), masquage immédiat dans la zone de notification si activé ou fermeture complète immédiate sinon, et zone `.resize-grip.ne` dégagée de `[X]`.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Paginazione adattiva alla finestra**: Calcolo dinamico degli elementi per pagina in `RuTracker PS4`, `Portali PS4` e `FPKGi JSON` con `ResizeObserver` e alla chiusura della barra laterale, riempiendo tutto lo spazio fino alla barra di paginazione.
- **Vista copertine in RuTracker PS4**: Nuovo selettore `Copertine / Elenco` in tutte le 16 lingue e nuovo endpoint `GET /api/title-cover` con cache locale delle copertine dai portali e da `orbispatches.com`.
- **Cataloghi, schede e copertine molto più rapidi**: Uscita immediata su EOF delle risposte `chunked` (`is_chunked_body_complete`), `DETAIL_CACHE` da 30 minuti, client keep-alive con cache negativa da 10 minuti e `Semaphore(8)`, pool `localhost` separato per le immagini e precaricamento di `dlpsgame` dopo 2 secondi.
- **Pulsante di chiusura `[X]` garantito e istantaneo**: IPC nativo diretto WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), riduzione immediata nella tray se abilitata oppure uscita immediata se disabilitata, e `.resize-grip.ne` spostato fuori dall'area di `[X]`.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Paginação adaptativa à janela**: Cálculo dinâmico de itens por página em `RuTracker PS4`, `Portais PS4` e `FPKGi JSON` via `ResizeObserver` e ao recolher a barra lateral, eliminando espaços vazios antes da barra inferior.
- **Visualização por capas no RuTracker PS4**: Novo alternador `Capas / Lista` nos 16 idiomas e rota `GET /api/title-cover` aproveitando o cache de portais e capas de `orbispatches.com`.
- **Carregamento muito mais rápido de catálogos, detalhes e capas**: Encerramento imediato de respostas `chunked` no EOF (`is_chunked_body_complete`), `DETAIL_CACHE` de 30 minutos, cliente keep-alive com cache negativo de 10 minutos e `Semaphore(8)`, pool `localhost` separado para imagens e aquecimento de `dlpsgame` após 2 segundos.
- **Botão fechar `[X]` instantâneo e garantido**: IPC nativo direto no WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), ocultação imediata para a bandeja quando ativada ou encerramento imediato quando desativada, sem sobreposição de `.resize-grip.ne`.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **Phân trang tự thích ứng theo khung cửa sổ**: Tự động tính số mục mỗi trang cho `RuTracker PS4`, `Cổng PS4` và `FPKGi JSON` qua `ResizeObserver` và khi thu gọn thanh bên, lấp đầy khoảng trống phía trên thanh phân trang.
- **Chế độ hiển thị ảnh bìa trong RuTracker PS4**: Thêm nút chuyển `Ảnh bìa / Danh sách` ở đủ 16 ngôn ngữ cùng tuyến `GET /api/title-cover` dùng bộ nhớ đệm ảnh bìa từ cổng game và `orbispatches.com`.
- **Tăng tốc mạnh danh mục, chi tiết game và ảnh bìa**: Kết thúc ngay phản hồi `chunked` khi gặp EOF (`is_chunked_body_complete`), `DETAIL_CACHE` 30 phút, client keep-alive kèm cache lỗi 10 phút và `Semaphore(8)`, tách pool `localhost` cho ảnh để không chặn `/api/cmd` và nạp nền `dlpsgame` sau 2 giây.
- **Nút đóng `[X]` phản hồi tức thì**: Dùng IPC gốc trực tiếp của WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), ẩn ngay xuống khay hệ thống khi bật hoặc thoát hẳn ngay lập tức khi tắt, không bị `.resize-grip.ne` che khuất.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Адаптыўнае запаўненне старонак**: Дынамічны разлік колькасці гульняў на старонку ў `RuTracker PS4`, `Парталы PS4` і `FPKGi JSON` праз `ResizeObserver` і пры згортванні бакавой панэлі без пустога месца да панэлі пагінацыі.
- **Адлюстраванне гульняў вокладкамі ў RuTracker PS4**: Дададзены пераключальнік `Вокладкі / Спіс` на ўсіх 16 мовах і маршрут `GET /api/title-cover` з выкарыстаннем дыскавага кэша парталаў і `orbispatches.com`.
- **Паскарэнне каталогаў, картак гульняў і вокладак**: Імгненнае завяршэнне `chunked`-адказаў (`is_chunked_body_complete`), 30-хвілінны `DETAIL_CACHE`, keep-alive кліент з 10-хвілінным негатыўным кэшам і `Semaphore(8)`, асобны пул `localhost` для вокладак і фонавы прагрэў `dlpsgame` праз 2 с.
- **Гарантаванае спрацоўванне крыжыка `[X]`**: Прамы натыўны IPC WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), імгненнае згортванне ў трэй пры ўключанай опцыі або поўнае закрыццё пры адключанай без перакрыцця `.resize-grip.ne`.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Адаптивное заполнение страниц без пустого места**: В `RuTracker PS4`, `Порталы PS4` и `FPKGi JSON` фиксированный размер страницы заменен на динамический расчет по реальным размерам окна (`getGridPageSize`, `getTablePageSize`, `ResizeObserver` и пересчет при сворачивании сайдбара), чтобы между списком/сеткой и закрепленной панелью пагинации не оставалось пустого пространства.
- **Отображение игр обложками в `RuTracker PS4`**: Добавлен переключатель вида `Обложки / Список` на всех 16 языках, сетка карточек с обложками, кодом игры, ПО, языком, размером, сидами и кнопками действий (`ST`, `Скачать`, `↗`), а также маршрут `GET /api/title-cover` с мгновенной выдачей из дискового кэша порталов и `orbispatches.com`.
- **Ускорение загрузки каталогов, карточек и обложек**: Реализован мгновенный выход по EOF для ответов `Transfer-Encoding: chunked` (`is_chunked_body_complete`, устранены 10-12-секундные зависания на Cloudflare), добавлены 30-минутный кэш деталей игр `DETAIL_CACHE`, пул keep-alive для обложек с 10-минутным негативным кэшем промахов и `Semaphore(8)`, отдельный пул сокетов `localhost` для изображений (чтобы обложки не блокировали `/api/cmd` на `127.0.0.1`) и фоновый прогрев `dlpsgame` через 2 секунды после запуска.
- **Гарантированное срабатывание крестика закрытия `[X]` (Закон 69)**: Кнопки управления окном переведены на прямой нативный IPC WebView2 (`with_ipc_handler` / `window.ipc.postMessage`); при включенной опции окно сразу сворачивается в трей, при отключенной приложение сразу полностью закрывается без ожидания асинхронного `confirm_exit`; угловая зона `.resize-grip.ne` уменьшена и больше не перекрывает кнопку `[X]`.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Адаптивне заповнення сторінок без порожнього місця**: Динамічний розрахунок кількості ігор на сторінку в `RuTracker PS4`, `Портали PS4` і `FPKGi JSON` через `ResizeObserver` та при згортанні бічної панелі.
- **Відображення ігор обкладинками в RuTracker PS4**: Додано перемикач `Обкладинки / Список` усіма 16 мовами та маршрут `GET /api/title-cover` з кешуванням обкладинок порталів і `orbispatches.com`.
- **Прискорення завантаження каталогів, карток і обкладинок**: Миттєве завершення `chunked`-відповідей по EOF (`is_chunked_body_complete`), 30-хвилинний `DETAIL_CACHE`, keep-alive клієнт із 10-хвилинним негативним кешем і `Semaphore(8)`, окремий пул `localhost` для зображень та фоновий прогрів `dlpsgame` через 2 с.
- **Гарантоване спрацьовування хрестика `[X]`**: Прямий нативний IPC WebView2 (`with_ipc_handler` / `window.ipc.postMessage`), миттєве згортання в трей при ввімкненій опції або повне закриття при вимкненій без перекриття `.resize-grip.ne`.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **ونڈو کے مطابق خودکار پیج سائز**: `RuTracker PS4`، `PS4 پورٹلز` اور `FPKGi JSON` میں خالی جگہ ختم کرنے کے لیے `ResizeObserver` اور سائیڈ بار ٹوگل کے ساتھ متحرک پیج سائز۔
- **RuTracker PS4 میں کور گرڈ ویو**: تمام 16 زبانوں میں `کور / فہرست` سوئچر اور `GET /api/title-cover` کے ذریعے کیش شدہ گیم کورز۔
- **کیٹلاگ، تفصیلات اور کورز کی تیز رفتار لوڈنگ**: `chunked` جوابات پر فوری EOF خاتمہ (`is_chunked_body_complete`)، 30 منٹ کا `DETAIL_CACHE`، 10 منٹ کا نیگیٹو کیش و `Semaphore(8)`، تصاویر کے لیے علیحدہ `localhost` پول اور 2 سیکنڈ بعد `dlpsgame` وارم اپ۔
- **بند کرنے کے بٹن `[X]` کی فوری کارروائی**: براہ راست WebView2 نیٹو IPC (`with_ipc_handler` / `window.ipc.postMessage`)، ٹرے آپشن فعال ہونے پر فوری ہائیڈ یا غیر فعال ہونے پر فوری مکمل بندش، اور `.resize-grip.ne` کا ہٹ باکس صاف کر دیا گیا۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **ترقيم صفحات متكيف يملأ الشاشة بالكامل**: حساب تلقائي لعدد الألعاب في كل صفحة داخل `RuTracker PS4` وبوابات PS4 و`FPKGi JSON` عبر `ResizeObserver` وعند طي الشريط الجانبي دون ترك فراغ فوق شريط الصفحات.
- **عرض الأغلفة في RuTracker PS4**: إضافة مبدل `الأغلفة / قائمة` في جميع اللغات الـ 16 ومسار `GET /api/title-cover` للاستفادة من ذاكرة أغلفة البوابات و`orbispatches.com`.
- **تسريع كبير لتحميل الكتالوجات والتفاصيل والأغلفة**: إنهاء فوري لردود `chunked` عند EOF (`is_chunked_body_complete`)، ذاكرة تفاصيل `DETAIL_CACHE` لمدة 30 دقيقة، عميل keep-alive مع ذاكرة فشل لمدة 10 دقائق و`Semaphore(8)`، تجمع `localhost` منفصل للصور وتسخين مسبق لـ `dlpsgame` بعد ثانيتين.
- **استجابة فورية ومضمونة لزر الإغلاق `[X]`**: IPC أصلي مباشر في WebView2 (`with_ipc_handler` / `window.ipc.postMessage`) مع إخفاء فوري في شريط النظام عند التفعيل أو إغلاق كامل فوري عند التعطيل دون تداخل `.resize-grip.ne`.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **विंडो के अनुसार अनुकूली पेजिनेशन**: `RuTracker PS4`, `PS4 पोर्टल्स` और `FPKGi JSON` में खाली स्थान हटाने के लिए `ResizeObserver` और साइडबार टॉगल के साथ गतिशील पेज आकार।
- **RuTracker PS4 में कवर ग्रिड दृश्य**: सभी 16 भाषाओं में `कवर / सूची` स्विचर और `GET /api/title-cover` के माध्यम से कैश किए गए गेम कवर।
- **कैटलॉग, विवरण और कवर की तेज लोडिंग**: `chunked` प्रतिक्रियाओं पर तुरंत EOF समाप्ति (`is_chunked_body_complete`), 30-मिनट `DETAIL_CACHE`, 10-मिनट नेगेटिव कैश व `Semaphore(8)`, छवियों के लिए अलग `localhost` सॉकेट पूल और 2 सेकंड में `dlpsgame` वार्म-अप।
- **बंद करें बटन `[X]` की त्वरित कार्यप्रणाली**: सीधा WebView2 नेटिव IPC (`with_ipc_handler` / `window.ipc.postMessage`), ट्रे विकल्प चालू होने पर तुरंत हाइड और बंद होने पर तुरंत पूर्ण एग्जिट, तथा `.resize-grip.ne` का ओवरलैप हटाया गया।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **উইন্ডো অনুযায়ী অ্যাডাপ্টিভ পেজিনেশন**: `RuTracker PS4`, `PS4 পোর্টাল` ও `FPKGi JSON`-এ ফাঁকা জায়গা দূর করতে `ResizeObserver` ও সাইডবার টগলের সাথে ডাইনামিক পেজ সাইজ।
- **RuTracker PS4-এ কভার গ্রিড ভিউ**: সব ১৬ ভাষায় `কভার / তালিকা` সুইচার এবং পোর্টাল ক্যাশ ও `orbispatches.com` থেকে দ্রুত কভার লোডের জন্য `GET /api/title-cover`।
- **ক্যাটালগ, বিবরণ ও কভার লোডিংয়ে বড় গতি বৃদ্ধি**: `chunked` রেসপন্সে তাৎক্ষণিক EOF সমাপ্তি (`is_chunked_body_complete`), ৩০ মিনিটের `DETAIL_CACHE`, ১০ মিনিটের নেগেটিভ ক্যাশ ও `Semaphore(8)`, ছবির জন্য আলাদা `localhost` সকেট পুল এবং ২ সেকেন্ডে `dlpsgame` ওয়ার্ম-আপ।
- **ক্লোজ বোতাম `[X]`-এর নিশ্চিত তাৎক্ষণিক সাড়া**: সরাসরি WebView2 নেটিভ IPC (`with_ipc_handler` / `window.ipc.postMessage`), ট্রে অপশন চালু থাকলে সাথে সাথে ট্রে-তে হাইড এবং বন্ধ থাকলে তাৎক্ষণিক সম্পূর্ণ প্রস্থান, আর `.resize-grip.ne` আর `[X]` ঢাকবে না।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **ウィンドウサイズ連動のアダプティブページネーション**: `RuTracker PS4`、`PS4ポータル`、`FPKGi JSON` で `ResizeObserver` とサイドバー開閉に応じて表示件数を自動計算し、下部バーまでの余白を解消。
- **RuTracker PS4 のカバーグリッド表示**: 全 16 言語で `カバー / リスト` 切替を追加し、ポータルキャッシュと `orbispatches.com` を活用する `GET /api/title-cover` を実装。
- **カタログ・詳細・カバー読み込みの大幅高速化**: `chunked` 応答の EOF 即時完了 (`is_chunked_body_complete`) により 10-12 秒の待機を解消。30 分 `DETAIL_CACHE`、10 分ネガティブキャッシュと `Semaphore(8)`、画像専用 `localhost` ソケットプール、起動 2 秒後の `dlpsgame` ウォームアップを追加。
- **閉じるボタン `[X]` の即時動作を保証**: WebView2 ネイティブ IPC (`with_ipc_handler` / `window.ipc.postMessage`) へ移行し、トレイ格納が有効なら即時非表示、無効なら即時完全終了。`.resize-grip.ne` と `[X]` の重なりも解消。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **自适应窗口分页，消除底部留白**: 在 `RuTracker PS4`、`PS4 门户` 和 `FPKGi JSON` 中通过 `ResizeObserver` 及侧边栏折叠自动计算每页数量，充分利用列表到分页栏之间的空间。
- **RuTracker PS4 新增封面网格视图**: 全部 16 种语言新增 `封面 / 列表` 切换，并通过新增接口 `GET /api/title-cover` 复用门户缓存与 `orbispatches.com` 在线封面。
- **大幅加快目录、详情与封面加载速度**: 为 `Transfer-Encoding: chunked` 响应增加 EOF 即时结束检测 (`is_chunked_body_complete`)，消除 10-12 秒尾延迟; 新增 30 分钟 `DETAIL_CACHE`、10 分钟失败缓存与 `Semaphore(8)`、独立 `localhost` 图片连接池以及启动 2 秒后 `dlpsgame` 后台预热。
- **确保关闭按钮 `[X]` 即时响应**: 改用 WebView2 原生 IPC (`with_ipc_handler` / `window.ipc.postMessage`)，开启托盘最小化时立即隐藏至托盘，关闭时立即完全退出，并缩小 `.resize-grip.ne` 避免遮挡 `[X]`。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**: Подписанные сборки доступны в секции **Assets** ниже:
  - `STORM_PS4_PKG_SENDER_2.3.3_Setup.exe` (`73 835 568` байт) - SHA-256: `AED23CD01C778990E2CB52B4ED760BD984C6B050C8A910805340CC96486B7763`
  - `STORM_PS4_PKG_SENDER_2.3.3_Portable.zip` (`20 009 982` байт) - SHA-256: `0EBC18D8254AF1444A1A78CC3C659600364EAA3E7946CCD48717D9D7CA4371E7`
  - `STORM_PS4_PKG_SENDER_2.3.3.apk` (`20 398 462` байт) - SHA-256: `91EE0A5ECC1BEFC3162E5DE2C75A135C095AD670BB84F3D02DBA8746889EC57B`
- **Контроль целостности**: Все бинарные файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` (`Valid`), Android APK подписан релизным ключом.
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
