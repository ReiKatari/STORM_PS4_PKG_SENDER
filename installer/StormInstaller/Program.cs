using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography.X509Certificates;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Win32;

namespace StormPs4PkgSender.Installer;

public sealed class VolumetricButton : Button
{
    public Color PrimaryColor { get; set; } = Color.FromArgb(139, 92, 246);
    public Color SecondaryColor { get; set; } = Color.FromArgb(6, 182, 212);
    public bool IsPrimary { get; set; } = false;
    public bool IsDayTheme { get; set; } = false;
    private bool _hover = false;
    private bool _pressed = false;

    public VolumetricButton()
    {
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
        FlatStyle = FlatStyle.Flat;
        FlatAppearance.BorderSize = 0;
        UseMnemonic = false;
        Cursor = Cursors.Hand;
    }

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = false; _pressed = false; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs mevent) { _pressed = true; Invalidate(); base.OnMouseDown(mevent); }
    protected override void OnMouseUp(MouseEventArgs mevent) { _pressed = false; Invalidate(); base.OnMouseUp(mevent); }

    protected override void OnPaint(PaintEventArgs pevent)
    {
        var g = pevent.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

        int offset = _pressed ? 2 : (_hover ? -1 : 0);
        Rectangle rect = new Rectangle(1, 2 + Math.Max(0, offset), Width - 3, Height - 5);
        using var path = InstallerForm.GetRoundedRectPath(rect, 9);

        if (!_pressed)
        {
            Rectangle shadowRect = new Rectangle(1, 4, Width - 3, Height - 5);
            using var shadowPath = InstallerForm.GetRoundedRectPath(shadowRect, 9);
            using var shadowBrush = new SolidBrush(Color.FromArgb(140, 0, 0, 0));
            g.FillPath(shadowBrush, shadowPath);
        }

        Color c1 = Enabled
            ? (IsPrimary ? PrimaryColor : (IsDayTheme ? Color.FromArgb(_hover ? 226 : 241, _hover ? 232 : 245, _hover ? 240 : 249) : Color.FromArgb(_hover ? 46 : 34, _hover ? 38 : 28, _hover ? 82 : 62)))
            : Color.FromArgb(40, 38, 52);
        Color c2 = Enabled
            ? (IsPrimary ? SecondaryColor : (IsDayTheme ? Color.White : Color.FromArgb(23, 19, 43)))
            : Color.FromArgb(28, 26, 38);
        using (var grad = new LinearGradientBrush(rect, c1, c2, 135f))
        {
            g.FillPath(grad, path);
        }

        using (var topPen = new Pen(Color.FromArgb(Enabled ? (_hover ? 140 : 90) : 40, IsDayTheme && !IsPrimary ? 100 : 255, IsDayTheme && !IsPrimary ? 116 : 255, IsDayTheme && !IsPrimary ? 139 : 255), 1.2f))
        {
            g.DrawPath(topPen, path);
        }

        Color fg = Enabled ? ForeColor : Color.FromArgb(148, 163, 184);
        TextRenderer.DrawText(g, Text, Font, rect, fg, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix);
    }
}

public sealed class StormCheckBox : CheckBox
{
    public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
    public Color InputBackColor { get; set; } = Color.FromArgb(24, 20, 44);
    public bool IsDayTheme { get; set; } = false;
    private bool _hover = false;

    public StormCheckBox()
    {
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
        AutoSize = false;
        Height = 26;
        Width = 784;
        UseMnemonic = false;
        Cursor = Cursors.Hand;
    }

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnCheckedChanged(EventArgs e) { Invalidate(); base.OnCheckedChanged(e); }

    protected override void OnPaint(PaintEventArgs pevent)
    {
        var g = pevent.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

        int boxSize = 16;
        int by = (Height - boxSize) / 2;
        bool rtl = RightToLeft == RightToLeft.Yes;
        var boxRect = rtl ? new Rectangle(Width - boxSize - 2, by, boxSize, boxSize) : new Rectangle(1, by, boxSize, boxSize);
        using var boxPath = InstallerForm.GetRoundedRectPath(boxRect, 3);

        if (Checked)
        {
            using var fill = new SolidBrush(AccentColor);
            g.FillPath(fill, boxPath);
            using var topPen = new Pen(Color.FromArgb(95, 255, 255, 255), 1f);
            g.DrawPath(topPen, boxPath);
        }
        else
        {
            Color bg = IsDayTheme ? Color.White : InputBackColor;
            Color border = _hover ? AccentColor : (IsDayTheme ? Color.FromArgb(100, 116, 139) : Color.FromArgb(148, 136, 188));
            using var fill = new SolidBrush(bg);
            g.FillPath(fill, boxPath);
            using var pen = new Pen(border, 1.5f);
            g.DrawPath(pen, boxPath);
        }

        var textRect = rtl
            ? new Rectangle(2, 0, Math.Max(10, Width - boxSize - 12), Height)
            : new Rectangle(boxSize + 10, 0, Math.Max(10, Width - boxSize - 12), Height);
        var flags = TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | (rtl ? (TextFormatFlags.Right | TextFormatFlags.RightToLeft) : TextFormatFlags.Left);
        TextRenderer.DrawText(g, Text, Font, textRect, ForeColor, flags);
    }
}

public sealed class StormRadioButton : RadioButton
{
    public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
    public Color InputBackColor { get; set; } = Color.FromArgb(24, 20, 44);
    public bool IsDayTheme { get; set; } = false;
    private bool _hover = false;

    public StormRadioButton()
    {
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
        AutoSize = false;
        Height = 24;
        Width = 784;
        UseMnemonic = false;
        Cursor = Cursors.Hand;
    }

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnCheckedChanged(EventArgs e) { Invalidate(); base.OnCheckedChanged(e); }

    protected override void OnPaint(PaintEventArgs pevent)
    {
        var g = pevent.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

        int size = 16;
        int cy = (Height - size) / 2;
        bool rtl = RightToLeft == RightToLeft.Yes;
        var outer = rtl ? new Rectangle(Width - size - 2, cy, size, size) : new Rectangle(1, cy, size, size);

        Color fillBg = IsDayTheme ? Color.White : InputBackColor;
        Color border = (Checked || _hover) ? AccentColor : (IsDayTheme ? Color.FromArgb(100, 116, 139) : Color.FromArgb(148, 136, 188));
        using (var bgBrush = new SolidBrush(fillBg))
        {
            g.FillEllipse(bgBrush, outer);
        }
        using (var pen = new Pen(border, Checked ? 2f : 1.5f))
        {
            g.DrawEllipse(pen, outer);
        }
        if (Checked)
        {
            var dot = new Rectangle(outer.X + 4, outer.Y + 4, size - 8, size - 8);
            using var dotBrush = new SolidBrush(AccentColor);
            g.FillEllipse(dotBrush, dot);
        }

        var textRect = rtl
            ? new Rectangle(2, 0, Math.Max(10, Width - size - 12), Height)
            : new Rectangle(size + 10, 0, Math.Max(10, Width - size - 12), Height);
        var flags = TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | (rtl ? (TextFormatFlags.Right | TextFormatFlags.RightToLeft) : TextFormatFlags.Left);
        TextRenderer.DrawText(g, Text, Font, textRect, ForeColor, flags);
    }
}

public sealed class InstallerForm : Form
{
    private const string AppDisplayName = "STORM PS4 PKG SENDER";
private static readonly string AppVersion = GetNormalizedAssemblyVersion();

private static string GetNormalizedAssemblyVersion()
{
    var v = Assembly.GetExecutingAssembly().GetName().Version;
    if (v == null) return "0.0.0";
    return $"{Math.Max(0, v.Major)}.{Math.Max(0, v.Minor)}.{Math.Max(0, v.Build)}";
}
    private const string AppFolderName = "STORM PS4 PKG SENDER";
    private const string ExeName = "STORM PS4 PKG SENDER.exe";
    private const string UninstallSubKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM_PS4_PKG_SENDER";
    private const int DiscoveryUdpPort = 12814;
    private const string HttpRangePorts = "12800-12820";

