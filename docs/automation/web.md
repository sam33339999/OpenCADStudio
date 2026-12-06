# Driving the web build

The web build exposes the same control core as `--serve` and `--mcp`, through two
functions on the WebAssembly module. This page covers only what is specific to the
browser; the operations, request envelope and replies are the ones in the
[README](README.md).

## Reaching the control channel

The Trunk loader publishes the wasm-bindgen module as `window.wasmBindings`. The
control channel is ready once `window.wasmBindings?.ocs_control_submit` is defined
(the [save smoke test](web_save_smoke.cjs) waits for exactly that).

| Function | Behaviour |
|---|---|
| `ocs_control_submit(request: string) → string` | Queues one request (a JSON string) and returns a ticket immediately. |
| `ocs_control_take(ticket: string) → string \| undefined` | Returns the reply (a JSON string) once it is ready, `undefined` before that. A reply is removed when taken. |

The page also loads `ocs-control.js`, which wraps the two functions in promises:

| API | Behaviour |
|---|---|
| `await window.ocsControl.ready` | Resolves once the control channel exists; the `ocs-ready` window event fires at the same moment. |
| `await window.ocsControl.request(request, {timeoutMs, pollMs})` | Submits one request and resolves with the final reply, following `accepted`/`running` replies through `op: "operation"`. Rejects only on timeout or a missing channel. |

Without the wrapper, poll `ocs_control_take` until it returns a reply, as the smoke test does:

```js
async function control(request) {
  const api = window.wasmBindings;
  const ticket = api.ocs_control_submit(JSON.stringify(request));
  for (let i = 0; i < 600; i++) {
    const reply = api.ocs_control_take(ticket);
    if (reply) return JSON.parse(reply);
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  throw new Error('control timed out');
}
```

Limits: at most 64 requests wait in the queue (a further `submit` is answered with the
`busy` error), and only the newest 64 replies are kept, so take a reply soon after it is
ready. A request that is not valid JSON is answered with `op: "invalid"` and a
`parse_error`.

## Opening a drawing from bytes

The web build has no file system, so `open` takes the file's bytes instead of a path:

```json
{"op":"open","name":"plan.dwg","data_base64":"…"}
```

`name` is reduced to its file name and labels the tab and the recent-files entry;
`data_base64` must be valid base64 and non-empty (`invalid_request` otherwise). While an
earlier drawing is still opening the request is answered with `busy`; retry it once
`state` shows the tab. A `path` is resolved against the browser's "recent files" store
rather than a disk, so use `data_base64` for a file the page has not seen.
`data_base64` is rejected on native builds; use `path` there.

## Getting the drawing back

`save` serializes the active drawing and returns it in the reply, without a download:

```json
{"op":"save","name":"plan.dwg","target_format":"dwg","target_version":"AC1032"}
```

The reply carries `name`, `target_format`, `target_version`, `dropped_on_save`, `bytes`
and `data_base64`, and the tab is marked clean. `target_format` and `target_version`
default to the drawing's own; a conversion that would drop unsupported records needs
`allow_lossy: true`, as on native.

## Supplying fonts

The web build has no font folder. A text style whose TrueType or OpenType file is not one
of the bundled Noto subsets falls back to them. The host page can hand the file over:

```json
{"op":"font_register","file_name":"Brand-Regular.ttf","data_base64":"…"}
```

`file_name` is the name the drawing's text styles use; it is matched case-insensitively and
without a directory, as for installed fonts. The reply carries the `family` inside the file
and the number of `faces` it added. Open drawings lay their text out again. The font stays
registered for the session and is never written into saved files. Bytes without a readable
face fail with `font_invalid`; a missing `file_name` or empty or invalid base64 with
`invalid_request`.

### Stroke fonts (`.shx`)

The desktop app lists the `.shx` fonts a drawing needs and offers to download them; the
web build cannot download or store them, so the host page does both. Ask which are missing:

```json
{"op":"fonts_missing"}
```

The reply's `fonts` lists the `.shx` files the active drawing's text styles name (primary
and big fonts) that are neither built in nor registered, as bare file names, with the
`document_id` they belong to. It is a read, so it needs no `request_id`. Hand each file
the host has over with the same `font_register`:

```json
{"op":"font_register","file_name":"hztxt.shx","data_base64":"…"}
```

A `file_name` ending in `.shx` is read as an AutoCAD shape file. The reply carries
`format: "shx"`, the file's `kind` (`shapes`, `unifont` or `bigfont`) and `missing`, the
fonts the active drawing still lacks. The file is matched by name alone: the host decides
which file answers to a name, and a file registered again under the same name replaces
the earlier one. A font left unregistered keeps drawing with its substitute.

### Missing TrueType fonts

`fonts_missing` also lists, in `truetype`, the TrueType fonts the styles name that are not
available, such as a Windows font the browser cannot reach:

```json
{"ok":true,"document_id":3,"fonts":["hztxt.shx"],"truetype":[{"name":"微软雅黑","file":"msyh.ttc"}]}
```

`name` is the reference the style resolves by (its typeface, else its font file) and
`file` the style's font file. Supply one with `font_register`, using `name` as the
`file_name`; a font whose own family name is `name` is found whatever `file_name` it was
registered under. Every `font_register` reply carries `missing` and `missing_truetype`,
what the active drawing still lacks.

Text in a missing TrueType font is drawn with the bundled Noto fonts throughout. The
style keeps its font: a saved drawing names the same font as before.

