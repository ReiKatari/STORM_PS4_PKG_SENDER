"""Generate unique STORM PS4 PKG SENDER neon line-art icon, ICO, logo, and Android adaptive icons."""

from __future__ import annotations

import math
import struct
from io import BytesIO
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = ROOT / "assets"
ANDROID_RES = ROOT / "android" / "app" / "src" / "main" / "res"


def _arc_point(cx: float, cy: float, r: float, deg: float) -> tuple[float, float]:
    rad = math.radians(deg)
    return cx + r * math.cos(rad), cy + r * math.sin(rad)


def _arrow_head(
    cx: float,
    cy: float,
    r: float,
    end_deg: float,
    clockwise: bool,
    length: float = 34.0,
    spread_deg: float = 34.0,
) -> str:
    ex, ey = _arc_point(cx, cy, r, end_deg)
    rad = math.radians(end_deg)
    tx, ty = (-math.sin(rad), math.cos(rad)) if clockwise else (math.sin(rad), -math.cos(rad))
    bx, by = -tx, -ty
    a1 = math.radians(spread_deg)
    a2 = -a1
    x1 = ex + length * (bx * math.cos(a1) - by * math.sin(a1))
    y1 = ey + length * (bx * math.sin(a1) + by * math.cos(a1))
    x2 = ex + length * (bx * math.cos(a2) - by * math.sin(a2))
    y2 = ey + length * (bx * math.sin(a2) + by * math.cos(a2))
    return f"M {x1:.1f} {y1:.1f} L {ex:.1f} {ey:.1f} L {x2:.1f} {y2:.1f}"