    private Panel headerPanel = null!;
    private Panel bodyPanel = null!;
    private Panel bottomPanel = null!;
    private Label lblTitle = null!;
    private Label lblSubtitle = null!;
    private Label lblModeTitle = null!;
    private RadioButton rbStandard = null!;
    private RadioButton rbPortable = null!;
    private Label lblPathTitle = null!;
    private TextBox txtInstallPath = null!;
    private VolumetricButton btnBrowse = null!;
    private Label lblDropHint = null!;
    private Label lblOptionsTitle = null!;

    private StormCheckBox chkDesktop = null!;
    private StormCheckBox chkStartMenu = null!;
    private StormCheckBox chkFirewall = null!;
    private StormCheckBox chkLongPaths = null!;
    private StormCheckBox chkAssociate = null!;
    private StormCheckBox chkInstallCert = null!;
    private StormCheckBox chkRunAfter = null!;

    private ComboBox cmbLang = null!;
    private ComboBox cmbTheme = null!;
    private ComboBox cmbAccent = null!;

    private ProgressBar progressBar = null!;
    private Label lblStatus = null!;
    private VolumetricButton btnCancel = null!;
    private VolumetricButton btnInstall = null!;

    private bool isInstalling = false;
    private bool isDayTheme = false;
    private Color currentAccent = Color.FromArgb(139, 92, 246);
    private string currentLang = "ru";
    private string? detectedInstallLocation = null;
    private Bitmap? _headerLogoBitmap;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool DeleteFileW(string lpFileName);

    [DllImport("dwmapi.dll", PreserveSig = true)]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

    [DllImport("shell32.dll")]
    private static extern void DragAcceptFiles(IntPtr hwnd, bool fAccept);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern uint DragQueryFile(IntPtr hDrop, uint iFile, System.Text.StringBuilder? lpszFile, int cch);

    [DllImport("shell32.dll")]
    private static extern void DragFinish(IntPtr hDrop);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool ChangeWindowMessageFilterEx(IntPtr hWnd, uint message, uint action, IntPtr pChangeFilterStruct);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool ChangeWindowMessageFilter(uint message, uint action);

    [DllImport("shell32.dll")]
    private static extern void SHChangeNotify(int wEventId, int uFlags, IntPtr dwItem1, IntPtr dwItem2);

    private const uint MSGFLT_ALLOW = 1;
    private const uint WM_DROPFILES = 0x0233;
    private const uint WM_COPYDATA = 0x004A;
    private const uint WM_COPYGLOBALDATA = 0x0049;
    private const int SHCNE_ASSOCCHANGED = 0x08000000;
    private const int SHCNF_IDLIST = 0x0000;

    private static readonly (string Code, string Name)[] LangOrder = new[]
    {
        ("de", "Deutsch"),
        ("en", "English"),
        ("es", "Español"),
        ("fr", "Français"),
        ("it", "Italiano"),
        ("pt-BR", "Português (Brasil)"),
        ("vi", "Tiếng Việt"),
        ("be", "Беларуская"),
        ("ru", "Русский"),
        ("uk", "Українська"),
        ("ur", "اردو"),
        ("ar", "العربية"),
        ("hi", "हिन्दी"),
        ("bn", "বাংলা"),
        ("ja", "日本語"),
        ("zh", "简体中文")
    };

    private static readonly Dictionary<string, string[]> L10n = new()
    {
        ["ru"] = new[] {
            "Мастер установки",
            "Режим установки:",
            $"Стандартная установка в C:\\Program Files\\{AppFolderName}",
            "Портативный режим (папка data/ и .portable, без реестра)",
            "Папка назначения (поддерживается перетаскивание из Проводника):",
            "Обзор...",
            "Перетащите любую папку из Проводника Windows прямо в это окно (UAC UIPI активен)",
            "Параметры интеграции и системы:",
            $"Создать ярлык на Рабочем столе ({AppDisplayName}.lnk)",
            "Добавить в меню Пуск и список приложений Windows",
            $"Добавить в исключения Брандмауэра Windows (exe, HTTP {HttpRangePorts} и UDP {DiscoveryUdpPort})",
            "Снять ограничение длины пути Windows 260 символов (LongPathsEnabled)",
            $"Ассоциировать файлы .pkg с {AppDisplayName}",
            "Установить единый сертификат доверия STORM SERTIFICATE (SIGNATURE)",
            $"Запустить {AppDisplayName} после завершения установки",
            "Отмена",
            "Установить",
            "Остановка запущенных процессов...",
            "Регистрация сертификата STORM SERTIFICATE (SIGNATURE)...",
            "Распаковка файлов приложения...",
            "Создание ярлыков и системной интеграции...",
            "Настройка длинных путей Windows...",
            "Регистрация ассоциации файлов .pkg...",
            "Настройка правил Брандмауэра Windows...",
            "Установка успешно завершена!",
            "Ошибка установки:"
        },
        ["en"] = new[] {
            "Setup wizard",
            "Installation mode:",
            $"Standard installation to C:\\Program Files\\{AppFolderName}",
            "Portable mode (creates .portable and data/ folder, zero registry writes)",
            "Destination folder (Explorer drag-and-drop supported):",
            "Browse...",
            "Drag and drop any folder from Windows Explorer directly into this window (UAC UIPI active)",
            "System integration options:",
            $"Create desktop shortcut ({AppDisplayName}.lnk)",
            "Install to Windows Start Menu",
            $"Add Windows Firewall exclusions (exe, HTTP {HttpRangePorts} and UDP {DiscoveryUdpPort})",
            "Remove Windows 260-char path length limit (LongPathsEnabled)",
            $"Associate .pkg files with {AppDisplayName}",
            "Register unified certificate STORM SERTIFICATE (SIGNATURE)",
            $"Launch {AppDisplayName} after installation",
            "Cancel",
            "Install",
            "Stopping running processes...",
            "Registering STORM SERTIFICATE (SIGNATURE)...",
            "Extracting application files...",
            "Creating shortcuts and system integration...",
            "Configuring Windows long paths...",
            "Registering .pkg file association...",
            "Configuring Windows Firewall rules...",
            "Installation completed successfully!",
            "Installation error:"
        }
    };

