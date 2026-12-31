// STORM PS4 PKG SENDER - PS4 / PS4 Pro Remote Play Client (WebCodecs H.264 + Opus + Gamepad + Mobile DS4 Touch Overlay)
(function () {
  const BTN = {
    CROSS: 1 << 0,
    CIRCLE: 1 << 1,
    SQUARE: 1 << 2,
    TRIANGLE: 1 << 3,
    DPAD_LEFT: 1 << 4,
    DPAD_RIGHT: 1 << 5,
    DPAD_UP: 1 << 6,
    DPAD_DOWN: 1 << 7,
    L1: 1 << 8,
    R1: 1 << 9,
    L3: 1 << 10,
    R3: 1 << 11,
    OPTIONS: 1 << 12,
    SHARE: 1 << 13,
    TOUCHPAD: 1 << 14,
    PS: 1 << 15,
  };

  let deps = null;
  let initialized = false;
  let ws = null;
  let wsReconnectTimer = null;
  let videoDecoder = null;
  let videoConfiguredCodec = "";
  let waitingForKey = true;
  let audioDecoder = null;
  let audioCtx = null;
  let gainNode = null;
  let nextAudioTime = 0;
  let muted = false;
  let volume = 0.85;
  let streamState = "idle"; // idle | connecting | streaming | error
  let selectedProfileId = "";
  let discoveredHosts = [];
  let rpQuality = "720p";
  let rpFps = 60;
  let rpBitrate = 12000;
  let showHud = true;
  let showTouch = false;
  let touchOpacity = 72;
  let touchScale = 100;
  let inputLoopTimer = null;
  let lastReportSig = "";
  let gamepadConnectedName = "";
  let localFramesDrawn = 0;
  let localFpsTs = 0;
  let localMeasuredFps = 0;
  let latestTelemetry = { width: 0, height: 0, fps: 0, bitrateKbps: 0, lossPct: 0, serverType: "PS4" };

  // Input layers merged together at 125 Hz (Gamepad + Keyboard + Mobile Touch)
  const kbState = { buttons: 0, lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0 };
  const touchState = {
    buttons: 0,
    lx: 0,
    ly: 0,
    rx: 0,
    ry: 0,
    l2: 0,
    r2: 0,
    touches: [
      { active: false, id: 1, x: 0, y: 0 },
      { active: false, id: 2, x: 0, y: 0 },
    ],
  };
  const pressedKeys = new Set();

  const $ = id => document.getElementById(id);
  const t = k => (deps ? deps.t(k) : k);
  const esc = s => (deps ? deps.esc(s) : String(s || ""));
  const ipc = (c, p) => (deps ? deps.ipc(c, p) : Promise.resolve({ ok: false, error: "Not initialized" }));
  const toast = (k, m) => deps && deps.toast(k, m);
  const getState = () => (deps ? deps.getState() : {});
  const isTouchDevice = () =>
    (getState().platform === "android") ||
    (typeof navigator !== "undefined" && navigator.maxTouchPoints > 0 && window.innerWidth <= 1180);

  function notifyAndroidRemotePlay(active) {
    if (window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
      try {
        window.StormAndroid.onAction(JSON.stringify({
          action: "setRemotePlayMode",
          active: !!active,
          landscape: !!active,
        }));
      } catch (err) { console.debug("[RemotePlay:androidMode]", err); }
    }
  }

  function extractAvcCodecFromAnnexB(bytes) {
    for (let i = 0; i + 7 < bytes.length; i++) {
      if (bytes[i] === 0 && bytes[i + 1] === 0) {
        let off = -1;
        if (bytes[i + 2] === 1) off = i + 3;
        else if (bytes[i + 2] === 0 && bytes[i + 3] === 1) off = i + 4;
        if (off > 0 && off + 3 < bytes.length && (bytes[off] & 0x1f) === 7) {
          const p = bytes[off + 1].toString(16).padStart(2, "0");
          const c = bytes[off + 2].toString(16).padStart(2, "0");
          const l = bytes[off + 3].toString(16).padStart(2, "0");
          return `avc1.${p}${c}${l}`;
        }
      }
    }
    return "";
  }

  function ensureVideoDecoder(codecStr) {
    if (typeof VideoDecoder === "undefined") {
      toast("err", t("rp_err_no_webcodecs"));
      return false;
    }
    const codec = codecStr || videoConfiguredCodec || "avc1.640028";
    if (videoDecoder && videoDecoder.state === "configured" && videoConfiguredCodec === codec) {
      return true;
    }
    closeVideoDecoder();
    try {
      videoDecoder = new VideoDecoder({
        output: frame => {
          try {
            const canvas = $("rpVideoCanvas");
            if (canvas) {
              if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
                canvas.width = frame.displayWidth;
                canvas.height = frame.displayHeight;
              }
              const ctx = canvas.getContext("2d", { alpha: false, desynchronized: true });
              if (ctx) {
                ctx.drawImage(frame, 0, 0, canvas.width, canvas.height);
              }
            }
            localFramesDrawn++;
            const now = performance.now();
            if (!localFpsTs) localFpsTs = now;
            if (now - localFpsTs >= 1000) {
              localMeasuredFps = Math.round((localFramesDrawn * 10000) / (now - localFpsTs)) / 10;
              localFramesDrawn = 0;
              localFpsTs = now;
              renderHud();
            }
          } finally {
            frame.close();
          }
        },
        error: err => {
          console.debug("[RemotePlay:videoDecoder]", err);
          waitingForKey = true;
          sendWsControl({ cmd: "requestIdr" });
        },
      });
      videoDecoder.configure({
        codec,
        hardwareAcceleration: "prefer-hardware",
        optimizeForLatency: true,
      });
      videoConfiguredCodec = codec;
      waitingForKey = true;
      return true;
    } catch (err) {
      console.debug("[RemotePlay:ensureVideoDecoder]", err);
      return false;
    }
  }

  function closeVideoDecoder() {
    if (videoDecoder) {
      try { videoDecoder.close(); } catch (err) { console.debug("[RemotePlay:closeVideoDecoder]", err); }
      videoDecoder = null;
    }
    videoConfiguredCodec = "";
    waitingForKey = true;
  }

  function ensureAudioDecoder(sampleRate = 48000, channels = 2) {
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      if (!audioCtx) {
        audioCtx = new AC({ sampleRate, latencyHint: "interactive" });
        gainNode = audioCtx.createGain();
        gainNode.gain.value = muted ? 0 : volume;
        gainNode.connect(audioCtx.destination);
      }
      if (audioCtx.state === "suspended") {
        audioCtx.resume().catch(err => console.debug("[RemotePlay:audioResume]", err));
      }
      if (typeof AudioDecoder === "undefined") return;
      if (audioDecoder && audioDecoder.state === "configured") return;
      closeAudioDecoder();
      audioDecoder = new AudioDecoder({
        output: audioData => {
          try {
            if (!audioCtx || !gainNode || audioCtx.state !== "running") return;
            const nCh = audioData.numberOfChannels || 2;
            const nFr = audioData.numberOfFrames;
            if (!nFr) return;
            const abuf = audioCtx.createBuffer(nCh, nFr, audioData.sampleRate || 48000);
            const fmt = String(audioData.format || "");
            if (fmt.includes("planar")) {
              for (let ch = 0; ch < nCh; ch++) {
                const f32 = new Float32Array(nFr);
                audioData.copyTo(f32, { planeIndex: ch, format: "f32-planar" });
                abuf.copyToChannel(f32, ch);
              }
            } else {
              const inter = new Float32Array(nFr * nCh);
              audioData.copyTo(inter, { planeIndex: 0, format: "f32" });
              for (let ch = 0; ch < nCh; ch++) {
                const chan = abuf.getChannelData(ch);
                for (let i = 0; i < nFr; i++) chan[i] = inter[i * nCh + ch];
              }
            }
            const src = audioCtx.createBufferSource();
            src.buffer = abuf;
            src.connect(gainNode);
            const now = audioCtx.currentTime;
            if (nextAudioTime < now + 0.01 || nextAudioTime > now + 0.14) {
              nextAudioTime = now + 0.025;
            }
            src.start(nextAudioTime);
            nextAudioTime += abuf.duration;
          } catch (err) {
            console.debug("[RemotePlay:audioFrame]", err);
          } finally {
            audioData.close();
          }
        },
        error: err => { console.debug("[RemotePlay:audioDecoder]", err); },
      });
      audioDecoder.configure({
        codec: "opus",
        sampleRate,
        numberOfChannels: channels,
      });
    } catch (err) { console.debug("[RemotePlay:ensureAudioDecoder]", err); }
  }

  function closeAudioDecoder() {
    if (audioDecoder) {
      try { audioDecoder.close(); } catch (err) { console.debug("[RemotePlay:closeAudioDecoder]", err); }
      audioDecoder = null;
    }
    nextAudioTime = 0;
  }

  function sendWsControl(obj) {
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    const enc = new TextEncoder().encode(JSON.stringify(obj));
    const buf = new Uint8Array(1 + enc.length);
    buf[0] = 0x11;
    buf.set(enc, 1);
    try { ws.send(buf); } catch (err) { console.debug("[RemotePlay:sendWsControl]", err); }
  }

  function connectWs() {
    if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;
    const tok = deps ? deps.getToken() : "";
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${proto}//${location.host}/api/remoteplay/ws${tok ? "?token=" + encodeURIComponent(tok) : ""}`;
    try {
      ws = new WebSocket(url);
      ws.binaryType = "arraybuffer";
    } catch (err) {
      console.debug("[RemotePlay:connectWs]", err);
      return;
    }
    ws.onmessage = ev => {
      if (!(ev.data instanceof ArrayBuffer)) return;
      const bytes = new Uint8Array(ev.data);
      if (bytes.length < 2) return;
      const tag = bytes[0];
      if (tag === 0x01 && bytes.length > 6) {
        const isKey = (bytes[1] & 1) !== 0;
        const view = new DataView(ev.data);
        const ptsUs = view.getUint32(2, true);
        const payload = bytes.subarray(6);
        if (isKey) {
          const detected = extractAvcCodecFromAnnexB(payload);
          ensureVideoDecoder(detected || videoConfiguredCodec || "avc1.640028");
          waitingForKey = false;
        }
        if (waitingForKey || !videoDecoder || videoDecoder.state !== "configured") return;
        // Drop backlog if decoder queue builds up to preserve minimal latency
        if (!isKey && videoDecoder.decodeQueueSize > 3) return;
        try {
          videoDecoder.decode(new EncodedVideoChunk({
            type: isKey ? "key" : "delta",
            timestamp: ptsUs,
            data: payload,
          }));
        } catch (err) {
          console.debug("[RemotePlay:decodeVideo]", err);
          waitingForKey = true;
          sendWsControl({ cmd: "requestIdr" });
        }
      } else if (tag === 0x02 && bytes.length > 5) {
        if (!audioDecoder || audioDecoder.state !== "configured" || muted) return;
        const view = new DataView(ev.data);
        const ptsUs = view.getUint32(1, true);
        const opus = bytes.subarray(5);
        try {
          audioDecoder.decode(new EncodedAudioChunk({
            type: "key",
            timestamp: ptsUs,
            data: opus,
          }));
        } catch (err) { console.debug("[RemotePlay:decodeAudio]", err); }
      } else if (tag === 0x03) {
        try {
          const msg = JSON.parse(new TextDecoder().decode(bytes.subarray(1)));
          handleServerEvent(msg);
        } catch (err) { console.debug("[RemotePlay:parseWsEvent]", err); }
      }
    };
    ws.onclose = () => {
      ws = null;
      if (streamState === "streaming" || streamState === "connecting") {
        clearTimeout(wsReconnectTimer);
        wsReconnectTimer = setTimeout(connectWs, 1200);
      }
    };
  }

  function handleServerEvent(msg) {
    if (!msg || !msg.type) return;
    if (msg.type === "status" && msg.status) {
      setStreamState(msg.status.state || "idle", msg.status.lastError || "");
    } else if (msg.type === "state") {
      setStreamState(msg.state || "idle", "");
    } else if (msg.type === "config") {
      latestTelemetry.width = msg.width || latestTelemetry.width;
      latestTelemetry.height = msg.height || latestTelemetry.height;
      latestTelemetry.serverType = msg.serverType || latestTelemetry.serverType;
      ensureAudioDecoder(msg.audioRate || 48000, msg.audioChannels || 2);
      setStreamState("streaming", "");
      renderHud();
    } else if (msg.type === "resize") {
      latestTelemetry.width = msg.width || latestTelemetry.width;
      latestTelemetry.height = msg.height || latestTelemetry.height;
      renderHud();
    } else if (msg.type === "telemetry") {
      latestTelemetry = {
        width: msg.width || latestTelemetry.width,
        height: msg.height || latestTelemetry.height,
        fps: msg.fps || 0,
        bitrateKbps: msg.bitrateKbps || 0,
        lossPct: msg.lossPct || 0,
        serverType: msg.serverType || latestTelemetry.serverType,
      };
      renderHud();
    } else if (msg.type === "rumble") {
      triggerRumble(msg.left || 0, msg.right || 0);
    } else if (msg.type === "keyboardOpen") {
      openRemoteKeyboardModal(msg.text || "");
    } else if (msg.type === "loginPinRequired") {
      openLoginPinModal(!!msg.incorrect);
    } else if (msg.type === "disconnected") {
      setStreamState("idle", "");
      if (msg.reason) toast("info", msg.reason);
    } else if (msg.type === "error") {
      setStreamState("error", msg.error || "");
      if (msg.error) toast("err", msg.error);
    }
  }

  function setStreamState(nextState, errMsg) {
    streamState = nextState;
    const streaming = nextState === "streaming";
    const connecting = nextState === "connecting";
    const badge = $("rpStatusBadge");
    if (badge) {
      badge.textContent = streaming
        ? `${t("rp_state_streaming")} (${latestTelemetry.serverType || "PS4"})`
        : connecting
          ? t("rp_state_connecting")
          : nextState === "error"
            ? t("rp_state_error")
            : t("rp_state_idle");
      badge.className = `badge xs ${streaming ? "ok" : connecting ? "cyan" : nextState === "error" ? "err" : ""}`;
    }
    if ($("rpIdleOverlay")) $("rpIdleOverlay").classList.toggle("hidden", streaming);
    if ($("rpIdleMsg")) {
      $("rpIdleMsg").textContent = errMsg || t("rp_idle_desc");
    }
    if ($("btnRpConnect")) {
      $("btnRpConnect").textContent = (streaming || connecting) ? t("rp_btn_disconnect") : t("rp_btn_connect");
      $("btnRpConnect").classList.toggle("danger", streaming || connecting);
      $("btnRpConnect").classList.toggle("primary", !(streaming || connecting));
    }
    if (streaming) {
      startInputLoop();
      notifyAndroidRemotePlay(true);
    } else {
      stopInputLoop();
      closeVideoDecoder();
      closeAudioDecoder();
      notifyAndroidRemotePlay(false);
    }
    renderHud();
  }

  function triggerRumble(left, right) {
    const strong = Math.min(1, left / 255);
    const weak = Math.min(1, right / 255);
    if (typeof navigator !== "undefined" && navigator.getGamepads) {
      const pads = navigator.getGamepads() || [];
      for (const p of pads) {
        if (p && p.vibrationActuator && typeof p.vibrationActuator.playEffect === "function") {
          p.vibrationActuator.playEffect("dual-rumble", {
            startDelay: 0,
            duration: 140,
            strongMagnitude: strong,
            weakMagnitude: weak,
          }).catch(err => console.debug("[RemotePlay:rumble]", err));
        }
      }
    }
    if (showTouch && typeof navigator !== "undefined" && typeof navigator.vibrate === "function" && (left > 35 || right > 35)) {
      try { navigator.vibrate(Math.min(60, Math.round(Math.max(left, right) / 5))); } catch (err) { console.debug("[RemotePlay:vibrateRumble]", err); }
    }
  }

  function pollGamepadState() {
    const out = { buttons: 0, lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0 };
    if (typeof navigator === "undefined" || !navigator.getGamepads) return out;
    const pads = navigator.getGamepads() || [];
    let activePad = null;
    for (const p of pads) {
      if (p && p.connected) { activePad = p; break; }
    }
    const name = activePad ? activePad.id.slice(0, 34) : "";
    if (name !== gamepadConnectedName) {
      gamepadConnectedName = name;
      renderHud();
    }
    if (!activePad) return out;
    const b = i => !!(activePad.buttons[i] && activePad.buttons[i].pressed);
    const v = i => (activePad.buttons[i] ? Math.round(Math.max(0, Math.min(1, activePad.buttons[i].value)) * 255) : 0);
    if (b(0)) out.buttons |= BTN.CROSS;
    if (b(1)) out.buttons |= BTN.CIRCLE;
    if (b(2)) out.buttons |= BTN.SQUARE;
    if (b(3)) out.buttons |= BTN.TRIANGLE;
    if (b(4)) out.buttons |= BTN.L1;
    if (b(5)) out.buttons |= BTN.R1;
    out.l2 = v(6);
    out.r2 = v(7);
    if (b(8)) out.buttons |= BTN.SHARE;
    if (b(9)) out.buttons |= BTN.OPTIONS;
    if (b(10)) out.buttons |= BTN.L3;
    if (b(11)) out.buttons |= BTN.R3;
    if (b(12)) out.buttons |= BTN.DPAD_UP;
    if (b(13)) out.buttons |= BTN.DPAD_DOWN;
    if (b(14)) out.buttons |= BTN.DPAD_LEFT;
    if (b(15)) out.buttons |= BTN.DPAD_RIGHT;
    if (b(16)) out.buttons |= BTN.PS;
    if (b(17)) out.buttons |= BTN.TOUCHPAD;

    const axis = idx => {
      const raw = activePad.axes[idx] || 0;
      const dead = 0.08;
      if (Math.abs(raw) < dead) return 0;
      const scaled = (raw - Math.sign(raw) * dead) / (1 - dead);
      return Math.max(-32768, Math.min(32767, Math.round(scaled * 32767)));
    };
    out.lx = axis(0);
    out.ly = axis(1);
    out.rx = axis(2);
    out.ry = axis(3);
    return out;
  }

  function recomputeKeyboardState() {
    let buttons = 0;
    let lx = 0, ly = 0, rx = 0, ry = 0, l2 = 0, r2 = 0;
    const has = code => pressedKeys.has(code);
    if (has("KeyW")) ly -= 32767;
    if (has("KeyS")) ly += 32767;
    if (has("KeyA")) lx -= 32767;
    if (has("KeyD")) lx += 32767;
    if (has("ArrowUp")) buttons |= BTN.DPAD_UP;
    if (has("ArrowDown")) buttons |= BTN.DPAD_DOWN;
    if (has("ArrowLeft")) buttons |= BTN.DPAD_LEFT;
    if (has("ArrowRight")) buttons |= BTN.DPAD_RIGHT;
    if (has("Enter") || has("Space") || has("KeyK")) buttons |= BTN.CROSS;
    if (has("Backspace") || has("KeyL")) buttons |= BTN.CIRCLE;
    if (has("KeyJ")) buttons |= BTN.SQUARE;
    if (has("KeyI")) buttons |= BTN.TRIANGLE;
    if (has("KeyQ")) buttons |= BTN.L1;
    if (has("KeyE")) buttons |= BTN.R1;
    if (has("Digit1") || has("ShiftLeft")) l2 = 255;
    if (has("Digit3") || has("ControlLeft")) r2 = 255;
    if (has("KeyZ")) buttons |= BTN.L3;
    if (has("KeyC")) buttons |= BTN.R3;
    if (has("Tab")) buttons |= BTN.TOUCHPAD;
    if (has("F4")) buttons |= BTN.SHARE;
    if (has("F2")) buttons |= BTN.OPTIONS;
    if (has("Home") || has("F3")) buttons |= BTN.PS;
    if (has("Numpad4")) rx -= 32767;
    if (has("Numpad6")) rx += 32767;
    if (has("Numpad8")) ry -= 32767;
    if (has("Numpad2")) ry += 32767;
    kbState.buttons = buttons;
    kbState.lx = lx;
    kbState.ly = ly;
    kbState.rx = rx;
    kbState.ry = ry;
    kbState.l2 = l2;
    kbState.r2 = r2;
  }

  function mergeAndSendDs4() {
    if (!ws || ws.readyState !== WebSocket.OPEN || streamState !== "streaming") return;
    const gp = pollGamepadState();
    const buttons = (gp.buttons | kbState.buttons | touchState.buttons) >>> 0;
    const clampAxis = (a, b, c) => Math.max(-32768, Math.min(32767, (a || b || c || 0)));
    const lx = clampAxis(gp.lx, touchState.lx, kbState.lx);
    const ly = clampAxis(gp.ly, touchState.ly, kbState.ly);
    const rx = clampAxis(gp.rx, touchState.rx, kbState.rx);
    const ry = clampAxis(gp.ry, touchState.ry, kbState.ry);
    const l2 = Math.max(gp.l2, kbState.l2, touchState.l2) & 0xff;
    const r2 = Math.max(gp.r2, kbState.r2, touchState.r2) & 0xff;
    const t0 = touchState.touches[0];
    const t1 = touchState.touches[1];

    const sig = `${buttons}|${lx}|${ly}|${rx}|${ry}|${l2}|${r2}|${t0.active ? 1 : 0}:${t0.x}:${t0.y}|${t1.active ? 1 : 0}:${t1.x}:${t1.y}`;
    if (sig === lastReportSig) return;
    lastReportSig = sig;

    const buf = new ArrayBuffer(27);
    const dv = new DataView(buf);
    dv.setUint8(0, 0x10);
    dv.setUint32(1, buttons, true);
    dv.setInt16(5, lx, true);
    dv.setInt16(7, ly, true);
    dv.setInt16(9, rx, true);
    dv.setInt16(11, ry, true);
    dv.setUint8(13, l2);
    dv.setUint8(14, r2);
    dv.setUint8(15, t0.active ? 1 : 0);
    dv.setUint8(16, t0.id & 0x7f);
    dv.setUint16(17, Math.min(1920, Math.max(0, t0.x)), true);
    dv.setUint16(19, Math.min(942, Math.max(0, t0.y)), true);
    dv.setUint8(21, t1.active ? 1 : 0);
    dv.setUint8(22, t1.id & 0x7f);
    dv.setUint16(23, Math.min(1920, Math.max(0, t1.x)), true);
    dv.setUint16(25, Math.min(942, Math.max(0, t1.y)), true);
    try { ws.send(buf); } catch (err) { console.debug("[RemotePlay:sendDs4Report]", err); }
  }

  function startInputLoop() {
    if (inputLoopTimer) return;
    lastReportSig = "";
    inputLoopTimer = setInterval(mergeAndSendDs4, 8); // 125 Hz low-latency polling
  }

  function stopInputLoop() {
    if (inputLoopTimer) {
      clearInterval(inputLoopTimer);
      inputLoopTimer = null;
    }
    pressedKeys.clear();
    recomputeKeyboardState();
  }

  function renderHud() {
    const hud = $("rpTelemetryHud");
    if (hud) {
      hud.classList.toggle("hidden", !showHud || streamState !== "streaming");
      const fpsVal = localMeasuredFps || latestTelemetry.fps || 0;
      const mbps = ((latestTelemetry.bitrateKbps || 0) / 1000).toFixed(1);
      const res = latestTelemetry.width ? `${latestTelemetry.width}x${latestTelemetry.height}` : rpQuality;
      hud.innerHTML = `
        <span class="rp-hud-chip"><span class="hv-field-label">FPS</span><b class="mono tabular">${fpsVal}</b></span>
        <span class="rp-hud-chip"><span class="hv-field-label">${esc(t("rp_hud_bitrate"))}</span><b class="mono tabular">${mbps} ${esc(t("rp_unit_mbps"))}</b></span>
        <span class="rp-hud-chip"><span class="hv-field-label">${esc(t("rp_hud_res"))}</span><b class="mono tabular">${esc(res)}</b></span>
        <span class="rp-hud-chip"><span class="hv-field-label">${esc(t("rp_hud_loss"))}</span><b class="mono tabular">${latestTelemetry.lossPct || 0}%</b></span>
      `;
    }
    const gBadge = $("rpGamepadBadge");
    if (gBadge) {
      gBadge.textContent = gamepadConnectedName ? `${t("rp_gamepad_ok")}: ${gamepadConnectedName}` : t("rp_gamepad_none");
      gBadge.className = `badge xs ${gamepadConnectedName ? "ok" : ""}`;
    }
  }

  function renderProfilesStrip() {
    const box = $("rpProfilesBar");
    if (!box) return;
    const profiles = (getState().settings && getState().settings.remotePlayProfiles) || [];
    if (!selectedProfileId && profiles.length) selectedProfileId = profiles[0].id;
    const parts = [];
    profiles.forEach(p => {
      const act = p.id === selectedProfileId ? "active" : "";
      parts.push(`<div class="rp-profile-pill ${act}" data-rpp="${esc(p.id)}" title="${esc(t("dblclick_open_hint"))}">
        <span class="dot ok"></span>
        <b>${esc(p.name || p.ip)}</b>
        <span class="mono muted">${esc(p.ip)}</span>
        <span class="badge xs cyan">${esc(p.resolution || "720p")}</span>
        <button class="icon-btn xs" data-rpwake="${esc(p.id)}" title="${esc(t("rp_btn_wakeup"))}"><svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2" fill="var(--ico-amber)" fill-opacity="0.28" stroke="var(--ico-amber)"/></svg></button>
        <button class="icon-btn xs del" data-rpdel="${esc(p.id)}" title="${esc(t("btn_delete"))}"><svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke-width="2.2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18" stroke="var(--ico-rose)"/><line x1="6" y1="6" x2="18" y2="18" stroke="var(--ico-pink)"/></svg></button>
      </div>`);
    });
    discoveredHosts.forEach(h => {
      const already = profiles.some(p => p.ip === h.ip);
      if (already) return;
      parts.push(`<div class="rp-profile-pill rp-found-pill" data-rpfound="${esc(h.ip)}" data-rpver="${esc(h.systemVersion || "")}" data-rptype="${esc(h.hostType || "PS4")}">
        <span class="dot ${h.state === "ready" ? "on" : "warn"}"></span>
        <b>${esc(h.hostName || h.ip)}</b>
        <span class="mono muted">${esc(h.ip)}</span>
        <span class="badge xs ${h.state === "ready" ? "ok" : "amber"}">${esc(h.state === "standby" ? t("rp_host_standby") : t("rp_host_ready"))}</span>
      </div>`);
    });
    if (!parts.length) {
      box.innerHTML = `<span class="muted" style="font-size:11.4px">${esc(t("rp_no_profiles"))}</span>`;
      return;
    }
    box.innerHTML = parts.join("");
    box.querySelectorAll("[data-rpp]").forEach(el => {
      const selectProf = () => {
        selectedProfileId = el.dataset.rpp;
        const p = profiles.find(x => x.id === selectedProfileId);
        if (p) {
          if ($("rpHostInput")) $("rpHostInput").value = p.ip;
          rpQuality = p.resolution || "720p";
          rpFps = p.fps || 60;
          rpBitrate = p.bitrateKbps || 12000;
          syncQualityControls();
        }
        box.querySelectorAll("[data-rpp]").forEach(chip => {
          chip.classList.toggle("active", chip.dataset.rpp === selectedProfileId);
        });
      };
      if (deps && typeof deps.bindDoubleAction === "function") {
        deps.bindDoubleAction(el, () => {
          selectProf();
        }, () => {
          selectProf();
          doConnectOrDisconnect();
        });
      } else {
        let lastTapAt = 0;
        let lastDblAt = 0;
        el.onclick = e => {
          if (e.target && e.target.closest("button")) return;
          selectProf();
        };
        el.ondblclick = e => {
          if (e.target && e.target.closest("button")) return;
          const now = Date.now();
          if (now - lastDblAt < 450) return;
          lastDblAt = now;
          e.preventDefault();
          selectProf();
          doConnectOrDisconnect();
        };
        el.addEventListener("pointerup", e => {
          if (e.pointerType !== "touch") return;
          if (e.target && e.target.closest("button")) return;
          const now = Date.now();
          if (now - lastTapAt < 340 && now - lastDblAt >= 450) {
            lastTapAt = 0;
            lastDblAt = now;
            selectProf();
            doConnectOrDisconnect();
          } else {
            lastTapAt = now;
          }
        });
      }
    });
    box.querySelectorAll("[data-rpfound]").forEach(el => el.onclick = () => {
      if ($("rpHostInput")) $("rpHostInput").value = el.dataset.rpfound;
      if ($("rpPairSysVer")) $("rpPairSysVer").value = el.dataset.rpver || "";
      if ($("rpPairHostType")) $("rpPairHostType").value = el.dataset.rptype || "PS4";
      togglePairingPanel(true);
    });
    box.querySelectorAll("[data-rpwake]").forEach(b => b.onclick = async e => {
      e.stopPropagation();
      const r = await ipc("rp_wakeup", { profileId: b.dataset.rpwake });
      toast(r.ok ? "ok" : "err", r.ok ? t("rp_wakeup_sent") : r.error);
    });
    box.querySelectorAll("[data-rpdel]").forEach(b => b.onclick = async e => {
      e.stopPropagation();
      const r = await ipc("rp_delete_profile", { profileId: b.dataset.rpdel });
      if (r.ok) {
        if (selectedProfileId === b.dataset.rpdel) selectedProfileId = "";
        toast("ok", t("rp_profile_deleted"));
      }
    });
  }

  function syncQualityControls() {
    if (deps && deps.renderDropdown) {
      deps.renderDropdown("ddRpQualityWrap", [
        { value: "1080p", label: "1080p (PS4 Pro)" },
        { value: "720p", label: "720p (HD)" },
        { value: "540p", label: "540p" },
        { value: "360p", label: "360p" },
      ], rpQuality, v => {
        rpQuality = v;
        if (v === "1080p" && rpBitrate < 15000) rpBitrate = 18000;
        else if (v === "720p" && rpBitrate > 16000) rpBitrate = 12000;
        syncBitrateSlider();
      });
      deps.renderDropdown("ddRpFpsWrap", [
        { value: "60", label: "60 FPS" },
        { value: "30", label: "30 FPS" },
      ], String(rpFps), v => { rpFps = Number(v) || 60; });
    }
    syncBitrateSlider();
  }

  function syncRangePct(el) {
    if (!el) return;
    const min = Number(el.min || 0);
    const max = Number(el.max || 100);
    const val = Number(el.value || 0);
    const pct = max > min ? Math.max(0, Math.min(100, ((val - min) / (max - min)) * 100)) : 0;
    el.style.setProperty("--st-pct", `${pct.toFixed(1)}%`);
    if (deps && deps.updateRangePct) deps.updateRangePct(el);
  }

  function syncBitrateSlider() {
    const rng = $("rngRpBitrate");
    if (rng) {
      rng.value = String(rpBitrate);
      syncRangePct(rng);
    }
    if ($("lblRpBitrateVal")) $("lblRpBitrateVal").textContent = `${(rpBitrate / 1000).toFixed(0)} ${t("rp_unit_mbps")}`;
  }

  function togglePairingPanel(forceShow) {
    const p = $("rpPairingPanel");
    if (!p) return;
    const show = typeof forceShow === "boolean" ? forceShow : p.classList.contains("hidden");
    p.classList.toggle("hidden", !show);
    if (show && $("rpPinInput")) $("rpPinInput").focus();
  }

  function applyTouchPrefs() {
    const ov = $("rpTouchOverlay");
    if (!ov) return;
    ov.classList.toggle("hidden", !showTouch);
    ov.style.setProperty("--rp-touch-opacity", String(touchOpacity / 100));
    ov.style.setProperty("--rp-touch-scale", String(touchScale / 100));
    if ($("btnRpTouchToggle")) $("btnRpTouchToggle").classList.toggle("active-toggle", showTouch);
    if ($("rngRpTouchOpacity")) {
      $("rngRpTouchOpacity").value = String(touchOpacity);
      syncRangePct($("rngRpTouchOpacity"));
    }
    if ($("rngRpTouchScale")) {
      $("rngRpTouchScale").value = String(touchScale);
      syncRangePct($("rngRpTouchScale"));
    }
  }

  function bindTouchOverlay() {
    const ov = $("rpTouchOverlay");
    if (!ov) return;

    // Digital & trigger touch buttons
    ov.querySelectorAll("[data-ds4-btn]").forEach(el => {
      const bitName = el.dataset.ds4Btn;
      const setActive = down => {
        el.classList.toggle("pressed", down);
        if (bitName === "L2") touchState.l2 = down ? 255 : 0;
        else if (bitName === "R2") touchState.r2 = down ? 255 : 0;
        else if (BTN[bitName]) {
          if (down) touchState.buttons |= BTN[bitName];
          else touchState.buttons &= ~BTN[bitName];
        }
        if (down && navigator.vibrate) { try { navigator.vibrate(10); } catch (err) { console.debug("[RemotePlay:touchVibrate]", err); } }
      };
      el.addEventListener("pointerdown", e => {
        e.preventDefault();
        try { el.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:btnPointerCapture]", err); }
        setActive(true);
      });
      const release = e => { e.preventDefault(); setActive(false); };
      el.addEventListener("pointerup", release);
      el.addEventListener("pointercancel", release);
    });

    // Virtual Analog Sticks (Left & Right)
    ov.querySelectorAll("[data-ds4-stick]").forEach(zone => {
      const side = zone.dataset.ds4Stick;
      const knob = zone.querySelector(".rp-stick-knob");
      let activePtr = null;
      const updateStick = (clientX, clientY) => {
        const rect = zone.getBoundingClientRect();
        const cx = rect.left + rect.width / 2;
        const cy = rect.top + rect.height / 2;
        const maxR = Math.max(18, rect.width * 0.36);
        let dx = clientX - cx;
        let dy = clientY - cy;
        const dist = Math.hypot(dx, dy);
        if (dist > maxR) {
          dx = (dx / dist) * maxR;
          dy = (dy / dist) * maxR;
        }
        if (knob) knob.style.transform = `translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`;
        const nx = Math.max(-32768, Math.min(32767, Math.round((dx / maxR) * 32767)));
        const ny = Math.max(-32768, Math.min(32767, Math.round((dy / maxR) * 32767)));
        if (side === "left") { touchState.lx = nx; touchState.ly = ny; }
        else { touchState.rx = nx; touchState.ry = ny; }
      };
      const resetStick = () => {
        activePtr = null;
        zone.classList.remove("active");
        if (knob) knob.style.transform = "translate(0px, 0px)";
        if (side === "left") { touchState.lx = 0; touchState.ly = 0; }
        else { touchState.rx = 0; touchState.ry = 0; }
      };
      zone.addEventListener("pointerdown", e => {
        e.preventDefault();
        activePtr = e.pointerId;
        zone.classList.add("active");
        try { zone.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:stickPointerCapture]", err); }
        updateStick(e.clientX, e.clientY);
      });
      zone.addEventListener("pointermove", e => {
        if (e.pointerId !== activePtr) return;
        e.preventDefault();
        updateStick(e.clientX, e.clientY);
      });
      zone.addEventListener("pointerup", e => { if (e.pointerId === activePtr) resetStick(); });
      zone.addEventListener("pointercancel", e => { if (e.pointerId === activePtr) resetStick(); });
    });

    // Multi-touch DS4 Touchpad surface (maps to 1920x942)
    const pad = $("rpTouchpadSurface");
    if (pad) {
      let ptrId = null;
      let downTs = 0;
      let moved = false;
      const mapCoords = (cx, cy) => {
        const r = pad.getBoundingClientRect();
        const x = Math.round(Math.max(0, Math.min(1, (cx - r.left) / Math.max(1, r.width))) * 1920);
        const y = Math.round(Math.max(0, Math.min(1, (cy - r.top) / Math.max(1, r.height))) * 942);
        return [x, y];
      };
      pad.addEventListener("pointerdown", e => {
        e.preventDefault();
        ptrId = e.pointerId;
        downTs = Date.now();
        moved = false;
        pad.classList.add("pressed");
        try { pad.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:padPointerCapture]", err); }
        const [x, y] = mapCoords(e.clientX, e.clientY);
        touchState.touches[0] = { active: true, id: 1, x, y };
      });
      pad.addEventListener("pointermove", e => {
        if (e.pointerId !== ptrId) return;
        e.preventDefault();
        moved = true;
        const [x, y] = mapCoords(e.clientX, e.clientY);
        touchState.touches[0] = { active: true, id: 1, x, y };
      });
      const endPad = e => {
        if (e.pointerId !== ptrId) return;
        ptrId = null;
        pad.classList.remove("pressed");
        touchState.touches[0].active = false;
        // Quick tap on touchpad triggers touchpad button click
        if (!moved && Date.now() - downTs < 240) {
          touchState.buttons |= BTN.TOUCHPAD;
          setTimeout(() => { touchState.buttons &= ~BTN.TOUCHPAD; }, 90);
        }
      };
      pad.addEventListener("pointerup", endPad);
      pad.addEventListener("pointercancel", endPad);
    }
  }

  function openControlsHelpModal() {
    if (!deps || !deps.openModal) return;
    deps.openModal(t("rp_controls_title"), `
      <div class="rp-help-grid">
        <div><span class="hv-field-label">W A S D</span><span>${esc(t("rp_key_lstick"))}</span></div>
        <div><span class="hv-field-label">&uarr; &darr; &larr; &rarr;</span><span>${esc(t("rp_key_dpad"))}</span></div>
        <div><span class="hv-field-label">Enter / ${esc(t("rp_key_space"))} / K</span><span>${esc(t("rp_key_cross"))} (&times;)</span></div>
        <div><span class="hv-field-label">Backspace / L</span><span>${esc(t("rp_key_circle"))} (&bigcirc;)</span></div>
        <div><span class="hv-field-label">J / I</span><span>${esc(t("rp_key_sq_tri"))} (&square; / &bigtriangleup;)</span></div>
        <div><span class="hv-field-label">Q / E</span><span>L1 / R1</span></div>
        <div><span class="hv-field-label">1 / 3 (Shift / Ctrl)</span><span>L2 / R2</span></div>
        <div><span class="hv-field-label">Tab / F4 / F2 / Home</span><span>${esc(t("rp_key_touch_sys"))}</span></div>
      </div>
    `);
  }

  function openRemoteKeyboardModal(initialText) {
    if (!deps || !deps.openModal) return;
    deps.openModal(t("rp_kb_title"), `
      <input class="input" id="rpKbInput" value="${esc(initialText || "")}" placeholder="${esc(t("rp_kb_ph"))}"/>
    `, [
      { label: t("cancel"), onClick: () => { sendWsControl({ cmd: "keyboardReject" }); deps.closeModal(); } },
      { label: t("apply"), cls: "primary", onClick: () => {
        const txt = ($("rpKbInput") && $("rpKbInput").value) || "";
        sendWsControl({ cmd: "keyboardText", text: txt });
        setTimeout(() => sendWsControl({ cmd: "keyboardAccept" }), 80);
        deps.closeModal();
      } },
    ]);
  }

  function openLoginPinModal(incorrect) {
    if (!deps || !deps.openModal) return;
    deps.openModal(t("rp_login_pin_title"), `
      <div class="muted" style="font-size:11.6px">${esc(incorrect ? t("rp_login_pin_wrong") : t("rp_login_pin_hint"))}</div>
      <input class="input mono" id="rpLoginPinIn" maxlength="4" placeholder="0000"/>
    `, [
      { label: t("cancel"), onClick: deps.closeModal },
      { label: t("apply"), cls: "primary", onClick: () => {
        const pin = ($("rpLoginPinIn") && $("rpLoginPinIn").value.trim()) || "";
        if (pin) sendWsControl({ cmd: "loginPin", pin });
        deps.closeModal();
      } },
    ]);
  }

  async function doConnectOrDisconnect() {
    if (streamState === "streaming" || streamState === "connecting") {
      await ipc("rp_disconnect");
      setStreamState("idle", "");
      return;
    }
    const ip = ($("rpHostInput") && $("rpHostInput").value.trim()) || "";
    const profiles = (getState().settings && getState().settings.remotePlayProfiles) || [];
    const matched = profiles.find(p => p.id === selectedProfileId) || profiles.find(p => p.ip === ip) || profiles[0];
    if (!matched) {
      toast("info", t("rp_need_pair_first"));
      togglePairingPanel(true);
      return;
    }
    // Unlock AudioContext on user gesture
    ensureAudioDecoder(48000, 2);
    connectWs();
    setStreamState("connecting", "");
    const r = await ipc("rp_connect", {
      profileId: matched.id,
      ip: ip || matched.ip,
      resolution: rpQuality,
      fps: rpFps,
      bitrateKbps: rpBitrate,
    });
    if (!r.ok) {
      setStreamState("error", r.error || "");
      toast("err", r.error);
    } else if (r.data) {
      latestTelemetry.serverType = r.data.serverType || "PS4";
      setStreamState("streaming", "");
      toast("ok", `${t("rp_state_streaming")}: ${r.data.hostName || r.data.ip} (${r.data.resolution} ${r.data.fps} FPS)`);
    }
  }

  async function doDiscover() {
    const btn = $("btnRpDiscover");
    if (btn) btn.disabled = true;
    const r = await ipc("rp_discover", { timeoutMs: 2200 });
    if (btn) btn.disabled = false;
    if (!r.ok) { toast("err", r.error); return; }
    discoveredHosts = r.data || [];
    renderProfilesStrip();
    if (discoveredHosts.length) {
      const first = discoveredHosts[0];
      if ($("rpHostInput") && !$("rpHostInput").value.trim()) {
        $("rpHostInput").value = first.ip;
      }
      toast("ok", `${t("rp_found_count")}: ${discoveredHosts.length}`);
    } else {
      toast("info", t("rp_found_none"));
    }
  }

  async function doPairSubmit() {
    const ip = ($("rpHostInput") && $("rpHostInput").value.trim()) || "";
    const accountId = ($("rpAccountIdInput") && $("rpAccountIdInput").value.trim()) || "";
    const pin = ($("rpPinInput") && $("rpPinInput").value.trim()) || "";
    const sysVer = ($("rpPairSysVer") && $("rpPairSysVer").value.trim()) || "";
    const hostType = ($("rpPairHostType") && $("rpPairHostType").value.trim()) || "";
    if (!ip || !accountId || pin.replace(/\D/g, "").length !== 8) {
      toast("err", t("rp_pair_validate_err"));
      return;
    }
    const btn = $("btnRpPairSubmit");
    if (btn) btn.disabled = true;
    const r = await ipc("rp_pair", { ip, accountId, pin, systemVersion: sysVer, hostType });
    if (btn) btn.disabled = false;
    if (!r.ok) {
      toast("err", r.error);
      return;
    }
    selectedProfileId = r.data.profileId || "";
    if ($("rpPinInput")) $("rpPinInput").value = "";
    togglePairingPanel(false);
    toast("ok", `${t("rp_pair_success")}: ${r.data.name || ip}`);
  }

  function toggleFullscreen() {
    const stage = $("rpStageWrap");
    if (!stage) return;
    const isFs = document.fullscreenElement === stage || stage.classList.contains("rp-fullscreen-fallback");
    if (!isFs) {
      if (stage.requestFullscreen) {
        stage.requestFullscreen().catch(err => {
          console.debug("[RemotePlay:enterFullscreen]", err);
          stage.classList.add("rp-fullscreen-fallback");
        });
      } else {
        stage.classList.add("rp-fullscreen-fallback");
      }
    } else {
      stage.classList.remove("rp-fullscreen-fallback");
      if (document.fullscreenElement && document.exitFullscreen) {
        document.exitFullscreen().catch(err => console.debug("[RemotePlay:exitFullscreen]", err));
      }
    }
  }

  function saveScreenshot() {
    const canvas = $("rpVideoCanvas");
    if (!canvas || streamState !== "streaming") return;
    canvas.toBlob(blob => {
      if (!blob) return;
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
      a.download = `STORM_PS4_RemotePlay_${ts}.png`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
      toast("ok", t("rp_screenshot_saved"));
    }, "image/png");
  }

  function init(appDeps) {
    deps = appDeps;
    if (initialized) return;
    initialized = true;

    try {
      const savedOp = Number(localStorage.getItem("storm_rp_touch_op"));
      if (savedOp >= 20 && savedOp <= 95) touchOpacity = savedOp;
      const savedSc = Number(localStorage.getItem("storm_rp_touch_sc"));
      if (savedSc >= 70 && savedSc <= 130) touchScale = savedSc;
    } catch (err) { console.debug("[RemotePlay:loadTouchPrefs]", err); }
    showTouch = isTouchDevice();

    if ($("btnRpDiscover")) $("btnRpDiscover").onclick = doDiscover;
    if ($("btnRpConnect")) $("btnRpConnect").onclick = doConnectOrDisconnect;
    if ($("btnRpPair")) $("btnRpPair").onclick = () => togglePairingPanel();
    if ($("btnRpPairSubmit")) $("btnRpPairSubmit").onclick = doPairSubmit;
    if ($("btnRpPairCancel")) $("btnRpPairCancel").onclick = () => togglePairingPanel(false);
    if ($("btnRpFullscreen")) $("btnRpFullscreen").onclick = toggleFullscreen;
    if ($("btnRpControlsHelp")) $("btnRpControlsHelp").onclick = openControlsHelpModal;
    if ($("btnRpScreenshot")) $("btnRpScreenshot").onclick = saveScreenshot;
    if ($("btnRpPsHome")) $("btnRpPsHome").onclick = () => sendWsControl({ cmd: "goHome" });
    if ($("btnRpRestMode")) $("btnRpRestMode").onclick = () => sendWsControl({ cmd: "gotoBed" });
    if ($("btnRpIdr")) $("btnRpIdr").onclick = () => sendWsControl({ cmd: "requestIdr" });

    if ($("btnRpTouchToggle")) $("btnRpTouchToggle").onclick = () => {
      showTouch = !showTouch;
      applyTouchPrefs();
    };
    if ($("btnRpMute")) $("btnRpMute").onclick = () => {
      muted = !muted;
      if (gainNode) gainNode.gain.value = muted ? 0 : volume;
      $("btnRpMute").classList.toggle("active-toggle", muted);
    };
    if ($("rngRpVolume")) $("rngRpVolume").oninput = e => {
      volume = Number(e.target.value) / 100;
      if (gainNode && !muted) gainNode.gain.value = volume;
      syncRangePct(e.target);
    };
    if ($("rngRpBitrate")) $("rngRpBitrate").oninput = e => {
      rpBitrate = Number(e.target.value) || 12000;
      syncBitrateSlider();
    };
    if ($("chkRpShowHud")) $("chkRpShowHud").onchange = e => {
      showHud = e.target.checked;
      renderHud();
    };
    if ($("rngRpTouchOpacity")) $("rngRpTouchOpacity").oninput = e => {
      touchOpacity = Number(e.target.value) || 72;
      try { localStorage.setItem("storm_rp_touch_op", String(touchOpacity)); } catch (err) { console.debug("[RemotePlay:saveTouchOpacity]", err); }
      syncRangePct(e.target);
      applyTouchPrefs();
    };
    if ($("rngRpTouchScale")) $("rngRpTouchScale").oninput = e => {
      touchScale = Number(e.target.value) || 100;
      try { localStorage.setItem("storm_rp_touch_sc", String(touchScale)); } catch (err) { console.debug("[RemotePlay:saveTouchScale]", err); }
      syncRangePct(e.target);
      applyTouchPrefs();
    };

    // Keyboard capture while streaming on active Remote Play page (never intercepts Law 77 shortcuts or open overlays)
    window.addEventListener("keydown", e => {
      const rpPage = $("page-remoteplay");
      if (!rpPage || !rpPage.classList.contains("active")) return;
      if (document.querySelector(".storm-ctx-menu:not([hidden])")) return;
      const modalOpen = $("modalBackdrop") && !$("modalBackdrop").classList.contains("hidden");
      const cmdOpen = $("cmdPaletteOverlay") && !$("cmdPaletteOverlay").classList.contains("hidden");
      if (modalOpen || cmdOpen || document.querySelector(".ss-portal")) return;
      const el = document.activeElement;
      const tag = (el && el.tagName) || "";
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (el && el.isContentEditable)) return;
      if (e.altKey && !e.ctrlKey && !e.metaKey && e.code === "Enter") {
        e.preventDefault();
        toggleFullscreen();
        return;
      }
      if (streamState !== "streaming") return;
      if (e.code === "F11" || e.code === "Escape" || e.code === "F1") return;
      if (e.altKey || ((e.ctrlKey || e.metaKey) && e.code !== "ControlLeft" && e.code !== "ControlRight")) return;
      if (["Space", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Tab", "Backspace"].includes(e.code)) {
        e.preventDefault();
      }
      pressedKeys.add(e.code);
      recomputeKeyboardState();
    });
    window.addEventListener("keyup", e => {
      if (!pressedKeys.size) return;
      pressedKeys.delete(e.code);
      recomputeKeyboardState();
    });
    window.addEventListener("blur", () => {
      if (pressedKeys.size) {
        pressedKeys.clear();
        recomputeKeyboardState();
      }
    });

    bindTouchOverlay();
    syncQualityControls();
    applyTouchPrefs();
    syncRangePct($("rngRpVolume"));
    renderHud();
  }

  function onStateUpdate(st) {
    if (!initialized) return;
    const hostInput = $("rpHostInput");
    if (hostInput && !hostInput.value.trim()) {
      const rpProfs = (st.settings && st.settings.remotePlayProfiles) || [];
      const activeCon = (st.settings && st.settings.consoles || []).find(c => c.id === st.settings.activeConsoleId) || (st.settings && st.settings.consoles && st.settings.consoles[0]);
      if (rpProfs.length && rpProfs[0].ip) hostInput.value = rpProfs[0].ip;
      else if (activeCon && activeCon.ip) hostInput.value = activeCon.ip;
    }
    renderProfilesStrip();
    syncBitrateSlider();
    renderHud();
  }

  function onPageShow() {
    syncQualityControls();
    applyTouchPrefs();
    renderProfilesStrip();
    renderHud();
    if (streamState === "streaming" || streamState === "connecting") {
      connectWs();
    }
  }

  function isStageFullscreen() {
    const stage = $("rpStageWrap");
    return !!(stage && (document.fullscreenElement === stage || stage.classList.contains("rp-fullscreen-fallback")));
  }

  function exitStageFullscreen() {
    const stage = $("rpStageWrap");
    if (!stage || !isStageFullscreen()) return false;
    stage.classList.remove("rp-fullscreen-fallback");
    if (document.fullscreenElement && document.exitFullscreen) {
      document.exitFullscreen().catch(err => console.debug("[RemotePlay:exitStageFullscreen]", err));
    }
    return true;
  }

  window.StormRemotePlay = {
    init,
    onStateUpdate,
    onPageShow,
    isStreaming: () => streamState === "streaming",
    isFullscreen: isStageFullscreen,
    exitFullscreen: exitStageFullscreen,
    disconnect: () => ipc("rp_disconnect"),
  };
})();