def build_svg(*, rounded: bool = True, tray: bool = False, transparent_bg: bool = False) -> str:
    """Isometric neon PKG cube with dual high-speed LAN transfer arcs + STORM cyan lightning bolt."""
    cx, cy = 512.0, 512.0

    if tray:
        rx_box, ry_box, sz_box, corner = 20, 20, 984, 196
        rim_w = 12.0
        scale = 1.12
        cube_w = 17.0
        arc_w = 20.0
        arc_r = 374.0
        arrow_len = 42.0
        bolt_scale = 1.25
    else:
        rx_box, ry_box, sz_box, corner = 36, 36, 952, 190
        rim_w = 4.5
        scale = 1.0 if rounded else 1.04
        cube_w = 12.0
        arc_w = 12.0
        arc_r = 366.0
        arrow_len = 34.0
        bolt_scale = 1.0

    # Isometric PKG cube vertices centered slightly lower for visual balance
    ox, oy = 512.0, 520.0
    dx, dy_top, dy_side = 212.0, 118.0, 232.0
    v_top = (ox, oy - dy_top - 110.0)
    v_tr = (ox + dx, oy - 110.0)
    v_br = (ox + dx, oy - 110.0 + dy_side)
    v_bot = (ox, oy + dy_top - 110.0 + dy_side)
    v_bl = (ox - dx, oy - 110.0 + dy_side)
    v_tl = (ox - dx, oy - 110.0)
    v_mid = (ox, oy + dy_top - 110.0)

    cube_outer = (
        f"M {v_top[0]:.1f} {v_top[1]:.1f} L {v_tr[0]:.1f} {v_tr[1]:.1f} "
        f"L {v_br[0]:.1f} {v_br[1]:.1f} L {v_bot[0]:.1f} {v_bot[1]:.1f} "
        f"L {v_bl[0]:.1f} {v_bl[1]:.1f} L {v_tl[0]:.1f} {v_tl[1]:.1f} Z"
    )
    cube_ribs = (
        f"M {v_tl[0]:.1f} {v_tl[1]:.1f} L {v_mid[0]:.1f} {v_mid[1]:.1f} "
        f"L {v_tr[0]:.1f} {v_tr[1]:.1f} "
        f"M {v_mid[0]:.1f} {v_mid[1]:.1f} L {v_bot[0]:.1f} {v_bot[1]:.1f}"
    )

    # Top face subtle isometric inner circuit diamond
    s_inner = 0.46
    tc = ((v_top[0] + v_mid[0]) / 2.0, (v_top[1] + v_mid[1]) / 2.0)
    def lerp(p):
        return (tc[0] + (p[0] - tc[0]) * s_inner, tc[1] + (p[1] - tc[1]) * s_inner)
    d1, d2, d3, d4 = lerp(v_top), lerp(v_tr), lerp(v_mid), lerp(v_tl)
    top_diamond = (
        f"M {d1[0]:.1f} {d1[1]:.1f} L {d2[0]:.1f} {d2[1]:.1f} "
        f"L {d3[0]:.1f} {d3[1]:.1f} L {d4[0]:.1f} {d4[1]:.1f} Z"
    )

    # Dual high-speed LAN send/stream orbital arcs
    r_s = _arc_point(cx, cy, arc_r, -52)
    r_e = _arc_point(cx, cy, arc_r, 42)
    right_arc = f"M {r_s[0]:.1f} {r_s[1]:.1f} A {arc_r:.1f} {arc_r:.1f} 0 0 1 {r_e[0]:.1f} {r_e[1]:.1f}"
    right_arrow = _arrow_head(cx, cy, arc_r, 42, clockwise=True, length=arrow_len, spread_deg=34.0)

    l_s = _arc_point(cx, cy, arc_r, 128)
    l_e = _arc_point(cx, cy, arc_r, 222)
    left_arc = f"M {l_s[0]:.1f} {l_s[1]:.1f} A {arc_r:.1f} {arc_r:.1f} 0 0 1 {l_e[0]:.1f} {l_e[1]:.1f}"
    left_arrow = _arrow_head(cx, cy, arc_r, 222, clockwise=True, length=arrow_len, spread_deg=34.0)

    # 3 speed chevron ticks flying out top-right (sender stream accent)
    bolt_pts = "544,322 440,502 508,502 478,684 590,482 522,482"

    # Corner nodes on the isometric cube
    node_pts = [v_top, v_tr, v_br, v_bot, v_bl, v_tl]
    node_colors = ["#67FFFF", "#38BDF8", "#8B5CF6", "#F472FF", "#8B5CF6", "#38BDF8"]
    nodes_svg = ""
    if not tray:
        for (nx, ny), col in zip(node_pts, node_colors):
            nodes_svg += (
                f'<circle cx="{nx:.1f}" cy="{ny:.1f}" r="18" fill="#060918"/>'
                f'<circle cx="{nx:.1f}" cy="{ny:.1f}" r="14" fill="#060918" stroke="url(#neonVert)" stroke-width="6.5"/>'
                f'<circle cx="{nx:.1f}" cy="{ny:.1f}" r="5.5" fill="{col}"/>'
            )

    if transparent_bg:
        bg_block = ""
        clip_open = "<g>"
        clip_close = "</g>"
        clip_def = ""
        rim_block = ""
        glow_rect = ""
    elif rounded:
        bg_block = f'''
  <g filter="url(#squircleShadow)">
    <rect x="{rx_box}" y="{ry_box}" width="{sz_box}" height="{sz_box}" rx="{corner}" ry="{corner}" fill="#060918"/>
  </g>'''
        clip_def = f'''
    <clipPath id="squircleClip">
      <rect x="{rx_box}" y="{ry_box}" width="{sz_box}" height="{sz_box}" rx="{corner}" ry="{corner}"/>
    </clipPath>'''
        clip_open = '<g clip-path="url(#squircleClip)">'
        clip_close = "</g>"
        rim_block = f'''
    <rect x="{rx_box + rim_w / 2:.2f}" y="{ry_box + rim_w / 2:.2f}"
          width="{sz_box - rim_w:.2f}" height="{sz_box - rim_w:.2f}"
          rx="{corner - rim_w / 2:.2f}" ry="{corner - rim_w / 2:.2f}"
          fill="none" stroke="url(#rimGrad)" stroke-width="{rim_w}" filter="url(#rimGlow)"/>'''
        glow_rect = '''
    <rect x="0" y="0" width="1024" height="1024" fill="url(#midBlueGlow)"/>
    <rect x="0" y="0" width="1024" height="1024" fill="url(#topCyanGlow)"/>
    <rect x="0" y="0" width="1024" height="1024" fill="url(#bottomPurpleGlow)"/>'''
    else:
        bg_block = '<rect x="0" y="0" width="1024" height="1024" fill="#060918"/>'
        clip_def = ""
        clip_open = "<g>"
        clip_close = "</g>"
        rim_block = ""
        glow_rect = '''
    <rect x="0" y="0" width="1024" height="1024" fill="url(#midBlueGlow)"/>
    <rect x="0" y="0" width="1024" height="1024" fill="url(#topCyanGlow)"/>
    <rect x="0" y="0" width="1024" height="1024" fill="url(#bottomPurpleGlow)"/>'''

    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <defs>
    <radialGradient id="topCyanGlow" cx="50%" cy="26%" r="50%">
      <stop offset="0%" stop-color="#00F0FF" stop-opacity="0.26"/>
      <stop offset="45%" stop-color="#0284C7" stop-opacity="0.12"/>
      <stop offset="100%" stop-color="#060918" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="midBlueGlow" cx="50%" cy="50%" r="44%">
      <stop offset="0%" stop-color="#3B82F6" stop-opacity="0.24"/>
      <stop offset="55%" stop-color="#1D4ED8" stop-opacity="0.10"/>
      <stop offset="100%" stop-color="#060918" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="bottomPurpleGlow" cx="50%" cy="76%" r="48%">
      <stop offset="0%" stop-color="#DF3BFF" stop-opacity="0.26"/>
      <stop offset="45%" stop-color="#7E22CE" stop-opacity="0.12"/>
      <stop offset="100%" stop-color="#060918" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="neonVert" gradientUnits="userSpaceOnUse" x1="512" y1="140" x2="512" y2="884">
      <stop offset="0%" stop-color="#00F0FF"/>
      <stop offset="28%" stop-color="#0EA5E9"/>
      <stop offset="52%" stop-color="#3B82F6"/>
      <stop offset="76%" stop-color="#9333EA"/>
      <stop offset="100%" stop-color="#DF3BFF"/>
    </linearGradient>
    <linearGradient id="neonCore" gradientUnits="userSpaceOnUse" x1="512" y1="140" x2="512" y2="884">
      <stop offset="0%" stop-color="#C8FFFF"/>
      <stop offset="50%" stop-color="#93C5FD"/>
      <stop offset="100%" stop-color="#F5B8FF"/>
    </linearGradient>
    <linearGradient id="rimGrad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#00F0FF" stop-opacity="0.62"/>
      <stop offset="50%" stop-color="#3B82F6" stop-opacity="0.45"/>
      <stop offset="100%" stop-color="#DF3BFF" stop-opacity="0.62"/>
    </linearGradient>
    <linearGradient id="boltCyan" x1="20%" y1="0%" x2="80%" y2="100%">
      <stop offset="0%" stop-color="#AEFFFF"/>
      <stop offset="45%" stop-color="#22F8FF"/>
      <stop offset="100%" stop-color="#00D4FF"/>
    </linearGradient>
    <filter id="squircleShadow" x="-10%" y="-10%" width="120%" height="120%">
      <feDropShadow dx="0" dy="3" stdDeviation="6" flood-color="#000000" flood-opacity="0.60"/>
    </filter>
    <filter id="rimGlow" x="-8%" y="-8%" width="116%" height="116%">
      <feGaussianBlur in="SourceGraphic" stdDeviation="4" result="b"/>
      <feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
    <filter id="neonGlow" x="-35%" y="-35%" width="170%" height="170%">
      <feGaussianBlur in="SourceGraphic" stdDeviation="20" result="g1"/>
      <feGaussianBlur in="SourceGraphic" stdDeviation="7.5" result="g2"/>
      <feGaussianBlur in="SourceGraphic" stdDeviation="2.5" result="g3"/>
      <feMerge><feMergeNode in="g1"/><feMergeNode in="g2"/><feMergeNode in="g3"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
    <filter id="boltGlow" x="-60%" y="-60%" width="220%" height="220%">
      <feGaussianBlur in="SourceGraphic" stdDeviation="22" result="b1"/>
      <feGaussianBlur in="SourceGraphic" stdDeviation="8" result="b2"/>
      <feGaussianBlur in="SourceGraphic" stdDeviation="2.5" result="b3"/>
      <feMerge><feMergeNode in="b1"/><feMergeNode in="b2"/><feMergeNode in="b3"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
    <mask id="boltCutout">
      <rect x="0" y="0" width="1024" height="1024" fill="#FFFFFF"/>
      <g transform="translate(512,504) scale({bolt_scale:.3f}) translate(-512,-504)">
        <polygon points="{bolt_pts}" fill="#000000" stroke="#000000" stroke-width="26" stroke-linejoin="round"/>
      </g>
    </mask>
    {clip_def}
  </defs>
  {bg_block}
  {clip_open}
    {glow_rect}
    <g transform="translate(512,512) scale({scale:.3f}) translate(-512,-512)">
      <!-- Subtle translucent cube face fill -->
      <path d="{cube_outer}" fill="#0B163A" fill-opacity="0.46"/>
      <g filter="url(#neonGlow)">
        <!-- Orbital LAN Send / Transfer Arcs -->
        <path d="{right_arc}" fill="none" stroke="url(#neonVert)" stroke-width="{arc_w:.1f}" stroke-linecap="round"/>
        <path d="{right_arrow}" fill="none" stroke="url(#neonVert)" stroke-width="{arc_w:.1f}" stroke-linecap="round" stroke-linejoin="round"/>
        <path d="{left_arc}" fill="none" stroke="url(#neonVert)" stroke-width="{arc_w:.1f}" stroke-linecap="round"/>
        <path d="{left_arrow}" fill="none" stroke="url(#neonVert)" stroke-width="{arc_w:.1f}" stroke-linecap="round" stroke-linejoin="round"/>
        <path d="{right_arc}" fill="none" stroke="url(#neonCore)" stroke-width="{max(2.0, arc_w * 0.25):.1f}" stroke-linecap="round" opacity="0.50"/>
        <path d="{left_arc}" fill="none" stroke="url(#neonCore)" stroke-width="{max(2.0, arc_w * 0.25):.1f}" stroke-linecap="round" opacity="0.50"/>

        <!-- Isometric PKG Cube -->
        <g mask="url(#boltCutout)">
          <path d="{cube_outer}" fill="none" stroke="url(#neonVert)" stroke-width="{cube_w:.1f}" stroke-linejoin="round"/>
          <path d="{cube_outer}" fill="none" stroke="url(#neonCore)" stroke-width="{max(2.0, cube_w * 0.26):.1f}" stroke-linejoin="round" opacity="0.48"/>
          <path d="{cube_ribs}" fill="none" stroke="url(#neonVert)" stroke-width="{cube_w * 0.85:.1f}" stroke-linecap="round" stroke-linejoin="round" opacity="0.92"/>
          <path d="{top_diamond}" fill="none" stroke="url(#neonCore)" stroke-width="{max(2.0, cube_w * 0.45):.1f}" stroke-linejoin="round" opacity="0.55"/>
        </g>

        <!-- Glowing corner nodes -->
        {nodes_svg}
      </g>

      <!-- Central Electric Cyan STORM lightning bolt -->
      <g transform="translate(512,504) scale({bolt_scale:.3f}) translate(-512,-504)">
        <g filter="url(#boltGlow)">
          <polygon points="{bolt_pts}" fill="#00E5FF"/>
          <polygon points="{bolt_pts}" fill="url(#boltCyan)"/>
        </g>
        <polygon points="{bolt_pts}" fill="none" stroke="#C8FFFF" stroke-width="2.5" stroke-linejoin="round" opacity="0.85"/>
      </g>
    </g>
    {rim_block}
  {clip_close}
