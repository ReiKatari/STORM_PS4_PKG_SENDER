> **Релиз 2.3.2** - *Исправление вылета при открытии `FPKGi JSON` и защита UTF-8 во всех парсерах, точное определение языков в `RuTracker PS4`, ускорение порталов с дисковым кэшем и тихой фоновой инкрементной синхронизацией каждые 5 минут, новая 3-зонная закрепленная пагинация, полная подпись «Удалять после установки» на всех 16 языках и гарантированный подъем единственного окна из системного трея и панели задач.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **FPKGi-JSON-Absturz behoben**: Sichere UTF-8-Zeichengrenzen in Portal-, Archiv- und PKG-Parsern (`floor_char_boundary` / `ceil_char_boundary`), Entfernen von `panic = "abort"` zugunsten sauberer Protokollierung, robuster `parse_fpkgi_json`-Parser und Schutz vor Tab-Race-Conditions (`portalLoadSeq`).
- **Korrekte Spracherkennung in RuTracker PS4**: Erweitertes `detect_topic_language`, kein falsches `ENG` mehr bei russischen oder unbekannten Releases (`RUS`, `ENG`, `FR`, `JPN`, `-`), angereicherter Index und Abgleich über `api.rutracker.cc`.
- **Schnellere Portale und stille 5-Minuten-Synchronisation**: Keep-Alive-HTTP-Client-Pools, 30-Minuten-Routencache (`HOST_ROUTE_CACHE`), komprimierter Festplattencache (`portals_catalog_cache.json.gz`) und sequenzieller 1-Seiten-Hintergrundabgleich alle 5 Minuten mit stillen SSE-Updates unter Windows und Android.
- **3-Zonen-Seitenleiste und vollständige Beschriftung**: Neugestaltete feste Seitenleiste (Bereich, `20 / Seite`, Navigationsschaltflächen, Direktsprung) sowie vollständige Beschriftung für «Nach Installation löschen» in allen 16 Sprachen.
- **Einzelinstanz mit sicherem Fenster-Wiederherstellen**: Bei erneutem Start wird das laufende Fenster aus dem Infobereich oder der Taskleiste zuverlässig in den Vordergrund geholt (`Local\`-Mutex, IPC-Wecksignal, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus`, auf Android `singleTask` mit `onNewIntent`).

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **FPKGi JSON crash fix and UTF-8 hardening**: Fixed UTF-8 slicing crash in `parse_pshome_html` and guarded all remaining byte slices in portal, archive, RuTracker, torrent, and PKG parsers; removed `panic = "abort"`, added panic file logging, hardened `parse_fpkgi_json` for multiple feed schemas, and added the `portalLoadSeq` tab-race guard.
- **Accurate RuTracker PS4 language detection**: Added `detect_topic_language` and `api.rutracker.cc` title enrichment so Russian and unknown topics are no longer falsely labeled `ENG`; rebuilt bundled index (`67 RUS`, `6 ENG`, `1 FR`, `1 JPN`, `4 -`).
- **Faster portal loading and silent 5-minute background sync**: Pooled keep-alive HTTP clients (including image proxy), 30-minute `HOST_ROUTE_CACHE`, gzipped persistent `portals_catalog_cache.json.gz` for instant loads, and sequential 1-page incremental sync every 5 minutes with silent SSE updates on both Windows and Android (preserving current page and scroll position).
- **3-zone pinned pagination and full delete label**: Redesigned bottom pagination bar with range readout, `20 / page`, `«`, `Prev`, windowed page pills, `Next`, `»`, and quick page-jump input; expanded `"Delete after install"` across all 16 language packs.
- **Guaranteed single-instance restore from tray and taskbar**: Implemented Law 68 using a `Local\` Mutex (handling `ERROR_ACCESS_DENIED`), named IPC wake-up event, `AllowSetForegroundWindow`, and main-thread `SW_SHOW` + `SW_RESTORE` + `SetForegroundWindow`/`set_focus` on Windows (plus `onNewIntent` for Android `singleTask`).

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **Corrección del cierre inesperado en FPKGi JSON**: Protección de límites UTF-8 en analizadores de portales, archivos y PKG, eliminación de `panic = "abort"` con registro de pánicos, analizador `parse_fpkgi_json` más tolerante y guarda `portalLoadSeq`.
- **Detección precisa de idiomas en RuTracker PS4**: Se elimina el falso `ENG` en juegos en ruso o sin etiqueta (`RUS`, `ENG`, `FR`, `JPN`, `-`), con índice actualizado y consulta automática a `api.rutracker.cc`.
- **Portales más rápidos y sincronización en segundo plano cada 5 minutos**: Clientes HTTP keep-alive reutilizables, caché de rutas de 30 minutos, caché en disco comprimido `portals_catalog_cache.json.gz` y sincronización incremental silenciosa por SSE en Windows y Android.
- **Paginación fija de 3 zonas y etiqueta completa**: Nueva barra inferior con rango, `20 / pág.`, botones Anterior/Siguiente y salto rápido a página; etiqueta completa para «Eliminar tras instalar» en los 16 idiomas.
- **Instancia única con restauración garantizada**: Al volver a abrir la aplicación, se restaura y enfoca la ventana existente desde la bandeja del sistema o la barra de tareas (`Local\` Mutex, evento IPC, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE` y `onNewIntent` en Android).

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Correction du plantage FPKGi JSON**: Sécurisation des découpes UTF-8 dans tous les analyseurs, retrait de `panic = "abort"` avec journalisation des paniques, `parse_fpkgi_json` renforcé et protection `portalLoadSeq` contre les courses d'onglets.
- **Détection fiable des langues RuTracker PS4**: Fin des faux `ENG` sur les jeux russes ou inconnus (`RUS`, `ENG`, `FR`, `JPN`, `-`), index enrichi et mise à jour via `api.rutracker.cc`.
- **Portails accélérés et synchronisation discrète toutes les 5 minutes**: Clients HTTP keep-alive mutualisés, cache de routes 30 min, cache disque compressé `portals_catalog_cache.json.gz` et mise à jour incrémentale silencieuse par SSE sous Windows et Android.
- **Pagination fixe à 3 zones et libellé complet**: Barre inférieure repensée (plage, `20 / page`, Précédent/Suivant, accès direct par numéro) et libellé complet « Supprimer après installation » dans les 16 langues.
- **Instance unique avec rappel garanti depuis la zone de notification et la barre des tâches**: Mutex `Local\`, événement IPC de réveil, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus` sous Windows et `onNewIntent` sous Android.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Risoluzione del crash FPKGi JSON**: Protezione dei confini UTF-8 nei parser di portali, archivi e PKG, rimozione di `panic = "abort"` con log dei panic, `parse_fpkgi_json` più robusto e guardia `portalLoadSeq`.
- **Rilevamento accurato delle lingue in RuTracker PS4**: Eliminati i falsi `ENG` per titoli russi o senza etichetta (`RUS`, `ENG`, `FR`, `JPN`, `-`), indice arricchito e integrazione con `api.rutracker.cc`.
- **Portali più veloci e sincronizzazione silenziosa ogni 5 minuti**: Pool HTTP keep-alive, cache rotte da 30 minuti, cache disco compressa `portals_catalog_cache.json.gz` e aggiornamenti SSE silenziosi su Windows e Android.
- **Paginazione fissa a 3 zone ed etichetta completa**: Barra inferiore rinnovata con intervallo, `20 / pag.`, pulsanti Indietro/Avanti e salto rapido; etichetta completa per «Elimina dopo installazione» in tutte le 16 lingue.
- **Istanza singola con ripristino garantito da tray e barra delle applicazioni**: Mutex `Local\`, evento IPC di risveglio, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus` su Windows e `onNewIntent` su Android.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Correção do encerramento ao abrir FPKGi JSON**: Proteção de limites UTF-8 em analisadores de portais, arquivos e PKG, remoção de `panic = "abort"` com log de erros, `parse_fpkgi_json` aprimorado e proteção `portalLoadSeq`.
- **Detecção precisa de idiomas no RuTracker PS4**: Elimina falsos `ENG` em jogos russos ou desconhecidos (`RUS`, `ENG`, `FR`, `JPN`, `-`), índice atualizado e enriquecimento via `api.rutracker.cc`.
- **Portais mais rápidos e sincronização silenciosa a cada 5 minutos**: Clientes HTTP keep-alive compartilhados, cache de rotas de 30 minutos, cache comprimido em disco `portals_catalog_cache.json.gz` e atualizações SSE silenciosas no Windows e Android.
- **Paginação fixa de 3 zonas e rótulo completo**: Barra inferior redesenhada com intervalo, `20 / pág.`, botões Anterior/Próximo e salto direto; rótulo completo de «Excluir após instalação» nos 16 idiomas.
- **Instância única com restauração garantida da bandeja e barra de tarefas**: Mutex `Local\`, evento IPC, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus` no Windows e `onNewIntent` no Android.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **Sửa lỗi thoát ứng dụng khi mở FPKGi JSON**: Bảo vệ ranh giới UTF-8 trong các bộ phân tích cổng game, tệp nén và PKG, bỏ `panic = "abort"`, bổ sung ghi log panic, gia cố `parse_fpkgi_json` và khóa đua tab `portalLoadSeq`.
- **Nhận diện chính xác ngôn ngữ RuTracker PS4**: Loại bỏ nhãn `ENG` sai cho các bản tiếng Nga hoặc chưa rõ (`RUS`, `ENG`, `FR`, `JPN`, `-`), cập nhật chỉ mục và bổ sung qua `api.rutracker.cc`.
- **Tăng tốc cổng game và đồng bộ nền 5 phút/lần**: Dùng chung kết nối HTTP keep-alive, bộ nhớ đệm tuyến 30 phút, cache nén trên đĩa `portals_catalog_cache.json.gz` và cập nhật SSE im lặng trên Windows và Android.
- **Phân trang cố định 3 vùng và nhãn đầy đủ**: Thanh phân trang mới với phạm vi, `20 / trang`, nút Trước/Sau và nhảy nhanh đến trang; hiển thị đầy đủ nhãn «Xóa sau khi cài đặt» ở cả 16 ngôn ngữ.
- **Một phiên bản duy nhất và tự động hiện lại cửa sổ từ khay hệ thống/thanh tác vụ**: Mutex `Local\`, sự kiện IPC đánh thức, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus` trên Windows và `onNewIntent` trên Android.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Выпраўленне вылету пры адкрыцці FPKGi JSON**: Абарона межаў UTF-8 у парсерах парталаў, архіваў і PKG, зняцце `panic = "abort"` з запісам у лог, узмацненне `parse_fpkgi_json` і абарона ад гонкі ўкладак `portalLoadSeq`.
- **Дакладнае вызначэнне моў у RuTracker PS4**: Выключана памылковае пазначэнне `ENG` для рускамоўных і невядомых тэм (`RUS`, `ENG`, `FR`, `JPN`, `-`), абноўлены індэкс і дададзена падгрузка праз `api.rutracker.cc`.
- **Паскарэнне парталаў і ціхая фонавая сінхранізацыя кожныя 5 хвілін**: Агульныя keep-alive HTTP-кліенты, 30-хвілінны кэш маршрутаў, сціснуты дыскавы кэш `portals_catalog_cache.json.gz` і паслядоўнае інкрэментнае абнаўленне праз SSE на Windows і Android.
- **Зручная 3-зонная пагінацыя і поўны подпіс**: Абноўленая замацаваная ніжняя панэль (дыяпазон, `20 / стар.`, Назад/Далей, хуткі пераход) і поўны подпіс «Выдаляць пасля ўстаноўкі» ва ўсіх 16 мовах.
- **Адзіны экзэмпляр і гарантаваны ўздым акна з трэя і панэлі задач**: Mutex `Local\`, IPC-падзея абуджэння, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus` на Windows і `onNewIntent` на Android.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Исправление вылета при открытии `FPKGi JSON`**: По креш-дампу устранено падение при небезопасном UTF-8 срезе в `parse_pshome_html`; добавлены `floor_char_boundary` и `ceil_char_boundary` во всех парсерах порталов, архивов, RuTracker, торрентов и PKG; убран `panic = "abort"` и добавлен глобальный `panic` hook с записью в лог; усилен парсер `parse_fpkgi_json` и добавлена защита `portalLoadSeq` от гонки переключения вкладок.
- **Точное определение языков в `RuTracker PS4`**: Реализованы `detect_topic_language` и автообогащение названий через `api.rutracker.cc` - больше нет ложного `ENG` для русскоязычных и неизвестных тем; пересобран встроенный индекс (79 записей: `RUS` - 67, `ENG` - 6, `FR` - 1, `JPN` - 1, `-` - 4).
- **Ускорение порталов и тихая фоновая синхронизация раз в 5 минут**: Переход на общие keep-alive HTTP-клиенты (включая прокси обложек), 30-минутный кэш маршрутов `HOST_ROUTE_CACHE`, сжатый дисковый кэш `portals_catalog_cache.json.gz` для мгновенной выдачи и последовательная фоновая дозагрузка по 1 странице каждые 5 минут с тихим SSE-обновлением на Windows и Android без сброса страницы и прокрутки.
- **Новая 3-зонная закрепленная пагинация и полная подпись**: Переработана нижняя панель пагинации (диапазон и `20 / стр.`, кнопки `«`, `‹ Назад`, номера страниц, `Далее ›`, `»`, быстрый переход по номеру страницы); подпись расширена до «Удалять после установки» во всех 16 языковых пакетах.
- **Гарантированный подъем окна из трея и панели задач (Закон 68)**: Реализован единый экземпляр с `Local\` Mutex (включая проверку `ERROR_ACCESS_DENIED`), именным IPC-событием пробуждения, `AllowSetForegroundWindow` и вызовом `SW_SHOW`/`SW_RESTORE`/`SetForegroundWindow`/`set_focus` в UI-потоке Windows, а также `onNewIntent` для `singleTask` на Android.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Виправлення вильоту при відкритті FPKGi JSON**: Захист меж UTF-8 у парсерах порталів, архівів і PKG, прибрано `panic = "abort"` із записом панік у лог, посилено `parse_fpkgi_json` і додано захист `portalLoadSeq`.
- **Точне визначення мов у RuTracker PS4**: Усунено хибне `ENG` для україномовних/російськомовних та невідомих тем (`RUS`, `ENG`, `FR`, `JPN`, `-`), оновлено індекс і додано збагачення через `api.rutracker.cc`.
- **Прискорення порталів і тиха фонова синхронізація кожні 5 хвилин**: Спільні keep-alive HTTP-клієнти, 30-хвилинний кеш маршрутів, стиснутий дисковий кеш `portals_catalog_cache.json.gz` і тихе інкрементне оновлення через SSE на Windows та Android.
- **Зручна 3-зонна пагінація і повний підпис**: Оновлена закріплена нижня панель (діапазон, `20 / стор.`, Назад/Далі, швидкий перехід) і повний підпис «Видаляти після встановлення» у всіх 16 мовах.
- **Єдиний екземпляр і гарантоване підняття вікна з трею та панелі завдань**: Mutex `Local\`, IPC-подія пробудження, `AllowSetForegroundWindow`, `SW_SHOW`/`SW_RESTORE`/`set_focus` на Windows і `onNewIntent` на Android.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **FPKGi JSON کریش کا حل**: پورٹل، آرکائیو اور PKG پارسر میں UTF-8 حدود کا تحفظ، `panic = "abort"` کا خاتمہ، panic لاگنگ، مضبوط `parse_fpkgi_json` اور `portalLoadSeq` تحفظ۔
- **RuTracker PS4 زبانوں کی درست شناخت**: روسی یا نامعلوم موضوعات کے لیے غلط `ENG` ختم (`RUS`, `ENG`, `FR`, `JPN`, `-`)، اپ ڈیٹ شدہ انڈیکس اور `api.rutracker.cc` سے خودکار تکمیل۔
- **تیز پورٹلز اور ہر 5 منٹ میں پس منظر سنک**: مشترکہ keep-alive HTTP کلائنٹس، 30 منٹ روٹ کیش، کمپریسڈ `portals_catalog_cache.json.gz` اور Windows/Android پر خاموش SSE اپ ڈیٹس۔
- **3-زون پیجینیشن اور مکمل لیبل**: رینج، `20 / صفحہ`، پچھلا/اگلا بٹن اور تیز جمپ ان پٹ؛ تمام 16 زبانوں میں «انسٹالیشن کے بعد حذف کریں» کا مکمل لیبل۔
- **سسٹم ٹرے اور ٹاسک بار سے سنگل ونڈو بحالی**: Windows میں `Local\` Mutex، IPC ویک ایونٹ، `AllowSetForegroundWindow` اور `SW_SHOW`/`SW_RESTORE`/`set_focus`، اور Android میں `onNewIntent`۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **إصلاح انهيار FPKGi JSON**: حماية حدود UTF-8 في محللات البوابات والأرشيفات وملفات PKG، وإزالة `panic = "abort"` مع تسجيل الأخطاء، وتعزيز `parse_fpkgi_json` وحارس `portalLoadSeq`.
- **تحديد دقيق للغات في RuTracker PS4**: إيقاف الوسم الخاطئ `ENG` للمحتوى الروسي أو غير المحدد (`RUS`, `ENG`, `FR`, `JPN`, `-`)، وتحديث الفهرس مع الإثراء التلقائي عبر `api.rutracker.cc`.
- **تسريع البوابات ومزامنة خلفية صامتة كل 5 دقائق**: عملاء HTTP keep-alive مشتركين، ذاكرة مسارات لمدة 30 دقيقة، ذاكرة قرص مضغوطة `portals_catalog_cache.json.gz` وتحديثات SSE صامتة على Windows وAndroid.
- **ترقيم صفحات ثابت من 3 مناطق وتسمية كاملة**: شريط سفلي مطور يعرض النطاق و`20 / صفحة` وأزرار السابق/التالي والانتقال السريع؛ وعرض التسمية الكاملة «حذف بعد التثبيت» في جميع اللغات الـ 16.
- **نسخة واحدة مع استعادة مضمونة من شريط النظام وشريط المهام**: `Local\` Mutex وحدث IPC و`AllowSetForegroundWindow` مع `SW_SHOW`/`SW_RESTORE`/`set_focus` على Windows و`onNewIntent` على Android.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **FPKGi JSON क्रैश का सुधार**: पोर्टल, आर्काइव और PKG पार्सर में UTF-8 सीमा सुरक्षा, `panic = "abort"` हटाया गया, panic लॉगिंग, मजबूत `parse_fpkgi_json` और `portalLoadSeq` सुरक्षा जोड़ी गई।
- **RuTracker PS4 भाषा की सटीक पहचान**: रूसी और अज्ञात विषयों पर गलत `ENG` टैग बंद (`RUS`, `ENG`, `FR`, `JPN`, `-`), अपडेट किया गया इंडेक्स और `api.rutracker.cc` एनरिचमेंट।
- **तेज पोर्टल लोडिंग और हर 5 मिनट बैकग्राउंड सिंक**: साझा keep-alive HTTP क्लाइंट, 30 मिनट रूट कैश, कंप्रेस्ड डिस्क कैश `portals_catalog_cache.json.gz` और Windows व Android पर साइलेंट SSE अपडेट।
- **3-जोन पिन पेजिनेशन और पूरा लेबल**: रेंज, `20 / पृष्ठ`, पिछला/अगला बटन और त्वरित पेज जंप; सभी 16 भाषाओं में पूरा «इंस्टॉल के बाद हटाएँ» लेबल।
- **ट्रे और टास्कबार से एकल विंडो की गारंटीड बहाली**: Windows पर `Local\` Mutex, IPC वेक इवेंट, `AllowSetForegroundWindow` और `SW_SHOW`/`SW_RESTORE`/`set_focus`, और Android पर `onNewIntent`।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **FPKGi JSON ক্র্যাশ সমাধান**: পোর্টাল, আর্কাইভ ও PKG পার্সারে UTF-8 সীমানা সুরক্ষা, `panic = "abort"` অপসারণ ও লগিং, উন্নত `parse_fpkgi_json` এবং `portalLoadSeq` রেস-গার্ড।
- **RuTracker PS4 ভাষার নির্ভুল শনাক্তকরণ**: রুশ বা অজানা টপিকে ভুল `ENG` লেবেল বন্ধ (`RUS`, `ENG`, `FR`, `JPN`, `-`), হালনাগাদ ইনডেক্স ও `api.rutracker.cc` এনরিচমেন্ট।
- **দ্রুত পোর্টাল লোডিং ও প্রতি ৫ মিনিটে ব্যাকগ্রাউন্ড সিঙ্ক**: শেয়ার্ড keep-alive HTTP ক্লায়েন্ট, ৩০ মিনিট রুট ক্যাশ, কম্প্রেসড ডিস্ক ক্যাশ `portals_catalog_cache.json.gz` এবং Windows ও Android-এ নীরব SSE আপডেট।
- **৩-জোন পিনড পেজিনেশন ও পূর্ণ লেবেল**: রেঞ্জ, `20 / পৃষ্ঠা`, পূর্ববর্তী/পরবর্তী বোতাম ও দ্রুত পেজ-জাম্প; সব ১৬ ভাষায় পূর্ণ «ইনস্টলের পরে মুছুন» লেবেল।
- **ট্রে ও টাস্কবার থেকে নিশ্চিত একক উইন্ডো পুনরুদ্ধার**: Windows-এ `Local\` Mutex, IPC ওয়েক ইভেন্ট, `AllowSetForegroundWindow` ও `SW_SHOW`/`SW_RESTORE`/`set_focus`, এবং Android-এ `onNewIntent`।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **FPKGi JSON 起動時クラッシュを修正**: ポータル/アーカイブ/PKG パーサー全体の UTF-8 境界スライスを安全化し、`panic = "abort"` を廃止してログ記録を追加。`parse_fpkgi_json` の互換性強化と `portalLoadSeq` によるタブ競合防止を実装。
- **RuTracker PS4 の言語判定を正確化**: ロシア語・未指定トピックに対する誤った `ENG` 表示を廃止（`RUS`, `ENG`, `FR`, `JPN`, `-`）。同梱インデックスを更新し、`api.rutracker.cc` による自動補完を追加。
- **ポータル高速化と 5 分間隔のサイレント増分同期**: keep-alive HTTP クライアントプール、30 分ルートキャッシュ、圧縮ディスクキャッシュ `portals_catalog_cache.json.gz`、Windows/Android 双方でのサイレント SSE 更新を実装。
- **3 ゾーン固定ページネーションと完全ラベル**: 範囲表示、`20 / ページ`、前へ/次へボタン、ページ番号ジャンプを備えた下部固定バーに刷新。16 言語すべてで「インストール後に削除」を完全表示。
- **トレイおよびタスクバーからの単一ウィンドウ復帰を保証**: Windows で `Local\` Mutex、IPC 起床イベント、`AllowSetForegroundWindow`、`SW_SHOW`/`SW_RESTORE`/`set_focus` を実装し、Android の `singleTask` に `onNewIntent` を追加。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **修复打开 FPKGi JSON 时闪退的问题**: 在门户、压缩包和 PKG 解析器中全面加固 UTF-8 字符边界切片，移除 `panic = "abort"` 并增加崩溃日志记录，增强 `parse_fpkgi_json` 兼容性并加入 `portalLoadSeq` 标签页竞态保护。
- **精准识别 RuTracker PS4 语言**: 新增 `detect_topic_language` 与 `api.rutracker.cc` 标题补全，杜绝将俄语或未知条目误标为 `ENG`（`RUS`, `ENG`, `FR`, `JPN`, `-`），并更新内置索引。
- **门户加速与每 5 分钟静默后台增量同步**: 共享 keep-alive HTTP 客户端、30 分钟路由缓存、压缩磁盘缓存 `portals_catalog_cache.json.gz`，并在 Windows 和 Android 上通过 SSE 静默更新而不重置当前页和滚动位置。
- **全新 3 区固定分页栏与完整标签**: 重构底部固定分页栏（范围与 `20 / 页`、上一页/下一页按钮及快速跳页输入框），并在全部 16 种语言中完整显示「安装后删除」。
- **确保单实例并可靠从托盘和任务栏恢复窗口**: 在 Windows 中采用 `Local\` Mutex、IPC 唤醒事件、`AllowSetForegroundWindow` 与 `SW_SHOW`/`SW_RESTORE`/`set_focus`，并在 Android 中为 `singleTask` 添加 `onNewIntent`。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**: Подписанные сборки доступны в секции **Assets** ниже:
  - `STORM_PS4_PKG_SENDER_2.3.2_Setup.exe` (`73 665 072` байт) - SHA-256: `C566C0A6BB0292B34E0CAC844339A81FAB9A5076AB864585FB1024618DA4E40B`
  - `STORM_PS4_PKG_SENDER_2.3.2_Portable.zip` (`19 839 664` байт) - SHA-256: `D80B6BF9530D451E83960BF1BEE4AE79F6D7C2F01A1008C6C354E6106CF2BE72`
  - `STORM_PS4_PKG_SENDER_2.3.2.apk` (`20 377 615` байт) - SHA-256: `E99DF65C0C519EA52651C827BC0C6F49875FF09C86F72FE2C005686559FF6FE4`
- **Контроль целостности**: Все бинарные файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` (`Valid`), Android APK подписан релизным ключом.
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
