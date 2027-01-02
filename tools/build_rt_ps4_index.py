import argparse
import concurrent.futures
import gzip
import html
import http.client
import json
import os
import re
import socket
import ssl
import sys
import threading
import time
import urllib.request
from pathlib import Path

ROOT = Path(r"f:\STORM PS4 PKG SENDER")
DST = ROOT / "assets" / "rutracker_ps4_index.json.gz"
DELTA_PATH = Path(os.environ.get("APPDATA", "")) / "STORM PS4 PKG SENDER" / "cache" / "icons" / "rutracker_ps4_delta.json"
CACHE_TMP = ROOT / "WORK" / "rt_itorrents_resolved.json"
CACHE_TMP.parent.mkdir(parents=True, exist_ok=True)

UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
CTX = ssl.create_default_context()

CUSA_RE = re.compile(r"(?:^|[^A-Za-z0-9])(CUSA\d{5}|PPSA\d{5})(?:[^0-9]|$)", re.I)
CID_REGION_RE = re.compile(r"\b(EP|UP|JP|HP|KP)\d{4}-([A-Z]{4}\d{5})", re.I)
VER_EXPLICIT_RE = re.compile(
    r"(?i)(?:\bv(?:er(?:sion)?)?\.?\s*|update\s+|patch\s+|версия\s*[:=]?\s*|\[)(\d{1,2}\.\d{2}(?:\.\d{1,2})?)(?:\b|\])"
)
PKG_APPVER_RE = re.compile(r"-A(\d{2})(\d{2})-")
FW_CTX_RE = re.compile(
    r"(?i)(?:fw|firmware|backport|бэкпорт|прошивк\w*|по)\s*[:=\[\(\s-]{0,4}((?:[5-9]|1[0-4])\.\d{2})\b"
)
FW_KNOWN_RE = re.compile(
    r"(?i)(?:^|[^a-z0-9.])(5\.05|6\.72|7\.02|7\.55|8\.52|8\.84|8\.95|9\.00|9\.03|9\.60|10\.01|10\.50|11\.00|11\.50|12\.00|12\.02|12\.50|12\.52)(?:[^0-9.]|$)"
)
RUS_RE = re.compile(
    r"(?i)(?:^|[^a-z0-9])(FULL\s*RUS|FULLRUS|MULTI\+RUS|MULTI/RUS|RUS/ENG|ENG/RUS|RUSTEXT|RUSSUB|RUSSOUND|RUSFULL|RUS|RU|MORPHEUSGAMES)(?:[^a-z0-9]|$)|(?:_|\[|\()(?:ENG_)?RUS(?:TEXT|SUB|SOUND|FULL)?(?:_|\]|\))"
)
SIZE_UNIT_AFTER_RE = re.compile(r"^\s*(?:gb|mb|гб|мб|tb|тб|kb|кб)", re.I)

KNOWN_FW_SET = {
    "5.05", "6.72", "7.02", "7.55", "8.52", "8.84", "8.95", "9.00", "9.03",
    "9.60", "10.01", "10.50", "11.00", "11.50", "12.00", "12.02", "12.50", "12.52",
    "13.00", "13.02", "13.04", "13.18", "13.50", "13.52", "14.00", "14.04", "14.05",
}


def clean_text(s: str) -> str:
    s = html.unescape(str(s or ""))
    return (
        s.replace("\u2014", "-")
        .replace("\u2013", "-")
        .replace("\u2012", "-")
        .replace("\u2015", "-")
        .replace("\u2212", "-")
        .replace("\u00b7", "-")
        .replace("\xa0", " ")
        .strip()
    )


