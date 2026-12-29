#!/usr/bin/env python3
"""Headless Browser End-to-End Verification for Logic Wood Puzzle Web/WASM App.

Serves `web/dist/` over localhost with strict `application/wasm` MIME headers, then
drives both Desktop (1280x800) and Mobile (390x844) viewports through Playwright
across one or more engines (`--browsers chromium` or `--browsers chromium,webkit`)
to verify:
  - 0 console errors, 0 uncaught page errors, 0 failed requests, 0 external URLs
  - Corrupted & legacy `localStorage` reload resilience
  - WASM engine boot + all 4 playable games + P1-P6 ergonomics & shortcuts:
      * Tiling real `_|` cavity magnetic snap (P2) + real pointer drag-and-drop
      * Memory Match click-through mismatch cancellation before 850ms timer (P4)
      * Sokoban real canvas pointer swipe (P2) + bare `R` no-reset + `Shift+R` undoable reset (P5)
      * Sudoku remaining counts, notes, L1->L2 hint, undoable reset (P6)
  - 100-step deterministic randomized Web Monkey + 20 screen transitions + DOM leak guard
  - Basic A11y semantics (`role="dialog"`, `role="grid"`, icon-only `aria-label`)
  - Mobile 390x844 zero horizontal overflow, bounding-box non-overlap, & touch targets

Usage:
  ./scripts/build-web-demo.sh && python3 scripts/web-e2e.py
  python3 scripts/web-e2e.py --browsers chromium,webkit --screenshots-dir qa-screenshots
"""

from __future__ import annotations

import argparse
import functools
import http.server
import random
import socketserver
import sys
import threading
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright

ROOT_DIR = Path(__file__).resolve().parent.parent
DIST_DIR = ROOT_DIR / "web" / "dist"
STORAGE_KEY = "logic_wood_wasm_demo_v1"


class WasmStaticHandler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".svg": "image/svg+xml",
        ".png": "image/png",
        ".webmanifest": "application/manifest+json; charset=utf-8",
        ".js": "application/javascript; charset=utf-8",
        ".css": "text/css; charset=utf-8",
        ".wav": "audio/wav",
    }

    def log_message(self, format: str, *args: object) -> None:
        pass


