"use strict";

// Logic Wood Puzzle — Zero-Dependency Offline PWA Service Worker.
// Precaches the complete static shell, WASM binary, 31 SVGs, 7 Foley WAVs, and
// PWA icons using relative scope URLs so both root and GitHub Pages subpaths
// work identically when completely offline.

const CACHE_NAME = "lwp-offline-v1.1.0";

const PRECACHE_URLS = [
  "./",
  "./index.html",
  "./style.css",
  "./app.js",
  "./logic_wood_wasm.wasm",
  "./manifest.webmanifest",
  "./icons/icon-192.png",
  "./icons/icon-512.png",
  "./svg/icon.svg",
  "./svg/game_tiling.svg",
  "./svg/game_memory.svg",
  "./svg/game_sokoban.svg",
  "./svg/game_sudoku.svg",
  "./svg/icon_back.svg",
  "./svg/icon_flip.svg",
  "./svg/icon_hint.svg",
  "./svg/icon_moon.svg",
  "./svg/icon_redo.svg",
  "./svg/icon_reset.svg",
  "./svg/icon_rotate.svg",
  "./svg/icon_sound_off.svg",
  "./svg/icon_sound_on.svg",
  "./svg/icon_stamp.svg",
  "./svg/icon_sun.svg",
  "./svg/icon_undo.svg",
  "./svg/totem_01_leaf.svg",
  "./svg/totem_02_acorn.svg",
  "./svg/totem_03_owl.svg",
  "./svg/totem_04_mushroom.svg",
  "./svg/totem_05_boat.svg",
  "./svg/totem_06_pine.svg",
  "./svg/totem_07_moon.svg",
  "./svg/totem_08_sun.svg",
  "./svg/totem_09_flower.svg",
  "./svg/totem_10_butterfly.svg",
  "./svg/totem_11_whale.svg",
  "./svg/totem_12_house.svg",
  "./svg/totem_13_star.svg",
  "./svg/totem_14_shell.svg",
  "./svg/totem_15_feather.svg",
  "./audio/error.wav",
  "./audio/match.wav",
  "./audio/mismatch.wav",
  "./audio/place.wav",
  "./audio/rotate.wav",
  "./audio/step.wav",
  "./audio/win.wav",
];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => cache.addAll(PRECACHE_URLS))
      .then(() => self.skipWaiting())
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((k) => k.startsWith("lwp-offline-") && k !== CACHE_NAME)
            .map((k) => caches.delete(k))
        )
      )
      .then(() => self.clients.claim())
  );
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Navigation requests (including ?lang=en / ?lang=zh): network-first for fresh
  // updates online, falling back cleanly to cached ./index.html when offline.
  if (req.mode === "navigate") {
    event.respondWith(
      fetch(req)
        .then((resp) => {
          if (resp && resp.ok) {
            const copy = resp.clone();
            caches.open(CACHE_NAME).then((cache) => cache.put("./index.html", copy)).catch(() => {});
          }
          return resp;
        })
        .catch(() =>
          caches
            .match("./index.html")
            .then((cached) => cached || caches.match("./"))
        )
    );
    return;
  }

  // Static app assets: cache-first with background refresh for instant offline boot.
  event.respondWith(
    caches.match(req, { ignoreSearch: true }).then((cached) => {
      const net = fetch(req)
        .then((resp) => {
          if (resp && resp.ok) {
            const copy = resp.clone();
            caches.open(CACHE_NAME).then((cache) => cache.put(req, copy)).catch(() => {});
          }
          return resp;
        })
        .catch(() => cached);
      return cached || net;
    })
  );
});