def extract_cusa_and_region(text: str):
    tid = ""
    reg = ""
    m_cid = CID_REGION_RE.search(text)
    if m_cid:
        pfx = m_cid.group(1).upper()
        tid = m_cid.group(2).upper()
        reg = {"EP": "EUR", "UP": "USA", "JP": "JPN", "HP": "ASIA", "KP": "ASIA"}.get(pfx, "")
    if not tid:
        m = CUSA_RE.search(text)
        if m:
            tid = m.group(1).upper()
    if not reg:
        up = text.upper()
        if re.search(r"[\[\(\s/_-](EUR|EU)[\]\)\s/_-]", up):
            reg = "EUR"
        elif re.search(r"[\[\(\s/_-](USA|US)[\]\)\s/_-]", up):
            reg = "USA"
        elif re.search(r"[\[\(\s/_-](JPN|JP|JAPAN)[\]\)\s/_-]", up):
            reg = "JPN"
        elif re.search(r"[\[\(\s/_-](ASIA|HK|CHN)[\]\)\s/_-]", up):
            reg = "ASIA"
        elif re.search(r"[\[\(\s/_-](RUS)[\]\)\s/_-]", up):
            reg = "RUS"
    return tid, reg


def extract_fw(text: str) -> str:
    m = FW_CTX_RE.search(text)
    if m:
        return m.group(1)
    m2 = FW_KNOWN_RE.search(text)
    if m2:
        start = m2.start(1)
        before = text[:start].rstrip()
        if not before.endswith(("v", "V")):
            return m2.group(1)
    return ""


def extract_version(text: str) -> str:
    m_a = PKG_APPVER_RE.search(text)
    if m_a:
        major = int(m_a.group(1))
        minor = m_a.group(2)
        if major > 0 or minor != "00":
            return f"{major}.{minor}"
    for m in VER_EXPLICIT_RE.finditer(text):
        ver = m.group(1)
        after = text[m.end():m.end() + 6]
        if SIZE_UNIT_AFTER_RE.match(after):
            continue
        before_low = text[max(0, m.start() - 16):m.start()].lower()
        if any(k in before_low for k in ("fw", "firmware", "backport", "бэкпорт", "прошив", "по ")):
            continue
        # Reject bracketed exploit firmware numbers without explicit 'v'
        tok = m.group(0)
        if tok.startswith("[") and ver in KNOWN_FW_SET:
            continue
        return ver
    return ""


def detect_lang(title: str) -> str:
    low = title.lower()
    up = title.upper()
    no_rus = any(k in low for k in ("без перевода", "без рус", "только англ"))
    if not no_rus and (RUS_RE.search(title) or "русск" in low or "[рус" in low or "(рус" in low):
        return "RUS"
    if re.search(r"[\[\(\s/_-](ENG|EN)[\]\)\s/_-]", up):
        return "ENG"
    if re.search(r"[\[\(\s/_-](JPN|JAP|JP)[\]\)\s/_-]", up):
        return "JPN"
    if re.search(r"[\[\(\s/_-](FR|FRA)[\]\)\s/_-]", up):
        return "FR"
    if re.search(r"[\[\(\s/_-](DEU|GER)[\]\)\s/_-]", up):
        return "DE"
    if re.search(r"[\[\(\s/_-](SPA|ESP)[\]\)\s/_-]", up):
        return "ES"
    if "[MULTI" in up or "(MULTI" in up:
        return "MULTI"
    return ""


def parse_torrent_header(data: bytes):
    """Extract torrent display name + any .pkg/inner path strings from first 6 KB before 6:pieces."""
    if not data.startswith(b"d"):
        return "", ""
    # Find 4:name<len>:<value>
    name = ""
    m_name = re.search(rb"4:name(\d+):", data)
    if m_name:
        nlen = int(m_name.group(1))
        if 1 <= nlen <= 260:
            raw_n = data[m_name.end():m_name.end() + nlen]
            if len(raw_n) == nlen:
                name = clean_text(raw_n.decode("utf-8", "replace"))
    # Collect ASCII/UTF-8 metadata strings (excluding binary piece hashes)
    cut = data.find(b"6:pieces")
    meta = data[:cut] if cut > 0 else data[:4096]
    meta_txt = meta.decode("utf-8", "ignore")
    return name, meta_txt