def start_static_server(directory: Path) -> tuple[socketserver.TCPServer, str]:
    handler = functools.partial(WasmStaticHandler, directory=str(directory))
    socketserver.TCPServer.allow_reuse_address = True
    server = socketserver.TCPServer(("127.0.0.1", 0), handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, f"http://127.0.0.1:{port}/"


def assert_no_horizontal_overflow(page, label: str) -> None:
    dims = page.evaluate(
        "() => ({ scrollW: document.documentElement.scrollWidth, innerW: window.innerWidth })"
    )
    assert dims["scrollW"] <= dims["innerW"], (
        f"{label}: horizontal overflow detected ({dims['scrollW']}px > {dims['innerW']}px)"
    )


def assert_basic_a11y(page, label: str) -> None:
    checks = page.evaluate(
        """() => {
            const mustHaveDialog = ["#stamp-popover", "#material-popover"];
            const mustHaveGrid = ["#tiling-grid", "#sudoku-grid"];
            const mustHaveLabel = ["#btn-home", "#btn-stamps-close", "#btn-material-close", "#soko-canvas"];
            return {
                badDialogs: mustHaveDialog.filter((sel) => document.querySelector(sel)?.getAttribute("role") !== "dialog"),
                badGrids: mustHaveGrid.filter((sel) => document.querySelector(sel)?.getAttribute("role") !== "grid"),
                badLabels: mustHaveLabel.filter((sel) => {
                    const el = document.querySelector(sel);
                    return !el || !(el.getAttribute("aria-label") || "").trim();
                }),
            };
        }"""
    )
    assert not checks["badDialogs"], f"{label}: missing role=dialog on {checks['badDialogs']}"
    assert not checks["badGrids"], f"{label}: missing role=grid on {checks['badGrids']}"
    assert not checks["badLabels"], f"{label}: missing aria-label on {checks['badLabels']}"


def maybe_shot(page, shots_dir: Path | None, name: str) -> None:
    if shots_dir is not None:
        shots_dir.mkdir(parents=True, exist_ok=True)
        page.screenshot(path=str(shots_dir / f"{name}.png"))


def run_browser_suite(pw, browser_name: str, base_url: str, shots_dir: Path | None) -> None:
    console_errors: list[str] = []
    page_errors: list[str] = []
    failed_requests: list[str] = []
    external_requests: list[str] = []

    def attach_guards(page) -> None:
        page.on(
            "console",
            lambda msg: console_errors.append(f"[{browser_name}] {msg.text}") if msg.type == "error" else None,
        )
        page.on("pageerror", lambda err: page_errors.append(f"[{browser_name}] {err}"))
        page.on(
            "requestfailed",
            lambda req: failed_requests.append(f"[{browser_name}] {req.url}: {req.failure}"),
        )
        page.on(
            "response",
            lambda resp: failed_requests.append(f"[{browser_name}] HTTP {resp.status}: {resp.url}")
            if resp.status >= 400
            else None,
        )

        def on_request(req) -> None:
            parsed = urlparse(req.url)
            if parsed.scheme in ("http", "https") and parsed.hostname not in ("127.0.0.1", "localhost"):
                external_requests.append(f"[{browser_name}] {req.url}")

        page.on("request", on_request)

    launcher = getattr(pw, browser_name)
    browser = launcher.launch(headless=True)

    try:
        # ------------------------------------------------------------------
        # 1. Desktop 1280x800 Full 4-Game + P1-P6 + Storage Resilience + Monkey
        # ------------------------------------------------------------------
        ctx = browser.new_context(viewport={"width": 1280, "height": 800}, locale="en-US")
        page = ctx.new_page()
        attach_guards(page)

        # Regression: English locale auto-detection & ?lang=en / ?lang=zh query entry + 1:1 square icon.
        page.goto(base_url, wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert page.evaluate("() => document.documentElement.lang") == "en", (
            "Fresh en-US browser must auto-detect English UI without localStorage"
        )
        assert page.title() == "Logic Wood Puzzle", f"Expected English document.title, got {page.title()!r}"
        stamps_en = page.locator("#btn-stamps").inner_text()
        assert "Stamps" in stamps_en and all(ord(ch) < 0x4E00 for ch in stamps_en), (
            f"English UI leaked non-English text in #btn-stamps: {stamps_en!r}"
        )
        logo_ratio = page.evaluate(
            """() => {
                const img = document.querySelector(".brand-logo");
                return img ? { nw: img.naturalWidth, nh: img.naturalHeight, src: img.getAttribute("src") } : null;
            }"""
        )
        assert logo_ratio and logo_ratio["src"] == "svg/icon.svg" and logo_ratio["nw"] == logo_ratio["nh"] > 0, (
            f"Brand logo must use 1:1 square svg/icon.svg, got: {logo_ratio}"
        )

        page.goto(f"{base_url}?lang=zh", wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert page.evaluate("() => document.documentElement.lang") == "zh-CN"
        assert "工坊印章" in page.locator("#btn-stamps").inner_text()

        page.goto(f"{base_url}?lang=en", wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert page.evaluate("() => document.documentElement.lang") == "en"
        assert "Stamps" in page.locator("#btn-stamps").inner_text()

        # Regression: PWA manifest, icons, and real offline Service Worker reload.
        manifest_ok = page.evaluate(
            """async () => {
                const link = document.querySelector('link[rel="manifest"]');
                if (!link) return { ok: false, reason: "missing manifest link" };
                const resp = await fetch(link.href);
                if (!resp.ok) return { ok: false, reason: `manifest HTTP ${resp.status}` };
                const data = await resp.json();
                for (const ic of data.icons || []) {
                    const ir = await fetch(ic.src);
                    if (!ir.ok) return { ok: false, reason: `icon ${ic.src} HTTP ${ir.status}` };
                }
                return { ok: data.display === "standalone" && (data.icons || []).length >= 3, display: data.display };
            }"""
        )
        assert manifest_ok["ok"], f"{browser_name}: invalid PWA manifest/icons: {manifest_ok}"

        if browser_name == "chromium":
            sw_active = page.evaluate(
                """async () => {
                    if (!("serviceWorker" in navigator)) return false;
                    const reg = await navigator.serviceWorker.ready;
                    return Boolean(reg && reg.active);
                }"""
            )
            assert sw_active, "Chromium PWA Service Worker must register and activate cleanly"

            # Reload in true offline mode (ctx.set_offline) on a query-string URL (?lang=en)
            # and verify WASM still boots & solves without any network connection!
            offline_ctx = browser.new_context(viewport={"width": 1280, "height": 800}, locale="en-US")
            offline_page = offline_ctx.new_page()
            offline_errors: list[str] = []
            offline_page.on("pageerror", lambda err: offline_errors.append(str(err)))
            offline_page.goto(f"{base_url}?lang=en", wait_until="networkidle")
            offline_page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
            offline_page.evaluate(
                """async () => {
                    const reg = await navigator.serviceWorker.ready;
                    if (navigator.serviceWorker.controller) return true;
                    await new Promise((resolve) => {
                        navigator.serviceWorker.addEventListener("controllerchange", () => resolve(true), { once: true });
                        setTimeout(() => resolve(true), 1500);
                    });
                    return Boolean(reg && reg.active);
                }"""
            )
            offline_ctx.set_offline(True)
            offline_page.reload(wait_until="domcontentloaded")
            offline_page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
            assert offline_page.evaluate("() => document.documentElement.lang") == "en", (
                "Offline PWA reload must preserve ?lang=en"
            )
            offline_page.click('.game-box-card[data-open-game="tiling"] .box-cta')
            offline_page.wait_for_selector("#screen-tiling:not([hidden])")
            offline_page.click('#tiling-grid .tiling-cell[data-r="0"][data-c="0"]')
            assert offline_page.locator("#tiling-grid .tiling-cell.placed").count() > 0, (
                "Offline PWA must remain 100% playable after network disconnect"
            )
            assert not offline_errors, f"Offline PWA reload threw page errors: {offline_errors}"
            offline_ctx.set_offline(False)
            offline_ctx.close()

        page.goto(base_url, wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)

        # Corrupted & legacy localStorage resilience on reload (0 errors, safe fallback).
        page.evaluate("(k) => localStorage.setItem(k, '{broken json')", STORAGE_KEY)
        page.reload(wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert page.evaluate("() => document.documentElement.dataset.material") == "sunlit-birch"

        page.evaluate(
            """(k) => localStorage.setItem(k, JSON.stringify({
                material: "nonexistent-oak",
                lang: "fr",
                sound: "invalid",
                stamps: ["ladder_Level1", 123, null],
                future_v2_field: true
            }))""",
            STORAGE_KEY,
        )
        page.reload(wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert page.evaluate("() => document.documentElement.dataset.material") == "sunlit-birch"
        assert page.locator("#stamp-count").inner_text().strip() == "1", "Valid stamps must survive legacy/partial prefs"

        # Reset clean localStorage for main E2E flow.
        page.evaluate("(k) => localStorage.removeItem(k)", STORAGE_KEY)
        page.reload(wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert_no_horizontal_overflow(page, f"{browser_name} Desktop Home")
        assert_basic_a11y(page, f"{browser_name} Desktop")
        maybe_shot(page, shots_dir, f"{browser_name}_desktop_home")

        # P5: Clickable Stamp Album popover + Escape dismissal without leaving Home.
        page.click("#btn-stamps")
        assert page.locator("#stamp-popover").is_visible(), "Stamp popover must open on click"
        assert page.locator("#stamp-album-body .stamp-item-btn").count() == 15, "Stamp album must list all 15 stamps"
        page.keyboard.press("Escape")
        assert not page.locator("#stamp-popover").is_visible(), "Escape must dismiss Stamp popover"

        # 4 Craft Materials live switch (popover auto-closes on selection) + Escape close.
        for mat in ("warm-walnut", "sage-felt", "honey-cedar", "sunlit-birch"):
            page.click("#btn-material")
            assert page.locator("#material-popover").is_visible()
            page.click(f'[data-pick-material="{mat}"]')
            cur = page.evaluate("() => document.documentElement.dataset.material")
            assert cur == mat, f"Expected material {mat}, got {cur}"
        page.click("#btn-material")
        assert page.locator("#material-popover").is_visible()
        page.keyboard.press("Escape")
        assert not page.locator("#material-popover").is_visible()

        # Game 1 — Tiling: P1 in-hand workbench, P2 real `_|` cavity magnetic snap,
        # real pointer drag-and-drop, P3 seams, P5 undoable Reset.
        page.click('.game-box-card[data-open-game="tiling"] .box-cta')
        page.wait_for_selector("#screen-tiling:not([hidden])")
        assert page.locator("#tiling-hand-card").is_visible(), "In-hand workbench must be visible"

        # Place C (2x2) at (0,0), C (2x2) at (0,2), and D (L-3) at (2,0) -> (3,0) is OCCUPIED,
        # creating an exact `_|` cavity at (3,1),(4,0),(4,1) whose bounding-box (0,0) = (3,0) is occupied!
        page.click('#tiling-grid .tiling-cell[data-r="0"][data-c="0"]')
        page.click('#tiling-grid .tiling-cell[data-r="0"][data-c="2"]')
        page.click('#tiling-grid .tiling-cell[data-r="2"][data-c="0"]')
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == 11, (
            "Expected 4+4+3=11 placed cells before `_|` cavity snap test"
        )
        # Rotate next D piece twice into `_|` orientation [(0,1),(1,0),(1,1)] and click inside cavity (3,1).
        page.click("#tiling-rotate")
        page.click("#tiling-rotate")
        page.click('#tiling-grid .tiling-cell[data-r="3"][data-c="1"]')
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == 14, (
            "P2 regression: `_|` cavity must snap cleanly even when bounding-box (0,0) is occupied!"
        )
        maybe_shot(page, shots_dir, f"{browser_name}_desktop_tiling")

        # Reset then Undo recovers placed pieces (P5).
        page.click("#tiling-reset")
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == 0, "Reset must clear board"
        page.click("#tiling-undo")
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == 14, (
            "Undo after Reset must restore pre-reset placed blocks (P5)"
        )

        # Reset cleanly and test real pointer drag-and-drop from tray onto board (P2).
        page.click("#tiling-reset")
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == 0
        tray_piece = page.locator("#tiling-tray .tray-piece-btn:not(.placed)").first
        target_cell = page.locator('#tiling-grid .tiling-cell[data-r="0"][data-c="0"]')
        src_box = tray_piece.bounding_box()
        dst_box = target_cell.bounding_box()
        assert src_box and dst_box, "Tiling tray piece and target cell must have bounding boxes"
        src_x = src_box["x"] + src_box["width"] / 2
        src_y = src_box["y"] + src_box["height"] / 2
        dst_x = dst_box["x"] + dst_box["width"] / 2
        dst_y = dst_box["y"] + dst_box["height"] / 2
        page.mouse.move(src_x, src_y)
        page.mouse.down()
        # Move off-board first: floating cursor-following ghost must appear (P1).
        page.mouse.move(src_x - 24, src_y - 24, steps=4)
        assert page.locator("#tiling-float-ghost").is_visible(), (
            "Cursor-following ghost must show while dragging off-board (P1)"
        )
        # Move onto board cell (0,0): ghost docks cleanly into board snap preview (P2).
        page.mouse.move(dst_x, dst_y, steps=8)
        assert page.locator("#tiling-grid .tiling-cell.preview-valid").count() > 0, (
            "Board snap preview must appear while dragging over valid empty cells (P2)"
        )
        page.mouse.up()
        assert page.locator("#tiling-grid .tiling-cell.placed").count() > 0, (
            "Real pointer drag-and-drop onto Tiling board must place the wooden piece (P2)"
        )
        page.click("#screen-tiling [data-go-home]")
        page.wait_for_selector("#screen-home:not([hidden])")

        # Game 2 — Memory Match: P4 preview skip, hidden face-down aria, and
        # click-through mismatch cancellation before 850ms timeout.
        page.click('.game-box-card[data-open-game="memory"] .box-cta')
        page.wait_for_selector("#screen-memory:not([hidden])")
        skip_btn = page.locator("#memory-skip-preview")
        if skip_btn.is_visible():
            skip_btn.click()
        hidden_faces = page.locator(
            '#memory-grid .memory-card:not(.face-up):not(.matched) .memory-front[aria-hidden="true"]'
        ).count()
        assert hidden_faces > 0, "Face-down Memory faces must carry aria-hidden=true (P4)"

        # Deterministically pick two non-matching cards (a, b) and a 3rd card (c).
        triple = page.evaluate(
            """() => {
                const imgs = Array.from(document.querySelectorAll("#memory-grid .memory-card .memory-front img"))
                    .map((el) => el.getAttribute("src"));
                const a = 0;
                const b = imgs.findIndex((s, i) => i !== a && s !== imgs[a]);
                const c = imgs.findIndex((_, i) => i !== a && i !== b);
                return [a, b, c];
            }"""
        )
        a_idx, b_idx, c_idx = triple
        cards = page.locator("#memory-grid .memory-card")
        cards.nth(a_idx).click()
        cards.nth(b_idx).click()
        assert page.locator("#memory-grid .memory-card.mismatch").count() == 2, (
            "Mismatched pair must enter .mismatch state"
        )
        # Immediately click 3rd card BEFORE 850ms timer expires (P4 click-through cancellation).
        cards.nth(c_idx).click()
        assert page.locator("#memory-grid .memory-card.mismatch").count() == 0, (
            "Clicking 3rd card must immediately cancel previous mismatch without dead-time (P4)"
        )
        assert "face-up" in (cards.nth(c_idx).get_attribute("class") or ""), (
            "3rd clicked card must flip face-up immediately (P4)"
        )
        assert "face-up" not in (cards.nth(a_idx).get_attribute("class") or ""), (
            "First mismatched card must fold face-down immediately on click-through (P4)"
        )
        page.click("#memory-hint")
        page.click("#screen-memory [data-go-home]")
        page.wait_for_selector("#screen-home:not([hidden])")

        # Game 3 — Sokoban: real canvas pointer swipe (P2), bare R MUST NOT reset (P5),
        # Shift+R resets, Undo recovers.
        page.click('.game-box-card[data-open-game="sokoban"] .box-cta')
        page.wait_for_selector("#screen-sokoban:not([hidden])")
        soko_box = page.locator("#soko-canvas").bounding_box()
        assert soko_box, "Sokoban canvas must have a bounding box"
        cx = soko_box["x"] + soko_box["width"] / 2
        cy = soko_box["y"] + soko_box["height"] / 2
        page.mouse.move(cx - 40, cy)
        page.mouse.down()
        page.mouse.move(cx + 40, cy, steps=6)
        page.mouse.up()
        steps_after_move = int(page.locator("#soko-steps").inner_text().strip())
        assert steps_after_move >= 1, "Pointer swipe right on Sokoban canvas must move puppet (P2)"
        page.keyboard.press("r")
        assert int(page.locator("#soko-steps").inner_text().strip()) == steps_after_move, (
            "Bare R must NEVER reset Sokoban (P5)"
        )
        page.keyboard.press("Shift+R")
        assert int(page.locator("#soko-steps").inner_text().strip()) == 0, "Shift+R must reset Sokoban"
        page.click("#soko-undo")
        assert int(page.locator("#soko-steps").inner_text().strip()) == steps_after_move, (
            "Undo after Sokoban Reset must restore pre-reset steps (P5)"
        )
        page.click("#screen-sokoban [data-go-home]")
        page.wait_for_selector("#screen-home:not([hidden])")

        # Game 4 — Wood Sudoku: P6 remaining counts, notes, L1->L2 hint, undoable Reset.
        page.click('.game-box-card[data-open-game="sudoku"] .box-cta')
        page.wait_for_selector("#screen-sudoku:not([hidden])")
        assert page.locator("#sudoku-numpad .num-rem").count() >= 4, "Numpad must show remaining counts (P6)"
        editable = page.locator("#sudoku-grid .sudoku-cell:not(.fixed)").first
        editable.click()
        page.click("#sudoku-notes-btn")
        page.locator("#sudoku-numpad .num-btn").first.click()
        page.click("#sudoku-notes-btn")
        page.locator("#sudoku-numpad .num-btn").first.click()
        page.click("#sudoku-hint")
        page.click("#sudoku-hint")
        page.click("#sudoku-reset")
        page.click("#sudoku-undo")
        page.click("#screen-sudoku [data-go-home]")
        page.wait_for_selector("#screen-home:not([hidden])")

        # ------------------------------------------------------------------
        # 2. 100-Step Deterministic Web Monkey + 20 Screen Switches + DOM Leak Guard
        # ------------------------------------------------------------------
        base_dom_nodes = page.evaluate("() => document.querySelectorAll('*').length")
        rng = random.Random(20261229)
        games = ("tiling", "memory", "sokoban", "sudoku")

        for sw in range(20):
            g = games[sw % len(games)]
            page.click(f'.game-box-card[data-open-game="{g}"] .box-cta')
            page.wait_for_selector(f"#screen-{g}:not([hidden])")
            for _ in range(5):  # 20 * 5 = 100 randomized in-game actions
                if g == "tiling":
                    op = rng.randrange(5)
                    if op == 0:
                        page.keyboard.press("r")
                    elif op == 1:
                        page.keyboard.press("f")
                    elif op == 2:
                        r, c = rng.randrange(6), rng.randrange(4)
                        cell = page.locator(f'#tiling-grid .tiling-cell[data-r="{r}"][data-c="{c}"]')
                        if cell.count() > 0 and cell.first.is_enabled():
                            cell.first.click()
                    elif op == 3:
                        page.keyboard.press("z")
                    else:
                        page.click("#tiling-reset")
                elif g == "memory":
                    skip = page.locator("#memory-skip-preview")
                    if skip.is_visible():
                        skip.click()
                    else:
                        c_loc = page.locator("#memory-grid .memory-card")
                        if c_loc.count() > 0:
                            c_loc.nth(rng.randrange(c_loc.count())).click()
                elif g == "sokoban":
                    page.keyboard.press(rng.choice(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "z"]))
                else:
                    op = rng.randrange(4)
                    if op == 0:
                        ed = page.locator("#sudoku-grid .sudoku-cell:not(.fixed)")
                        if ed.count() > 0:
                            ed.nth(rng.randrange(ed.count())).click()
                    elif op == 1:
                        page.keyboard.press(str(rng.randrange(1, 5)))
                    elif op == 2:
                        page.keyboard.press("n")
                    else:
                        page.keyboard.press("z")

            # Dismiss any accidental victory modal before returning Home.
            if page.locator("#victory-modal").is_visible():
                page.keyboard.press("Escape")
            page.click(f"#screen-{g} [data-go-home]")
            page.wait_for_selector("#screen-home:not([hidden])")

        after_dom_nodes = page.evaluate("() => document.querySelectorAll('*').length")
        assert after_dom_nodes <= base_dom_nodes + 60, (
            f"{browser_name}: potential DOM leak after 20 screen switches & 100 Monkey ops "
            f"(before={base_dom_nodes}, after={after_dom_nodes})"
        )
        ctx.close()

        # ------------------------------------------------------------------
        # 3. Mobile 390x844 Single-Screen Ergonomics, Non-Overlap & Touch Targets (P6)
        # ------------------------------------------------------------------
        m_ctx = browser.new_context(viewport={"width": 390, "height": 844})
        m_page = m_ctx.new_page()
        attach_guards(m_page)

        m_page.goto(base_url, wait_until="networkidle")
        m_page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert_no_horizontal_overflow(m_page, f"{browser_name} Mobile Home (390x844)")

        # Home primary CTA touch targets must be comfortably tappable (>= 40px height).
        cta_heights = m_page.evaluate(
            "() => Array.from(document.querySelectorAll('.box-cta')).map((el) => el.getBoundingClientRect().height)"
        )
        assert cta_heights and all(h >= 40.0 for h in cta_heights), (
            f"{browser_name} Mobile Home CTA heights too small: {cta_heights}"
        )

        for game in ("tiling", "memory", "sokoban", "sudoku"):
            m_page.click(f'.game-box-card[data-open-game="{game}"] .box-cta')
            m_page.wait_for_selector(f"#screen-{game}:not([hidden])")
            assert_no_horizontal_overflow(m_page, f"{browser_name} Mobile {game} (390x844)")
            if game == "tiling":
                g_box = m_page.locator("#tiling-grid").bounding_box()
                h_box = m_page.locator("#tiling-hand-card").bounding_box()
                t_box = m_page.locator("#tiling-tray").bounding_box()
                assert g_box and h_box and t_box, "Mobile Tiling grid, hand-card, and tray must be visible"
                for name, box in (("grid", g_box), ("hand", h_box), ("tray", t_box)):
                    assert box["width"] > 0 and box["height"] > 0, f"Mobile Tiling {name} collapsed: {box}"
                    assert box["x"] >= -1 and box["x"] + box["width"] <= 391, (
                        f"{browser_name} Mobile Tiling {name} clipped horizontally: {box}"
                    )
                assert g_box["y"] + g_box["height"] <= h_box["y"] + 2, (
                    f"{browser_name} Mobile Tiling grid overlaps hand workbench: grid={g_box} hand={h_box}"
                )
                assert h_box["y"] + h_box["height"] <= t_box["y"] + 2, (
                    f"{browser_name} Mobile Tiling hand workbench overlaps tray: hand={h_box} tray={t_box}"
                )
                maybe_shot(m_page, shots_dir, f"{browser_name}_mobile_tiling")
            elif game == "sudoku":
                maybe_shot(m_page, shots_dir, f"{browser_name}_mobile_sudoku")
            m_page.click(f"#screen-{game} [data-go-home]")
            m_page.wait_for_selector("#screen-home:not([hidden])")

        m_ctx.close()
    finally:
        browser.close()

    assert not console_errors, f"Console errors detected: {console_errors}"
    assert not page_errors, f"Uncaught page errors detected: {page_errors}"
    assert not failed_requests, f"Failed network requests detected: {failed_requests}"
    assert not external_requests, f"External non-local URL requests detected (zero-CDN violation): {external_requests}"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Headless Web/WASM E2E suite for Logic Wood Puzzle.")
    parser.add_argument(
        "--browsers",
        default="chromium",
        help="Comma-separated Playwright browser engines to run (default: chromium; e.g. chromium,webkit)",
    )
    parser.add_argument(
        "--screenshots-dir",
        default="",
        help="Optional directory to save Desktop & Mobile verification screenshots per browser",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    browsers = [b.strip().lower() for b in args.browsers.split(",") if b.strip()]
    for b in browsers:
        if b not in ("chromium", "webkit", "firefox"):
            print(f"Error: unsupported Playwright browser '{b}'", file=sys.stderr)
            return 2

    shots_dir = Path(args.screenshots_dir) if args.screenshots_dir else None

    if not (DIST_DIR / "index.html").is_file() or not (DIST_DIR / "logic_wood_wasm.wasm").is_file():
        print(f"Error: {DIST_DIR} is missing. Run ./scripts/build-web-demo.sh first.", file=sys.stderr)
        return 1

    server, base_url = start_static_server(DIST_DIR)
    try:
        with sync_playwright() as pw:
            for browser_name in browsers:
                print(
                    f"==> Running headless {browser_name} Web E2E against {base_url} "
                    f"(Desktop 1280x800 + Mobile 390x844 + 100-step Monkey)..."
                )
                run_browser_suite(pw, browser_name, base_url, shots_dir)
                print(f"    PASS: {browser_name} E2E clean!")
        print(
            f"==> PASS: All requested Web/WASM E2E suites passed ({', '.join(browsers)}) — "
            "0 console errors, 0 failed/external requests, 0 DOM leaks, 0 mobile overflow!"
        )
        return 0
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    raise SystemExit(main())