    private static string[] GetStrings(string code)
    {
        if (L10n.TryGetValue(code, out var arr)) return arr;
        return code switch
        {
            "de" => new[] { "Installationsassistent", "Installationsmodus:", $"Standardinstallation in C:\\Program Files\\{AppFolderName}", "Portabler Modus (.portable und data/)", "Zielordner:", "Durchsuchen...", "Ordner aus dem Explorer hierher ziehen", "Systemintegration:", $"Desktop-Verknüpfung erstellen ({AppDisplayName}.lnk)", "Im Startmenü registrieren", $"Windows-Firewall-Ausnahmen ({HttpRangePorts} TCP, {DiscoveryUdpPort} UDP)", "Pfadlimit 260 Zeichen aufheben", $".pkg-Dateien mit {AppDisplayName} verknüpfen", "STORM SERTIFICATE (SIGNATURE) installieren", $"{AppDisplayName} nach Abschluss starten", "Abbrechen", "Installieren", "Laufende Prozesse beenden...", "Zertifikat wird registriert...", "Dateien werden entpackt...", "Verknüpfungen werden erstellt...", "Lange Pfade werden aktiviert...", ".pkg-Verknüpfung wird erstellt...", "Firewall-Regeln werden gesetzt...", "Installation abgeschlossen!", "Fehler:" },
            "es" => new[] { "Asistente de instalación", "Modo de instalación:", $"Instalación estándar en C:\\Program Files\\{AppFolderName}", "Modo portátil (.portable y data/)", "Carpeta de destino:", "Examinar...", "Arrastre cualquier carpeta desde el Explorador", "Opciones de integración:", $"Crear acceso directo ({AppDisplayName}.lnk)", "Añadir al menú Inicio", $"Excepciones de Firewall ({HttpRangePorts} TCP y {DiscoveryUdpPort} UDP)", "Quitar límite de 260 caracteres", $"Asociar archivos .pkg con {AppDisplayName}", "Registrar STORM SERTIFICATE (SIGNATURE)", $"Iniciar {AppDisplayName} al finalizar", "Cancelar", "Instalar", "Deteniendo procesos...", "Registrando certificado...", "Extrayendo archivos...", "Creando accesos directos...", "Habilitando rutas largas...", "Registrando asociación .pkg...", "Configurando Firewall...", "Instalación completada.", "Error:" },
            "fr" => new[] { "Assistant d'installation", "Mode d'installation :", $"Installation standard dans C:\\Program Files\\{AppFolderName}", "Mode portable (.portable et data/)", "Dossier de destination :", "Parcourir...", "Glissez-déposez un dossier depuis l'Explorateur", "Options d'intégration :", $"Créer un raccourci Bureau ({AppDisplayName}.lnk)", "Ajouter au menu Démarrer", $"Exceptions Pare-feu ({HttpRangePorts} TCP et {DiscoveryUdpPort} UDP)", "Lever la limite de 260 caractères", $"Associer les fichiers .pkg à {AppDisplayName}", "Installer STORM SERTIFICATE (SIGNATURE)", $"Lancer {AppDisplayName} après installation", "Annuler", "Installer", "Arrêt des processus...", "Enregistrement du certificat...", "Extraction des fichiers...", "Création des raccourcis...", "Activation des chemins longs...", "Association .pkg...", "Configuration du pare-feu...", "Installation terminée !", "Erreur :" },
            "it" => new[] { "Procedura di installazione", "Modalità:", $"Installazione standard in C:\\Program Files\\{AppFolderName}", "Modalità portatile (.portable e data/)", "Cartella di destinazione:", "Sfoglia...", "Trascina una cartella da Esplora file", "Opzioni di integrazione:", $"Crea collegamento Desktop ({AppDisplayName}.lnk)", "Aggiungi al menu Start", $"Eccezioni Firewall ({HttpRangePorts} TCP e {DiscoveryUdpPort} UDP)", "Rimuovi limite di 260 caratteri", $"Associa file .pkg a {AppDisplayName}", "Installa STORM SERTIFICATE (SIGNATURE)", $"Avvia {AppDisplayName} al termine", "Annulla", "Installa", "Arresto processi...", "Registrazione certificato...", "Estrazione file...", "Creazione collegamenti...", "Abilitazione percorsi lunghi...", "Associazione .pkg...", "Configurazione firewall...", "Installazione completata!", "Errore:" },
            "pt-BR" => new[] { "Assistente de instalação", "Modo de instalação:", $"Instalação padrão em C:\\Program Files\\{AppFolderName}", "Modo portátil (.portable e data/)", "Pasta de destino:", "Procurar...", "Arraste uma pasta do Explorador para cá", "Opções de integração:", $"Criar atalho na Área de Trabalho ({AppDisplayName}.lnk)", "Adicionar ao menu Iniciar", $"Exceções do Firewall ({HttpRangePorts} TCP e {DiscoveryUdpPort} UDP)", "Remover limite de 260 caracteres", $"Associar arquivos .pkg ao {AppDisplayName}", "Instalar STORM SERTIFICATE (SIGNATURE)", $"Iniciar {AppDisplayName} após instalar", "Cancelar", "Instalar", "Parando processos...", "Registrando certificado...", "Extraindo arquivos...", "Criando atalhos...", "Ativando caminhos longos...", "Associando .pkg...", "Configurando firewall...", "Instalação concluída!", "Erro:" },
            "vi" => new[] { "Trình cài đặt", "Chế độ cài đặt:", $"Cài đặt tiêu chuẩn vào C:\\Program Files\\{AppFolderName}", "Chế độ di động (.portable và data/)", "Thư mục đích:", "Duyệt...", "Kéo thả thư mục từ Explorer vào đây", "Tùy chọn tích hợp:", $"Tạo lối tắt màn hình nền ({AppDisplayName}.lnk)", "Thêm vào menu Start", $"Ngoại lệ tường lửa ({HttpRangePorts} TCP và {DiscoveryUdpPort} UDP)", "Gỡ giới hạn đường dẫn 260 ký tự", $"Liên kết tệp .pkg với {AppDisplayName}", "Đăng ký STORM SERTIFICATE (SIGNATURE)", $"Chạy {AppDisplayName} sau khi cài đặt", "Hủy", "Cài đặt", "Đang dừng tiến trình...", "Đang đăng ký chứng chỉ...", "Đang giải nén tệp...", "Đang tạo lối tắt...", "Đang bật đường dẫn dài...", "Đang liên kết .pkg...", "Đang cấu hình tường lửa...", "Cài đặt hoàn tất!", "Lỗi:" },
            "be" => new[] { "Майстар усталёўкі", "Рэжым усталёўкі:", $"Стандартная ўсталёўка ў C:\\Program Files\\{AppFolderName}", "Партатыўны рэжым (data/ і .portable)", "Папка прызначэння:", "Агляд...", "Перацягніце папку з Правадніка ў гэта акно", "Параметры інтэграцыі:", $"Стварыць ярлык на Працоўным стале ({AppDisplayName}.lnk)", "Дадаць у меню Пуск", $"Выключэнні Брандмаўэра ({HttpRangePorts} TCP і {DiscoveryUdpPort} UDP)", "Зняць абмежаванне 260 сімвалаў", $"Асацыяваць файлы .pkg з {AppDisplayName}", "Усталяваць STORM SERTIFICATE (SIGNATURE)", $"Запусціць {AppDisplayName} пасля ўсталёўкі", "Адмена", "Усталяваць", "Спыненне працэсаў...", "Рэгістрацыя сертыфіката...", "Распакоўка файлаў...", "Стварэнне ярлыкоў...", "Налада доўгіх шляхоў...", "Рэгістрацыя .pkg...", "Налада брандмаўэра...", "Усталёўка паспяхова завершана!", "Памылка:" },
            "uk" => new[] { "Майстер встановлення", "Режим встановлення:", $"Стандартне встановлення в C:\\Program Files\\{AppFolderName}", "Портативний режим (data/ і .portable)", "Папка призначення:", "Огляд...", "Перетягніть папку з Провідника у це вікно", "Параметри інтеграції:", $"Створити ярлик на Робочому столі ({AppDisplayName}.lnk)", "Додати до меню Пуск", $"Винятки Брандмауера ({HttpRangePorts} TCP і {DiscoveryUdpPort} UDP)", "Зняти обмеження 260 символів", $"Асоціювати файли .pkg з {AppDisplayName}", "Встановити STORM SERTIFICATE (SIGNATURE)", $"Запустити {AppDisplayName} після встановлення", "Скасувати", "Встановити", "Зупинка процесів...", "Реєстрація сертифіката...", "Розпакування файлів...", "Створення ярликів...", "Налаштування довгих шляхів...", "Реєстрація .pkg...", "Налаштування брандмауера...", "Встановлення успішно завершено!", "Помилка:" },
            "ur" => new[] { "سیٹ اپ وزرڈ", "انسٹالیشن موڈ:", $"معیاری انسٹالیشن C:\\Program Files\\{AppFolderName}", "پورٹ ایبل موڈ (.portable اور data/)", "منزل کا فولڈر:", "براؤز...", "کوئی فولڈر یہاں ڈریگ کریں", "سسٹم انضمام:", $"ڈیسک ٹاپ شارٹ کٹ ({AppDisplayName}.lnk)", "اسٹارٹ مینو میں شامل کریں", $"فائر وال استثناء ({HttpRangePorts} TCP اور {DiscoveryUdpPort} UDP)", "260 حروف کی حد ختم کریں", $".pkg فائلیں {AppDisplayName} سے منسلک کریں", "STORM SERTIFICATE (SIGNATURE) انسٹال کریں", $"انسٹالیشن کے بعد {AppDisplayName} چلائیں", "منسوخ", "انسٹال", "پراسیس بند ہو رہے ہیں...", "سرٹیفکیٹ رجسٹر ہو رہا ہے...", "فائلیں نکالی جا رہی ہیں...", "شارٹ کٹس بن رہے ہیں...", "طویل راستے فعال ہو رہے ہیں...", ".pkg ایسوسی ایشن...", "فائر وال سیٹ اپ...", "انسٹالیشن مکمل!", "خرابی:" },
            "ar" => new[] { "معالج التثبيت", "وضع التثبيت:", $"تثبيت قياسي في C:\\Program Files\\{AppFolderName}", "الوضع المحمول (.portable و data/)", "مجلد الوجهة:", "استعراض...", "اسحب أي مجلد من المستكشف هنا", "خيارات التكامل:", $"إنشاء اختصار على سطح المكتب ({AppDisplayName}.lnk)", "إضافة إلى قائمة ابدأ", $"استثناءات جدار الحماية ({HttpRangePorts} TCP و {DiscoveryUdpPort} UDP)", "إزالة حد 260 حرفا", $"ربط ملفات .pkg بـ {AppDisplayName}", "تثبيت STORM SERTIFICATE (SIGNATURE)", $"تشغيل {AppDisplayName} بعد التثبيت", "إلغاء", "تثبيت", "إيقاف العمليات...", "تسجيل الشهادة...", "استخراج الملفات...", "إنشاء الاختصارات...", "تفعيل المسارات الطويلة...", "ربط .pkg...", "ضبط جدار الحماية...", "اكتمل التثبيت بنجاح!", "خطأ:" },
            "hi" => new[] { "सेटअप विज़ार्ड", "इंस्टॉलेशन मोड:", $"मानक इंस्टॉलेशन (C:\\Program Files\\{AppFolderName})", "पोर्टेबल मोड (.portable और data/)", "लक्ष्य फ़ोल्डर:", "ब्राउज़...", "Explorer से कोई भी फ़ोल्डर यहां खींचें", "सिस्टम विकल्प:", $"डेस्कटॉप शॉर्टकट ({AppDisplayName}.lnk)", "स्टार्ट मेनू में जोड़ें", $"फ़ायरवॉल अपवाद ({HttpRangePorts} TCP और {DiscoveryUdpPort} UDP)", "260-अक्षर पथ सीमा हटाएँ", $".pkg फ़ाइलें {AppDisplayName} से जोड़ें", "STORM SERTIFICATE (SIGNATURE) पंजीकृत करें", $"इंस्टॉलेशन के बाद {AppDisplayName} चलाएँ", "रद्द करें", "इंस्टॉल", "प्रक्रियाएँ रोकी जा रही हैं...", "प्रमाणपत्र पंजीकरण...", "फ़ाइलें निकाली जा रही हैं...", "शॉर्टकट बनाए जा रहे हैं...", "लंबे पथ सक्षम हो रहे हैं...", ".pkg जुड़ाव...", "फ़ायरवॉल सेटअप...", "इंस्टॉलेशन पूर्ण!", "त्रुटि:" },
            "bn" => new[] { "সেটআপ উইজার্ড", "ইনস্টলেশন মোড:", $"স্ট্যান্ডার্ড ইনস্টলেশন C:\\Program Files\\{AppFolderName}", "পোর্টেবল মোড (.portable ও data/)", "গন্তব্য ফোল্ডার:", "ব্রাউজ...", "Explorer থেকে যেকোনো ফোল্ডার এখানে টেনে আনুন", "সিস্টেম ইন্টিগ্রেশন:", $"ডেস্কটপ শর্টকাট ({AppDisplayName}.lnk)", "স্টার্ট মেনুতে যোগ করুন", $"ফায়ারওয়াল ব্যতিক্রম ({HttpRangePorts} TCP ও {DiscoveryUdpPort} UDP)", "260 অক্ষরের সীমা সরান", $".pkg ফাইল {AppDisplayName}-এর সাথে যুক্ত করুন", "STORM SERTIFICATE (SIGNATURE) ইনস্টল করুন", $"ইনস্টলেশন শেষে {AppDisplayName} চালান", "বাতিল", "ইনস্টল", "প্রসেস বন্ধ হচ্ছে...", "সার্টিফিকেট নিবন্ধন হচ্ছে...", "ফাইল এক্সট্রাক্ট হচ্ছে...", "শর্টকাট তৈরি হচ্ছে...", "দীর্ঘ পাথ সক্রিয় হচ্ছে...", ".pkg সংযোগ হচ্ছে...", "ফায়ারওয়াল কনফিগার হচ্ছে...", "ইনস্টলেশন সম্পন্ন!", "ত্রুটি:" },
            "ja" => new[] { "セットアップウィザード", "インストールモード:", $"標準インストール (C:\\Program Files\\{AppFolderName})", "ポータブルモード (.portable と data/)", "インストール先フォルダ:", "参照...", "エクスプローラーからフォルダをドロップできます", "システム統合:", $"デスクトップショートカット ({AppDisplayName}.lnk)", "スタートメニューに追加", $"ファイアウォール例外 ({HttpRangePorts} TCP と {DiscoveryUdpPort} UDP)", "260文字パス制限を解除", $".pkg ファイルを {AppDisplayName} に関連付け", "STORM SERTIFICATE (SIGNATURE) を登録", $"完了後に {AppDisplayName} を起動", "キャンセル", "インストール", "プロセスを停止中...", "証明書を登録中...", "ファイルを展開中...", "ショートカットを作成中...", "長いパスを有効化中...", ".pkg を関連付け中...", "ファイアウォールを設定中...", "インストールが完了しました!", "エラー:" },
            "zh" => new[] { "安装向导", "安装模式:", $"标准安装至 C:\\Program Files\\{AppFolderName}", "便携模式 (.portable 和 data/)", "目标文件夹:", "浏览...", "可将资源管理器中的任意文件夹拖入此窗口", "系统集成选项:", $"创建桌面快捷方式 ({AppDisplayName}.lnk)", "添加到开始菜单", $"添加防火墙例外 ({HttpRangePorts} TCP 和 {DiscoveryUdpPort} UDP)", "解除 260 字符路径长度限制", $"将 .pkg 文件关联到 {AppDisplayName}", "注册 STORM SERTIFICATE (SIGNATURE)", $"安装完成后启动 {AppDisplayName}", "取消", "安装", "正在停止进程...", "正在注册证书...", "正在解压文件...", "正在创建快捷方式...", "正在启用长路径...", "正在关联 .pkg...", "正在配置防火墙...", "安装成功!", "安装错误:" },
            _ => L10n["en"]
        };
    }

