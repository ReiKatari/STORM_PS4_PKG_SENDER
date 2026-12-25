// STORM PS4 PKG SENDER - STORM AURORA FLUID Frontend Controller
(function () {
  const qs = new URLSearchParams(location.search);
  const TOKEN = qs.get("token") || "";
  let state = {
    settings: {
      language: "ru", theme: "midnight", accent: "#8B5CF6", font: "Inter",
      uiScale: 100, myFirmware: "9.00", autoBackportSmall: true, autoBackportMaxMb: 25,
      groupByGame: true, tourCompleted: true,
    },
    queue: [], pipelineJobs: [], firmwares: [], logs: [], pshomeLoggedIn: false,
  };
  let activePage = "sender";
  let activePortal = "dlpsgame";
  let portalPage = 1;
  let savesCache = [];
  let speedHistory = new Array(32).fill(0);
  let queueSearch = "";
  let sortField = "default";
  let sortAsc = true;
  let groupByGame = true;
  let collapsedGroups = new Set();
  let autoTourPrompted = false;

  const THEMES = [
    ["midnight", "MIDNIGHT"], ["night", "NIGHT (OLED)"], ["dark", "DARK"],
    ["day", "DAY"], ["fantasy", "FANTASY"], ["cyberpunk", "CYBERPUNK"],
    ["warhammer", "WARHAMMER 40K"], ["elemental", "ELEMENTAL"], ["storm", "STORM"],
  ];
  const ACCENTS = [
    "#8B5CF6", "#06B6D4", "#3B82F6", "#6366F1", "#14B8A6", "#10B981", "#84CC16",
    "#F59E0B", "#F97316", "#EF4444", "#F43F5E", "#EC4899", "#E2E8F0",
  ];
  const FONTS = [
    "Inter", "Plus Jakarta Sans", "Geist Sans", "Manrope", "Outfit",
    "Montserrat", "Rubik", "Orbitron", "JetBrains Mono", "Fira Code",
  ];

  const SVG = {
    play: '<svg viewBox="0 0 24 24"><polygon points="6 4 20 12 6 20 6 4" fill="currentColor" stroke="none"/></svg>',
    pause: '<svg viewBox="0 0 24 24"><rect x="6" y="4" width="4" height="16" fill="currentColor" stroke="none"/><rect x="14" y="4" width="4" height="16" fill="currentColor" stroke="none"/></svg>',
    stop: '<svg viewBox="0 0 24 24"><rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor" stroke="none"/></svg>',
    edit: '<svg viewBox="0 0 24 24"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/></svg>',
    x: '<svg viewBox="0 0 24 24"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>',
    chev: '<svg viewBox="0 0 24 24" style="width:12px;height:12px"><polyline points="9 18 15 12 9 6" fill="none" stroke="currentColor" stroke-width="2.5"/></svg>',
  };

  const NAV = [
    { id: "sender", key: "nav_sender", bg: "linear-gradient(135deg,#8b5cf6,#06b6d4)", svg: '<path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/>' },
    { id: "rutracker", key: "nav_rutracker", bg: "linear-gradient(135deg,#3b82f6,#1d4ed8)", svg: '<circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>' },
    { id: "portals", key: "nav_portals", bg: "linear-gradient(135deg,#ec4899,#8b5cf6)", svg: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18"/>' },
    { id: "downloads", key: "nav_downloads", bg: "linear-gradient(135deg,#10b981,#06b6d4)", svg: '<path d="M12 3v12"/><path d="M7 10l5 5 5-5"/><path d="M5 21h14"/>' },
    { id: "saves", key: "nav_saves", bg: "linear-gradient(135deg,#f59e0b,#f97316)", svg: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/>' },
    { id: "console", key: "nav_console", bg: "linear-gradient(135deg,#6366f1,#a855f7)", svg: '<rect x="2" y="6" width="20" height="12" rx="3"/><line x1="6" y1="12" x2="10" y2="12"/><line x1="8" y1="10" x2="8" y2="14"/><circle cx="16" cy="11" r="1"/><circle cx="18" cy="13" r="1"/>' },
    { id: "ftp", key: "nav_ftp", bg: "linear-gradient(135deg,#14b8a6,#0ea5e9)", svg: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>' },
    { id: "backport", key: "nav_backport", bg: "linear-gradient(135deg,#ef4444,#f97316)", svg: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>' },
    { id: "settings", key: "nav_settings", bg: "linear-gradient(135deg,#64748b,#334155)", svg: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06-2 2-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21h-2.8v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06-2-2 .06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3v-2.8h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06 2-2 .06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3h2.8v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06 2 2-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21v2.8h-.09a1.65 1.65 0 0 0-1.51 1z"/>' },
  ];

  const lang = () => state.settings.language || "ru";
  const t = k => window.StormI18n.t(lang(), k);
  const esc = s => String(s || "").replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const fmtBytes = b => {
    const n = Number(b || 0);
    if (n >= 1073741824) return (n / 1073741824).toFixed(2) + " " + t("unit_gb");
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " " + t("unit_mb");
    if (n >= 1024) return (n / 1024).toFixed(0) + " " + t("unit_kb");
    return n + " " + t("unit_b");
  };
  const catLabel = c => t(`cat_${c || "GAME"}`);
  const stLabel = s => t(`st_${s || "IDLE"}`);
  const stageLabel = s => t(`stage_${s || "queued"}`);
  const portLabel = m => (!m || m === "auto") ? t("port_auto") : m.toUpperCase();
  const proxyCover = (site, url) => {
    if (!url) return "/assets/icon_128.png";
    if (url.startsWith("/") || url.startsWith("data:")) return url;
    return `/api/img-proxy?site=${encodeURIComponent(site || "")}&url=${encodeURIComponent(url)}`;
  };
  const fwNum = s => parseFloat(String(s || "0").replace(/[^0-9.]/g, "")) || 0;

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

  function openModal(title, bodyHtml, buttons = []) {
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
  document.getElementById("modalBackdrop").addEventListener("click", e => { if (e.target.id === "modalBackdrop") closeModal(); });
  document.addEventListener("keydown", e => {
    if (e.key === "Escape") {
      if (window.StormTour && window.StormTour.isActive()) window.StormTour.stop();
      else if (!document.getElementById("modalBackdrop").classList.contains("hidden")) closeModal();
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
    const h = hex.replace("#", "");
    const n = parseInt(h.length === 3 ? h.split("").map(x => x + x).join("") : h, 16);
    return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
  }

  function applyThemeSettings() {
    const s = state.settings;
    document.body.className = `theme-${s.theme || "midnight"}`;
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
  }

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
    const activeCon = (state.settings.consoles || []).find(c => c.id === state.settings.activeConsoleId) || (state.settings.consoles || [])[0];
    const st = document.createElement("div");
    st.className = "sidebar-status";
    st.innerHTML = activeCon
      ? `<div><span class="dot ok" style="display:inline-block;margin-inline-end:6px"></span><b>${esc(activeCon.ip)}</b></div><div class="muted">${esc(activeCon.model || "PS4")} · ${esc(t("fw_short"))} ${esc(activeCon.firmware || "-")}</div>`
      : `<div><span class="dot" style="display:inline-block;margin-inline-end:6px"></span><span>${esc(t("status_offline"))}</span></div>`;
    nav.appendChild(st);
  }

  function switchPage(pageId) {
    activePage = pageId;
    document.querySelectorAll(".page").forEach(p => p.classList.remove("active"));
    const target = document.getElementById(`page-${pageId}`);
    if (target) target.classList.add("active");
    renderSidebar();
    if (pageId === "portals") loadPortal();
  }

  function sortItems(items) {
    const catRank = c => ({ GAME: 0, UPDATE: 1, DLC: 2, THEME: 3 }[c] ?? 4);
    const stRank = s => ({ INSTALLING: 0, BACKPORTING: 1, QUEUED: 2, PAUSED: 3, IDLE: 4, INSTALLED: 5, CANCELLED: 6, ERROR: 7 }[s] ?? 8);
    const dir = sortAsc ? 1 : -1;
    return items.slice().sort((a, b) => {
      if (sortField === "title") return dir * (a.alias || a.title || "").localeCompare(b.alias || b.title || "");
      if (sortField === "size") return dir * ((a.sizeBytes || 0) - (b.sizeBytes || 0));
      if (sortField === "type") return dir * (catRank(a.category) - catRank(b.category));
      if (sortField === "fw") return dir * (fwNum(a.minFw) - fwNum(b.minFw));
      if (sortField === "status") return dir * (stRank(a.status) - stRank(b.status));
      return (catRank(a.category) - catRank(b.category)) || (a.alias || a.title || "").localeCompare(b.alias || b.title || "");
    });
  }

  function statusBadge(st) {
    const cls = st === "INSTALLED" ? "ok" : (st === "ERROR" || st === "CANCELLED") ? "err" : (st === "INSTALLING" || st === "BACKPORTING") ? "cyan" : st === "PAUSED" ? "amber" : "";
    return `<span class="badge ${cls}">${esc(stLabel(st))}</span>`;
  }

  function catBadge(cat) {
    const cls = cat === "GAME" ? "" : cat === "UPDATE" ? "cyan" : cat === "DLC" ? "amber" : "";
    return `<span class="badge ${cls}">${esc(catLabel(cat))}</span>`;
  }

  function renderFileRow(it, isChild = false) {
    return `<tr class="${isChild ? "child-row" : ""}">
      <td class="c-center"><input type="checkbox" class="q-chk" data-id="${esc(it.id)}"/></td>
      <td class="c-center"><img class="pkg-icon ${isChild ? "sm" : ""}" src="/api/pkg-icon/${esc(it.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>
      <td class="${isChild ? "child-indent" : ""}"><div style="font-weight:700">${esc(it.alias || it.title)}</div><div class="muted mono" style="font-size:10.5px">${esc(it.fileName)}</div>${it.message ? `<div style="font-size:10.5px;color:var(--amber)">${esc(it.message)}</div>` : ""}</td>
      <td class="c-center mono nowrap">${esc(it.titleId)}</td>
      <td class="c-center">${catBadge(it.category)}</td>
      <td class="c-center mono nowrap">${esc(it.minFw || "-")}</td>
      <td class="c-center mono nowrap">${fmtBytes(it.sizeBytes)}</td>
      <td class="c-center">${statusBadge(it.status)}</td>
      <td class="c-center nowrap">
        <div class="act-row">
          <button class="icon-btn play" data-start="${esc(it.id)}" title="${esc(t("tip_start"))}">${SVG.play}</button>
          <button class="icon-btn pause" data-pause="${esc(it.id)}" title="${esc(t("tip_pause"))}">${SVG.pause}</button>
          <button class="icon-btn cancel" data-cancel="${esc(it.id)}" title="${esc(t("tip_cancel"))}">${SVG.stop}</button>
          <button class="icon-btn edit" data-rename="${esc(it.id)}" title="${esc(t("tip_rename"))}">${SVG.edit}</button>
          <button class="icon-btn del" data-rm="${esc(it.id)}" title="${esc(t("tip_remove"))}">${SVG.x}</button>
        </div>
      </td>
    </tr>`;
  }

  function renderQueue() {
    const tb = document.getElementById("queueTbody");
    const rawQ = state.queue || [];
    const totalSz = rawQ.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const activeSpeed = rawQ.reduce((s, i) => s + (i.status === "INSTALLING" ? Number(i.speedMbps || 0) : 0), 0);
    document.getElementById("statQueueCount").textContent = rawQ.length;
    document.getElementById("statQueueSize").textContent = fmtBytes(totalSz);
    document.getElementById("statSpeed").textContent = `${activeSpeed.toFixed(activeSpeed > 0 ? 1 : 0)} ${t("unit_mbs")}`;

    const activeCon = (state.settings.consoles || []).find(c => c.id === state.settings.activeConsoleId) || (state.settings.consoles || [])[0];
    const pillDot = document.getElementById("pillDot");
    const pillText = document.getElementById("pillText");
    if (activeCon) {
      pillDot.classList.add("ok");
      pillText.textContent = `${activeCon.ip} (${t("fw_short")} ${activeCon.firmware || "-"})`;
      document.getElementById("statConsolePort").textContent = portLabel(state.settings.transportMode);
    } else {
      pillDot.classList.remove("ok");
      pillText.textContent = t("discover_ps4");
      document.getElementById("statConsolePort").textContent = portLabel(state.settings.transportMode);
    }

    const qStr = queueSearch.trim().toLowerCase();
    const filtered = rawQ.filter(it => {
      if (!qStr) return true;
      return `${it.title} ${it.alias} ${it.titleId} ${it.fileName} ${it.category}`.toLowerCase().includes(qStr);
    });

    if (!filtered.length) {
      tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(qStr ? t("msg_no_results") : t("empty_queue"))}</td></tr>`;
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
          : sorted.every(x => x.status === "INSTALLED") ? "INSTALLED"
          : sorted.some(x => x.status === "ERROR") ? "ERROR"
          : "IDLE";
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
        if (g.items.length === 1) {
          html += renderFileRow(g.items[0], false);
          continue;
        }
        const open = !collapsedGroups.has(g.tid);
        const cntText = window.StormI18n.pluralFiles(lang(), g.items.length);
        html += `<tr class="group-row" data-gtid="${esc(g.tid)}">
          <td class="c-center"><span class="grp-chevron ${open ? "open" : ""}" data-gtoggle="${esc(g.tid)}">${SVG.chev}</span></td>
          <td class="c-center"><img class="pkg-icon" src="/api/pkg-icon/${esc(g.base.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>
          <td><div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap"><span>${esc(g.base.alias || g.base.title)}</span><span class="badge">${esc(cntText)}</span></div></td>
          <td class="c-center mono nowrap">${esc(g.tid)}</td>
          <td class="c-center">${catBadge(g.base.category)}</td>
          <td class="c-center mono nowrap">${esc(g.maxFw || "-")}</td>
          <td class="c-center mono nowrap">${fmtBytes(g.sz)}</td>
          <td class="c-center">${statusBadge(g.st)}</td>
          <td class="c-center nowrap">
            <div class="act-row">
              <button class="icon-btn play" data-gstart="${esc(g.tid)}" title="${esc(t("tip_start_group"))}">${SVG.play}</button>
              <button class="icon-btn pause" data-gpause="${esc(g.tid)}" title="${esc(t("tip_pause_group"))}">${SVG.pause}</button>
              <button class="icon-btn cancel" data-gcancel="${esc(g.tid)}" title="${esc(t("tip_cancel_group"))}">${SVG.stop}</button>
            </div>
          </td>
        </tr>`;
        if (open) {
          html += g.items.map(it => renderFileRow(it, true)).join("");
        }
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
    tb.querySelectorAll("[data-rm]").forEach(b => b.onclick = () => ipc("queue_remove", { id: b.dataset.rm }));
    tb.querySelectorAll("[data-rename]").forEach(b => b.onclick = () => {
      const item = rawQ.find(x => x.id === b.dataset.rename);
      if (item) openRenameModal(item);
    });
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
    if (!list.length) {
      tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("empty_pipeline"))}</td></tr>`;
      return;
    }
    tb.innerHTML = list.map(j => `
      <tr>
        <td><b>${esc(j.title)}</b>${j.error ? `<div style="color:var(--err);font-size:11px">${esc(j.error)}</div>` : ""}</td>
        <td class="c-center"><span class="badge">${esc(j.source)}</span></td>
        <td class="c-center"><span class="badge ${j.stage === "done" ? "ok" : j.stage === "error" ? "err" : "cyan"}">${esc(stageLabel(j.stage))}</span></td>
        <td style="width:200px"><div class="prog-track"><div class="prog-fill" style="width:${Math.min(100, j.progress || 0)}%"></div></div><div class="muted mono c-center" style="font-size:10.5px">${(j.progress || 0).toFixed(1)}% · ${fmtBytes(j.downloadedBytes)} / ${fmtBytes(j.totalBytes)}</div></td>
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
    canvas.height = Math.max(40, rect.height);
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

  async function runRuTrackerSearch() {
    const q = document.getElementById("rtSearchInput").value.trim();
    const tb = document.getElementById("rtTbody");
    tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("msg_loading_rt"))}</td></tr>`;
    const r = await ipc("rutracker_search", { query: q });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    if (r.data.needsBrowser) {
      tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("btn_auth_cf"))}</td></tr>`;
      return;
    }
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
        ipc("open_auth_browser", { site: "rutracker", url: `https://rutracker.org/forum/viewtopic.php?t=${b.dataset.rtDl}` });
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
        ipc("open_external", { url: `https://rutracker.org/forum/viewtopic.php?t=${b.dataset.rtDl}` });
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
    if (r.data.needsAuth) {
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("auth_title"))}</div>`;
      showPshomeAuthModal();
      return;
    }
    const games = r.data.games || [];
    if (!games.length) { grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_no_results"))}</div>`; return; }
    grid.innerHTML = games.map(g => `
      <div class="game-card" data-purl="${esc(g.url)}">
        <img class="game-cover" src="${esc(proxyCover(activePortal, g.coverUrl))}" loading="lazy" onerror="this.src='/assets/icon_128.png'"/>
        <div class="game-body">
          <div class="game-title">${esc(g.title)}</div>
          <div class="game-meta">
            ${g.titleId ? `<span class="badge">${esc(g.titleId)}</span>` : ""}
            ${g.firmware ? `<span class="badge cyan">${esc(g.firmware)}+</span>` : ""}
            ${g.hasRus ? `<span class="badge ok">RUS</span>` : ""}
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
      <div class="card" style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:9px 12px">
        <div><b>${esc(l.label)}</b><div class="muted mono" style="font-size:10.5px">${esc(l.provider)} · ${esc(l.kind)}</div></div>
        <div style="display:flex;gap:6px">
          <button class="btn sm primary" data-dl-idx="${i}">${esc(t("download"))}</button>
          <button class="btn sm" data-ext-idx="${i}">↗</button>
        </div>
      </div>`).join("") || `<div class="empty-state">${esc(t("msg_no_results"))}</div>`;
    openModal(d.title || "PS4", `
      <div style="display:flex;gap:12px">
        ${d.coverUrl ? `<img src="${esc(proxyCover(activePortal, d.coverUrl))}" style="width:110px;border-radius:10px;object-fit:cover"/>` : ""}
        <div style="display:flex;flex-direction:column;gap:5px">
          <div>${d.titleId ? `<span class="badge">${esc(d.titleId)}</span>` : ""} ${d.firmware ? `<span class="badge cyan">${esc(t("fw_short"))} ${esc(d.firmware)}+</span>` : ""} ${d.region ? `<span class="badge">${esc(d.region)}</span>` : ""}</div>
          <div class="muted" style="font-size:12px">${esc(d.languages)}</div>
          <div class="muted" style="font-size:11.5px">${esc(d.description)}</div>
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
    if (!r.ok || !(r.data || []).length) {
      card.innerHTML = `<span style="color:var(--amber)">${esc(t("msg_no_ps4"))}</span>`;
      return;
    }
    card.innerHTML = (r.data || []).map(c => `
      <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:4px 0">
        <div>
          <b>${esc(c.model || "PS4")} · ${esc(c.ip)}</b>
          <span class="badge cyan">${esc(t("fw_short"))} ${esc(c.firmware || "-")}</span>
          <span class="badge ok">${esc(portLabel(c.bestTransport))}:${c.bestPort}</span>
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
          <button class="btn sm" data-cren="${esc(tid)}" data-cname="${esc(a.title)}">${esc(t("rename_game"))}</button>
          <button class="btn sm danger" data-cdel="${esc(tid)}">${esc(t("btn_delete"))}</button>
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="6" class="empty-state">${esc(t("empty_apps"))}</td></tr>`;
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

  async function loadFtp(path) {
    document.getElementById("ftpPathInput").value = path;
    const tb = document.getElementById("ftpTbody");
    const r = await ipc("ftp_list", { path });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    const list = r.data || [];
    tb.innerHTML = list.map(e => `
      <tr>
        <td><b>${e.isDir ? "📁 " : "📄 "}${esc(e.name)}</b></td>
        <td class="c-center">${e.isDir ? "DIR" : "FILE"}</td>
        <td class="c-center mono">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center mono">${esc(e.modified)}</td>
        <td class="c-center nowrap">
          ${e.isDir ? `<button class="btn sm" data-fopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          <button class="btn sm danger" data-fdel="${esc(e.path)}" data-fdir="${e.isDir}">✕</button>
        </td>
      </tr>`).join("");
    tb.querySelectorAll("[data-fopen]").forEach(b => b.onclick = () => loadFtp(b.dataset.fopen));
    tb.querySelectorAll("[data-fdel]").forEach(b => b.onclick = async () => {
      await ipc("ftp_delete", { path: b.dataset.fdel, isDir: b.dataset.fdir === "true" });
      loadFtp(path);
    });
  }

  function renderSettingsControls() {
    const s = state.settings;
    renderDropdown("ddLangWrap", window.StormI18n.LANGS.map(l => ({ value: l.code, label: l.name })), s.language, v => {
      s.language = v; applyThemeSettings(); renderQueue(); renderPipeline(); renderSettingsControls(); ipc("save_settings", { language: v });
      if (window.StormTour.isActive()) window.StormTour.renderStep();
    });
    renderDropdown("ddThemeWrap", THEMES.map(([v, l]) => ({ value: v, label: l })), s.theme, v => {
      s.theme = v; applyThemeSettings(); ipc("save_settings", { theme: v });
    });
    renderDropdown("ddFontWrap", FONTS.map(f => ({ value: f, label: f })), s.font, v => {
      s.font = v; applyThemeSettings(); ipc("save_settings", { font: v });
    });
    renderDropdown("ddTransportWrap", [
      { value: "auto", label: t("auto_transport") },
      { value: "storm", label: "STORM (12813)" },
      { value: "pkgflow", label: "PackageFlow (12801)" },
      { value: "rpi", label: "RPI (12800)" },
      { value: "payload", label: "Payload (9090)" },
    ], s.transportMode || "auto", v => { s.transportMode = v; renderQueue(); ipc("save_settings", { transportMode: v }); });
    renderDropdown("ddSortWrap", [
      { value: "default", label: t("sort_default") },
      { value: "title", label: t("sort_title") },
      { value: "size", label: t("sort_size") },
      { value: "type", label: t("sort_type") },
      { value: "fw", label: t("sort_fw") },
      { value: "status", label: t("sort_status") },
    ], sortField, v => { sortField = v; renderQueue(); });
    renderDropdown("ddProfileWrap", [
      { value: "turbo", label: t("prof_turbo") },
      { value: "balanced", label: t("prof_balanced") },
      { value: "eco", label: t("prof_eco") },
    ], s.extractProfile || "turbo", v => { s.extractProfile = v; ipc("save_settings", { extractProfile: v }); });
    const fwOpts = (state.firmwares || []).map(f => ({ value: f, label: `${t("fw_short")} ${f}` }));
    renderDropdown("ddBpFwWrap", fwOpts, s.myFirmware || "9.00", v => { s.myFirmware = v; ipc("save_settings", { myFirmware: v }); });
    renderDropdown("ddMyFwWrap", fwOpts, s.myFirmware || "9.00", v => { s.myFirmware = v; ipc("save_settings", { myFirmware: v }); });

    const sw = document.getElementById("accentSwatches");
    sw.innerHTML = ACCENTS.map(c => `<div class="swatch ${s.accent === c ? "sel" : ""}" style="background:${c};color:${c}" data-acc="${c}"></div>`).join("");
    sw.querySelectorAll("[data-acc]").forEach(el => el.onclick = () => {
      s.accent = el.dataset.acc; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { accent: s.accent });
    });

    document.getElementById("rngScale").value = s.uiScale || 100;
    document.getElementById("lblScaleVal").textContent = `${s.uiScale || 100}%`;
    document.getElementById("rngConns").value = s.httpConnections || 16;
    document.getElementById("lblConnsVal").textContent = String(s.httpConnections || 16);
    document.getElementById("chkCloseToTray").checked = s.closeToTray !== false;
    document.getElementById("chkAutoBackport").checked = s.autoBackportSmall !== false;
    document.getElementById("chkSetAutoBp").checked = s.autoBackportSmall !== false;
    document.getElementById("rngBpMaxMb").value = s.autoBackportMaxMb || 25;
    document.getElementById("lblBpMaxMbVal").textContent = String(s.autoBackportMaxMb || 25);
    document.getElementById("setDlDir").value = s.downloadDir || "";
    document.getElementById("setExDir").value = s.extractDir || "";
    document.getElementById("setSavesDir").value = s.saveBackupDir || "";
    document.getElementById("setRtMirror").value = s.rutrackerMirror || "https://rutracker.org";
    document.getElementById("setQbitUrl").value = s.qbitUrl || "";
    document.getElementById("setQbitUser").value = s.qbitUsername || "";
    document.getElementById("setTorznabUrl").value = s.torznabUrl || "";
    document.getElementById("setTorznabKey").value = s.torznabApiKey || "";
    document.getElementById("logsPre").textContent = (state.logs || []).join("\n");
  }

  function startTour() {
    window.StormTour.start({
      getLang: lang,
      switchPage,
      onComplete: () => {
        state.settings.tourCompleted = true;
        ipc("save_settings", { tourCompleted: true });
      },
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
  document.getElementById("tbDrag").onmousedown = () => ipc("window_cmd", { action: "drag" });
  document.querySelectorAll("[data-resize]").forEach(el => el.onmousedown = () => ipc("window_cmd", { action: el.dataset.resize }));
  document.getElementById("btnMin").onclick = () => ipc("window_cmd", { action: "minimize" });
  document.getElementById("btnMax").onclick = () => ipc("window_cmd", { action: "maximize" });
  document.getElementById("btnClose").onclick = () => ipc("window_cmd", { action: "close" });
  document.getElementById("btnConsolePill").onclick = () => switchPage("console");
  document.getElementById("btnOpenGuide").onclick = startTour;
  document.getElementById("btnStartTour").onclick = startTour;
  document.getElementById("btnOpenRefGuide").onclick = () => openModal(t("btn_guide_ref"), window.StormGuide(lang()));

  document.getElementById("btnAddPkg").onclick = () => ipc("pick_files", { mode: "pkg" });
  document.getElementById("btnAddFolder").onclick = () => ipc("pick_folder", { target: "pkgs" });
  document.getElementById("queueSearchInput").oninput = e => { queueSearch = e.target.value; renderQueue(); };
  document.getElementById("btnToggleGroup").onclick = () => {
    groupByGame = !groupByGame;
    state.settings.groupByGame = groupByGame;
    applyThemeSettings();
    renderQueue();
    ipc("save_settings", { groupByGame });
  };
  document.getElementById("btnCollapseAll").onclick = () => {
    (state.queue || []).forEach(it => { if (it.titleId) collapsedGroups.add(it.titleId); });
    renderQueue();
  };
  document.getElementById("btnExpandAll").onclick = () => { collapsedGroups.clear(); renderQueue(); };
  document.getElementById("btnSortDir").onclick = () => { sortAsc = !sortAsc; applyThemeSettings(); renderQueue(); };
  document.querySelectorAll("#queueTableWrap th.sortable").forEach(th => th.onclick = () => {
    const f = th.dataset.sort;
    if (sortField === f) sortAsc = !sortAsc;
    else { sortField = f; sortAsc = true; }
    applyThemeSettings();
    renderQueue();
  });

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
  document.getElementById("rngBpMaxMb").oninput = e => document.getElementById("lblBpMaxMbVal").textContent = e.target.value;

  document.getElementById("chkQueueAll").onchange = e => document.querySelectorAll(".q-chk").forEach(c => c.checked = e.target.checked);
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
    btn.classList.add("active");
    activePortal = btn.dataset.site;
    portalPage = 1;
    loadPortal();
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

  document.getElementById("btnDiscoverPs4").onclick = discoverPs4;
  document.getElementById("btnAddConsole").onclick = async () => {
    const ip = document.getElementById("manualIpInput").value.trim();
    if (!ip) return;
    const r = await ipc("add_console_manual", { ip });
    toast(r.ok ? "ok" : "err", r.ok ? `${ip} (${portLabel(r.data.bestTransport)}:${r.data.bestPort})` : r.error);
    if (r.ok) loadConsoleApps();
  };
  document.getElementById("btnDiagnostics").onclick = async () => {
    const r = await ipc("run_diagnostics");
    if (r.ok) openModal(t("diag_btn"), `<pre class="mono" style="font-size:12px">${esc(JSON.stringify(r.data, null, 2))}</pre>`);
  };
  document.getElementById("btnSendPayload").onclick = () => ipc("pick_files", { mode: "payload" });
  document.getElementById("btnRefreshApps").onclick = loadConsoleApps;

  document.querySelectorAll("[data-ftp]").forEach(b => b.onclick = () => loadFtp(b.dataset.ftp));
  document.getElementById("btnFtpGo").onclick = () => loadFtp(document.getElementById("ftpPathInput").value.trim());
  document.getElementById("btnFtpMkdir").onclick = async () => {
    const name = prompt(t("btn_mkdir"));
    if (!name) return;
    const base = document.getElementById("ftpPathInput").value.replace(/\/$/, "");
    await ipc("ftp_mkdir", { path: `${base}/${name}` });
    loadFtp(document.getElementById("ftpPathInput").value);
  };

  document.getElementById("btnBpPickPkg").onclick = () => ipc("pick_files", { mode: "backportPkg" });
  document.getElementById("btnRunBackport").onclick = async () => {
    const p = document.getElementById("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    document.getElementById("bpStatus").textContent = t("st_BACKPORTING");
    const r = await ipc("backport_pkg", { path: p, targetFw: state.settings.myFirmware || "9.00", passcode: document.getElementById("bpPasscode").value.trim(), newTitle: document.getElementById("bpNewTitle").value.trim() });
    document.getElementById("bpStatus").textContent = r.ok ? `${r.data.outputPath}` : `${r.error}`;
  };

  document.getElementById("rngScale").oninput = e => {
    document.getElementById("lblScaleVal").textContent = e.target.value + "%";
    document.documentElement.style.setProperty("--ui-scale", String(e.target.value / 100));
  };
  document.getElementById("rngConns").oninput = e => document.getElementById("lblConnsVal").textContent = e.target.value;
  document.getElementById("btnPickDlDir").onclick = () => ipc("pick_folder", { target: "downloads" });
  document.getElementById("btnPickExDir").onclick = () => ipc("pick_folder", { target: "extract" });
  document.getElementById("btnPickSavesDir").onclick = () => ipc("pick_folder", { target: "saves" });
  document.getElementById("btnCheckUpdates").onclick = () => ipc("check_updates");
  document.getElementById("btnSaveSettings").onclick = async () => {
    await ipc("save_settings", {
      uiScale: Number(document.getElementById("rngScale").value),
      httpConnections: Number(document.getElementById("rngConns").value),
      closeToTray: document.getElementById("chkCloseToTray").checked,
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

  const es = new EventSource(`/api/events${TOKEN ? "?token=" + encodeURIComponent(TOKEN) : ""}`);
  es.onmessage = ev => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.event === "state") applyState(msg.payload);
      else if (msg.event === "toast") toast(msg.payload.kind, msg.payload.text);
      else if (msg.event === "update_checked" && msg.payload.hasUpdate) {
        const u = msg.payload;
        openModal(`STORM PS4 PKG SENDER ${u.latestVersion}`, `<div class="muted">${esc(u.currentVersion)} -> ${esc(u.latestVersion)}</div><pre class="mono muted" style="font-size:11px;max-height:220px;overflow:auto">${esc(u.releaseNotes.slice(0, 1200))}</pre>`, [
          { label: t("later"), onClick: closeModal },
          { label: t("update"), cls: "primary", onClick: () => { ipc("download_update", { url: u.downloadUrl, assetName: u.assetName }); closeModal(); } },
        ]);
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
          ipc("inject_payload", { path, port: 9090 }).then(r => toast(r.ok ? "ok" : "err", r.ok ? `${r.data.bytesSent} ${t("unit_b")}` : r.error));
        } else if (mode === "backup") {
          const uid = prompt("User ID (PS4):", "10000000");
          if (uid) ipc("saves_restore", { backupPath: path, targetUserId: uid }).then(r => toast(r.ok ? "ok" : "err", r.ok ? String(r.data.restored) : r.error));
        }
      }
    } catch (_) {}
  };

  ipc("get_state").then(r => { if (r.ok) applyState(r.data); });
})();