def doh_resolve(host: str):
    c = http.client.HTTPSConnection("1.1.1.1", timeout=6, context=CTX)
    c.request("GET", f"/dns-query?name={host}&type=A", headers={"Accept": "application/dns-json"})
    d = json.loads(c.getresponse().read().decode("utf-8", "replace"))
    c.close()
    return [a["data"] for a in d.get("Answer", []) if a.get("type") == 1]


class KeepAliveFetcher:
    def __init__(self, ips):
        self.ips = ips
        self.idx = 0

    def close(self):
        pass

    def fetch_head(self, info_hash: str):
        """Returns (body_bytes, is_confirmed_404)."""
        req = (
            f"GET /torrent/{info_hash}.torrent HTTP/1.1\r\n"
            f"Host: itorrents.net\r\n"
            f"User-Agent: {UA}\r\n"
            f"Range: bytes=0-8191\r\n"
            f"Accept-Encoding: identity\r\n"
            f"Connection: close\r\n\r\n"
        ).encode("ascii")
        for attempt in range(3):
            sock = None
            try:
                ip = self.ips[(self.idx + attempt) % len(self.ips)]
                self.idx += 1
                raw = socket.create_connection((ip, 443), timeout=1.8)
                raw.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                sock = CTX.wrap_socket(raw, server_hostname="itorrents.net")
                sock.settimeout(1.8)
                sock.sendall(req)
                buf = bytearray()
                header_end = -1
                content_len = -1
                status = 0
                while True:
                    chunk = sock.recv(8192)
                    if not chunk:
                        break
                    buf.extend(chunk)
                    if header_end < 0:
                        sep = buf.find(b"\r\n\r\n")
                        if sep >= 0:
                            header_end = sep + 4
                            hdr_s = buf[:sep].decode("latin1", "replace")
                            first_line = hdr_s.split("\r\n", 1)[0]
                            parts = first_line.split()
                            status = int(parts[1]) if len(parts) > 1 and parts[1].isdigit() else 0
                            for line in hdr_s.split("\r\n")[1:]:
                                if line.lower().startswith("content-length:"):
                                    try:
                                        content_len = int(line.split(":", 1)[1].strip())
                                    except ValueError:
                                        pass
                    if header_end >= 0 and content_len >= 0 and len(buf) >= header_end + content_len:
                        break
                    if header_end >= 0 and len(buf) - header_end >= 8192:
                        break
                if status in (200, 206) and header_end >= 0:
                    return (bytes(buf[header_end:header_end + content_len]) if content_len >= 0 else bytes(buf[header_end:])), False
                if status == 404:
                    return b"", True
                if status in (429, 503):
                    time.sleep(0.25)
                    continue
                return b"", False
            except Exception:
                continue
            finally:
                if sock:
                    try:
                        sock.close()
                    except Exception:
                        pass
        return b"", False


