// The page's side of the web build's window and display (`rc2k_platform/src/ffi/web.rs`): Emscripten
// library functions that run on the page's thread (the game runs on a worker, which has no
// `document` or `screen`). Linked by `tools/web/build.sh` with `--js-library`.
mergeInto(LibraryManager.library, {
  // The sizes the game offers as resolutions, in device pixels, written as six 32-bit
  // numbers at `out` (room for eight): the page's window (width, height), the screen (width, height), and the
  // two of the window in CSS pixels.
  rc2k_web_sizes__proxy: 'sync',
  rc2k_web_sizes__sig: 'vp',
  rc2k_web_sizes: (out) => {
    const dpr = window.devicePixelRatio || 1;
    const sizes = [
      Math.round(window.innerWidth * dpr), Math.round(window.innerHeight * dpr),
      Math.round(screen.width * dpr), Math.round(screen.height * dpr),
      window.innerWidth, window.innerHeight,
    ];
    sizes.forEach((v, i) => { HEAP32[(out >> 2) + i] = v; });
  },

  // The display's refreshes a second as the page measured them (`index.html`), 0 if not yet.
  rc2k_web_refresh__proxy: 'sync',
  rc2k_web_refresh__sig: 'd',
  rc2k_web_refresh: () => window.rc2kRefresh || 0,

  // The whole page (both canvases) put into the browser's full screen, or back; 1 when the
  // request went through. Only a key or click lets the browser do it: a request without one
  // answers 0 and the page stays as it was.
  rc2k_web_set_full_screen__proxy: 'sync',
  rc2k_web_set_full_screen__sig: 'ii',
  rc2k_web_set_full_screen: (on) => {
    const root = document.documentElement;
    try {
      if (on) {
        if (document.fullscreenElement) return 1;
        if (navigator.userActivation && !navigator.userActivation.isActive) return 0;
        root.requestFullscreen({ navigationUI: 'hide' }).catch(() => {});
        return 1;
      }
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      return 1;
    } catch (e) {
      return 0;
    }
  },

  // Whether the page is in the browser's full screen now (it leaves by Esc or F11 on its own).
  rc2k_web_is_full_screen__proxy: 'sync',
  rc2k_web_is_full_screen__sig: 'i',
  rc2k_web_is_full_screen: () => (document.fullscreenElement ? 1 : 0),

  // A file given to the player: the browser downloads `len` bytes at `data` under the name at
  // `name` (a NUL-ended text), as `mime`. The bytes are copied before the call returns.
  rc2k_web_download__proxy: 'sync',
  rc2k_web_download__sig: 'vppip',
  rc2k_web_download: (name, data, len, mime) => {
    const bytes = HEAPU8.slice(data, data + len);
    const blob = new Blob([bytes], { type: UTF8ToString(mime) });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(blob);
    link.download = UTF8ToString(name);
    document.body.appendChild(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href), 10000);
  },

  // A file picked by the player (the mods page's "add a mod"): `rc2k_web_pick_start` opens the
  // browser's file dialog for a zip, unless a zip was dropped on the page already (`index.html`
  // keeps it in `window.rc2kPicked`). `rc2k_web_pick_state`: 0 waiting, 1 a file is there,
  // 2 the dialog was closed with none. The file's name is written NUL-ended at `out` (room for
  // `cap` bytes), its length is `rc2k_web_pick_len`, its bytes are copied to `dst` by
  // `rc2k_web_pick_read`, and `rc2k_web_pick_clear` forgets it.
  rc2k_web_pick_start__proxy: 'sync',
  rc2k_web_pick_start__sig: 'v',
  rc2k_web_pick_start: () => {
    if (window.rc2kPicked) { window.rc2kPickState = 1; return; }
    window.rc2kPickState = 0;
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.zip,application/zip';
    input.onchange = async () => {
      const file = input.files[0];
      if (!file) { window.rc2kPickState = 2; return; }
      try {
        window.rc2kPicked = { name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) };
        window.rc2kPickState = 1;
      } catch (e) {
        window.rc2kPickState = 2;
      }
    };
    input.oncancel = () => { window.rc2kPickState = 2; };
    input.click();
  },

  rc2k_web_pick_state__proxy: 'sync',
  rc2k_web_pick_state__sig: 'i',
  rc2k_web_pick_state: () => window.rc2kPickState || 0,

  rc2k_web_pick_len__proxy: 'sync',
  rc2k_web_pick_len__sig: 'i',
  rc2k_web_pick_len: () => (window.rc2kPicked ? window.rc2kPicked.bytes.length : -1),

  rc2k_web_pick_name__proxy: 'sync',
  rc2k_web_pick_name__sig: 'vpi',
  rc2k_web_pick_name: (out, cap) => {
    if (window.rc2kPicked) stringToUTF8(window.rc2kPicked.name, out, cap);
  },

  rc2k_web_pick_read__proxy: 'sync',
  rc2k_web_pick_read__sig: 'vp',
  rc2k_web_pick_read: (dst) => {
    if (window.rc2kPicked) HEAPU8.set(window.rc2kPicked.bytes, dst);
  },

  rc2k_web_pick_clear__proxy: 'sync',
  rc2k_web_pick_clear__sig: 'v',
  rc2k_web_pick_clear: () => { window.rc2kPicked = null; window.rc2kPickState = 0; },
});