## Receiving saved files in the host page

A page that embeds the app can take every saved or exported file itself instead of a
browser download by defining a function on the app's window before saving:

```js
window.openCadStudioSaveFile = (name, bytes) => {
  // name: file name, bytes: Uint8Array
};
```

While it is defined, Save, Save As, the save-before-close prompt and the exports call it
with the file name and the bytes, and no file picker opens. Without it nothing changes.

## Embedding in an iframe (`?embed=1`)

Loading the app with `?embed=1` turns on a `postMessage` bridge for the parent page, and the app stops using its own browser storage (recent files, autosave
snapshots, the restored session, the service worker, `?file=` links). `window.ocsControl`
stays off unless `&automation=1` is added too.

Messages from the parent carry `source: "opencadstudio-host"`, messages from the app
`source: "opencadstudio-embed"`; others are ignored.

| Parent → app | Fields |
|---|---|
| `ocs:open` | `name`, `buffer` (ArrayBuffer), `readOnly` (default `true`) |
| `ocs:request-save` | `format` (`"dwg"`/`"dxf"`, optional) |
| `ocs:saved` | `ok`, `saveId`, `name`, `error` |
| `ocs:control` | `id`, `request` (a control request, as an object or JSON text) |

| App → parent | Fields |
|---|---|
| `ocs:ready` | `version`, `capabilities` |
| `ocs:loaded` | `name` |
| `ocs:dirty` | `dirty` |
| `ocs:save` | `name`, `format`, `saveId`, `buffer` |
| `ocs:control-reply` | `id`, `reply` |
| `ocs:error` | `code` (`open_failed`, `read_only`, `save_failed`, `host_save_failed`, `control_disabled`, `invalid_control`, `queue_full`), `message` |

A DWG/DXF save is sent as `ocs:save`; the drawing stays modified until the parent answers
`ocs:saved` with `ok: true` and the same `saveId`, and only if nothing changed in between.
Other exports still download (or go to `openCadStudioSaveFile`).

### A parent page on another origin

By default only a parent on the app's own origin is heard and answered. The deployment
that serves the app can name further origins in its `index.html`:

```html
<meta name="ocs-embed-origins" content="https://portal.example.com http://10.10.14.30:8080" />
```

Entries are separated by spaces or commas and must be exact `http(s)://host[:port]`
origins; a wildcard, a path or anything else is ignored. The parent addresses the app's
origin and checks it on what it receives:

```js
const APP = 'https://cad.example.com';
frame.contentWindow.postMessage(
  { source: 'opencadstudio-host', type: 'ocs:open', name, buffer, readOnly: false },
  APP, [buffer]);
window.addEventListener('message', (e) => {
  if (e.origin !== APP || e.source !== frame.contentWindow) return;
  // e.data.type: ocs:ready, ocs:loaded, …
});
```

The server must also let that page frame the app (no `X-Frame-Options: DENY`/`SAMEORIGIN`,
and a `frame-ancestors` that includes it if a Content-Security-Policy is sent).

### Control requests over the bridge

A parent on another origin cannot reach `window.ocsControl` in the frame. With
`?embed=1&automation=1` (`ocs:ready` then lists the `control` capability) it sends the
same requests as messages:

```js
post({ type: 'ocs:control', id: 'r1', request: { op: 'state' } });
// → { type: 'ocs:control-reply', id: 'r1', reply: { ok: true, … } }
```

`id` is the parent's own and comes back unchanged. Each request gets one reply; an
`accepted` or `running` reply is followed up by the parent with `op: "operation"`, as
`ocsControl.request` does. Without `automation=1` the request is answered with
`ocs:error` `control_disabled`.

## Handing a drawing to a new tab (`?handoff=1`)

Another web app can open the hosted app in a new tab and pass it one drawing it made in
memory, with no upload and no copy of the app on its own site:

```js
const tab = window.open('https://<ocs-web>/?handoff=1');
window.addEventListener('message', (e) => {
  if (e.source !== tab || e.data?.source !== 'opencadstudio-embed') return;
  if (e.data.type === 'ocs:ready') {
    tab.postMessage(
      { source: 'opencadstudio-host', type: 'ocs:open', name: 'plan.dxf', buffer },
      '*', [buffer]);
  }
});
```

The tab sends `ocs:ready` (`version`) to its opener, then accepts only the first
`ocs:open` (`name`, `buffer`) from that window. The user is asked to confirm the file
name and the sending origin before it opens; the drawing is editable, saved by the user
like any other, and not added to the recent files. The tab answers the sender's origin
with `ocs:accepted` (`name`) or `ocs:error` (`code`: `invalid_open`, `file_too_large`,
`declined`, `queue_full`). Only `.dwg`/`.dxf` up to 256 MB are taken.

## Startup dialogs

A dialog can be open when the page is ready. The donation prompt appears once per
application version in each browser profile, so a fresh or disposable profile always
sees it — unless the session is automated: the first control request drops a prompt
that is still queued, and a host that sets `localStorage["opencadstudio.automation"]`
to `"1"` before the page loads never gets one. A prompt already on screen stays. While a modal is open `state.modal` is set, and `{"op":"new"}` returns `ok`
without creating a tab until the modal is closed. Close it first:

```js
const state = await control({ op: 'state' });
if (state.modal) await control({ op: 'action', name: 'close_modal' });
await control({ op: 'new' });
```

Native builds can show a second dialog at launch (the file-association prompt), so check
`state.modal` again after closing one.