def save_compressed_index(by_id_dict, t0, pvc_total=0):
    topics = []
    with_cusa = 0
    with_ver = 0
    for item in list(by_id_dict.values()):
        n = clean_text(item["n"])
        if not n:
            continue
        cusa = item.get("tid", "")
        reg = item.get("reg", "")
        if not cusa or not reg:
            c2, r2 = extract_cusa_and_region(n)
            if not cusa:
                cusa = c2
            if not reg:
                reg = r2
        ver = item.get("ver", "") or extract_version(n)
        fw = item.get("fw", "") or extract_fw(n)
        lang = item.get("lang", "") or detect_lang(n)
        out_item = {
            "t": item["t"],
            "n": n,
            "h": item.get("h", ""),
            "sd": int(item.get("sd", 0) or 0),
            "sz": int(item.get("sz", 0) or 0),
            "rt": int(item.get("rt", 0) or 0),
        }
        if cusa:
            out_item["tid"] = cusa
            with_cusa += 1
        if ver:
            out_item["ver"] = ver
            with_ver += 1
        if reg:
            out_item["reg"] = reg
        if fw:
            out_item["fw"] = fw
        if lang:
            out_item["lang"] = lang
        topics.append(out_item)
    topics.sort(key=lambda x: (x["sd"], x["rt"]), reverse=True)
    if len(topics) < 98:
        return len(topics), with_cusa, with_ver
    root = {"topics": topics}
    if pvc_total > 0:
        root["pvc_total"] = int(pvc_total)
    payload = json.dumps(root, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    tmp = DST.with_suffix(".gz.tmp")
    with gzip.open(tmp, "wb", compresslevel=9) as f:
        f.write(payload)
    os.replace(tmp, DST)
    print(f"SAVED {DST}: {len(topics)} topics ({(len(topics)+19)//20} pages), pvc_total={pvc_total}, with_cusa={with_cusa}, with_ver={with_ver}, gz={DST.stat().st_size/1024:.1f} KB, elapsed={time.time()-t0:.1f}s", flush=True)
    return len(topics), with_cusa, with_ver


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--max-fetch", type=int, default=0, help="Max missing hashes to fetch live from itorrents.net (0 = skip live fetch)")
    ap.add_argument("--enrich-cusa", action="store_true", help="Resolve missing CUSA IDs via PlayStation Store Chihiro API")
    args = ap.parse_args()
    t0 = time.time()
    by_id = {}

    # 1. Load existing embedded index
    if DST.exists():
        with gzip.open(DST, "rt", encoding="utf-8") as f:
            old = json.load(f)
        for item in old.get("topics", []):
            tid = str(item.get("t", "")).strip()
            name = clean_text(item.get("n", ""))
            if tid and name:
                by_id[tid] = {
                    "t": int(tid) if tid.isdigit() else tid,
                    "n": name,
                    "h": str(item.get("h", "")).upper(),
                    "sd": int(item.get("sd", 0) or 0),
                    "sz": int(item.get("sz", 0) or 0),
                    "rt": int(item.get("rt", 0) or 0),
                    "tid": str(item.get("tid", "")).upper(),
                    "ver": str(item.get("ver", "")),
                    "reg": str(item.get("reg", "")).upper(),
                    "fw": str(item.get("fw", "")),
                    "lang": str(item.get("lang", "")).upper(),
                }
    print(f"Loaded existing embedded index: {len(by_id)}", flush=True)

    # 2. Merge local delta cache if present
    if DELTA_PATH.exists():
        try:
            delta = json.loads(DELTA_PATH.read_text(encoding="utf-8"))
            for item in delta:
                tid = str(item.get("topicId", "")).strip()
                name = clean_text(item.get("title", ""))
                if not tid or not name:
                    continue
                if tid not in by_id or len(name) > len(by_id[tid]["n"]):
                    by_id[tid] = {
                        "t": int(tid) if tid.isdigit() else tid,
                        "n": name,
                        "h": str(item.get("infoHash", "")).upper(),
                        "sd": int(item.get("seeds", 0) or 0),
                        "sz": int(item.get("sizeBytes", 0) or 0),
                        "rt": int(item.get("regTime", 0) or 0),
                        "tid": str(item.get("titleId", "")).upper(),
                        "ver": "",
                        "reg": "",
                        "fw": str(item.get("firmware", "")),
                        "lang": str(item.get("language", "")).upper(),
                    }
        except Exception as e:
            print(f"Warn delta: {e}", flush=True)

    # 3. Load incremental resolved cache (resume support) - discard transient timeouts/503s!
    resolved_cache = {}
    if CACHE_TMP.exists():
        try:
            raw_cache = json.loads(CACHE_TMP.read_text(encoding="utf-8"))
            resolved_cache = {k: v for k, v in raw_cache.items() if v.get("n") or v.get("nf")}
            print(f"Loaded resume cache: {len(resolved_cache)} definitive entries (discarded {len(raw_cache) - len(resolved_cache)} transient misses)", flush=True)
        except Exception:
            resolved_cache = {}

    # 4. Fetch ALL ~4,192 topics from api.rutracker.cc/v1/static/pvc/f/973
    req = urllib.request.Request("https://api.rutracker.cc/v1/static/pvc/f/973", headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=15, context=CTX) as r:
        pvc = json.loads(r.read().decode("utf-8", "replace")).get("result", {})
    print(f"Fetched PVC f=973: {len(pvc)} total topics", flush=True)

    # 5. Update existing stats & collect missing topics sorted by seeds desc, reg_time desc
    missing = []
    for tid, arr in pvc.items():
        if not isinstance(arr, list) or len(arr) < 8:
            continue
        sd = int(arr[1] or 0)
        rt = int(arr[2] or 0)
        sz = int(arr[3] or 0)
        ih = str(arr[7] or "").upper()
        if tid in by_id:
            by_id[tid]["sd"] = sd
            if sz > 0:
                by_id[tid]["sz"] = sz
            if rt > 0:
                by_id[tid]["rt"] = rt
            if len(ih) == 40:
                by_id[tid]["h"] = ih
        elif len(ih) == 40:
            missing.append((tid, ih, sd, sz, rt))

    missing.sort(key=lambda x: (x[2], x[4]), reverse=True)
    print(f"Missing topics to resolve via itorrents.net: {len(missing)}", flush=True)

    # Apply already-cached resolutions first
    to_fetch = []
    for tid, ih, sd, sz, rt in missing:
        if ih in resolved_cache:
            c = resolved_cache[ih]
            if c.get("n"):
                by_id[tid] = {
                    "t": int(tid) if tid.isdigit() else tid,
                    "n": c["n"],
                    "h": ih,
                    "sd": sd,
                    "sz": sz,
                    "rt": rt,
                    "tid": c.get("tid", ""),
                    "ver": c.get("ver", ""),
                    "reg": c.get("reg", ""),
                    "fw": c.get("fw", ""),
                    "lang": c.get("lang", ""),
                }
        else:
            to_fetch.append((tid, ih, sd, sz, rt))

    pvc_total = len(pvc)
    print(f"Need live fetch: {len(to_fetch)} (already cached: {len(missing) - len(to_fetch)}, max_fetch={args.max_fetch})", flush=True)

    if args.max_fetch > 0:
        to_fetch = to_fetch[:args.max_fetch]
    else:
        to_fetch = []

    if to_fetch:
        cand_ips = list(dict.fromkeys((doh_resolve("itorrents.net") or []) + ["172.67.183.202", "188.114.96.0", "188.114.97.0"]))
        # Probe and keep ONLY fast live edge IPs (never stall half the pool on a dead IP!)
        ips = []
        for ip in cand_ips:
            try:
                raw = socket.create_connection((ip, 443), timeout=2.0)
                s = CTX.wrap_socket(raw, server_hostname="itorrents.net")
                s.settimeout(2.0)
                s.sendall(b"GET /torrent/A65FB94C0DC8D7D987147B6F538E5961F2891AC6.torrent HTTP/1.1\r\nHost: itorrents.net\r\nRange: bytes=0-255\r\nConnection: close\r\n\r\n")
                head = s.recv(512)
                s.close()
                if b"206" in head or b"200" in head:
                    ips.append(ip)
                    print(f"  fast edge IP OK: {ip}", flush=True)
            except Exception:
                print(f"  skipping dead edge IP: {ip}", flush=True)
        if not ips:
            ips = ["172.67.183.202"]
        print(f"itorrents.net active fast IPs: {ips}", flush=True)

        tls = threading.local()
        lock = threading.Lock()
        done_cnt = 0
        ok_cnt = 0
        total_fetch = len(to_fetch)

        def worker(item):
            nonlocal done_cnt, ok_cnt
            tid, ih, sd, sz, rt = item
            f = getattr(tls, "fetcher", None)
            if f is None:
                f = KeepAliveFetcher(ips)
                tls.fetcher = f
            raw, is_404 = f.fetch_head(ih)
            name, meta = parse_torrent_header(raw) if raw else ("", "")
            rec = None
            if name and len(name) >= 2:
                combined = f"{name} {meta}"
                cusa, reg = extract_cusa_and_region(combined)
                ver = extract_version(combined)
                fw = extract_fw(combined)
                lang = detect_lang(combined)
                rec = {"n": name, "tid": cusa, "ver": ver, "reg": reg, "fw": fw, "lang": lang}
            elif is_404:
                rec = {"n": "", "nf": True}
            with lock:
                done_cnt += 1
                if rec and rec.get("n"):
                    ok_cnt += 1
                    by_id[tid] = {
                        "t": int(tid) if tid.isdigit() else tid,
                        "n": rec["n"],
                        "h": ih,
                        "sd": sd,
                        "sz": sz,
                        "rt": rt,
                        "tid": rec["tid"],
                        "ver": rec["ver"],
                        "reg": rec["reg"],
                        "fw": rec["fw"],
                        "lang": rec["lang"],
                    }
                if rec is not None:
                    resolved_cache[ih] = rec
                if done_cnt % 50 == 0 or done_cnt == total_fetch:
                    print(f"  progress {done_cnt}/{total_fetch} (resolved={ok_cnt}, total_idx={len(by_id)}, elapsed={time.time()-t0:.1f}s)", flush=True)
                if done_cnt % 200 == 0 or done_cnt == total_fetch:
                    try:
                        CACHE_TMP.write_text(json.dumps(resolved_cache, ensure_ascii=False), encoding="utf-8")
                    except Exception:
                        pass
                if done_cnt % 500 == 0:
                    try:
                        save_compressed_index(by_id, t0, pvc_total)
                    except Exception as e:
                        print(f"  warn incremental save: {e}", flush=True)

        # 6 workers avoids CF 503 throttling while rotating across active edge IPs
        with concurrent.futures.ThreadPoolExecutor(max_workers=6) as ex:
            list(ex.map(worker, to_fetch))

    # 6. Merge Atom feed for newest named topics
    try:
        req_a = urllib.request.Request("https://feed.rutracker.cc/atom/f/973.atom", headers={"User-Agent": UA})
        with urllib.request.urlopen(req_a, timeout=8, context=CTX) as ra:
            xml_txt = ra.read().decode("utf-8", "replace")
        atom_added = 0
        for entry in xml_txt.split("<entry>")[1:]:
            tm = re.search(r"<title[^>]*>(.*?)</title>", entry, re.S | re.I)
            im = re.search(r"viewtopic\.php\?t=(\d+)", entry)
            if not (tm and im):
                continue
            tid = im.group(1)
            title = clean_text(tm.group(1))
            if tid and len(title) >= 3 and tid not in by_id:
                cusa, reg = extract_cusa_and_region(title)
                by_id[tid] = {
                    "t": int(tid),
                    "n": title,
                    "h": "",
                    "sd": 1,
                    "sz": 0,
                    "rt": int(time.time()),
                    "tid": cusa,
                    "ver": extract_version(title),
                    "reg": reg,
                    "fw": extract_fw(title),
                    "lang": detect_lang(title),
                }
                atom_added += 1
        print(f"Atom feed merged: +{atom_added} topics", flush=True)
    except Exception as e:
        print(f"Warn Atom: {e}", flush=True)

    # 6b. Optional CUSA enrichment via PlayStation Store Chihiro API
    if args.enrich_cusa:
        import urllib.parse as _up
        cusa_re = re.compile(r"(CUSA\d{5})", re.I)
        stop_words = {"the", "of", "and", "for", "in", "a", "an", "tm", "edition", "ps4", "ps5", "remastered", "game", "year"}

        def norm_clean_title(raw):
            s = raw.replace("_", " ")
            s = re.sub(r"\[[^\]]*\]", " ", s)
            s = re.sub(r"\([^)]*\)", " ", s)
            s = re.sub(r"(?i)\s+(?:repack\s+by\s+.*$|by\s+(?:cyb1k|opoisso893|fugazi|arczi|kiiwii|morpheusgames|duplex|unlimited|ps4\s*repack)\b.*$)", "", s)
            s = re.sub(r"(?i)\b(?:playstation\s*4\s+edition|game\s+of\s+the\s+year\s+edition|game\s+of\s+the\s+year|goty|definitive\s+edition|complete\s+edition|director'?s\s+cut|ultimate\s+edition|remastered|remake|repack|fullrus|rus|eng|ps4|pkg|fpkg|eur|usa|jpn|v\d+\.\d+(?:\.\d+)*|\d+\.\d+\.\d+)\b", " ", s)
            return re.sub(r"\s+", " ", s).strip(" -_|:.")

        def tok_score(q, c):
            qt = [w for w in re.sub(r"[^a-z0-9 ]", " ", q.lower()).split() if w not in stop_words]
            ct = [w for w in re.sub(r"[^a-z0-9 ]", " ", c.lower()).split() if w not in stop_words]
            if not qt or not ct:
                return 0.0
            m = sum(1 for w in qt if w in ct)
            if m == 0:
                return 0.0
            sc = (m / len(qt)) * 0.56 + (m / len(ct)) * 0.44
            extra_c = len(ct) - m
            seq_words = {"ii", "iii", "iv", "vi", "vii", "viii", "ix", "xi", "xii", "ragnarok", "part"}
            if extra_c > 0 and any((w not in qt) and (w.isdigit() or w in seq_words) for w in ct):
                sc *= 0.45
            return sc

        need_cusa = [k for k, v in by_id.items() if not v.get("tid") and v.get("n")]
        print(f"Enriching CUSA via PS Store Chihiro for {len(need_cusa)} topics...", flush=True)
        enriched = 0

        def lookup_one(k):
            name = by_id[k]["n"]
            # Prefer Latin/English segment on bilingual "/" or "|" separated titles
            segs = [s.strip() for s in re.split(r"[/|]", name) if len(s.strip()) >= 3]
            lat_seg = next((s for s in segs if any(c.isascii() and c.isalpha() for c in s) and not any("\u0400" <= ch <= "\u04ff" for ch in s)), name)
            clean = norm_clean_title(lat_seg)
            if len(clean) < 3 or any("\u0400" <= ch <= "\u04ff" for ch in clean):
                return (k, "")
            u = f"https://store.playstation.com/store/api/chihiro/00_09_000/tumbler/US/en/999/{_up.quote(clean)}?suggested_size=8&mode=game"
            try:
                req = urllib.request.Request(u, headers={"User-Agent": UA})
                with urllib.request.urlopen(req, timeout=5, context=CTX) as r:
                    data = json.loads(r.read().decode("utf-8", "replace"))
                best = (0.0, "")
                for link in data.get("links", []):
                    cid = str(link.get("id", ""))
                    cm = cusa_re.search(cid)
                    if not cm:
                        continue
                    lname = str(link.get("name", ""))
                    sc = tok_score(clean, lname)
                    if sc < 0.62:
                        continue
                    plats = " ".join(link.get("playable_platform", [])).upper()
                    if "PS4" in plats:
                        sc += 0.12
                    if sc > best[0]:
                        best = (sc, cm.group(1).upper())
                return (k, best[1])
            except Exception:
                return (k, "")

        with concurrent.futures.ThreadPoolExecutor(max_workers=6) as ex:
            for k, cusa in ex.map(lookup_one, need_cusa):
                if cusa:
                    by_id[k]["tid"] = cusa
                    enriched += 1
        print(f"PS Store CUSA enrichment resolved: +{enriched} topics", flush=True)

    # 7. Enrich missing ver/tid/reg/fw/lang across all entries & compact output
    n_tot, with_cusa, with_ver = save_compressed_index(by_id, t0, pvc_total)
    print(f"Final count: {n_tot} topics ({(n_tot+19)//20} pages @ 20/page), pvc_total={pvc_total}, with_cusa={with_cusa}, with_ver={with_ver}, elapsed={time.time()-t0:.1f}s", flush=True)
    if n_tot < 98:
        sys.exit(1)


if __name__ == "__main__":
    main()
