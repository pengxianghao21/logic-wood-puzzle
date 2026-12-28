#!/usr/bin/env python3
"""Headless Chromium End-to-End Verification for Logic Wood Puzzle Web/WASM App.

Serves `web/dist/` over localhost with strict `application/wasm` MIME headers, then
drives both Desktop (1280x800) and Mobile (390x844) viewports through Playwright to
verify:
  - 0 console errors, 0 uncaught page errors, 0 failed requests, 0 external URLs
  - WASM engine boot + all 4 playable games + P1-P6 ergonomics & shortcuts
  - Clickable Stamp Album popover, 4 Craft Materials, unified Escape stack
  - Mobile 390x844 zero horizontal page overflow across every screen

Usage:
  ./scripts/build-web-demo.sh && python3 scripts/web-e2e.py
"""

from __future__ import annotations

import functools
import http.server
import socketserver
import sys
import threading
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright

ROOT_DIR = Path(__file__).resolve().parent.parent
DIST_DIR = ROOT_DIR / "web" / "dist"


class WasmStaticHandler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".svg": "image/svg+xml",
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


def run_e2e(base_url: str) -> None:
    console_errors: list[str] = []
    page_errors: list[str] = []
    failed_requests: list[str] = []
    external_requests: list[str] = []

    def attach_guards(page) -> None:
        page.on(
            "console",
            lambda msg: console_errors.append(msg.text) if msg.type == "error" else None,
        )
        page.on("pageerror", lambda err: page_errors.append(str(err)))
        page.on(
            "requestfailed",
            lambda req: failed_requests.append(f"{req.url}: {req.failure}"),
        )
        page.on(
            "response",
            lambda resp: failed_requests.append(f"HTTP {resp.status}: {resp.url}")
            if resp.status >= 400
            else None,
        )

        def on_request(req) -> None:
            parsed = urlparse(req.url)
            if parsed.scheme in ("http", "https") and parsed.hostname not in ("127.0.0.1", "localhost"):
                external_requests.append(req.url)

        page.on("request", on_request)

    def assert_no_horizontal_overflow(page, label: str) -> None:
        dims = page.evaluate(
            "() => ({ scrollW: document.documentElement.scrollWidth, innerW: window.innerWidth })"
        )
        assert dims["scrollW"] <= dims["innerW"], (
            f"{label}: horizontal overflow detected ({dims['scrollW']}px > {dims['innerW']}px)"
        )

    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=True)

        # ------------------------------------------------------------------
        # 1. Desktop 1280x800 Full 4-Game + P1-P6 Verification
        # ------------------------------------------------------------------
        ctx = browser.new_context(viewport={"width": 1280, "height": 800})
        page = ctx.new_page()
        attach_guards(page)

        page.goto(base_url, wait_until="networkidle")
        page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert_no_horizontal_overflow(page, "Desktop Home")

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

        # Game 1 — Tiling (P1 in-hand workbench, P2 click-to-place, P3 seams, P5 undoable Reset).
        page.click('.game-box-card[data-open-game="tiling"] .box-cta')
        page.wait_for_selector("#screen-tiling:not([hidden])")
        assert page.locator("#tiling-hand-card").is_visible(), "In-hand workbench must be visible"
        page.click("#tiling-rotate")
        page.click("#tiling-flip")
        # Click cell (0, 0) to click-place active piece.
        page.click('#tiling-grid .tiling-cell[data-r="0"][data-c="0"]')
        placed_before = page.locator("#tiling-grid .tiling-cell.placed").count()
        assert placed_before > 0, "Click-to-place must place selected block onto board"
        # Reset then Undo recovers placed piece (P5).
        page.click("#tiling-reset")
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == 0, "Reset must clear board"
        page.click("#tiling-undo")
        assert page.locator("#tiling-grid .tiling-cell.placed").count() == placed_before, (
            "Undo after Reset must restore pre-reset placed blocks (P5)"
        )
        page.click("#screen-tiling [data-go-home]")
        page.wait_for_selector("#screen-home:not([hidden])")

        # Game 2 — Memory Match (P4 preview skip, hidden face-down aria, hint).
        page.click('.game-box-card[data-open-game="memory"] .box-cta')
        page.wait_for_selector("#screen-memory:not([hidden])")
        skip_btn = page.locator("#memory-skip-preview")
        if skip_btn.is_visible():
            skip_btn.click()
        hidden_faces = page.locator(
            '#memory-grid .memory-card:not(.face-up):not(.matched) .memory-front[aria-hidden="true"]'
        ).count()
        assert hidden_faces > 0, "Face-down Memory faces must carry aria-hidden=true (P4)"
        page.locator("#memory-grid .memory-card").nth(0).click()
        page.locator("#memory-grid .memory-card").nth(1).click()
        page.click("#memory-hint")
        page.click("#screen-memory [data-go-home]")
        page.wait_for_selector("#screen-home:not([hidden])")

        # Game 3 — Sokoban (P5 bare R MUST NOT reset, Shift+R resets, Undo recovers).
        page.click('.game-box-card[data-open-game="sokoban"] .box-cta')
        page.wait_for_selector("#screen-sokoban:not([hidden])")
        page.click('.dpad-btn[data-soko-dir="right"]')
        steps_after_move = int(page.locator("#soko-steps").inner_text().strip())
        assert steps_after_move >= 1, "Sokoban move must increment steps"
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

        # Game 4 — Wood Sudoku (P6 remaining counts, notes, L1->L2 hint, undoable Reset).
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
        ctx.close()

        # ------------------------------------------------------------------
        # 2. Mobile 390x844 Single-Screen Ergonomics & Zero Overflow (P6)
        # ------------------------------------------------------------------
        m_ctx = browser.new_context(viewport={"width": 390, "height": 844})
        m_page = m_ctx.new_page()
        attach_guards(m_page)

        m_page.goto(base_url, wait_until="networkidle")
        m_page.wait_for_selector("#wasm-status-dot.ready", timeout=15_000)
        assert_no_horizontal_overflow(m_page, "Mobile Home (390x844)")

        for game in ("tiling", "memory", "sokoban", "sudoku"):
            m_page.click(f'.game-box-card[data-open-game="{game}"] .box-cta')
            m_page.wait_for_selector(f"#screen-{game}:not([hidden])")
            assert_no_horizontal_overflow(m_page, f"Mobile {game} (390x844)")
            if game == "tiling":
                assert m_page.locator("#tiling-grid").is_visible()
                assert m_page.locator("#tiling-hand-card").is_visible()
                assert m_page.locator("#tiling-tray").is_visible()
            m_page.click(f"#screen-{game} [data-go-home]")
            m_page.wait_for_selector("#screen-home:not([hidden])")

        m_ctx.close()
        browser.close()

    assert not console_errors, f"Console errors detected: {console_errors}"
    assert not page_errors, f"Uncaught page errors detected: {page_errors}"
    assert not failed_requests, f"Failed network requests detected: {failed_requests}"
    assert not external_requests, f"External non-local URL requests detected (zero-CDN violation): {external_requests}"


def main() -> int:
    if not (DIST_DIR / "index.html").is_file() or not (DIST_DIR / "logic_wood_wasm.wasm").is_file():
        print(f"Error: {DIST_DIR} is missing. Run ./scripts/build-web-demo.sh first.", file=sys.stderr)
        return 1
    server, base_url = start_static_server(DIST_DIR)
    try:
        print(f"==> Running headless Chromium Web E2E against {base_url} (Desktop 1280x800 + Mobile 390x844)...")
        run_e2e(base_url)
        print("==> PASS: Web/WASM E2E passed (0 console errors, 0 failed requests, 0 external URLs, 0 mobile overflow)!")
        return 0
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    raise SystemExit(main())
