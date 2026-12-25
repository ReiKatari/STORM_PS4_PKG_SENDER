// STORM PS4 PKG SENDER - STORM AURORA FLUID Frontend Controller (2.1.0)
(function () {
  const qs = new URLSearchParams(location.search);
  const TOKEN = qs.get("token") || "";
  let state = {
    version: "2.1.0",
    platform: "windows",
    httpServerPort: 8899,
    isPortable: false,
    settings: {
      language: "ru", theme: "midnight", accent: "#8B5CF6", font: "Inter",
      uiScale: 100, myFirmware: "9.00", manualPort: 0, manualFtpPort: 2121,
      manualPayloadPort: 9090, overwriteInstalled: false, hidePinned: false,
      concurrentInstalls: 1, sidebarCollapsed: false, autoBackportSmall: true,
      autoBackportMaxMb: 25, groupByGame: true, tourCompleted: true,
      hiddenColumns: [], myBackportFirmwares: ["5.05", "6.72", "9.00", "11.00"],
      updateMirror: "github", skippedVersion: "", consoles: [],
    },
    queue: [], pipelineJobs: [], installedApps: [], firmwares: [], logs: [], pshomeLoggedIn: false,
  };
  let activePage = "sender";
  let activeConsoleTab = "apps";
  let activeSettingsTab = "appearance";
  let activePortal = "dlpsgame";
  let portalPage = 1;
  let savesCache = [];
  let goldhenCache = [];
  let goldhenFilterMyFw = false;
  let telemetry = { ramMb: 0, cpuThreads: 0, isPortable: false, httpServerPort: 0 };
  let speedHistory = new Array(32).fill(0);
  let queueSearch = "";
  let sortField = "default";
  let sortAsc = true;
  let groupByGame = true;
  let collapsedGroups = new Set();
  let autoTourPrompted = false;
  let localCurrentPath = "";
  let localEntriesCache = [];
  let remoteCurrentPath = "/user/home/";
  let modalDownOnBackdrop = false;

  const THEMES = [
    ["midnight", "MIDNIGHT", "#141026"], ["night", "NIGHT (OLED)", "#000000"], ["dark", "DARK", "#191c22"],
    ["day", "DAY", "#f4f6fb"], ["fantasy", "FANTASY", "#19142e"], ["cyberpunk", "CYBERPUNK", "#151026"],
    ["warhammer", "WARHAMMER 40K", "#191410"], ["elemental", "ELEMENTAL", "#102028"], ["storm", "STORM", "#0e1734"],
  ];
  const ACCENTS = [
    "#8B5CF6", "#06B6D4", "#3B82F6", "#6366F1", "#14B8A6", "#10B981", "#84CC16",
    "#F59E0B", "#F97316", "#EF4444", "#F43F5E", "#EC4899", "#E2E8F0",
  ];
  const FONTS = [
    "Inter", "Plus Jakarta Sans", "Geist Sans", "Manrope", "Outfit",
    "Montserrat", "Rubik", "Orbitron", "JetBrains Mono", "Fira Code",
  ];
  const QUEUE_COLS = [
    { key: "cover", i18n: "col_cover", w: "58px" },
    { key: "title", i18n: "col_title", sort: "title" },
    { key: "tid", i18n: "col_tid", w: "108px" },
    { key: "ver", i18n: "col_ver", w: "92px" },
    { key: "cat", i18n: "col_cat", sort: "type", w: "94px" },
    { key: "fw", i18n: "col_fw", sort: "fw", w: "68px" },
    { key: "size", i18n: "col_size", sort: "size", w: "86px" },
    { key: "status", i18n: "col_status", sort: "status", w: "118px" },
    { key: "actions", i18n: "col_actions", w: "178px" },
  ];

  const SVG = {
    play: '<svg viewBox="0 0 24 24"><polygon points="6 4 20 12 6 20 6 4" fill="currentColor" stroke="none"/></svg>',
    pause: '<svg viewBox="0 0 24 24"><rect x="6" y="4" width="4" height="16" fill="currentColor" stroke="none"/><rect x="14" y="4" width="4" height="16" fill="currentColor" stroke="none"/></svg>',
    stop: '<svg viewBox="0 0 24 24"><rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor" stroke="none"/></svg>',
    info: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><line x1="12" y1="11" x2="12" y2="16"/><circle cx="12" cy="7.5" r="0.8" fill="currentColor"/></svg>',
    edit: '<svg viewBox="0 0 24 24"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/></svg>',
    more: '<svg viewBox="0 0 24 24"><circle cx="5" cy="12" r="1.6" fill="currentColor"/><circle cx="12" cy="12" r="1.6" fill="currentColor"/><circle cx="19" cy="12" r="1.6" fill="currentColor"/></svg>',
    x: '<svg viewBox="0 0 24 24"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>',
    chev: '<svg viewBox="0 0 24 24" style="width:12px;height:12px"><polyline points="9 18 15 12 9 6" fill="none" stroke="currentColor" stroke-width="2.5"/></svg>',
    dl: '<svg viewBox="0 0 24 24"><path d="M12 3v12"/><path d="M7 10l5 5 5-5"/><path d="M5 21h14"/></svg>',
  };

  // Unique colored gradient icons per nav item (zero duplicates, Law 4)
  const NAV = [
    { id: "sender", key: "nav_sender", bg: "linear-gradient(135deg,#8b5cf6,#06b6d4)", svg: '<path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/>' },
    { id: "rutracker", key: "nav_rutracker", bg: "linear-gradient(135deg,#3b82f6,#1d4ed8)", svg: '<circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>' },
    { id: "portals", key: "nav_portals", bg: "linear-gradient(135deg,#ec4899,#8b5cf6)", svg: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18"/>' },
    { id: "downloads", key: "nav_downloads", bg: "linear-gradient(135deg,#10b981,#06b6d4)", svg: '<path d="M12 3v12"/><path d="M7 10l5 5 5-5"/><path d="M5 21h14"/>' },
    { id: "saves", key: "nav_saves", bg: "linear-gradient(135deg,#f59e0b,#f97316)", svg: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/>' },
    { id: "console", key: "nav_console", bg: "linear-gradient(135deg,#6366f1,#eab308)", svg: '<rect x="2" y="6" width="20" height="12" rx="3"/><line x1="6" y1="12" x2="10" y2="12"/><line x1="8" y1="10" x2="8" y2="14"/><circle cx="16" cy="11" r="1"/><circle cx="18" cy="13" r="1"/>' },
    { id: "ftp", key: "nav_ftp", bg: "linear-gradient(135deg,#14b8a6,#0ea5e9)", svg: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>' },
    { id: "backport", key: "nav_backport", bg: "linear-gradient(135deg,#ef4444,#f97316)", svg: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>' },
    { id: "settings", key: "nav_settings", bg: "linear-gradient(135deg,#64748b,#334155)", svg: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06-2 2-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21h-2.8v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06-2-2 .06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3v-2.8h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06 2-2 .06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3h2.8v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06 2 2-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21v2.8h-.09a1.65 1.65 0 0 0-1.51 1z"/>' },
  ];

  const lang = () => state.settings.language || "ru";
  const t = k => window.StormI18n.t(lang(), k);
  const esc = s => String(s == null ? "" : s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const fmtBytes = b => {
    const n = Number(b || 0);
    if (n >= 1073741824) return (n / 1073741824).toFixed(2) + " " + t("unit_gb");
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " " + t("unit_mb");
    if (n >= 1024) return (n / 1024).toFixed(0) + " " + t("unit_kb");
    return n + " " + t("unit_b");
  };
  const activeCon = () => (state.settings.consoles || []).find(c => c.id === state.settings.activeConsoleId) || (state.settings.consoles || [])[0] || null;
  const colHidden = k => (state.settings.hiddenColumns || []).includes(k);
  const catLabel = c => t(`cat_${c || "GAME"}`);
  const stLabel = s => t(`st_${s || "IDLE"}`);
  const stageLabel = s => t(`stage_${s || "queued"}`);
  const portLabel = (m, mp) => {
    const p = Number(mp || 0);
    if (m === "manual" && p > 0) return `${p} (${t("port_manual")})`;
    if (p > 0) return `${p} (${t("port_manual")})`;
    if (!m || m === "auto") return t("port_auto");
    return m.toUpperCase();
  };
  const proxyCover = (site, url) => {
    if (!url) return "/assets/icon_128.png";
    if (url.startsWith("/") || url.startsWith("data:")) return url;
    return `/api/img-proxy?site=${encodeURIComponent(site || "")}&url=${encodeURIComponent(url)}`;
  };
  const fwNum = s => {
    const m = String(s || "0").match(/(\d+)\.(\d+)/);
    return m ? Number(m[1]) * 100 + Number(m[2].padEnd(2, "0").slice(0, 2)) : 0;
  };
  const updateRangePct = el => {
    if (!el) return;
    const min = Number(el.min || 0), max = Number(el.max || 100), val = Number(el.value || 0);
    const pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
    el.style.setProperty("--range-pct", `${pct.toFixed(1)}%`);
  };

  async function ipc(cmd, payload = {}) {
    const r = await fetch(`/api/cmd${TOKEN ? "?token=" + encodeURIComponent(TOKEN) : ""}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Storm-Token": TOKEN },
      body: JSON.stringify({ cmd, payload }),
    });
    return r.json();
  }

  function toast(kind, text) {
    const el = document.createElement("div");
    el.className = `toast ${kind || ""}`;
    el.textContent = text;
    document.getElementById("toastWrap").appendChild(el);
    setTimeout(() => el.remove(), 4200);
  }

  function openModal(title, bodyHtml, buttons = [], extraClass = "") {
    const card = document.getElementById("modalCard");
    card.className = `modal-card ${extraClass}`.trim();
    document.getElementById("modalTitle").textContent = title;
    document.getElementById("modalBody").innerHTML = bodyHtml;
    const foot = document.getElementById("modalFoot");
    foot.innerHTML = "";
    buttons.forEach(b => {
      const btn = document.createElement("button");
      btn.className = `btn ${b.cls || ""}`;
      btn.textContent = b.label;
      btn.onclick = b.onClick || closeModal;
      foot.appendChild(btn);
    });
    if (!buttons.length) {
      const closeBtn = document.createElement("button");
      closeBtn.className = "btn";
      closeBtn.textContent = t("close");
      closeBtn.onclick = closeModal;
      foot.appendChild(closeBtn);
    }
    document.getElementById("modalBackdrop").classList.remove("hidden");
  }

  function closeModal() { document.getElementById("modalBackdrop").classList.add("hidden"); }

  // Safe click-outside guard (prevents closing while dragging text selection)
  const backdrop = document.getElementById("modalBackdrop");
  backdrop.addEventListener("pointerdown", e => { modalDownOnBackdrop = (e.target === backdrop); });
  backdrop.addEventListener("click", e => {
    if (e.target === backdrop && modalDownOnBackdrop) closeModal();
    modalDownOnBackdrop = false;
  });

  function showExitConfirm() {
    openModal("STORM PS4 PKG SENDER", `<div style="text-align:center;font-size:13.4px">${esc(t("exit_confirm"))}</div>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("exit_btn"), cls: "danger", onClick: () => ipc("force_quit") },
    ]);
  }

  // Layered Back handler (Android Back / Escape, Law 56)
  window.__stormBack = function () {
    if (window.StormTour && window.StormTour.isActive()) { window.StormTour.stop(); return true; }
    if (!backdrop.classList.contains("hidden")) { closeModal(); return true; }
    if (document.querySelector(".s-dd-menu:not(.hidden)")) {
      document.querySelectorAll(".s-dd-menu").forEach(m => m.classList.add("hidden"));
      return true;
    }
    if (activePage !== "sender") { switchPage("sender"); return true; }
    showExitConfirm();
    return true;
  };
  document.addEventListener("keydown", e => {
    if (e.key === "Escape") {
      if (window.StormTour && window.StormTour.isActive()) window.StormTour.stop();
      else if (!backdrop.classList.contains("hidden")) closeModal();
      else if (document.querySelector(".s-dd-menu:not(.hidden)")) {
        document.querySelectorAll(".s-dd-menu").forEach(m => m.classList.add("hidden"));
      }
    }
  });

  function renderDropdown(mountId, options, currentVal, onChange) {
    const wrap = document.getElementById(mountId);
    if (!wrap) return;
    const cur = options.find(o => o.value === currentVal) || options[0] || { value: "", label: "-" };
    wrap.innerHTML = `<div class="s-dd"><button type="button" class="s-dd-btn"><span>${esc(cur.label)}</span><span>▾</span></button><div class="s-dd-menu hidden"></div></div>`;
    const btn = wrap.querySelector(".s-dd-btn");
    const menu = wrap.querySelector(".s-dd-menu");
    options.forEach(opt => {
      const d = document.createElement("div");
      d.className = `s-dd-opt ${opt.value === currentVal ? "sel" : ""}`;
      d.textContent = opt.label;
      d.onclick = e => {
        e.stopPropagation();
        menu.classList.add("hidden");
        onChange(opt.value);
      };
      menu.appendChild(d);
    });
    btn.onclick = e => {
      e.stopPropagation();
      document.querySelectorAll(".s-dd-menu").forEach(m => { if (m !== menu) m.classList.add("hidden"); });
      menu.classList.toggle("hidden");
    };
  }
  document.addEventListener("click", () => document.querySelectorAll(".s-dd-menu").forEach(m => m.classList.add("hidden")));

  function hexToRgb(hex) {
    const h = String(hex || "#8B5CF6").replace("#", "");
    const n = parseInt(h.length === 3 ? h.split("").map(x => x + x).join("") : h, 16);
    return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
  }

  function applyThemeSettings() {
    const s = state.settings;
    document.body.className = `theme-${s.theme || "midnight"}${s.sidebarCollapsed ? " sidebar-collapsed" : ""}`;
    document.documentElement.style.setProperty("--accent", s.accent || "#8B5CF6");
    document.documentElement.style.setProperty("--accent-rgb", hexToRgb(s.accent || "#8B5CF6"));
    document.documentElement.style.setProperty("--font-family", `'${s.font || "Inter"}', 'Segoe UI', system-ui, sans-serif`);
    document.documentElement.style.setProperty("--ui-scale", String((s.uiScale || 100) / 100));
    document.documentElement.lang = lang();
    document.documentElement.dir = window.StormI18n.isRtl(lang()) ? "rtl" : "ltr";
    document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll("[data-i18n-ph]").forEach(el => { el.placeholder = t(el.dataset.i18nPh); });
    document.querySelectorAll("[data-i18n-title]").forEach(el => { el.title = t(el.dataset.i18nTitle); });
    document.getElementById("tbVersion").textContent = state.version || "";
    document.getElementById("btnToggleGroup").classList.toggle("active-toggle", groupByGame);
    document.getElementById("btnSortDir").textContent = sortAsc ? "▲" : "▼";
    renderSidebar();
    renderFooter();
  }

  // Upgraded Sidebar with Hamburger support + Rich Console Status Card (Law 58)
  function renderSidebar() {
    const nav = document.getElementById("sidebar");
    nav.innerHTML = "";
    NAV.forEach(item => {
      const btn = document.createElement("button");
      btn.className = `nav-item ${activePage === item.id ? "active" : ""}`;
      btn.innerHTML = `<span class="nav-ico" style="background:${item.bg}"><svg viewBox="0 0 24 24">${item.svg}</svg></span><span>${esc(t(item.key))}</span>`;
      btn.onclick = () => switchPage(item.id);
      nav.appendChild(btn);
    });
    const sp = document.createElement("div");
    sp.className = "nav-spacer";
    nav.appendChild(sp);

    const con = activeCon();
    const mp = Number(state.settings.manualPort || (con && con.customPort) || 0);
    const activePortStr = con
      ? (mp > 0 ? `${mp} (${t("port_manual")})` : (con.stormActive ? "12813 (STORM)" : con.pkgflowActive ? "12801 (Flow)" : con.rpiActive ? "12800 (RPI)" : t("port_auto")))
      : "-";
    const freeStr = con && con.storageTotalGb > 0
      ? `${con.storageFreeGb} / ${con.storageTotalGb} ${t("unit_gb")}`
      : "-";

    const footer = document.createElement("div");
    footer.className = "sidebar-footer";
    footer.innerHTML = `
      <div class="sidebar-status-card">
        <div class="ssc-head">
          <div class="ssc-head-left">
            <span class="dot ${con ? "ok" : ""}"></span>
            <span>${esc(con ? (con.model || "PlayStation 4") : t("status_offline"))}</span>
          </div>
          ${con && con.hen ? `<span class="badge xs amber">${esc(con.hen)}</span>` : ""}
        </div>
        <div class="sidebar-status-row"><span>${esc(t("ssc_ip"))}</span><b class="mono tabular">${esc(con ? con.ip : "-")}</b></div>
        <div class="sidebar-status-row"><span>${esc(t("ssc_port"))}</span><b class="mono tabular">${esc(activePortStr)}</b></div>
        <div class="sidebar-status-row"><span>${esc(t("ssc_fw"))}</span><b class="mono tabular">${esc((con && con.firmware) || state.settings.myFirmware || "-")}</b></div>
        ${con && con.storageTotalGb > 0 ? `<div class="sidebar-status-row"><span>${esc(t("ssc_free"))}</span><b class="mono tabular">${esc(freeStr)}</b></div>` : ""}
        <div class="ssc-ports">
          <span class="svc-pill ${con && con.stormActive ? "on" : ""}">12813</span>
          <span class="svc-pill ${con && con.pkgflowActive ? "on" : ""}">12801</span>
          <span class="svc-pill ${con && con.rpiActive ? "on" : ""}">12800</span>
          <span class="svc-pill ${con && con.ftpActive ? "on" : ""}">FTP</span>
          <span class="svc-pill ${con && con.payloadActive ? "on" : ""}">9090</span>
        </div>
        <div class="ssc-actions">
          <button class="btn xs primary" id="sscFind">${esc(t("discover_ps4"))}</button>
          <button class="btn xs" id="sscEdit">${esc(t("configure_ps4"))}</button>
        </div>
      </div>
    `;
    nav.appendChild(footer);
    footer.querySelector("#sscFind").onclick = () => { switchPage("console"); switchConsoleTab("apps"); discoverPs4(); };
    footer.querySelector("#sscEdit").onclick = openConsoleEditModal;
  }

  function openConsoleEditModal() {
    const con = activeCon() || { ip: "", customPort: 0, ftpPort: 2121, payloadPort: 9090, firmware: state.settings.myFirmware || "9.00", model: "PS4 Pro" };
    openModal(t("configure_ps4"), `
      <div class="settings-grid">
        <div class="set-field"><span class="set-label">${esc(t("ssc_ip"))}</span><input class="input" id="ceIp" value="${esc(con.ip)}" placeholder="192.168.1.50"/></div>
        <div class="set-field"><span class="set-label">${esc(t("manual_port_lbl"))}</span><input class="input" type="number" min="0" max="65535" id="cePort" value="${esc(state.settings.manualPort || con.customPort || 0)}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("ftp_port_lbl"))}</span><input class="input" type="number" min="1" max="65535" id="ceFtp" value="${esc(con.ftpPort || 2121)}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("payload_port_lbl"))}</span><input class="input" type="number" min="1" max="65535" id="cePayload" value="${esc(con.payloadPort || 9090)}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("ssc_fw"))}</span><input class="input" id="ceFw" value="${esc(con.firmware || state.settings.myFirmware || "9.00")}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("ps4_model_lbl"))}</span><input class="input" id="ceModel" value="${esc(con.model || "PS4")}"/></div>
      </div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("save"), cls: "primary", onClick: async () => {
        const ip = document.getElementById("ceIp").value.trim();
        const customPort = Number(document.getElementById("cePort").value || 0);
        const ftpPort = Number(document.getElementById("ceFtp").value || 2121);
        const payloadPort = Number(document.getElementById("cePayload").value || 9090);
        const firmware = document.getElementById("ceFw").value.trim();
        const model = document.getElementById("ceModel").value.trim();
        const r = await ipc("update_console_profile", { ip, customPort, ftpPort, payloadPort, firmware, model });
        if (r.ok) { toast("ok", t("msg_saved")); closeModal(); }
        else toast("err", r.error);
      } },
    ]);
  }

  // Unified 3-Zone Footer (Law 58)
  function renderFooter() {
    const httpPort = state.httpServerPort || telemetry.httpServerPort || 0;
    document.getElementById("sbDot").className = `dot ${httpPort > 0 ? "ok" : ""}`;
    document.getElementById("sbBrand").textContent = `STORM PS4 PKG SENDER ${state.version || ""}`.trim();
    document.getElementById("sbEngine").textContent = `${t("ft_http")}: ${httpPort > 0 ? httpPort : "-"}`;

    const q = state.queue || [];
    const totalSz = q.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const instCnt = q.filter(i => ["installed", "same_version", "older_patch", "newer_patch"].includes(i.installedStatus)).length;
    const updCnt = q.filter(i => i.latestPatchVer && fwNum(i.latestPatchVer) > fwNum(i.version)).length;
    const bpCnt = q.filter(i => i.backportHint === "needs_backport" || i.backportHint === "auto_backport").length;
    document.getElementById("sbCenter").textContent = `${q.length} PKG · ${fmtBytes(totalSz)} · ${instCnt} ${t("ft_installed_short")} · ${window.StormI18n.pluralPatches(lang(), updCnt)} · ${window.StormI18n.pluralBackports(lang(), bpCnt)}`;

    const modeLbl = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
    const ram = telemetry.ramMb ? `${t("ft_ram")}: ${telemetry.ramMb} ${t("unit_mb")}` : "";
    const thr = telemetry.cpuThreads ? `${telemetry.cpuThreads} ${t("ft_threads")}` : "";
    document.getElementById("sbRight").textContent = [ram, thr, modeLbl].filter(Boolean).join(" | ");
  }

  function switchPage(pageId) {
    activePage = pageId;
    document.querySelectorAll(".page").forEach(p => p.classList.remove("active"));
    const target = document.getElementById(`page-${pageId}`);
    if (target) target.classList.add("active");
    renderSidebar();
    if (pageId === "portals") loadPortal();
    if (pageId === "ftp" && !localEntriesCache.length) initDualFtp();
    if (pageId === "console" && activeConsoleTab === "goldhen" && !goldhenCache.length) loadGoldhenReleases();
  }

  function switchConsoleTab(tab) {
    activeConsoleTab = tab;
    document.querySelectorAll("#consoleSubTabs .sub-tab").forEach(b => b.classList.toggle("active", b.dataset.ctab === tab));
    document.getElementById("ctab-apps").classList.toggle("hidden", tab !== "apps");
    document.getElementById("ctab-goldhen").classList.toggle("hidden", tab !== "goldhen");
    if (tab === "goldhen" && !goldhenCache.length) loadGoldhenReleases();
  }

  function switchSettingsTab(tab) {
    activeSettingsTab = tab;
    document.querySelectorAll("#settingsSubTabs .sub-tab").forEach(b => b.classList.toggle("active", b.dataset.stab === tab));
    document.querySelectorAll(".stab-pane").forEach(p => p.classList.toggle("hidden", p.id !== `stab-${tab}`));
    if (tab === "about") renderAboutTab();
  }

  function sortItems(items) {
    const catRank = c => ({ GAME: 0, UPDATE: 1, DLC: 2, THEME: 3 }[c] ?? 4);
    const stRank = s => ({ INSTALLING: 0, BACKPORTING: 1, QUEUED: 2, PAUSED: 3, IDLE: 4, UNCONFIRMED: 5, ALREADY_INSTALLED: 6, INSTALLED: 7, CANCELLED: 8, ERROR: 9 }[s] ?? 10);
    const dir = sortAsc ? 1 : -1;
    return items.slice().sort((a, b) => {
      if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
      if (sortField === "title") return dir * (a.alias || a.title || "").localeCompare(b.alias || b.title || "");
      if (sortField === "size") return dir * ((a.sizeBytes || 0) - (b.sizeBytes || 0));
      if (sortField === "type") return dir * (catRank(a.category) - catRank(b.category));
      if (sortField === "fw") return dir * (fwNum(a.minFw) - fwNum(b.minFw));
      if (sortField === "status") return dir * (stRank(a.status) - stRank(b.status));
      return (catRank(a.category) - catRank(b.category)) || (a.alias || a.title || "").localeCompare(b.alias || b.title || "");
    });
  }

  function renderQueueHeader() {
    const thead = document.getElementById("queueThead");
    let h = `<tr><th style="width:34px"><input type="checkbox" id="chkQueueAll"/></th>`;
    QUEUE_COLS.forEach(c => {
      if (colHidden(c.key)) return;
      const cls = c.sort ? ` class="sortable"` : "";
      const ds = c.sort ? ` data-sort="${c.sort}"` : "";
      const st = c.w ? ` style="width:${c.w}"` : "";
      const arrow = c.sort && sortField === c.sort ? (sortAsc ? " ▲" : " ▼") : "";
      h += `<th${cls}${ds}${st}>${esc(t(c.i18n))}${arrow}</th>`;
    });
    h += `</tr>`;
    thead.innerHTML = h;
    const chkAll = document.getElementById("chkQueueAll");
    if (chkAll) chkAll.onchange = e => document.querySelectorAll(".q-chk").forEach(c => c.checked = e.target.checked);
    thead.querySelectorAll("th.sortable").forEach(th => th.onclick = () => {
      const f = th.dataset.sort;
      if (sortField === f) sortAsc = !sortAsc;
      else { sortField = f; sortAsc = true; }
      renderQueue();
    });
  }

  function advisoryBadgesHtml(it) {
    const out = [];
    // Languages pills (show up to 4 + counter)
    const langs = Array.isArray(it.languages) ? it.languages : [];
    langs.slice(0, 4).forEach(l => {
      out.push(`<span class="lang-pill ${l === "RU" ? "rus" : ""}">${esc(l === "RU" ? "RUS" : l)}</span>`);
    });
    if (langs.length > 4) {
      out.push(`<span class="lang-pill" title="${esc(langs.join(", "))}">+${langs.length - 4}</span>`);
    }
    if (it.vrSupport) out.push(`<span class="lang-pill vr">VR</span>`);
    // Installed status
    if (it.installedStatus === "same_version") out.push(`<span class="badge xs ok" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_same"))}</span>`);
    else if (it.installedStatus === "installed") out.push(`<span class="badge xs ok" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_installed"))}</span>`);
    else if (it.installedStatus === "newer_patch") out.push(`<span class="badge xs cyan" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_newer"))}</span>`);
    else if (it.installedStatus === "older_patch") out.push(`<span class="badge xs amber" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_older"))}</span>`);
    else if (it.installedStatus === "missing_base") out.push(`<span class="badge xs err">${esc(t("adv_no_base"))}</span>`);
    // Backport hint
    if (it.backportHint === "auto_backport") out.push(`<span class="badge xs cyan">${esc(t("adv_bp_auto"))}</span>`);
    else if (it.backportHint === "needs_backport") out.push(`<span class="badge xs amber">${esc(t("adv_bp_need"))}</span>`);
    else if (it.backportHint === "backported") out.push(`<span class="badge xs ok">${esc(t("adv_bp_ready"))}</span>`);
    else if (it.backportHint === "compatible") out.push(`<span class="badge xs ok">${esc(t("adv_bp_ok"))}</span>`);
    // Official Sony patch hint
    if (it.latestPatchVer) {
      if (fwNum(it.latestPatchVer) > fwNum(it.version)) {
        out.push(`<span class="badge xs amber" title="${esc(t("adv_patch_avail"))}: ${esc(it.latestPatchVer)} (${esc(t("fw_short"))} ${esc(it.latestPatchFw || "-")})">${esc(t("adv_patch_avail"))} ${esc(it.latestPatchVer)}</span>`);
      } else {
        out.push(`<span class="badge xs ok">${esc(t("adv_patch_latest"))}</span>`);
      }
    }
    return out.length ? `<div class="meta-strip">${out.join("")}</div>` : "";
  }

  function statusCellHtml(it) {
    const cls = (it.status === "INSTALLED" || it.status === "ALREADY_INSTALLED") ? "ok"
      : (it.status === "ERROR" || it.status === "CANCELLED") ? "err"
      : (it.status === "INSTALLING" || it.status === "BACKPORTING") ? "cyan"
      : (it.status === "PAUSED" || it.status === "UNCONFIRMED") ? "amber" : "";
    let extra = "";
    if (it.status === "INSTALLING" || it.status === "BACKPORTING") {
      const pct = Math.min(100, Number(it.progress || 0));
      extra = `<div class="prog-track"><div class="prog-fill" style="width:${pct}%"></div></div><div class="muted mono" style="font-size:9.8px;margin-top:2px">${pct.toFixed(0)}%${it.speedMbps > 0 ? ` · ${it.speedMbps.toFixed(1)} ${t("unit_mbs")}` : ""}</div>`;
    }
    return `<span class="badge ${cls}" title="${esc(it.message || "")}">${esc(stLabel(it.status))}</span>${extra}`;
  }

  function catBadge(cat) {
    const cls = cat === "GAME" ? "" : cat === "UPDATE" ? "cyan" : cat === "DLC" ? "amber" : "";
    return `<span class="badge ${cls}">${esc(catLabel(cat))}</span>`;
  }

  function renderFileRow(it, isChild = false) {
    const pinMark = it.pinned ? `<span class="badge xs amber">PIN</span> ` : "";
    let row = `<tr class="${isChild ? "child-row" : ""}">`;
    row += `<td class="c-center"><input type="checkbox" class="q-chk" data-id="${esc(it.id)}"/></td>`;
    if (!colHidden("cover")) {
      row += `<td class="c-center"><img class="pkg-icon ${isChild ? "sm" : ""}" src="/api/pkg-icon/${esc(it.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>`;
    }
    if (!colHidden("title")) {
      row += `<td class="${isChild ? "child-indent" : ""}">
        <div style="font-weight:700">${pinMark}${esc(it.alias || it.title)}</div>
        <div class="muted mono" style="font-size:10px">${esc(it.fileName)}</div>
        ${advisoryBadgesHtml(it)}
      </td>`;
    }
    if (!colHidden("tid")) {
      row += `<td class="c-center mono nowrap">
        <div><b>${esc(it.titleId)}</b></div>
        <div class="meta-strip" style="justify-content:center">
          <span class="lang-pill">${esc(it.region || "-")}</span>
          <span class="lang-pill ${it.isFpkg ? "fpkg" : ""}">${it.isFpkg ? "FPKG" : "RETAIL"}</span>
        </div>
      </td>`;
    }
    if (!colHidden("ver")) {
      row += `<td class="c-center mono nowrap">
        <div><b>${esc(it.appVer || it.version || "-")}</b></div>
        ${it.installedVer ? `<div class="muted" style="font-size:9.8px">PS4: ${esc(it.installedVer)}</div>` : ""}
        ${it.latestPatchVer ? `<div style="font-size:9.8px;color:var(--cyan)">Sony: ${esc(it.latestPatchVer)}</div>` : ""}
      </td>`;
    }
    if (!colHidden("cat")) row += `<td class="c-center">${catBadge(it.category)}</td>`;
    if (!colHidden("fw")) {
      row += `<td class="c-center mono nowrap">
        <div><b>${esc(it.minFw || "-")}</b></div>
        ${it.sdkVer && it.sdkVer !== it.minFw ? `<div class="muted" style="font-size:9.5px">SDK ${esc(it.sdkVer)}</div>` : ""}
      </td>`;
    }
    if (!colHidden("size")) row += `<td class="c-center mono nowrap">${fmtBytes(it.sizeBytes)}</td>`;
    if (!colHidden("status")) row += `<td class="c-center">${statusCellHtml(it)}</td>`;
    if (!colHidden("actions")) {
      row += `<td class="c-center nowrap"><div class="act-row">
        <button class="icon-btn xs play" data-start="${esc(it.id)}" title="${esc(t("tip_start"))}">${SVG.play}</button>
        <button class="icon-btn xs pause" data-pause="${esc(it.id)}" title="${esc(t("tip_pause"))}">${SVG.pause}</button>
        <button class="icon-btn xs cancel" data-cancel="${esc(it.id)}" title="${esc(t("tip_cancel"))}">${SVG.stop}</button>
        <button class="icon-btn xs info" data-info="${esc(it.id)}" title="${esc(t("tip_info"))}">${SVG.info}</button>
        <button class="icon-btn xs edit" data-rename="${esc(it.id)}" title="${esc(t("tip_rename"))}">${SVG.edit}</button>
        <button class="icon-btn xs" data-more="${esc(it.id)}" title="${esc(t("col_actions"))}">${SVG.more}</button>
        <button class="icon-btn xs del" data-rm="${esc(it.id)}" title="${esc(t("tip_remove"))}">${SVG.x}</button>
      </div></td>`;
    }
    row += `</tr>`;
    return row;
  }

  function renderQueue() {
    renderQueueHeader();
    const tb = document.getElementById("queueTbody");
    const rawQ = state.queue || [];
    const totalSz = rawQ.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const activeSpeed = rawQ.reduce((s, i) => s + (i.status === "INSTALLING" ? Number(i.speedMbps || 0) : 0), 0);
    if (activeSpeed > 0) {
      speedHistory.push(activeSpeed);
      if (speedHistory.length > 32) speedHistory.shift();
    }
    document.getElementById("statQueueCount").textContent = rawQ.length;
    document.getElementById("statQueueSize").textContent = fmtBytes(totalSz);
    document.getElementById("statSpeed").textContent = `${activeSpeed.toFixed(activeSpeed > 0 ? 1 : 0)} ${t("unit_mbs")}`;

    const con = activeCon();
    const mp = Number(state.settings.manualPort || 0);
    document.getElementById("pillDot").classList.toggle("ok", !!con);
    document.getElementById("pillText").textContent = con
      ? `${con.ip} (${t("fw_short")} ${con.firmware || state.settings.myFirmware || "-"})`
      : t("discover_ps4");
    document.getElementById("statConsolePort").textContent = portLabel(state.settings.transportMode, mp);

    // Advisory summary strip
    const instCnt = rawQ.filter(i => ["installed", "same_version", "older_patch", "newer_patch"].includes(i.installedStatus)).length;
    const updCnt = rawQ.filter(i => i.latestPatchVer && fwNum(i.latestPatchVer) > fwNum(i.version)).length;
    const bpCnt = rawQ.filter(i => i.backportHint === "needs_backport" || i.backportHint === "auto_backport").length;
    const missCnt = rawQ.filter(i => i.installedStatus === "missing_base").length;
    const advEl = document.getElementById("advisorySummary");
    advEl.innerHTML = [
      `<span class="badge ok">${esc(t("adv_installed"))}: ${instCnt}</span>`,
      `<span class="badge cyan">${esc(t("adv_patch_avail"))}: ${updCnt}</span>`,
      `<span class="badge amber">${esc(t("adv_bp_need"))}: ${bpCnt}</span>`,
      missCnt ? `<span class="badge err">${esc(t("adv_no_base"))}: ${missCnt}</span>` : "",
    ].filter(Boolean).join("");

    const hidePin = !!state.settings.hidePinned;
    const qStr = queueSearch.trim().toLowerCase();
    const filtered = rawQ.filter(it => {
      if (hidePin && it.pinned) return false;
      if (!qStr) return true;
      return `${it.title} ${it.alias} ${it.titleId} ${it.fileName} ${it.category} ${(it.languages || []).join(" ")}`.toLowerCase().includes(qStr);
    });

    const visibleSpan = 1 + QUEUE_COLS.filter(c => !colHidden(c.key)).length;
    if (!filtered.length) {
      tb.innerHTML = `<tr><td colspan="${visibleSpan}" class="empty-state">${esc(qStr ? t("msg_no_results") : t("empty_queue"))}</td></tr>`;
      return;
    }

    if (!groupByGame) {
      tb.innerHTML = sortItems(filtered).map(it => renderFileRow(it, false)).join("");
    } else {
      const map = new Map();
      for (const it of filtered) {
        const key = it.titleId && it.titleId !== "Unknown" ? it.titleId : it.id;
        if (!map.has(key)) map.set(key, []);
        map.get(key).push(it);
      }
      const groups = Array.from(map.entries()).map(([tid, items]) => {
        const sorted = sortItems(items);
        const base = sorted.find(x => x.category === "GAME") || sorted[0];
        const sz = sorted.reduce((s, x) => s + (x.sizeBytes || 0), 0);
        const maxFw = sorted.reduce((m, x) => fwNum(x.minFw) > fwNum(m) ? x.minFw : m, base.minFw || "-");
        const st = sorted.some(x => x.status === "INSTALLING") ? "INSTALLING"
          : sorted.some(x => x.status === "BACKPORTING") ? "BACKPORTING"
          : sorted.some(x => x.status === "PAUSED") ? "PAUSED"
          : sorted.some(x => x.status === "QUEUED") ? "QUEUED"
          : sorted.every(x => x.status === "INSTALLED" || x.status === "ALREADY_INSTALLED") ? "INSTALLED"
          : sorted.some(x => x.status === "ERROR") ? "ERROR" : "IDLE";
        return { tid, items: sorted, base, sz, maxFw, st };
      });
      const dir = sortAsc ? 1 : -1;
      groups.sort((a, b) => {
        if (sortField === "title") return dir * (a.base.alias || a.base.title).localeCompare(b.base.alias || b.base.title);
        if (sortField === "size") return dir * (a.sz - b.sz);
        if (sortField === "fw") return dir * (fwNum(a.maxFw) - fwNum(b.maxFw));
        return (a.base.alias || a.base.title).localeCompare(b.base.alias || b.base.title);
      });

      let html = "";
      for (const g of groups) {
        if (g.items.length === 1) { html += renderFileRow(g.items[0], false); continue; }
        const open = !collapsedGroups.has(g.tid);
        const cntText = window.StormI18n.pluralFiles(lang(), g.items.length);
        html += `<tr class="group-row" data-gtid="${esc(g.tid)}">`;
        html += `<td class="c-center"><span class="grp-chevron ${open ? "open" : ""}" data-gtoggle="${esc(g.tid)}">${SVG.chev}</span></td>`;
        if (!colHidden("cover")) html += `<td class="c-center"><img class="pkg-icon" src="/api/pkg-icon/${esc(g.base.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>`;
        if (!colHidden("title")) html += `<td><div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap"><span>${esc(g.base.alias || g.base.title)}</span><span class="badge">${esc(cntText)}</span>${g.base.hasRus ? '<span class="lang-pill rus">RUS</span>' : ""}</div></td>`;
        if (!colHidden("tid")) html += `<td class="c-center mono nowrap">${esc(g.tid)}</td>`;
        if (!colHidden("ver")) html += `<td class="c-center mono nowrap">${esc(g.base.appVer || g.base.version || "-")}</td>`;
        if (!colHidden("cat")) html += `<td class="c-center">${catBadge(g.base.category)}</td>`;
        if (!colHidden("fw")) html += `<td class="c-center mono nowrap">${esc(g.maxFw || "-")}</td>`;
        if (!colHidden("size")) html += `<td class="c-center mono nowrap">${fmtBytes(g.sz)}</td>`;
        const gProg = Math.round(g.items.reduce((s, x) => s + Number(x.progress || (x.status === "INSTALLED" || x.status === "ALREADY_INSTALLED" ? 100 : 0)), 0) / Math.max(1, g.items.length));
        const gSpeed = g.items.reduce((s, x) => s + (x.status === "INSTALLING" ? Number(x.speedMbps || 0) : 0), 0);
        if (!colHidden("status")) html += `<td class="c-center">${statusCellHtml({ status: g.st, progress: gProg, speedMbps: gSpeed, message: "" })}</td>`;
        if (!colHidden("actions")) {
          html += `<td class="c-center nowrap"><div class="act-row">
            <button class="icon-btn xs play" data-gstart="${esc(g.tid)}" title="${esc(t("tip_start_group"))}">${SVG.play}</button>
            <button class="icon-btn xs pause" data-gpause="${esc(g.tid)}" title="${esc(t("tip_pause_group"))}">${SVG.pause}</button>
            <button class="icon-btn xs cancel" data-gcancel="${esc(g.tid)}" title="${esc(t("tip_cancel_group"))}">${SVG.stop}</button>
          </div></td>`;
        }
        html += `</tr>`;
        if (open) html += g.items.map(it => renderFileRow(it, true)).join("");
      }
      tb.innerHTML = html;
    }

    const delAfter = document.getElementById("chkSenderDeleteAfter").checked;
    const tr = state.settings.transportMode || "auto";
    tb.querySelectorAll("[data-gtoggle]").forEach(b => b.onclick = () => {
      const k = b.dataset.gtoggle;
      if (collapsedGroups.has(k)) collapsedGroups.delete(k); else collapsedGroups.add(k);
      renderQueue();
    });
    tb.querySelectorAll("[data-gstart]").forEach(b => b.onclick = () => ipc("send_group", { titleId: b.dataset.gstart, transport: tr, deleteAfter: delAfter }));
    tb.querySelectorAll("[data-gpause]").forEach(b => b.onclick = () => ipc("pause_group", { titleId: b.dataset.gpause }));
    tb.querySelectorAll("[data-gcancel]").forEach(b => b.onclick = () => ipc("cancel_group", { titleId: b.dataset.gcancel }));
    tb.querySelectorAll("[data-start]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.start);
      if (it && it.status === "PAUSED") ipc("resume_item", { id: it.id });
      else ipc("send_single", { id: b.dataset.start, transport: tr, deleteAfter: delAfter });
    });
    tb.querySelectorAll("[data-pause]").forEach(b => b.onclick = () => ipc("pause_item", { id: b.dataset.pause }));
    tb.querySelectorAll("[data-cancel]").forEach(b => b.onclick = () => ipc("cancel_item", { id: b.dataset.cancel }));
    tb.querySelectorAll("[data-info]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.info);
      if (it) openGamePassportModal(it);
    });
    tb.querySelectorAll("[data-more]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.more);
      if (it) openItemActionsModal(it);
    });
    tb.querySelectorAll("[data-rm]").forEach(b => b.onclick = () => ipc("queue_remove", { id: b.dataset.rm }));
    tb.querySelectorAll("[data-rename]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.rename);
      if (it) openRenameModal(it);
    });
    renderFooter();
  }

  function openGamePassportModal(it) {
    const langs = (it.languages || []).join(", ") || "-";
    openModal(it.alias || it.title, `
      <div style="display:flex;gap:14px;align-items:center">
        <img src="/api/pkg-icon/${esc(it.id)}" onerror="this.src='/assets/icon_128.png'" style="width:82px;height:82px;border-radius:12px;object-fit:cover;border:1px solid var(--border-strong)"/>
        <div>
          <div style="font-size:15px;font-weight:800">${esc(it.title)}</div>
          <div class="muted mono" style="font-size:11px;margin-top:3px">${esc(it.contentId || it.fileName)}</div>
          <div style="margin-top:6px">${advisoryBadgesHtml(it)}</div>
        </div>
      </div>
      <div class="kv-grid">
        <div class="kv-item"><div class="k">${esc(t("col_tid"))}</div><div class="v mono">${esc(it.titleId)} (${esc(it.region)})</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_ver"))}</div><div class="v mono">${esc(it.appVer || it.version || "-")} / PKG ${esc(it.pkgVer || "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_fw"))} / SDK</div><div class="v mono">${esc(it.minFw || "-")} / ${esc(it.sdkVer || "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_lang"))}</div><div class="v">${esc(langs)}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_date"))}</div><div class="v mono">${esc(it.creationDate || "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_size"))}</div><div class="v mono">${fmtBytes(it.sizeBytes)}</div></div>
        <div class="kv-item"><div class="k">PS4</div><div class="v mono">${esc(it.installedVer || "-")} (${esc(({ installed: t("adv_installed"), same_version: t("adv_same"), newer_patch: t("adv_newer"), older_patch: t("adv_older"), missing_base: t("adv_no_base") })[it.installedStatus] || t("adv_not_installed"))})</div></div>
        <div class="kv-item"><div class="k">${esc(t("sony_latest_patch"))}</div><div class="v mono">${esc(it.latestPatchVer || "-")} (${esc(t("fw_short"))} ${esc(it.latestPatchFw || "-")})</div></div>
      </div>
    `, [
      { label: t("tip_folder"), onClick: () => ipc("show_in_folder", { path: it.path }) },
      { label: t("close"), cls: "primary", onClick: closeModal },
    ]);
  }

  function openItemActionsModal(it) {
    openModal(it.alias || it.title, `
      <div class="muted mono" style="font-size:11px;text-align:center">${esc(it.fileName)}</div>
      <div style="display:grid;grid-template-columns:1fr 1fr;gap:8px">
        <button class="btn" id="iaPin">${esc(it.pinned ? t("tip_unpin") : t("tip_pin"))}</button>
        <button class="btn" id="iaIcon">${esc(t("tip_icon"))}</button>
        <button class="btn" id="iaFolder">${esc(t("tip_folder"))}</button>
        <button class="btn" id="iaRenDisk">${esc(t("tip_ren_disk"))}</button>
        <button class="btn" id="iaBp">${esc(t("nav_backport"))}</button>
        <button class="btn primary" id="iaInfo">${esc(t("tip_info"))}</button>
      </div>
    `, [{ label: t("close"), onClick: closeModal }]);
    document.getElementById("iaPin").onclick = () => { ipc("queue_toggle_pin", { id: it.id }); closeModal(); };
    document.getElementById("iaIcon").onclick = async () => {
      const r = await ipc("extract_pkg_icon_file", { id: it.id });
      toast(r.ok ? "ok" : "err", r.ok ? r.data.outputPath : r.error);
      closeModal();
    };
    document.getElementById("iaFolder").onclick = () => { ipc("show_in_folder", { path: it.path }); closeModal(); };
    document.getElementById("iaRenDisk").onclick = () => {
      openModal(t("tip_ren_disk"), `<input class="input" id="rdName" value="${esc(it.fileName)}"/>`, [
        { label: t("cancel"), onClick: closeModal },
        { label: t("apply"), cls: "primary", onClick: async () => {
          const r = await ipc("rename_pkg_file", { id: it.id, newName: document.getElementById("rdName").value.trim() });
          toast(r.ok ? "ok" : "err", r.ok ? r.data.fileName : r.error);
          if (r.ok) closeModal();
        } },
      ]);
    };
    document.getElementById("iaBp").onclick = () => {
      document.getElementById("bpPkgPath").value = it.path;
      switchPage("backport");
      closeModal();
    };
    document.getElementById("iaInfo").onclick = () => openGamePassportModal(it);
  }

  function openColumnsModal() {
    const hidden = new Set(state.settings.hiddenColumns || []);
    const html = QUEUE_COLS.map(c => `<label class="chk-pill" style="padding:4px 0"><input type="checkbox" class="col-vis-chk" data-col="${c.key}" ${hidden.has(c.key) ? "" : "checked"}/><span>${esc(t(c.i18n))}</span></label>`).join("");
    openModal(t("btn_columns"), `<div style="display:grid;grid-template-columns:1fr 1fr;gap:8px">${html}</div>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("save"), cls: "primary", onClick: async () => {
        const nextHidden = [];
        document.querySelectorAll(".col-vis-chk").forEach(ch => { if (!ch.checked) nextHidden.push(ch.dataset.col); });
        state.settings.hiddenColumns = nextHidden;
        await ipc("save_settings", { hiddenColumns: nextHidden });
        renderQueue();
        closeModal();
      } },
    ]);
  }

  function openRenameModal(item) {
    let mode = "inplace";
    openModal(t("rename_game"), `
      <div class="muted">${esc(item.titleId)} - ${esc(item.fileName)}</div>
      <input class="input" id="rnNewTitle" value="${esc(item.title)}" placeholder="${esc(t("bp_title_ph"))}"/>
      <div id="ddRenameModeWrap"></div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("apply"), cls: "primary", onClick: async () => {
        const nt = document.getElementById("rnNewTitle").value.trim();
        if (!nt) return;
        const res = await ipc("rename_pkg_internal", { path: item.path, newTitle: nt, mode });
        if (res.ok) { toast("ok", `${t("msg_renamed")} ${nt}`); closeModal(); }
        else toast("err", res.error);
      } },
    ]);
    renderDropdown("ddRenameModeWrap", [
      { value: "inplace", label: t("inplace_mode") },
      { value: "rebuild", label: t("rebuild_mode") },
    ], mode, v => mode = v);
  }

  function renderPipeline() {
    const tb = document.getElementById("pipelineTbody");
    const list = state.pipelineJobs || [];
    if (!list.length) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("empty_pipeline"))}</td></tr>`; return; }
    tb.innerHTML = list.map(j => `
      <tr>
        <td><b>${esc(j.title)}</b>${j.error ? `<div style="color:var(--err);font-size:10.5px">${esc(j.error)}</div>` : ""}</td>
        <td class="c-center"><span class="badge">${esc(j.source)}</span></td>
        <td class="c-center"><span class="badge ${j.stage === "done" ? "ok" : j.stage === "error" ? "err" : "cyan"}">${esc(stageLabel(j.stage))}</span></td>
        <td style="width:190px"><div class="prog-track"><div class="prog-fill" style="width:${Math.min(100, j.progress || 0)}%"></div></div><div class="muted mono c-center" style="font-size:10px">${(j.progress || 0).toFixed(1)}% · ${fmtBytes(j.downloadedBytes)} / ${fmtBytes(j.totalBytes)}</div></td>
        <td class="c-center">${j.deleteAfter ? esc(t("yes")) : esc(t("no"))}</td>
        <td class="c-center"><button class="btn sm danger" data-cj="${esc(j.id)}">${esc(t("cancel"))}</button></td>
      </tr>`).join("");
    tb.querySelectorAll("[data-cj]").forEach(b => b.onclick = () => ipc("cancel_pipeline", { id: b.dataset.cj }));
  }

  function drawSpeedChart() {
    const canvas = document.getElementById("speedChart");
    if (!canvas) return;
    const rect = canvas.parentElement.getBoundingClientRect();
    canvas.width = Math.max(300, rect.width);
    canvas.height = Math.max(36, rect.height);
    const ctx = canvas.getContext("2d");
    const w = canvas.width, h = canvas.height;
    ctx.clearRect(0, 0, w, h);
    const maxV = Math.max(10, ...speedHistory);
    ctx.beginPath();
    speedHistory.forEach((v, i) => {
      const x = (i / (speedHistory.length - 1)) * w;
      const y = h - (v / maxV) * (h - 10) - 5;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    });
    const accent = state.settings.accent || "#8B5CF6";
    ctx.strokeStyle = accent;
    ctx.lineWidth = 2.2;
    ctx.stroke();
    ctx.lineTo(w, h); ctx.lineTo(0, h); ctx.closePath();
    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, `rgba(${hexToRgb(accent)}, 0.35)`);
    grad.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = grad;
    ctx.fill();
  }

  // ---------- GoldHEN Official Downloader ----------
  async function loadGoldhenReleases() {
    const tb = document.getElementById("ghTbody");
    tb.innerHTML = `<tr><td colspan="7" class="empty-state">${esc(t("msg_loading_portal"))}</td></tr>`;
    const r = await ipc("goldhen_list");
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="7" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    goldhenCache = r.data.releases || [];
    renderGoldhenTable();
  }

  function renderGoldhenTable() {
    const tb = document.getElementById("ghTbody");
    const myFw = (activeCon() && activeCon().firmware) || state.settings.myFirmware || "9.00";
    const list = goldhenFilterMyFw
      ? goldhenCache.filter(r => (r.supportedFws || []).includes(myFw))
      : goldhenCache;
    if (!list.length) {
      tb.innerHTML = `<tr><td colspan="7" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
      return;
    }
    tb.innerHTML = list.map((rel, i) => {
      const fwsHtml = (rel.supportedFws || []).map(f => `<span class="lang-pill ${f === myFw ? "rus" : ""}">${esc(f)}</span>`).join(" ");
      const binsHtml = (rel.extractedBins || []).map(b => `
        <div class="gh-bin-chip">
          <b class="mono">${esc(b.firmware)}</b>
          <button class="btn xs primary" data-gh-inj="${esc(b.path)}">${esc(t("gh_send_btn"))}</button>
          <button class="btn xs" data-gh-exp="${esc(b.path)}">${esc(t("gh_save_bin"))}</button>
        </div>`).join("");
      return `<tr>
        <td class="c-center mono"><b>${esc(rel.version)}</b></td>
        <td class="c-center mono nowrap">${esc(rel.publishedAt)}</td>
        <td class="c-center"><span class="badge xs ${rel.prerelease ? "amber" : "ok"}">${esc(rel.prerelease ? t("gh_beta") : t("gh_stable"))}</span></td>
        <td class="c-center"><div class="meta-strip" style="justify-content:center">${fwsHtml}</div></td>
        <td class="c-center mono nowrap">${fmtBytes(rel.assetSize)}</td>
        <td class="c-center">${binsHtml ? `<div class="gh-bins">${binsHtml}</div>` : `<span class="muted">-</span>`}</td>
        <td class="c-center nowrap">
          <button class="btn sm primary" data-gh-dl="${esc(rel.tag)}" data-gh-url="${esc(rel.downloadUrl)}" data-gh-name="${esc(rel.assetName)}">${SVG.dl} ${esc(t("gh_dl_btn"))}</button>
          <button class="btn sm" data-gh-ext="${esc(rel.htmlUrl)}" title="${esc(t("tip_open_ext"))}">↗</button>
        </td>
      </tr>`;
    }).join("");
    tb.querySelectorAll("[data-gh-ext]").forEach(b => b.onclick = () => ipc("open_external", { url: b.dataset.ghExt }));
    tb.querySelectorAll("[data-gh-dl]").forEach(b => b.onclick = async () => {
      b.disabled = true;
      const r = await ipc("goldhen_download", { tag: b.dataset.ghDl, downloadUrl: b.dataset.ghUrl, assetName: b.dataset.ghName });
      b.disabled = false;
      if (r.ok) {
        toast("ok", `${t("gh_downloaded")} (${r.data.version}) SHA-256: ${String(r.data.sha256 || "").slice(0, 12)}...`);
        loadGoldhenReleases();
      } else toast("err", r.error);
    });
    tb.querySelectorAll("[data-gh-inj]").forEach(b => b.onclick = async () => {
      const port = Number(document.getElementById("ghBinPortInput").value || 9090);
      const r = await ipc("goldhen_inject", { path: b.dataset.ghInj, port });
      toast(r.ok ? "ok" : "err", r.ok ? `Payload -> ${port} (${r.data.bytesSent} ${t("unit_b")})` : r.error);
    });
    tb.querySelectorAll("[data-gh-exp]").forEach(b => b.onclick = async () => {
      const r = await ipc("goldhen_export_bin", { path: b.dataset.ghExp, destDir: "" });
      toast(r.ok ? "ok" : "err", r.ok ? r.data.outputPath : r.error);
    });
  }

  // ---------- Dual-Panel FTP ----------
  async function initDualFtp() {
    const dr = await ipc("local_fs_drives");
    const drives = dr.ok ? (dr.data || []) : [];
    const curDrive = drives[0] || "";
    renderDropdown("ddLocalDriveWrap", drives.map(d => ({ value: d, label: d })), curDrive, v => loadLocalFs(v));
    loadLocalFs(state.settings.downloadDir || curDrive);
  }

  async function loadLocalFs(path) {
    const r = await ipc("local_fs_list", { path });
    if (!r.ok) return;
    localCurrentPath = r.data.path;
    localEntriesCache = r.data.entries || [];
    document.getElementById("localPathInput").value = localCurrentPath;
    const tb = document.getElementById("localFtpTbody");
    tb.innerHTML = localEntriesCache.map(e => {
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      return `<tr>
        <td><b>${e.isDir ? "📁 " : "📄 "}${esc(e.name)}</b></td>
        <td class="c-center mono nowrap">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center nowrap">
          ${e.isDir ? `<button class="btn xs" data-lopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          ${isImg ? `<button class="btn xs" data-limg="${esc(e.path)}">${esc(t("ftp_preview"))}</button>` : ""}
          ${!e.isDir ? `<button class="btn xs primary" data-lup="${esc(e.path)}" data-ldir="false">→</button>` : ""}
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="3" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    tb.querySelectorAll("[data-lopen]").forEach(b => b.onclick = () => loadLocalFs(b.dataset.lopen));
    tb.querySelectorAll("[data-limg]").forEach(b => b.onclick = () => previewImage(b.dataset.limg, false));
    tb.querySelectorAll("[data-lup]").forEach(b => b.onclick = async () => {
      const fn = b.dataset.lup.split(/[\\/]/).pop();
      const dst = `${remoteCurrentPath.replace(/\/$/, "")}/${fn}`;
      const r = await ipc("ftp_upload", { localPath: b.dataset.lup, remotePath: dst, isDir: false });
      toast(r.ok ? "ok" : "err", r.ok ? `${fn} -> PS4` : r.error);
      if (r.ok) loadFtp(remoteCurrentPath);
    });
  }

  async function loadFtp(path) {
    remoteCurrentPath = path || "/";
    document.getElementById("ftpPathInput").value = remoteCurrentPath;
    const tb = document.getElementById("ftpTbody");
    const r = await ipc("ftp_list", { path: remoteCurrentPath });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="3" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    const list = r.data || [];
    tb.innerHTML = list.map(e => {
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      return `<tr>
        <td><b>${e.isDir ? "📁 " : "📄 "}${esc(e.name)}</b></td>
        <td class="c-center mono nowrap">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center nowrap">
          ${e.isDir ? `<button class="btn xs" data-fopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          ${isImg ? `<button class="btn xs" data-fimg="${esc(e.path)}">${esc(t("ftp_preview"))}</button>` : ""}
          ${!e.isDir ? `<button class="btn xs primary" data-fdl="${esc(e.path)}">←</button>` : ""}
          <button class="btn xs danger" data-fdel="${esc(e.path)}" data-fdir="${e.isDir}">✕</button>
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="3" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    tb.querySelectorAll("[data-fopen]").forEach(b => b.onclick = () => loadFtp(b.dataset.fopen));
    tb.querySelectorAll("[data-fimg]").forEach(b => b.onclick = () => previewImage(b.dataset.fimg, true));
    tb.querySelectorAll("[data-fdl]").forEach(b => b.onclick = async () => {
      const fn = b.dataset.fdl.split("/").pop();
      const dst = `${localCurrentPath.replace(/[\\/]+$/, "")}\\${fn}`;
      const r = await ipc("ftp_download", { localPath: dst, remotePath: b.dataset.fdl, isDir: false });
      toast(r.ok ? "ok" : "err", r.ok ? `${fn} -> PC` : r.error);
      if (r.ok) loadLocalFs(localCurrentPath);
    });
    tb.querySelectorAll("[data-fdel]").forEach(b => b.onclick = async () => {
      await ipc("ftp_delete", { path: b.dataset.fdel, isDir: b.dataset.fdir === "true" });
      loadFtp(remoteCurrentPath);
    });
  }

  async function previewImage(path, isRemote) {
    const r = await ipc("ftp_preview_image", { path, isRemote });
    if (!r.ok) { toast("err", r.error); return; }
    openModal(path.split(/[\\/]/).pop(), `<div style="text-align:center"><img src="${r.data.dataUrl}" style="max-width:100%;max-height:65vh;border-radius:10px"/></div>`);
  }

  // ---------- RuTracker / Portals / Saves / Console ----------
  async function runRuTrackerSearch() {
    const q = document.getElementById("rtSearchInput").value.trim();
    const tb = document.getElementById("rtTbody");
    tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("msg_loading_rt"))}</td></tr>`;
    const r = await ipc("rutracker_search", { query: q });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    if (r.data.needsBrowser) { tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("btn_auth_cf"))}</td></tr>`; return; }
    const hits = r.data.hits || [];
    if (!hits.length) { tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`; return; }
    tb.innerHTML = hits.map(h => `
      <tr>
        <td><b>${esc(h.title)}</b></td>
        <td class="c-center mono">${esc(h.titleId || "-")}</td>
        <td class="c-center mono">${esc(h.firmware || "-")}</td>
        <td class="c-center">${h.hasRus ? '<span class="badge ok">RUS</span>' : '<span class="badge">ENG</span>'}</td>
        <td class="c-center nowrap">
          <button class="btn sm primary" data-rt-dl="${esc(h.topicId)}" data-rt-t="${esc(h.title)}">${esc(t("download"))}</button>
          <button class="btn sm" data-rt-open="${esc(h.url)}" title="${esc(t("tip_open_ext"))}">↗</button>
        </td>
      </tr>`).join("");
    tb.querySelectorAll("[data-rt-open]").forEach(b => b.onclick = () => ipc("open_external", { url: b.dataset.rtOpen }));
    tb.querySelectorAll("[data-rt-dl]").forEach(b => b.onclick = async () => {
      const info = await ipc("rutracker_topic", { topicId: b.dataset.rtDl });
      if (!info.ok || info.data.needsBrowser) {
        toast("err", t("btn_auth_cf"));
        ipc("open_auth_browser", { site: "rutracker", url: `${state.settings.rutrackerMirror || "https://rutracker.org"}/forum/viewtopic.php?t=${b.dataset.rtDl}` });
        return;
      }
      const del = document.getElementById("chkRtDeleteAfter").checked;
      if (info.data.magnet) {
        await ipc("start_pipeline", { title: b.dataset.rtT, source: "rutracker", url: info.data.magnet, kind: "magnet", deleteAfter: del, autoInstall: true });
        switchPage("downloads");
      } else if ((info.data.clouds || []).length) {
        await ipc("start_pipeline", { title: b.dataset.rtT, source: "rutracker", url: info.data.clouds[0].url, kind: "cloud", deleteAfter: del, autoInstall: true });
        switchPage("downloads");
      } else {
        ipc("open_external", { url: `${state.settings.rutrackerMirror || "https://rutracker.org"}/forum/viewtopic.php?t=${b.dataset.rtDl}` });
      }
    });
  }

  function showPshomeAuthModal() {
    openModal(t("auth_title"), `
      <div class="muted">${esc(t("auth_hint"))}</div>
      <input class="input" id="pshomeUser" placeholder="pshome.org"/>
      <input class="input" id="pshomePass" type="password" placeholder="${esc(t("lbl_qbit_pass_ph"))}"/>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("open_site"), onClick: () => ipc("open_auth_browser", { site: "pshome", url: "https://pshome.org/for-ps4/" }) },
      { label: t("login_btn"), cls: "primary", onClick: async () => {
        const u = document.getElementById("pshomeUser").value.trim();
        const p = document.getElementById("pshomePass").value;
        const r = await ipc("pshome_login", { username: u, password: p });
        if (r.ok) { toast("ok", t("status_online")); closeModal(); loadPortal(); }
        else toast("err", r.error);
      } },
    ]);
  }

  async function loadPortal() {
    document.getElementById("portalPageLbl").textContent = String(portalPage);
    document.getElementById("btnPshomeLogout").classList.toggle("hidden", !(activePortal === "pshome" && state.pshomeLoggedIn));
    const grid = document.getElementById("portalGrid");
    const q = document.getElementById("portalSearchInput").value.trim();
    grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_loading_portal"))}</div>`;
    const r = await ipc("portal_browse", { site: activePortal, query: q, page: portalPage });
    if (!r.ok) { grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(r.error)}</div>`; return; }
    if (r.data.needsAuth) { grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("auth_title"))}</div>`; showPshomeAuthModal(); return; }
    const games = r.data.games || [];
    if (!games.length) { grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_no_results"))}</div>`; return; }
    grid.innerHTML = games.map(g => `
      <div class="game-card" data-purl="${esc(g.url)}">
        <img class="game-cover" src="${esc(proxyCover(activePortal, g.coverUrl))}" loading="lazy" onerror="this.src='/assets/icon_128.png'"/>
        <div class="game-body">
          <div class="game-title">${esc(g.title)}</div>
          <div class="game-meta">
            ${g.titleId ? `<span class="badge xs">${esc(g.titleId)}</span>` : ""}
            ${g.firmware ? `<span class="badge xs cyan">${esc(g.firmware)}+</span>` : ""}
            ${g.hasRus ? `<span class="badge xs ok">RUS</span>` : ""}
          </div>
        </div>
      </div>`).join("");
    grid.querySelectorAll("[data-purl]").forEach(card => card.onclick = () => openPortalDetail(card.dataset.purl));
  }

  async function openPortalDetail(url) {
    openModal(t("msg_loading_portal"), `<div class="muted">${esc(url)}</div>`);
    const r = await ipc("portal_detail", { site: activePortal, url });
    if (!r.ok) { openModal(t("st_ERROR"), `<div style="color:var(--err)">${esc(r.error)}</div>`); return; }
    const d = r.data;
    if (d.needsAuth) { closeModal(); showPshomeAuthModal(); return; }
    const delDefault = document.getElementById("chkPortalDeleteAfter").checked;
    const linksHtml = (d.links || []).map((l, i) => `
      <div class="card" style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:8px 11px">
        <div><b>${esc(l.label)}</b><div class="muted mono" style="font-size:10.5px">${esc(l.provider)} · ${esc(l.kind)}</div></div>
        <div style="display:flex;gap:6px">
          <button class="btn sm primary" data-dl-idx="${i}">${esc(t("download"))}</button>
          <button class="btn sm" data-ext-idx="${i}">↗</button>
        </div>
      </div>`).join("") || `<div class="empty-state">${esc(t("msg_no_results"))}</div>`;
    openModal(d.title || "PS4", `
      <div style="display:flex;gap:12px">
        ${d.coverUrl ? `<img src="${esc(proxyCover(activePortal, d.coverUrl))}" style="width:105px;border-radius:10px;object-fit:cover"/>` : ""}
        <div style="display:flex;flex-direction:column;gap:5px">
          <div>${d.titleId ? `<span class="badge">${esc(d.titleId)}</span>` : ""} ${d.firmware ? `<span class="badge cyan">${esc(t("fw_short"))} ${esc(d.firmware)}+</span>` : ""} ${d.region ? `<span class="badge">${esc(d.region)}</span>` : ""}</div>
          <div class="muted" style="font-size:11.6px">${esc(d.languages)}</div>
          <div class="muted" style="font-size:11.2px">${esc(d.description)}</div>
        </div>
      </div>
      ${linksHtml}
    `, [
      { label: t("open_site"), onClick: () => ipc("open_auth_browser", { site: activePortal, url }) },
      { label: t("close"), onClick: closeModal },
    ]);
    document.querySelectorAll("[data-ext-idx]").forEach(b => b.onclick = () => ipc("open_external", { url: d.links[b.dataset.extIdx].url }));
    document.querySelectorAll("[data-dl-idx]").forEach(b => b.onclick = async () => {
      const l = d.links[b.dataset.dlIdx];
      if (l.kind === "page") { ipc("open_auth_browser", { site: activePortal, url: l.url }); return; }
      await ipc("start_pipeline", { title: d.title, source: activePortal, url: l.url, kind: l.kind, deleteAfter: delDefault, autoInstall: true });
      closeModal();
      switchPage("downloads");
    });
  }

  async function loadSaves() {
    const tb = document.getElementById("savesTbody");
    tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(t("msg_loading_saves"))}</td></tr>`;
    const r = await ipc("saves_list", {});
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    savesCache = r.data || [];
    if (!savesCache.length) { tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(t("empty_saves"))}</td></tr>`; return; }
    tb.innerHTML = savesCache.map((s, i) => `
      <tr>
        <td class="c-center"><input type="checkbox" class="s-chk" data-idx="${i}"/></td>
        <td class="c-center"><img class="pkg-icon" src="${esc(s.iconUrl)}" onerror="this.src='/assets/icon_128.png'"/></td>
        <td><b>${esc(s.gameTitle)}</b></td>
        <td class="c-center mono">${esc(s.titleId)}</td>
        <td class="c-center"><b>${esc(s.username)}</b><div class="muted mono" style="font-size:10.5px">${esc(s.accountId || "-")} (${esc(s.userId)})</div></td>
        <td class="c-center mono">${s.fileCount}</td>
        <td class="c-center mono">${fmtBytes(s.sizeBytes)}</td>
        <td class="c-center mono nowrap">${esc(s.modified)}</td>
      </tr>`).join("");
  }

  function selectedSaves(all = false) {
    if (all) return savesCache;
    return Array.from(document.querySelectorAll(".s-chk:checked")).map(c => savesCache[Number(c.dataset.idx)]).filter(Boolean);
  }

  async function discoverPs4() {
    const card = document.getElementById("consoleInfoCard");
    card.innerHTML = `<span class="muted">${esc(t("msg_scanning"))}</span>`;
    const r = await ipc("discover_consoles", {});
    if (!r.ok || !(r.data || []).length) { card.innerHTML = `<span style="color:var(--amber)">${esc(t("msg_no_ps4"))}</span>`; return; }
    card.innerHTML = (r.data || []).map(c => `
      <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:3px 0;flex-wrap:wrap">
        <div>
          <b>${esc(c.model || "PS4")} · ${esc(c.ip)}</b>
          <span class="badge cyan">${esc(t("fw_short"))} ${esc(c.firmware || "-")}</span>
          <span class="badge ok">${esc(portLabel(c.bestTransport, 0))}:${c.bestPort}</span>
          ${c.ftpActive ? '<span class="badge">FTP 2121</span>' : ''}
          ${c.payloadActive ? '<span class="badge amber">9090</span>' : ''}
        </div>
        <div class="muted mono">${c.storageFreeGb} / ${c.storageTotalGb} ${esc(t("unit_gb"))} · ${c.latencyMs} ms</div>
      </div>`).join("");
    loadConsoleApps();
  }

  async function loadConsoleApps() {
    const tb = document.getElementById("appsTbody");
    const r = await ipc("console_apps", {});
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    const apps = (r.data && r.data.apps) || [];
    tb.innerHTML = apps.map(a => {
      const tid = a.titleId || a.title_id || "";
      return `<tr>
        <td><b>${esc(a.title)}</b></td>
        <td class="c-center mono">${esc(tid)}</td>
        <td class="c-center mono">${esc(a.version || "1.00")}</td>
        <td class="c-center"><span class="badge">${esc(a.storage || "internal")}</span></td>
        <td class="c-center mono">${fmtBytes(a.sizeBytes || a.size || 0)}</td>
        <td class="c-center nowrap">
          <button class="btn xs ok" data-claunch="${esc(tid)}">${esc(t("btn_launch"))}</button>
          <button class="btn xs" data-cren="${esc(tid)}" data-cname="${esc(a.title)}">${esc(t("rename_game"))}</button>
          <button class="btn xs danger" data-cdel="${esc(tid)}">${esc(t("btn_delete"))}</button>
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="6" class="empty-state">${esc(t("empty_apps"))}</td></tr>`;
    tb.querySelectorAll("[data-claunch]").forEach(b => b.onclick = async () => {
      const r = await ipc("console_launch_app", { titleId: b.dataset.claunch });
      toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_launched")} ${b.dataset.claunch}` : r.error);
    });
    tb.querySelectorAll("[data-cren]").forEach(b => b.onclick = () => {
      openModal(t("rename_game"), `<input class="input" id="cRenVal" value="${esc(b.dataset.cname)}"/>`, [
        { label: t("cancel"), onClick: closeModal },
        { label: t("apply"), cls: "primary", onClick: async () => {
          const r = await ipc("rename_console_game", { titleId: b.dataset.cren, newTitle: document.getElementById("cRenVal").value.trim() });
          if (r.ok) { toast("ok", t("msg_renamed")); closeModal(); loadConsoleApps(); }
          else toast("err", r.error);
        } },
      ]);
    });
    tb.querySelectorAll("[data-cdel]").forEach(b => b.onclick = async () => {
      await ipc("console_remove_component", { titleId: b.dataset.cdel, kind: "game", componentId: b.dataset.cdel });
      loadConsoleApps();
    });
  }

  // ---------- Canonical Update Modal (Law 53 / 57) ----------
  function showUpdateModal(u) {
    let mirror = u.mirror || state.settings.updateMirror || "github";
    const meta = [
      u.mirror ? `<span class="badge">${esc(t("upd_mirror"))}: ${esc(u.mirror === "sgw" ? "STORM GAMES WORLD" : "GitHub")}</span>` : "",
      u.sizeBytes ? `<span class="badge cyan">${fmtBytes(u.sizeBytes)}</span>` : "",
      u.publishedAt ? `<span class="badge">${esc(u.publishedAt)}</span>` : "",
    ].filter(Boolean).join("");
    openModal(t("upd_available"), `
      <div class="storm-upd-head">
        <div class="storm-upd-ico"><img src="/assets/icon_128.png" style="width:26px;height:26px;border-radius:6px"/></div>
        <div><b>${esc(t("upd_available"))}</b><div class="muted" style="font-size:11px">STORM PS4 PKG SENDER</div></div>
      </div>
      <div class="storm-upd-ver-card">
        <div class="c-center"><div class="muted" style="font-size:10px">${esc(t("upd_current"))}</div><b class="mono" style="font-size:16px">${esc(u.currentVersion)}</b></div>
        <span style="font-size:18px;color:var(--accent)">→</span>
        <div class="c-center"><div class="muted" style="font-size:10px">${esc(t("upd_new"))}</div><b class="mono" style="font-size:16px;color:var(--ok)">${esc(u.latestVersion)}</b></div>
      </div>
      <div class="upd-meta-chips">${meta}</div>
      <div class="upd-md mono">${esc((u.releaseNotes || "").slice(0, 1600))}</div>
      <div class="storm-upd-mirrors">
        <button class="btn sm ${mirror === "github" ? "active-toggle" : ""}" id="updMirGh">GitHub</button>
        <button class="btn sm ${mirror === "sgw" ? "active-toggle" : ""}" id="updMirSgw">STORM GAMES WORLD</button>
      </div>
      <div class="storm-upd-actions">
        <button class="btn primary" style="height:40px" id="updBtnGo">${esc(t("update"))}</button>
        <div class="storm-upd-row2">
          <button class="btn sm" id="updBtnLater">${esc(t("later"))}</button>
          <button class="btn sm" id="updBtnSkip">${esc(t("skip_ver"))}</button>
        </div>
        <div style="text-align:center"><button class="btn xs" id="updBtnPage">${esc(t("upd_open_release"))}</button></div>
      </div>
    `, [], "storm-upd-modal");
    document.getElementById("modalFoot").innerHTML = "";
    document.getElementById("updMirGh").onclick = () => { ipc("save_settings", { updateMirror: "github" }); ipc("check_updates", { mirror: "github", manual: true }); };
    document.getElementById("updMirSgw").onclick = () => { ipc("save_settings", { updateMirror: "sgw" }); ipc("check_updates", { mirror: "sgw", manual: true }); };
    document.getElementById("updBtnGo").onclick = () => { ipc("download_update", { url: u.downloadUrl, assetName: u.assetName }); closeModal(); };
    document.getElementById("updBtnLater").onclick = closeModal;
    document.getElementById("updBtnSkip").onclick = () => { ipc("save_settings", { skippedVersion: u.latestVersion }); closeModal(); };
    document.getElementById("updBtnPage").onclick = () => ipc("open_external", { url: u.htmlUrl });
  }

  // ---------- Canonical Settings & About (Law 57) ----------
  function renderAboutTab() {
    document.getElementById("aboutVer").textContent = state.version || "";
    const grid = document.getElementById("aboutSysGrid");
    grid.innerHTML = [
      [t("about_platform"), state.platform],
      [t("ft_http"), String(state.httpServerPort || telemetry.httpServerPort || 0)],
      [t("ft_ram"), telemetry.ramMb ? `${telemetry.ramMb} ${t("unit_mb")}` : "-"],
      [t("ft_threads"), String(telemetry.cpuThreads || "-")],
      [t("about_mode"), (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed")],
    ].map(([k, v]) => `<div class="about-kv"><div class="k">${esc(k)}</div><div class="v mono">${esc(v)}</div></div>`).join("");
  }

  function renderSettingsControls() {
    const s = state.settings;
    renderDropdown("setLang", window.StormI18n.LANGS.map(l => ({ value: l.code, label: l.name })), s.language, v => {
      s.language = v; applyThemeSettings(); renderQueue(); renderPipeline(); renderSettingsControls();
      ipc("save_settings", { language: v });
      if (window.StormTour.isActive()) window.StormTour.renderStep();
    });

    // 9 canonical theme chips with 12x12 color swatches (Law 57)
    const tc = document.getElementById("themeChips");
    tc.innerHTML = THEMES.map(([id, label, sw]) => `<button class="theme-chip ${s.theme === id ? "active" : ""}" data-theme="${id}"><span class="theme-swatch" style="background:${sw}"></span><span>${label}</span></button>`).join("");
    tc.querySelectorAll("[data-theme]").forEach(b => b.onclick = () => {
      s.theme = b.dataset.theme; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { theme: s.theme });
    });

    // 13 circular accent dots (Law 57)
    const ad = document.getElementById("accentDots");
    ad.innerHTML = ACCENTS.map(c => `<div class="accent-dot ${s.accent === c ? "active" : ""}" style="background:${c}" data-acc="${c}"></div>`).join("");
    ad.querySelectorAll("[data-acc]").forEach(el => el.onclick = () => {
      s.accent = el.dataset.acc; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { accent: s.accent });
    });

    // 10 font pills rendered in their own font-family (Law 57)
    const fp = document.getElementById("fontPills");
    fp.innerHTML = FONTS.map(f => `<button class="font-pill ${s.font === f ? "active" : ""}" style="font-family:'${f}',sans-serif" data-font="${f}">${f}</button>`).join("");
    fp.querySelectorAll("[data-font]").forEach(b => b.onclick = () => {
      s.font = b.dataset.font; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { font: s.font });
    });

    renderDropdown("ddTransportWrap", [
      { value: "auto", label: t("auto_transport") },
      { value: "storm", label: "STORM (12813)" },
      { value: "pkgflow", label: "PackageFlow (12801)" },
      { value: "rpi", label: "RPI (12800)" },
      { value: "payload", label: "Payload (9090)" },
      { value: "manual", label: t("manual_transport") },
    ], s.transportMode || "auto", v => { s.transportMode = v; renderQueue(); ipc("save_settings", { transportMode: v }); });

    renderDropdown("ddSortWrap", [
      { value: "default", label: t("sort_default") }, { value: "title", label: t("sort_title") },
      { value: "size", label: t("sort_size") }, { value: "type", label: t("sort_type") },
      { value: "fw", label: t("sort_fw") }, { value: "status", label: t("sort_status") },
    ], sortField, v => { sortField = v; renderQueue(); });

    renderDropdown("ddProfileWrap", [
      { value: "turbo", label: t("prof_turbo") }, { value: "balanced", label: t("prof_balanced") }, { value: "eco", label: t("prof_eco") },
    ], s.extractProfile || "turbo", v => { s.extractProfile = v; ipc("save_settings", { extractProfile: v }); });

    renderDropdown("ddUpdMirrorWrap", [
      { value: "github", label: "GitHub" }, { value: "sgw", label: "STORM GAMES WORLD" },
    ], s.updateMirror || "github", v => { s.updateMirror = v; ipc("save_settings", { updateMirror: v }); });

    const fwOpts = (state.firmwares || []).map(f => ({ value: f, label: `${t("fw_short")} ${f}` }));
    renderDropdown("ddBpFwWrap", fwOpts, s.myFirmware || "9.00", v => { s.myFirmware = v; ipc("save_settings", { myFirmware: v }); });
    renderDropdown("ddMyFwWrap", fwOpts, s.myFirmware || "9.00", v => { s.myFirmware = v; ipc("save_settings", { myFirmware: v }); });

    // My Backport Firmwares chips
    const myFws = new Set(s.myBackportFirmwares || ["5.05", "6.72", "9.00", "11.00"]);
    const bpChips = document.getElementById("bpMyListChips");
    bpChips.innerHTML = ["5.05", "6.72", "7.02", "7.55", "9.00", "10.00", "11.00", "11.50", "12.00", "13.00", "14.00", "14.05"]
      .map(f => `<button class="fw-chip ${myFws.has(f) ? "active" : ""}" data-myfw="${f}">${f}</button>`).join("");
    bpChips.querySelectorAll("[data-myfw]").forEach(b => b.onclick = () => {
      if (myFws.has(b.dataset.myfw)) myFws.delete(b.dataset.myfw); else myFws.add(b.dataset.myfw);
      const arr = Array.from(myFws);
      s.myBackportFirmwares = arr;
      renderSettingsControls();
      ipc("save_settings", { myBackportFirmwares: arr });
    });

    const scaleEl = document.getElementById("rngScale");
    scaleEl.value = s.uiScale || 100; updateRangePct(scaleEl);
    document.getElementById("lblScaleVal").textContent = `${s.uiScale || 100}%`;
    const connsEl = document.getElementById("rngConns");
    connsEl.value = s.httpConnections || 16; updateRangePct(connsEl);
    document.getElementById("lblConnsVal").textContent = String(s.httpConnections || 16);
    const bpEl = document.getElementById("rngBpMaxMb");
    bpEl.value = s.autoBackportMaxMb || 25; updateRangePct(bpEl);
    document.getElementById("lblBpMaxMbVal").textContent = String(s.autoBackportMaxMb || 25);
    const concEl = document.getElementById("rngConcurrent");
    concEl.value = s.concurrentInstalls || 1; updateRangePct(concEl);
    document.getElementById("lblConcurrentVal").textContent = String(s.concurrentInstalls || 1);

    document.getElementById("manualPortInput").value = s.manualPort > 0 ? String(s.manualPort) : "";
    document.getElementById("setManualPort").value = String(s.manualPort || 0);
    document.getElementById("setFtpPort").value = String(s.manualFtpPort || 2121);
    document.getElementById("setPayloadPort").value = String(s.manualPayloadPort || 9090);
    document.getElementById("chkCloseToTray").checked = s.closeToTray !== false;
    document.getElementById("chkOverwrite").checked = !!s.overwriteInstalled;
    document.getElementById("chkSetOverwrite").checked = !!s.overwriteInstalled;
    document.getElementById("chkHidePinned").checked = !!s.hidePinned;
    document.getElementById("chkAutoBackport").checked = s.autoBackportSmall !== false;
    document.getElementById("chkSetAutoBp").checked = s.autoBackportSmall !== false;
    document.getElementById("chkAutoBackup").checked = !!s.autoBackupEnabled;
    document.getElementById("autoBackupInterval").value = String(s.autoBackupIntervalMin || 60);
    document.getElementById("setDlDir").value = s.downloadDir || "";
    document.getElementById("setExDir").value = s.extractDir || "";
    document.getElementById("setSavesDir").value = s.saveBackupDir || "";
    document.getElementById("setRtMirror").value = s.rutrackerMirror || "https://rutracker.org";
    document.getElementById("setQbitUrl").value = s.qbitUrl || "";
    document.getElementById("setQbitUser").value = s.qbitUsername || "";
    document.getElementById("setTorznabUrl").value = s.torznabUrl || "";
    document.getElementById("setTorznabKey").value = s.torznabApiKey || "";
    document.getElementById("logsPre").textContent = (state.logs || []).join("\n");
    if (activeSettingsTab === "about") renderAboutTab();
  }

  function startTour() {
    window.StormTour.start({
      getLang: lang,
      switchPage,
      onComplete: () => { state.settings.tourCompleted = true; ipc("save_settings", { tourCompleted: true }); },
    });
  }

  function applyState(newState) {
    state = newState;
    if (typeof state.settings.groupByGame === "boolean") groupByGame = state.settings.groupByGame;
    applyThemeSettings();
    renderQueue();
    renderPipeline();
    renderSettingsControls();
    drawSpeedChart();
    if (!autoTourPrompted && state.settings && state.settings.tourCompleted === false) {
      autoTourPrompted = true;
      setTimeout(startTour, 450);
    }
  }

  // ---------- Event Wiring ----------
  document.getElementById("btnToggleSidebar").onclick = () => {
    state.settings.sidebarCollapsed = !state.settings.sidebarCollapsed;
    document.body.classList.toggle("sidebar-collapsed", state.settings.sidebarCollapsed);
    ipc("save_settings", { sidebarCollapsed: state.settings.sidebarCollapsed });
    setTimeout(drawSpeedChart, 240);
  };
  document.getElementById("tbDrag").onmousedown = () => ipc("window_cmd", { action: "drag" });
  document.querySelectorAll("[data-resize]").forEach(el => el.onmousedown = () => ipc("window_cmd", { action: el.dataset.resize }));
  document.getElementById("btnMin").onclick = () => ipc("window_cmd", { action: "minimize" });
  document.getElementById("btnMax").onclick = () => ipc("window_cmd", { action: "maximize" });
  document.getElementById("btnClose").onclick = () => ipc("window_cmd", { action: "close" });
  document.getElementById("btnConsolePill").onclick = () => { switchPage("console"); switchConsoleTab("apps"); };
  document.getElementById("btnOpenGuide").onclick = startTour;
  document.getElementById("btnStartTour").onclick = startTour;
  document.getElementById("btnOpenRefGuide").onclick = () => openModal(t("btn_guide_ref"), window.StormGuide(lang()));

  document.getElementById("btnSyncInstalled").onclick = async () => {
    const r = await ipc("sync_installed_apps");
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_synced")} ${r.data.count}` : r.error);
  };
  document.getElementById("btnCheckPatches").onclick = async () => {
    const r = await ipc("check_queue_versions");
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_patches_checked")} ${r.data.checked}` : r.error);
  };

  document.getElementById("btnAddPkg").onclick = () => ipc("pick_files", { mode: "pkg" });
  document.getElementById("btnAddFolder").onclick = () => ipc("pick_folder", { target: "pkgs" });
  document.getElementById("queueSearchInput").oninput = e => { queueSearch = e.target.value; renderQueue(); };
  document.getElementById("btnToggleGroup").onclick = () => {
    groupByGame = !groupByGame; state.settings.groupByGame = groupByGame;
    applyThemeSettings(); renderQueue(); ipc("save_settings", { groupByGame });
  };
  document.getElementById("btnCollapseAll").onclick = () => { (state.queue || []).forEach(it => { if (it.titleId) collapsedGroups.add(it.titleId); }); renderQueue(); };
  document.getElementById("btnExpandAll").onclick = () => { collapsedGroups.clear(); renderQueue(); };
  document.getElementById("btnSortDir").onclick = () => { sortAsc = !sortAsc; applyThemeSettings(); renderQueue(); };
  document.getElementById("chkHidePinned").onchange = e => { state.settings.hidePinned = e.target.checked; renderQueue(); ipc("save_settings", { hidePinned: e.target.checked }); };
  document.getElementById("btnColumnsModal").onclick = openColumnsModal;
  document.getElementById("manualPortInput").onchange = e => {
    const val = Math.max(0, Math.min(65535, Number(e.target.value || 0)));
    state.settings.manualPort = val;
    if (val > 0) state.settings.transportMode = "manual";
    ipc("save_settings", { manualPort: val, transportMode: state.settings.transportMode });
  };
  document.getElementById("chkOverwrite").onchange = e => {
    state.settings.overwriteInstalled = e.target.checked;
    document.getElementById("chkSetOverwrite").checked = e.target.checked;
    ipc("save_settings", { overwriteInstalled: e.target.checked });
  };
  document.getElementById("chkSetOverwrite").onchange = e => {
    state.settings.overwriteInstalled = e.target.checked;
    document.getElementById("chkOverwrite").checked = e.target.checked;
    ipc("save_settings", { overwriteInstalled: e.target.checked });
  };
  document.getElementById("chkAutoBackport").onchange = e => {
    state.settings.autoBackportSmall = e.target.checked;
    document.getElementById("chkSetAutoBp").checked = e.target.checked;
    ipc("save_settings", { autoBackportSmall: e.target.checked });
  };
  document.getElementById("chkSetAutoBp").onchange = e => {
    state.settings.autoBackportSmall = e.target.checked;
    document.getElementById("chkAutoBackport").checked = e.target.checked;
    ipc("save_settings", { autoBackportSmall: e.target.checked });
  };

  document.getElementById("btnSendSelected").onclick = () => {
    const ids = Array.from(document.querySelectorAll(".q-chk:checked")).map(c => c.dataset.id);
    if (!ids.length) { toast("err", t("msg_select_pkg")); return; }
    ipc("send_selected", { ids, transport: state.settings.transportMode || "auto", deleteAfter: document.getElementById("chkSenderDeleteAfter").checked });
  };
  document.getElementById("btnSendAll").onclick = () => ipc("send_all", { transport: state.settings.transportMode || "auto", deleteAfter: document.getElementById("chkSenderDeleteAfter").checked });
  document.getElementById("btnPauseAll").onclick = async () => { await ipc("pause_all"); toast("ok", t("msg_paused")); };
  document.getElementById("btnResumeAll").onclick = async () => { await ipc("resume_all"); toast("ok", t("msg_resumed")); };
  document.getElementById("btnCancelAll").onclick = async () => { await ipc("cancel_all"); toast("ok", t("msg_cancelled")); };
  document.getElementById("btnClearQueue").onclick = () => ipc("queue_clear");

  document.getElementById("btnRtSearch").onclick = runRuTrackerSearch;
  document.getElementById("rtSearchInput").onkeydown = e => { if (e.key === "Enter") runRuTrackerSearch(); };
  document.getElementById("btnRtAuth").onclick = () => ipc("open_auth_browser", { site: "rutracker", url: `${state.settings.rutrackerMirror || "https://rutracker.org"}/forum/viewforum.php?f=973` });

  document.querySelectorAll(".portal-tab").forEach(btn => btn.onclick = () => {
    document.querySelectorAll(".portal-tab").forEach(x => x.classList.remove("active"));
    btn.classList.add("active"); activePortal = btn.dataset.site; portalPage = 1; loadPortal();
  });
  document.getElementById("btnPortalSearch").onclick = () => { portalPage = 1; loadPortal(); };
  document.getElementById("portalSearchInput").onkeydown = e => { if (e.key === "Enter") { portalPage = 1; loadPortal(); } };
  document.getElementById("btnPortalPrev").onclick = () => { if (portalPage > 1) { portalPage--; loadPortal(); } };
  document.getElementById("btnPortalNext").onclick = () => { portalPage++; loadPortal(); };
  document.getElementById("btnPshomeLogout").onclick = async () => { await ipc("pshome_logout"); loadPortal(); };

  document.getElementById("btnStartDirect").onclick = () => {
    const u = document.getElementById("dlDirectUrl").value.trim();
    if (!u) return;
    ipc("start_pipeline", { title: u.split("/").pop().slice(0, 60), source: "direct", url: u, kind: u.startsWith("magnet:") ? "magnet" : u.endsWith(".torrent") ? "torrent" : "direct", deleteAfter: document.getElementById("chkPortalDeleteAfter").checked, autoInstall: true });
  };
  document.getElementById("btnFastExtract").onclick = () => ipc("pick_files", { mode: "archive" });
  document.getElementById("btnRefreshQbit").onclick = async () => {
    const r = await ipc("qbit_list");
    toast(r.ok ? "ok" : "err", r.ok ? `qBittorrent: ${(r.data || []).length}` : r.error);
  };
  document.getElementById("btnTorznabSearch").onclick = async () => {
    const q = document.getElementById("dlDirectUrl").value.trim() || "PS4";
    const r = await ipc("torznab_search", { query: q });
    toast(r.ok ? "ok" : "err", r.ok ? `Torznab: ${(r.data || []).length}` : r.error);
  };

  document.getElementById("btnLoadSaves").onclick = loadSaves;
  document.getElementById("chkSavesAll").onchange = e => document.querySelectorAll(".s-chk").forEach(c => c.checked = e.target.checked);
  document.getElementById("chkAutoBackup").onchange = e => ipc("save_settings", { autoBackupEnabled: e.target.checked, autoBackupIntervalMin: Number(document.getElementById("autoBackupInterval").value || 60) });
  document.getElementById("autoBackupInterval").onchange = e => ipc("save_settings", { autoBackupIntervalMin: Number(e.target.value || 60) });
  document.getElementById("btnBackupSelSaves").onclick = async () => {
    const sel = selectedSaves(false);
    if (!sel.length) { toast("err", t("msg_select_save")); return; }
    const r = await ipc("saves_backup", { saves: sel, asZip: true });
    toast(r.ok ? "ok" : "err", r.ok ? r.data.path : r.error);
  };
  document.getElementById("btnBackupAllSaves").onclick = async () => {
    if (!savesCache.length) await loadSaves();
    const r = await ipc("saves_backup", { saves: savesCache, asZip: true });
    toast(r.ok ? "ok" : "err", r.ok ? r.data.path : r.error);
  };
  document.getElementById("btnRestoreSave").onclick = () => ipc("pick_files", { mode: "backup" });
  document.getElementById("btnTransferSaves").onclick = () => {
    const sel = selectedSaves(false);
    if (!sel.length) { toast("err", t("msg_select_save")); return; }
    openModal(t("transfer_ps4"), `
      <input class="input" id="trTargetIp" placeholder="192.168.1.60"/>
      <input class="input" id="trTargetUid" placeholder="10000000"/>
      <label class="chk-pill"><input type="checkbox" id="trApollo"/><span>Apollo Save Tool (/data/apollo/)</span></label>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("transfer_ps4"), cls: "primary", onClick: async () => {
        const r = await ipc("saves_transfer", { targetIp: document.getElementById("trTargetIp").value.trim(), targetUserId: document.getElementById("trTargetUid").value.trim(), apolloStaging: document.getElementById("trApollo").checked, saves: sel });
        if (r.ok) { toast("ok", `${r.data.transferred} ${r.data.warning || ""}`); closeModal(); }
        else toast("err", r.error);
      } },
    ]);
  };

  document.querySelectorAll("#consoleSubTabs .sub-tab").forEach(b => b.onclick = () => switchConsoleTab(b.dataset.ctab));
  document.getElementById("btnDiscoverPs4").onclick = discoverPs4;
  document.getElementById("btnAddConsole").onclick = async () => {
    const ip = document.getElementById("manualIpInput").value.trim();
    const customPort = Number(document.getElementById("consolePortInput").value || 0);
    if (!ip) return;
    const r = await ipc("add_console_manual", { ip, customPort });
    toast(r.ok ? "ok" : "err", r.ok ? `${ip} (${portLabel(r.data.bestTransport, customPort)}:${r.data.bestPort})` : r.error);
    if (r.ok) loadConsoleApps();
  };
  document.getElementById("btnDiagnostics").onclick = async () => {
    const r = await ipc("run_diagnostics");
    if (r.ok) openModal(t("diag_btn"), `<pre class="mono" style="font-size:11.6px">${esc(JSON.stringify(r.data, null, 2))}</pre>`);
  };
  document.getElementById("btnSendPayload").onclick = () => ipc("pick_files", { mode: "payload" });
  document.getElementById("btnRefreshApps").onclick = loadConsoleApps;
  document.getElementById("btnGhRefresh").onclick = loadGoldhenReleases;
  document.getElementById("btnGhKofi").onclick = () => ipc("open_external", { url: "https://ko-fi.com/sistro/shop" });
  document.getElementById("btnGhRepo").onclick = () => ipc("open_external", { url: "https://github.com/GoldHEN/GoldHEN/releases" });
  document.getElementById("btnGhFilterAll").onclick = () => {
    goldhenFilterMyFw = false;
    document.getElementById("btnGhFilterAll").classList.add("active-toggle");
    document.getElementById("btnGhFilterMyFw").classList.remove("active-toggle");
    renderGoldhenTable();
  };
  document.getElementById("btnGhFilterMyFw").onclick = () => {
    goldhenFilterMyFw = true;
    document.getElementById("btnGhFilterMyFw").classList.add("active-toggle");
    document.getElementById("btnGhFilterAll").classList.remove("active-toggle");
    renderGoldhenTable();
  };

  document.getElementById("btnLocalUp").onclick = () => {
    const parent = localCurrentPath.replace(/[\\/][^\\/]+[\\/]?$/, "");
    loadLocalFs(parent || localCurrentPath);
  };
  document.getElementById("btnLocalGo").onclick = () => loadLocalFs(document.getElementById("localPathInput").value.trim());
  document.getElementById("btnLocalToQueue").onclick = () => {
    const pkgs = localEntriesCache.filter(e => !e.isDir && e.name.toLowerCase().endsWith(".pkg")).map(e => e.path);
    if (!pkgs.length) { toast("err", t("msg_no_results")); return; }
    ipc("add_paths", { paths: pkgs });
    switchPage("sender");
  };
  document.querySelectorAll("[data-ftp]").forEach(b => b.onclick = () => loadFtp(b.dataset.ftp));
  document.getElementById("btnFtpUp").onclick = () => {
    const p = remoteCurrentPath.replace(/\/$/, "").replace(/\/[^/]+$/, "") || "/";
    loadFtp(p.endsWith("/") ? p : `${p}/`);
  };
  document.getElementById("btnFtpGo").onclick = () => loadFtp(document.getElementById("ftpPathInput").value.trim());
  document.getElementById("btnFtpSearch").onclick = async () => {
    const pat = document.getElementById("ftpSearchInput").value.trim();
    if (!pat) return;
    const r = await ipc("ftp_search", { path: remoteCurrentPath, pattern: pat });
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_hits")} ${(r.data || []).length}` : r.error);
  };
  document.getElementById("btnFtpMkdir").onclick = () => {
    openModal(t("btn_mkdir"), `<input class="input" id="mkDirVal" placeholder="${esc(t("folder_name_ph"))}"/>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_add"), cls: "primary", onClick: async () => {
        const name = document.getElementById("mkDirVal").value.trim();
        if (!name) return;
        const base = remoteCurrentPath.replace(/\/$/, "");
        await ipc("ftp_mkdir", { path: `${base}/${name}` });
        closeModal(); loadFtp(remoteCurrentPath);
      } },
    ]);
  };

  document.getElementById("btnBpPickPkg").onclick = () => ipc("pick_files", { mode: "backportPkg" });
  document.getElementById("btnBpExtractPass").onclick = async () => {
    const p = document.getElementById("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("extract_passcode", { path: p });
    if (r.ok) { document.getElementById("bpPasscode").value = r.data.passcode; toast("ok", t("msg_passcode_ok")); }
    else toast("err", r.error);
  };
  document.getElementById("btnRunBackport").onclick = async () => {
    const p = document.getElementById("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    document.getElementById("bpStatus").textContent = t("st_BACKPORTING");
    const r = await ipc("backport_pkg", { path: p, targetFw: state.settings.myFirmware || "9.00", passcode: document.getElementById("bpPasscode").value.trim(), newTitle: document.getElementById("bpNewTitle").value.trim() });
    document.getElementById("bpStatus").textContent = r.ok ? r.data.outputPath : r.error;
  };
  document.getElementById("btnRunBackportMulti").onclick = async () => {
    const p = document.getElementById("bpPkgPath").value.trim();
    const fws = state.settings.myBackportFirmwares || [];
    if (!p || !fws.length) { toast("err", t("msg_select_pkg")); return; }
    document.getElementById("bpStatus").textContent = t("st_BACKPORTING");
    const r = await ipc("backport_pkg_multi", { path: p, targetFws: fws, passcode: document.getElementById("bpPasscode").value.trim(), newTitle: document.getElementById("bpNewTitle").value.trim() });
    document.getElementById("bpStatus").textContent = r.ok ? `${t("msg_bp_done")} ${(r.data.results || []).length}` : r.error;
  };

  document.querySelectorAll("#settingsSubTabs .sub-tab").forEach(b => b.onclick = () => switchSettingsTab(b.dataset.stab));
  document.getElementById("rngScale").oninput = e => {
    updateRangePct(e.target);
    document.getElementById("lblScaleVal").textContent = e.target.value + "%";
    document.documentElement.style.setProperty("--ui-scale", String(e.target.value / 100));
  };
  document.getElementById("rngScale").onchange = e => ipc("save_settings", { uiScale: Number(e.target.value) });
  document.getElementById("rngConns").oninput = e => { updateRangePct(e.target); document.getElementById("lblConnsVal").textContent = e.target.value; };
  document.getElementById("rngBpMaxMb").oninput = e => { updateRangePct(e.target); document.getElementById("lblBpMaxMbVal").textContent = e.target.value; };
  document.getElementById("rngConcurrent").oninput = e => { updateRangePct(e.target); document.getElementById("lblConcurrentVal").textContent = e.target.value; };
  document.getElementById("chkCloseToTray").onchange = e => ipc("save_settings", { closeToTray: e.target.checked });
  document.getElementById("btnPickDlDir").onclick = () => ipc("pick_folder", { target: "downloads" });
  document.getElementById("btnPickExDir").onclick = () => ipc("pick_folder", { target: "extract" });
  document.getElementById("btnPickSavesDir").onclick = () => ipc("pick_folder", { target: "saves" });
  document.getElementById("btnCheckUpdates").onclick = () => ipc("check_updates", { manual: true, mirror: state.settings.updateMirror || "github" });
  document.getElementById("btnOpenSgw").onclick = () => ipc("open_external", { url: "https://stormgamesworld.ru/programs?repo=STORM_PS4_PKG_SENDER" });
  document.getElementById("btnOpenGithub").onclick = () => ipc("open_external", { url: "https://github.com/ReiKatari/STORM_PS4_PKG_SENDER" });

  document.getElementById("btnSaveNetSettings").onclick = async () => {
    const mp = Math.max(0, Math.min(65535, Number(document.getElementById("setManualPort").value || 0)));
    await ipc("save_settings", {
      manualPort: mp,
      manualFtpPort: Number(document.getElementById("setFtpPort").value || 2121),
      manualPayloadPort: Number(document.getElementById("setPayloadPort").value || 9090),
      concurrentInstalls: Number(document.getElementById("rngConcurrent").value || 1),
      overwriteInstalled: document.getElementById("chkSetOverwrite").checked,
    });
    toast("ok", t("msg_saved"));
  };
  document.getElementById("btnSaveSettings").onclick = async () => {
    await ipc("save_settings", {
      httpConnections: Number(document.getElementById("rngConns").value),
      autoBackportSmall: document.getElementById("chkSetAutoBp").checked,
      autoBackportMaxMb: Number(document.getElementById("rngBpMaxMb").value),
      downloadDir: document.getElementById("setDlDir").value.trim(),
      extractDir: document.getElementById("setExDir").value.trim(),
      saveBackupDir: document.getElementById("setSavesDir").value.trim(),
      rutrackerMirror: document.getElementById("setRtMirror").value.trim(),
      qbitUrl: document.getElementById("setQbitUrl").value.trim(),
      qbitUsername: document.getElementById("setQbitUser").value.trim(),
      qbitPassword: document.getElementById("setQbitPass").value,
      torznabUrl: document.getElementById("setTorznabUrl").value.trim(),
      torznabApiKey: document.getElementById("setTorznabKey").value.trim(),
    });
    toast("ok", t("msg_saved"));
  };

  // Telemetry poll for unified 3-zone footer
  async function pollTelemetry() {
    try {
      const r = await ipc("app_telemetry");
      if (r.ok) { telemetry = r.data; renderFooter(); if (activeSettingsTab === "about") renderAboutTab(); }
    } catch (_) {}
  }

  const es = new EventSource(`/api/events${TOKEN ? "?token=" + encodeURIComponent(TOKEN) : ""}`);
  es.onmessage = ev => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.event === "state") applyState(msg.payload);
      else if (msg.event === "toast") toast(msg.payload.kind, msg.payload.text);
      else if (msg.event === "confirm_exit") showExitConfirm();
      else if (msg.event === "update_checked") {
        if (msg.payload.hasUpdate) showUpdateModal(msg.payload);
        else toast("ok", `${t("upd_up_to_date")} (${msg.payload.currentVersion})`);
      } else if (msg.event === "action" && window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
        window.StormAndroid.onAction(JSON.stringify(msg.payload));
      } else if (msg.event === "picked") {
        const parts = String(msg.payload).split(":");
        const mode = parts[1], path = parts.slice(2).join(":");
        if (mode === "backportPkg") {
          document.getElementById("bpPkgPath").value = path;
          ipc("inspect_pkg", { path }).then(r => { if (r.ok) document.getElementById("sfoOut").textContent = JSON.stringify(r.data, null, 2); });
        } else if (mode === "archive") {
          ipc("extract_archive", { path, deleteAfter: false }).then(r => toast(r.ok ? "ok" : "err", r.ok ? String(r.data.files.length) : r.error));
        } else if (mode === "payload") {
          const port = Number(document.getElementById("ghBinPortInput").value || state.settings.manualPayloadPort || 9090);
          ipc("inject_payload", { path, port }).then(r => toast(r.ok ? "ok" : "err", r.ok ? `${r.data.bytesSent} ${t("unit_b")}` : r.error));
        } else if (mode === "backup") {
          openModal(t("restore"), `<input class="input" id="resUid" value="10000000" placeholder="${esc(t("uid_ps4_ph"))}"/>`, [
            { label: t("cancel"), onClick: closeModal },
            { label: t("restore"), cls: "primary", onClick: async () => {
              const uid = document.getElementById("resUid").value.trim();
              if (!uid) return;
              const r = await ipc("saves_restore", { backupPath: path, targetUserId: uid });
              toast(r.ok ? "ok" : "err", r.ok ? String(r.data.restored) : r.error);
              closeModal();
            } },
          ]);
        }
      }
    } catch (_) {}
  };

  ipc("get_state").then(r => { if (r.ok) { applyState(r.data); pollTelemetry(); } });
  setInterval(pollTelemetry, 5000);
})();