    private readonly bool _autoInstall;

    public InstallerForm(bool autoInstall = false)
    {
        _autoInstall = autoInstall;
        try
        {
            var selfPath = Environment.ProcessPath;
            if (!string.IsNullOrEmpty(selfPath))
                DeleteFileW(selfPath + ":Zone.Identifier");
        }
        catch { }

        detectedInstallLocation = DetectExistingInstallLocation();
        LoadEmbeddedIcon();
        InitializeComponent();
        DetectAndApplyDefaultLanguage();
        if (_autoInstall)
        {
            this.Shown += (s, e) => BtnInstall_Click(this, EventArgs.Empty);
        }
    }

    private static string? DetectExistingInstallLocation()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(UninstallSubKey);
            var existing = key?.GetValue("InstallLocation") as string;
            if (!string.IsNullOrWhiteSpace(existing))
                return existing.Trim();
        }
        catch { }
        return null;
    }

    private static string GetDefaultStandardPath(string? existing)
    {
        if (!string.IsNullOrWhiteSpace(existing))
            return existing;
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), AppFolderName);
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        try
        {
            int dark = 1;
            DwmSetWindowAttribute(this.Handle, 20, ref dark, sizeof(int));
            DragAcceptFiles(this.Handle, true);
            ChangeWindowMessageFilterEx(this.Handle, WM_DROPFILES, MSGFLT_ALLOW, IntPtr.Zero);
            ChangeWindowMessageFilterEx(this.Handle, WM_COPYDATA, MSGFLT_ALLOW, IntPtr.Zero);
            ChangeWindowMessageFilterEx(this.Handle, WM_COPYGLOBALDATA, MSGFLT_ALLOW, IntPtr.Zero);
            ChangeWindowMessageFilter(WM_DROPFILES, MSGFLT_ALLOW);
            ChangeWindowMessageFilter(WM_COPYDATA, MSGFLT_ALLOW);
            ChangeWindowMessageFilter(WM_COPYGLOBALDATA, MSGFLT_ALLOW);
        }
        catch { }
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == (int)WM_DROPFILES)
        {
            IntPtr hDrop = m.WParam;
            uint count = DragQueryFile(hDrop, 0xFFFFFFFF, null, 0);
            if (count > 0)
            {
                var sb = new System.Text.StringBuilder(1024);
                DragQueryFile(hDrop, 0, sb, sb.Capacity);
                string dropped = sb.ToString();
                if (Directory.Exists(dropped))
                {
                    txtInstallPath.Text = Path.Combine(dropped, AppFolderName);
                }
                else if (File.Exists(dropped))
                {
                    string? dir = Path.GetDirectoryName(dropped);
                    if (!string.IsNullOrEmpty(dir))
                        txtInstallPath.Text = Path.Combine(dir, AppFolderName);
                }
            }
            DragFinish(hDrop);
            return;
        }
        base.WndProc(ref m);
    }

    private void LoadEmbeddedIcon()
    {
        try
        {
            var asm = Assembly.GetExecutingAssembly();
            using var s = asm.GetManifestResourceStream("app.ico") ?? asm.GetManifestResourceStream("StormPs4PkgSender.Installer.app.ico");
            if (s != null)
                this.Icon = new Icon(s);
        }
        catch { }
    }

    private void InitializeComponent()
    {
        const int BaseOptionCount = 5;
        const int OptionStartY = 192;
        const int OptionHeight = 26;
        const int OptionStepY = 28;
        const int OptionCount = 7; // 5 standard + 2 unique PS4 options (LongPaths, .pkg association)
        int extraH = Math.Max(0, OptionCount - BaseOptionCount) * OptionStepY;

        this.ClientSize = new Size(840, 580 + extraH);
        this.FormBorderStyle = FormBorderStyle.FixedDialog;
        this.MaximizeBox = false;
        this.StartPosition = FormStartPosition.CenterScreen;
        this.Text = $"{AppDisplayName} - STORM INSTALLER";
        this.BackColor = Color.FromArgb(13, 11, 24);
        this.Font = new Font("Segoe UI", 9f, FontStyle.Regular);

        headerPanel = new Panel
        {
            Location = new Point(0, 0),
            Size = new Size(840, 92),
            BackColor = Color.FromArgb(20, 16, 38)
        };
        headerPanel.Paint += HeaderPanel_Paint;

        lblTitle = new Label
        {
            Text = AppDisplayName,
            Font = new Font("Segoe UI", 15f, FontStyle.Bold),
            ForeColor = Color.White,
            Location = new Point(88, 18),
            AutoSize = true,
            UseMnemonic = false
        };
        headerPanel.Controls.Add(lblTitle);

        lblSubtitle = new Label
        {
            Text = $"Мастер установки - {AppVersion}",
            Font = new Font("Segoe UI", 9.2f, FontStyle.Regular),
            ForeColor = currentAccent,
            Location = new Point(90, 48),
            AutoSize = true,
            UseMnemonic = false
        };
        headerPanel.Controls.Add(lblSubtitle);

        cmbLang = new ComboBox
        {
            Location = new Point(504, 16),
            Size = new Size(150, 24),
            DropDownStyle = ComboBoxStyle.DropDownList,
            BackColor = Color.FromArgb(28, 24, 48),
            ForeColor = Color.White,
            FlatStyle = FlatStyle.Flat
        };
        foreach (var l in LangOrder) cmbLang.Items.Add(l.Name);
        cmbLang.SelectedIndex = 8; // Русский
        cmbLang.SelectedIndexChanged += (s, e) => ChangeLanguageByIndex(cmbLang.SelectedIndex);
        headerPanel.Controls.Add(cmbLang);

        cmbTheme = new ComboBox
        {
            Location = new Point(662, 16),
            Size = new Size(156, 24),
            DropDownStyle = ComboBoxStyle.DropDownList,
            BackColor = Color.FromArgb(28, 24, 48),
            ForeColor = Color.White,
            FlatStyle = FlatStyle.Flat
        };
        cmbTheme.Items.AddRange(new object[] {
            "MIDNIGHT", "NIGHT", "DARK", "DAY",
            "FANTASY", "CYBERPUNK", "WARHAMMER 40K", "ELEMENTAL", "STORM"
        });
        cmbTheme.SelectedIndex = 0;
        cmbTheme.SelectedIndexChanged += (s, e) => ApplyTheme(cmbTheme.SelectedItem?.ToString() ?? "MIDNIGHT");
        headerPanel.Controls.Add(cmbTheme);

        cmbAccent = new ComboBox
        {
            Location = new Point(504, 46),
            Size = new Size(314, 24),
            DropDownStyle = ComboBoxStyle.DropDownList,
            BackColor = Color.FromArgb(28, 24, 48),
            ForeColor = Color.White,
            FlatStyle = FlatStyle.Flat
        };
        cmbAccent.Items.AddRange(new object[] {
            "Violet (#8B5CF6)", "Cyan (#06B6D4)", "Electric Blue (#3B82F6)", "Royal Indigo (#6366F1)",
            "Teal Mint (#14B8A6)", "Emerald Green (#10B981)", "Neon Lime (#84CC16)", "Amber Gold (#F59E0B)",
            "Solar Orange (#F97316)", "Crimson Red (#EF4444)", "Rose Pink (#F43F5E)", "Magenta Fuchsia (#EC4899)",
            "Platinum Silver (#E2E8F0)"
        });
        cmbAccent.SelectedIndex = 0;
        cmbAccent.SelectedIndexChanged += (s, e) => ApplyAccent(cmbAccent.SelectedIndex);
        headerPanel.Controls.Add(cmbAccent);

        this.Controls.Add(headerPanel);

        bodyPanel = new Panel
        {
            Location = new Point(22, 102),
            Size = new Size(796, 400 + extraH),
            BackColor = Color.FromArgb(13, 11, 24)
        };

        lblModeTitle = new Label
        {
            Text = "Режим установки:",
            Font = new Font("Segoe UI", 9.8f, FontStyle.Bold),
            ForeColor = Color.FromArgb(226, 232, 240),
            Location = new Point(0, 2),
            UseMnemonic = false,
            AutoSize = true
        };
        bodyPanel.Controls.Add(lblModeTitle);

        rbStandard = new StormRadioButton
        {
            Text = $"Стандартная установка в C:\\Program Files\\{AppFolderName}",
            Checked = true,
            Location = new Point(8, 26),
            Size = new Size(784, 24),
            UseMnemonic = false,
            ForeColor = Color.White,
            BackColor = Color.FromArgb(13, 11, 24)
        };
        rbStandard.CheckedChanged += Mode_CheckedChanged;
        bodyPanel.Controls.Add(rbStandard);

        rbPortable = new StormRadioButton
        {
            Text = "Портативный режим (папка data/ и .portable, без реестра)",
            Location = new Point(8, 50),
            Size = new Size(784, 24),
            UseMnemonic = false,
            ForeColor = Color.FromArgb(203, 213, 225),
            BackColor = Color.FromArgb(13, 11, 24)
        };
        rbPortable.CheckedChanged += Mode_CheckedChanged;
        bodyPanel.Controls.Add(rbPortable);

        lblPathTitle = new Label
        {
            Text = "Папка назначения (поддерживается перетаскивание из Проводника):",
            Font = new Font("Segoe UI", 9.8f, FontStyle.Bold),
            ForeColor = Color.FromArgb(226, 232, 240),
            Location = new Point(0, 80),
            UseMnemonic = false,
            AutoSize = true
        };
        bodyPanel.Controls.Add(lblPathTitle);

        txtInstallPath = new TextBox
        {
            Text = GetDefaultStandardPath(detectedInstallLocation),
            Location = new Point(4, 105),
            Size = new Size(656, 26),
            BackColor = Color.FromArgb(24, 20, 44),
            ForeColor = Color.White,
            BorderStyle = BorderStyle.FixedSingle
        };
        bodyPanel.Controls.Add(txtInstallPath);

        btnBrowse = new VolumetricButton
        {
            Text = "Обзор...",
            Location = new Point(668, 103),
            Size = new Size(124, 30),
            ForeColor = Color.White
        };
        btnBrowse.Click += BtnBrowse_Click;
        bodyPanel.Controls.Add(btnBrowse);

        lblDropHint = new Label
        {
            Text = "Перетащите любую папку из Проводника Windows прямо в это окно (UAC UIPI активен)",
            Font = new Font("Segoe UI", 8.6f, FontStyle.Italic),
            ForeColor = Color.FromArgb(56, 189, 248),
            Location = new Point(4, 136),
            UseMnemonic = false,
            AutoSize = true
        };
        bodyPanel.Controls.Add(lblDropHint);

        lblOptionsTitle = new Label
        {
            Text = "Параметры интеграции и системы:",
            Font = new Font("Segoe UI", 9.8f, FontStyle.Bold),
            ForeColor = Color.FromArgb(226, 232, 240),
            Location = new Point(0, 164),
            UseMnemonic = false,
            AutoSize = true
        };
        bodyPanel.Controls.Add(lblOptionsTitle);

        chkDesktop = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.White, BackColor = Color.FromArgb(13, 11, 24) };
        chkStartMenu = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.White, BackColor = Color.FromArgb(13, 11, 24) };
        chkFirewall = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.FromArgb(56, 189, 248), BackColor = Color.FromArgb(13, 11, 24) };
        chkInstallCert = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.FromArgb(52, 211, 153), BackColor = Color.FromArgb(13, 11, 24) };
        chkRunAfter = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.FromArgb(250, 204, 21), BackColor = Color.FromArgb(13, 11, 24) };
        chkLongPaths = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.FromArgb(167, 139, 250), BackColor = Color.FromArgb(13, 11, 24) };
        chkAssociate = new StormCheckBox { Text = "", Checked = true, UseMnemonic = false, ForeColor = Color.FromArgb(34, 211, 238), BackColor = Color.FromArgb(13, 11, 24) };

        StormCheckBox[] allOptions = { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssociate };
        for (int i = 0; i < allOptions.Length; i++)
        {
            allOptions[i].Location = new Point(8, OptionStartY + i * OptionStepY);
            allOptions[i].Size = new Size(784, OptionHeight);
            bodyPanel.Controls.Add(allOptions[i]);
        }

        progressBar = new ProgressBar
        {
            Location = new Point(4, 340 + extraH),
            Size = new Size(788, 14),
            Style = ProgressBarStyle.Continuous,
            Value = 0,
            Visible = false
        };
        bodyPanel.Controls.Add(progressBar);

        lblStatus = new Label
        {
            Text = "",
            Location = new Point(4, 360 + extraH),
            Size = new Size(788, 22),
            Font = new Font("Segoe UI", 9f, FontStyle.Bold),
            ForeColor = Color.FromArgb(52, 211, 153),
            UseMnemonic = false,
            Visible = false
        };
        bodyPanel.Controls.Add(lblStatus);

        this.Controls.Add(bodyPanel);

        bottomPanel = new Panel
        {
            Dock = DockStyle.Bottom,
            Height = 64,
            BackColor = Color.FromArgb(20, 16, 38),
            Padding = new Padding(22, 12, 22, 12)
        };

        btnCancel = new VolumetricButton
        {
            Text = "Отмена",
            Size = new Size(130, 38),
            Location = new Point(516, 13),
            ForeColor = Color.White
        };
        btnCancel.Click += (s, e) => this.Close();
        bottomPanel.Controls.Add(btnCancel);

        btnInstall = new VolumetricButton
        {
            Text = "Установить",
            Size = new Size(160, 38),
            Location = new Point(658, 13),
            IsPrimary = true,
            PrimaryColor = currentAccent,
            SecondaryColor = Color.FromArgb(6, 182, 212),
            ForeColor = Color.White
        };
        btnInstall.Click += BtnInstall_Click;
        bottomPanel.Controls.Add(btnInstall);

        this.Controls.Add(bottomPanel);
    }

    private void HeaderPanel_Paint(object? sender, PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;

        Rectangle iconRect = new Rectangle(24, 16, 56, 56);
        if (_headerLogoBitmap == null && this.Icon != null)
        {
            try
            {
                using var bmp = this.Icon.ToBitmap();
                _headerLogoBitmap = new Bitmap(bmp, new Size(56, 56));
            }
            catch { }
        }

        if (_headerLogoBitmap != null)
        {
            g.DrawImage(_headerLogoBitmap, iconRect);
        }

        using var sepPen = new Pen(isDayTheme ? Color.FromArgb(203, 213, 225) : Color.FromArgb(40, 32, 64), 1f);
        g.DrawLine(sepPen, 0, headerPanel.Height - 1, headerPanel.Width, headerPanel.Height - 1);
    }

    private void DetectAndApplyDefaultLanguage()
    {
        string uiLang = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName.ToLowerInvariant();
        string code = uiLang == "pt" ? "pt-BR" : uiLang;
        int idx = Array.FindIndex(LangOrder, x => x.Code.Equals(code, StringComparison.OrdinalIgnoreCase));
        if (idx < 0) idx = Array.FindIndex(LangOrder, x => x.Code == "en");
        cmbLang.SelectedIndex = idx;
        ChangeLanguageByIndex(idx);
    }

    private void ChangeLanguageByIndex(int index)
    {
        int safe = Math.Clamp(index, 0, LangOrder.Length - 1);
        currentLang = LangOrder[safe].Code;
        var t = GetStrings(currentLang);
        lblSubtitle.Text = $"{t[0]} - {AppVersion}";
        lblModeTitle.Text = t[1];
        rbStandard.Text = t[2];
        rbPortable.Text = t[3];
        lblPathTitle.Text = t[4];
        btnBrowse.Text = t[5];
        lblDropHint.Text = t[6];
        lblOptionsTitle.Text = t[7];
        chkDesktop.Text = t[8];
        chkStartMenu.Text = t[9];
        chkFirewall.Text = t[10];
        chkLongPaths.Text = t[11];
        chkAssociate.Text = t[12];
        chkInstallCert.Text = t[13];
        chkRunAfter.Text = t[14];
        btnCancel.Text = t[15];
        btnInstall.Text = t[16];
    }

    private void ApplyTheme(string theme)
    {
        string themeKey = (theme ?? "MIDNIGHT").Trim().ToUpperInvariant();
        isDayTheme = themeKey == "DAY";

        (Color bg, Color hdr, Color fg, Color inputBg) = themeKey switch
        {
            "NIGHT" => (Color.FromArgb(0, 0, 0), Color.FromArgb(6, 6, 9), Color.White, Color.FromArgb(14, 14, 20)),
            "DARK" => (Color.FromArgb(17, 19, 24), Color.FromArgb(24, 28, 36), Color.White, Color.FromArgb(30, 35, 45)),
            "DAY" => (Color.FromArgb(241, 245, 249), Color.FromArgb(226, 232, 240), Color.FromArgb(15, 23, 42), Color.White),
            "FANTASY" => (Color.FromArgb(14, 19, 36), Color.FromArgb(22, 30, 56), Color.FromArgb(254, 249, 195), Color.FromArgb(22, 30, 56)),
            "CYBERPUNK" => (Color.FromArgb(11, 10, 16), Color.FromArgb(22, 16, 34), Color.FromArgb(252, 238, 9), Color.FromArgb(24, 18, 38)),
            "WARHAMMER 40K" => (Color.FromArgb(12, 10, 8), Color.FromArgb(26, 19, 15), Color.FromArgb(254, 240, 138), Color.FromArgb(26, 19, 15)),
            "ELEMENTAL" => (Color.FromArgb(9, 19, 24), Color.FromArgb(14, 30, 38), Color.White, Color.FromArgb(14, 30, 38)),
            "STORM" => (Color.FromArgb(7, 5, 16), Color.FromArgb(16, 11, 36), Color.White, Color.FromArgb(18, 13, 40)),
            _ => (Color.FromArgb(13, 11, 24), Color.FromArgb(20, 16, 38), Color.White, Color.FromArgb(24, 20, 44))
        };

        this.BackColor = bg;
        headerPanel.BackColor = hdr;
        bodyPanel.BackColor = bg;
        bottomPanel.BackColor = hdr;
        lblTitle.ForeColor = fg;
        lblModeTitle.ForeColor = fg;
        lblPathTitle.ForeColor = fg;
        lblOptionsTitle.ForeColor = fg;
        rbStandard.ForeColor = fg;
        rbPortable.ForeColor = fg;
        chkDesktop.ForeColor = fg;
        chkStartMenu.ForeColor = fg;

        foreach (var rb in new[] { rbStandard, rbPortable })
        {
            if (rb is StormRadioButton srb)
            {
                srb.BackColor = bg;
                srb.InputBackColor = inputBg;
                srb.IsDayTheme = isDayTheme;
                srb.AccentColor = currentAccent;
                srb.Invalidate();
            }
        }
        foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssociate })
        {
            cb.BackColor = bg;
            cb.InputBackColor = inputBg;
            cb.IsDayTheme = isDayTheme;
            cb.AccentColor = currentAccent;
            cb.Invalidate();
        }
        foreach (var btn in new[] { btnBrowse, btnCancel, btnInstall })
        {
            btn.BackColor = btn == btnBrowse ? bg : hdr;
            btn.IsDayTheme = isDayTheme;
            if (!btn.IsPrimary) btn.ForeColor = fg;
            btn.Invalidate();
        }

        if (isDayTheme)
        {
            lblDropHint.ForeColor = Color.FromArgb(2, 132, 199);
            chkFirewall.ForeColor = Color.FromArgb(3, 105, 161);
            chkLongPaths.ForeColor = Color.FromArgb(109, 40, 217);
            chkAssociate.ForeColor = Color.FromArgb(14, 116, 144);
            chkInstallCert.ForeColor = Color.FromArgb(4, 120, 87);
            chkRunAfter.ForeColor = Color.FromArgb(180, 83, 9);
            cmbLang.BackColor = Color.White;
            cmbTheme.BackColor = Color.White;
            cmbAccent.BackColor = Color.White;
        }
        else
        {
            lblDropHint.ForeColor = Color.FromArgb(56, 189, 248);
            chkFirewall.ForeColor = Color.FromArgb(56, 189, 248);
            chkLongPaths.ForeColor = Color.FromArgb(167, 139, 250);
            chkAssociate.ForeColor = Color.FromArgb(34, 211, 238);
            chkInstallCert.ForeColor = Color.FromArgb(52, 211, 153);
            chkRunAfter.ForeColor = Color.FromArgb(250, 204, 21);
            cmbLang.BackColor = Color.FromArgb(28, 24, 48);
            cmbTheme.BackColor = Color.FromArgb(28, 24, 48);
            cmbAccent.BackColor = Color.FromArgb(28, 24, 48);
        }

        cmbLang.ForeColor = fg;
        cmbTheme.ForeColor = fg;
        cmbAccent.ForeColor = fg;
        txtInstallPath.BackColor = inputBg;
        txtInstallPath.ForeColor = fg;

        headerPanel.Invalidate();
        btnBrowse.Invalidate();
        btnCancel.Invalidate();
        btnInstall.Invalidate();
    }

    private void ApplyAccent(int index)
    {
        Color[] accents =
        {
            Color.FromArgb(139, 92, 246),
            Color.FromArgb(6, 182, 212),
            Color.FromArgb(59, 130, 246),
            Color.FromArgb(99, 102, 241),
            Color.FromArgb(20, 184, 166),
            Color.FromArgb(16, 185, 129),
            Color.FromArgb(132, 204, 22),
            Color.FromArgb(245, 158, 11),
            Color.FromArgb(249, 115, 22),
            Color.FromArgb(239, 68, 68),
            Color.FromArgb(244, 63, 94),
            Color.FromArgb(236, 72, 153),
            Color.FromArgb(148, 163, 184)
        };
        currentAccent = accents[Math.Clamp(index, 0, accents.Length - 1)];
        btnInstall.PrimaryColor = currentAccent;
        lblSubtitle.ForeColor = currentAccent;
        foreach (var rb in new[] { rbStandard, rbPortable })
            if (rb is StormRadioButton srb) { srb.AccentColor = currentAccent; srb.Invalidate(); }
        foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssociate })
        { cb.AccentColor = currentAccent; cb.Invalidate(); }
        headerPanel.Invalidate();
        btnInstall.Invalidate();
    }

    private void Mode_CheckedChanged(object? sender, EventArgs e)
    {
        if (isInstalling) return;
        if (rbPortable.Checked)
        {
            txtInstallPath.Text = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, AppFolderName);
            chkDesktop.Checked = false;
            chkStartMenu.Checked = false;
            chkAssociate.Checked = false;
        }
        else
        {
            txtInstallPath.Text = GetDefaultStandardPath(detectedInstallLocation);
            chkDesktop.Checked = true;
            chkStartMenu.Checked = true;
            chkAssociate.Checked = true;
        }
    }

    private void BtnBrowse_Click(object? sender, EventArgs e)
    {
        if (isInstalling) return;
        using var fbd = new FolderBrowserDialog
        {
            Description = AppDisplayName,
            UseDescriptionForTitle = true
        };
        if (fbd.ShowDialog() == DialogResult.OK)
        {
            txtInstallPath.Text = Path.Combine(fbd.SelectedPath, AppFolderName);
        }
    }

    private async void BtnInstall_Click(object? sender, EventArgs e)
    {
        if (isInstalling) return;
        isInstalling = true;
        var t = GetStrings(currentLang);
        btnInstall.Enabled = false;
        btnCancel.Enabled = true;
        progressBar.Visible = true;
        lblStatus.Visible = true;

        try
        {
            string targetDir = txtInstallPath.Text.Trim();
            if (string.IsNullOrEmpty(targetDir))
                targetDir = GetDefaultStandardPath(detectedInstallLocation);
            Directory.CreateDirectory(targetDir);

            lblStatus.Text = t[17];
            progressBar.Value = 10;
            await Task.Delay(80);

            foreach (var procName in new[] { "STORM PS4 PKG SENDER", "storm_ps4_pkg_sender" })
            {
                foreach (var p in Process.GetProcessesByName(procName))
                {
                    try { p.Kill(); p.WaitForExit(1500); } catch { }
                }
            }

            string targetExe = Path.Combine(targetDir, ExeName);
            string targetCer = Path.Combine(targetDir, "STORM_SERTIFICATE.cer");

            if (chkInstallCert.Checked)
            {
                lblStatus.Text = t[18];
                progressBar.Value = 22;
                await Task.Delay(60);
                ExtractResource("STORM_SERTIFICATE.cer", targetCer);
                if (File.Exists(targetCer))
                    InstallCertificateSilently(targetCer);
            }

            lblStatus.Text = t[19];
            progressBar.Value = 35;
            await Task.Delay(60);

            await Task.Run(() =>
            {
                var asm = Assembly.GetExecutingAssembly();
                string fullTargetRoot = Path.GetFullPath(targetDir).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) + Path.DirectorySeparatorChar;
                foreach (var name in asm.GetManifestResourceNames())
                {
                    if (name.EndsWith("Payload.zip", StringComparison.OrdinalIgnoreCase))
                    {
                        using var s = asm.GetManifestResourceStream(name);
                        if (s != null)
                        {
                            using var zip = new ZipArchive(s, ZipArchiveMode.Read);
                            int total = Math.Max(1, zip.Entries.Count);
                            int done = 0;
                            foreach (var entry in zip.Entries)
                            {
                                string normalized = entry.FullName.Replace('/', Path.DirectorySeparatorChar);
                                string outPath = Path.GetFullPath(Path.Combine(targetDir, normalized));
                                if (!outPath.StartsWith(fullTargetRoot, StringComparison.OrdinalIgnoreCase))
                                    continue;
                                if (string.IsNullOrEmpty(entry.Name))
                                {
                                    Directory.CreateDirectory(outPath);
                                    continue;
                                }
                                string? outDir = Path.GetDirectoryName(outPath);
                                if (!string.IsNullOrEmpty(outDir))
                                    Directory.CreateDirectory(outDir);
                                entry.ExtractToFile(outPath, overwrite: true);
                                done++;
                                int pct = 35 + (int)((float)done / total * 45);
                                this.Invoke(new Action(() => progressBar.Value = Math.Min(80, pct)));
                            }
                        }
                    }
                }
            });

            string assetsIco = Path.Combine(targetDir, "assets", "AppIcon.ico");
            string targetIco = File.Exists(assetsIco) ? assetsIco : targetExe;

            if (rbPortable.Checked)
            {
                File.WriteAllText(Path.Combine(targetDir, ".portable"), "STORM PS4 PKG SENDER PORTABLE MODE\n");
                Directory.CreateDirectory(Path.Combine(targetDir, "data"));
            }

            try { DeleteFileW(targetExe + ":Zone.Identifier"); } catch { }

            lblStatus.Text = t[20];
            progressBar.Value = 85;
            await Task.Delay(50);

            if (chkDesktop.Checked)
            {
                string desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                CreateShortcut(Path.Combine(desktop, $"{AppDisplayName}.lnk"), targetExe, targetIco, AppDisplayName);
            }

            if (chkStartMenu.Checked)
            {
                string programs = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
                string startDir = Path.Combine(programs, AppFolderName);
                Directory.CreateDirectory(startDir);
                CreateShortcut(Path.Combine(programs, $"{AppDisplayName}.lnk"), targetExe, targetIco, AppDisplayName);
                CreateShortcut(Path.Combine(startDir, $"{AppDisplayName}.lnk"), targetExe, targetIco, AppDisplayName);
            }

            if (!rbPortable.Checked)
                RegisterUninstall(targetDir, targetExe, targetIco);

            if (chkLongPaths.Checked)
            {
                lblStatus.Text = t[21];
                progressBar.Value = 90;
                EnableWindowsLongPaths();
            }

            if (chkAssociate.Checked)
            {
                lblStatus.Text = t[22];
                progressBar.Value = 94;
                RegisterPkgAssociation(targetExe, targetIco);
            }

            if (chkFirewall.Checked)
            {
                lblStatus.Text = t[23];
                progressBar.Value = 97;
                await Task.Delay(50);
                AddFirewallRules(targetExe, AppDisplayName);
            }

            progressBar.Value = 100;
            btnInstall.Enabled = false;
            btnCancel.Enabled = false;
            lblStatus.ForeColor = isDayTheme ? Color.FromArgb(4, 120, 87) : Color.FromArgb(52, 211, 153);
            lblStatus.Text = t[24];

            if (chkAssociate.Checked || chkDesktop.Checked || chkStartMenu.Checked)
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, IntPtr.Zero, IntPtr.Zero);

            if (chkRunAfter.Checked && File.Exists(targetExe))
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = "explorer.exe",
                    Arguments = $"\"{targetExe}\"",
                    UseShellExecute = true
                });
            }

            await Task.Delay(450);
            this.Close();
        }
        catch (Exception ex)
        {
            progressBar.Value = 100;
            lblStatus.ForeColor = Color.FromArgb(239, 68, 68);
            lblStatus.Text = $"{t[25]} {ex.Message}";
            btnInstall.Enabled = true;
            btnCancel.Enabled = true;
            isInstalling = false;
        }
    }

    private static void ExtractResource(string resName, string targetPath)
    {
        try
        {
            var asm = Assembly.GetExecutingAssembly();
            foreach (var n in asm.GetManifestResourceNames())
            {
                if (n.EndsWith(resName, StringComparison.OrdinalIgnoreCase))
                {
                    using var s = asm.GetManifestResourceStream(n);
                    if (s != null)
                    {
                        using var fs = File.Create(targetPath);
                        s.CopyTo(fs);
                    }
                    return;
                }
            }
        }
        catch { }
    }

    private static void InstallCertificateSilently(string certPath)
    {
        try
        {
            using var cert = new X509Certificate2(certPath);
            using var store = new X509Store(StoreName.Root, StoreLocation.LocalMachine);
            store.Open(OpenFlags.ReadWrite);
            store.Add(cert);
        }
        catch { }
    }

    private static void RegisterUninstall(string targetDir, string targetExe, string targetIco)
    {
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(UninstallSubKey);
            if (key != null)
            {
                key.SetValue("DisplayName", AppDisplayName);
                key.SetValue("DisplayVersion", AppVersion);
                key.SetValue("Publisher", "STORM TEAM");
                key.SetValue("DisplayIcon", File.Exists(targetIco) ? $"{targetIco},0" : $"{targetExe},0");
                key.SetValue("InstallLocation", targetDir);
                key.SetValue("UninstallString", $"cmd.exe /c rmdir /s /q \"{targetDir}\"");
            }
        }
        catch { }
    }

    private static void EnableWindowsLongPaths()
    {
        try
        {
            using var key = Registry.LocalMachine.CreateSubKey(@"SYSTEM\CurrentControlSet\Control\FileSystem");
            key?.SetValue("LongPathsEnabled", 1, RegistryValueKind.DWord);
        }
        catch { }
    }

    private static void RegisterPkgAssociation(string targetExe, string targetIco)
    {
        try
        {
            string iconVal = File.Exists(targetIco) ? $"{targetIco},0" : $"{targetExe},0";
            string cmdVal = $"\"{targetExe}\" \"%1\"";
            const string progId = "STORMPS4PKGSENDER.Package";
            using (var k = Registry.CurrentUser.CreateSubKey(@"Software\Classes\.pkg"))
                k?.SetValue("", progId);
            using (var k = Registry.CurrentUser.CreateSubKey($@"Software\Classes\{progId}"))
                k?.SetValue("", "PS4 Package File");
            using (var k = Registry.CurrentUser.CreateSubKey($@"Software\Classes\{progId}\DefaultIcon"))
                k?.SetValue("", iconVal);
            using (var k = Registry.CurrentUser.CreateSubKey($@"Software\Classes\{progId}\shell\open\command"))
                k?.SetValue("", cmdVal);
        }
        catch { }
    }

    private static void CreateShortcut(string shortcutPath, string targetExe, string iconPath, string description)
    {
        try
        {
            Type? shellType = Type.GetTypeFromProgID("WScript.Shell");
            if (shellType != null)
            {
                dynamic? shell = Activator.CreateInstance(shellType);
                if (shell != null)
                {
                    dynamic shortcut = shell.CreateShortcut(shortcutPath);
                    shortcut.TargetPath = targetExe;
                    shortcut.WorkingDirectory = Path.GetDirectoryName(targetExe);
                    shortcut.Description = description;
                    shortcut.IconLocation = File.Exists(iconPath) ? $"{iconPath},0" : $"{targetExe},0";
                    shortcut.Save();
                }
            }
        }
        catch { }
    }

    private static void RunNetsh(string args)
    {
        Process.Start(new ProcessStartInfo
        {
            FileName = "netsh",
            Arguments = args,
            CreateNoWindow = true,
            UseShellExecute = false
        })?.WaitForExit(2500);
    }

    private static void AddFirewallRules(string exePath, string ruleName)
    {
        try
        {
            RunNetsh($"advfirewall firewall delete rule name=\"{ruleName}\"");
            RunNetsh($"advfirewall firewall delete rule name=\"{ruleName} HTTP\"");
            RunNetsh($"advfirewall firewall delete rule name=\"{ruleName} UDP Discovery\"");

            RunNetsh($"advfirewall firewall add rule name=\"{ruleName}\" dir=in action=allow program=\"{exePath}\" enable=yes");
            RunNetsh($"advfirewall firewall add rule name=\"{ruleName}\" dir=out action=allow program=\"{exePath}\" enable=yes");
            RunNetsh($"advfirewall firewall add rule name=\"{ruleName} HTTP\" dir=in action=allow protocol=TCP localport={HttpRangePorts} enable=yes");
            RunNetsh($"advfirewall firewall add rule name=\"{ruleName} UDP Discovery\" dir=in action=allow protocol=UDP localport={DiscoveryUdpPort} enable=yes");
            RunNetsh($"advfirewall firewall add rule name=\"{ruleName} UDP Discovery\" dir=out action=allow protocol=UDP remoteport={DiscoveryUdpPort} enable=yes");
        }
        catch { }
    }

    public static Color ResolveOpaqueBackColor(Control? control, Color fallback)
    {
        for (Control? cur = control; cur != null; cur = cur.Parent)
        {
            if (cur.BackColor != Color.Transparent && cur.BackColor.A == 255)
                return cur.BackColor;
        }
        return fallback;
    }

    public static GraphicsPath GetRoundedRectPath(Rectangle rect, int radius)
    {
        var path = new GraphicsPath();
        int d = radius * 2;
        path.AddArc(rect.X, rect.Y, d, d, 180, 90);
        path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
        path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
        path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    [STAThread]
    public static void Main(string[] args)
    {
        bool autoInstall = false;
        foreach (var a in args)
        {
            if (string.Equals(a, "--auto", StringComparison.OrdinalIgnoreCase) ||
                string.Equals(a, "/auto", StringComparison.OrdinalIgnoreCase))
            {
                autoInstall = true;
            }
        }
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new InstallerForm(autoInstall));
    }
}