</svg>'''


def render_svg(page, svg: str) -> Image.Image:
    html = (
        "<!DOCTYPE html><html><head><meta charset='utf-8'>"
        "<style>html,body{margin:0;padding:0;background:transparent;overflow:hidden;}"
        "svg{display:block;width:2048px;height:2048px;}</style></head>"
        f"<body>{svg}</body></html>"
    )
    page.set_content(html)
    png_bytes = page.screenshot(type="png", omit_background=True)
    return Image.open(BytesIO(png_bytes)).convert("RGBA")


def build_ico(hi_res: Image.Image, tray_hi_res: Image.Image, out_ico: Path) -> None:
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    entries = []
    payloads = []
    offset = 6 + 16 * len(sizes)
    for s in sizes:
        src = tray_hi_res if s <= 24 else hi_res
        layer = src.resize((s, s), Image.Resampling.LANCZOS)
        buf = BytesIO()
        layer.save(buf, format="PNG", optimize=True)
        data = buf.getvalue()
        w_byte = 0 if s >= 256 else s
        h_byte = 0 if s >= 256 else s
        entries.append(struct.pack("<BBBBHHII", w_byte, h_byte, 0, 0, 1, 32, len(data), offset))
        payloads.append(data)
        offset += len(data)
    out_ico.write_bytes(struct.pack("<HHH", 0, 1, len(sizes)) + b"".join(entries) + b"".join(payloads))


def main() -> None:
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    icon_svg = build_svg(rounded=True, tray=False)
    tray_svg = build_svg(rounded=True, tray=True)
    logo_svg = build_svg(rounded=False, tray=False)
    fg_svg = build_svg(rounded=False, tray=False, transparent_bg=True)

    with sync_playwright() as p:
        try:
            browser = p.chromium.launch(channel="msedge")
        except Exception:
            browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": 2048, "height": 2048}, device_scale_factor=1)
        hi_res = render_svg(page, icon_svg)
        tray_hi_res = render_svg(page, tray_svg)
        logo_hi_res = render_svg(page, logo_svg)
        fg_hi_res = render_svg(page, fg_svg)
        browser.close()

    hi_res.resize((1024, 1024), Image.Resampling.LANCZOS).save(ASSETS_DIR / "icon.png", format="PNG", optimize=True)
    hi_res.resize((128, 128), Image.Resampling.LANCZOS).save(ASSETS_DIR / "icon_128.png", format="PNG", optimize=True)
    logo_hi_res.resize((512, 512), Image.Resampling.LANCZOS).save(ROOT / "logo.png", format="PNG", optimize=True)
    build_ico(hi_res, tray_hi_res, ASSETS_DIR / "AppIcon.ico")

    # Android adaptive & legacy mipmaps
    draw_dir = ANDROID_RES / "drawable"
    draw_dir.mkdir(parents=True, exist_ok=True)
    logo_hi_res.resize((512, 512), Image.Resampling.LANCZOS).save(draw_dir / "app_logo.png", format="PNG", optimize=True)
    fg_hi_res.resize((432, 432), Image.Resampling.LANCZOS).save(draw_dir / "ic_launcher_foreground.png", format="PNG", optimize=True)
    for density, px in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)]:
        mdir = ANDROID_RES / f"mipmap-{density}"
        mdir.mkdir(parents=True, exist_ok=True)
        hi_res.resize((px, px), Image.Resampling.LANCZOS).save(mdir / "ic_launcher.png", format="PNG", optimize=True)
        hi_res.resize((px, px), Image.Resampling.LANCZOS).save(mdir / "ic_launcher_round.png", format="PNG", optimize=True)

    print("STORM PS4 PKG SENDER icons generated successfully.")


if __name__ == "__main__":
    main()
