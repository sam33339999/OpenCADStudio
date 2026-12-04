# 嵌入部署：跨源白名單與 postMessage 控制

這份文件說明如何把 web 版放到自己的伺服器上，讓另一個系統（母頁）用 iframe 嵌入，
並透過 `postMessage` 開檔、存檔和送控制指令。訊息格式的完整定義在
[web.md](web.md)，這裡只講部署步驟。

## 整體架構

```
母頁（你的系統，例如 https://portal.example.com）
   │  iframe src="https://cad.example.com/app/?embed=1&automation=1"
   │  postMessage ⇅
   ▼
OpenCADStudio web 版（https://cad.example.com/app/）
```

- 母頁和 CAD 同源時，不需要白名單，母頁也可以直接呼叫
  `frame.contentWindow.ocsControl.request(...)`。
- 母頁和 CAD 不同源時，CAD 那邊要把母頁的 origin 寫進白名單，控制指令改走
  `ocs:control` 訊息。

## 1. 取得 web 版

在 fork 上推一個 `v<上游版本>-dev.<n>` 的 tag（例如 `v2026.48-dev.2`），
`.github/workflows/fork-web-zip.yml` 會編出 `OpenCADStudio-<tag>-web.zip` 並掛在同名的
prerelease 上。解壓後是一個 `app/` 目錄，要放在網站的 `/app/` 路徑下。

本機編譯：

```bash
trunk build --release
```

`wasm-bindgen` CLI 的版本必須和 `Cargo.lock` 裡的一致，不一致時 worker 那一步會失敗。
Trunk 自己會下載對的版本放在 `~/.cache/trunk/`，可以把它放到 `PATH` 前面：

```bash
PATH="$HOME/.cache/trunk/wasm-bindgen-<版本>:$PATH" trunk build --release
```

## 2. nginx 設定

```nginx
server {
    listen 443 ssl;
    server_name cad.example.com;

    ssl_certificate     /etc/nginx/ssl/cad.crt;
    ssl_certificate_key /etc/nginx/ssl/cad.key;

    location /app/ {
        alias /var/www/ocs/app/;

        # 白名單：允許哪些 origin 的母頁嵌入並收發訊息。
        sub_filter '<head>' '<head><meta name="ocs-embed-origins" content="https://portal.example.com" />';
        sub_filter_once on;

        # 允許被這些母頁放進 iframe。
        add_header Content-Security-Policy "frame-ancestors 'self' https://portal.example.com";
    }
}
```

要點：

- **一定要 HTTPS（或 `localhost`）**。用 `http://<IP>` 開的頁面不是安全來源，
  `navigator.storage` 不存在，啟動時會出現
  `Cannot read properties of undefined (reading 'getDirectory')`。母頁也要是 HTTPS，
  否則 iframe 裡的 CAD 同樣不算安全來源。
- **不要送 `X-Frame-Options: DENY` 或 `SAMEORIGIN`**，否則母頁嵌不進來。
- **`sub_filter` 對壓縮過的回應無效**。如果 `index.html` 是預先 gzip 的檔案或上游已壓縮，
  改成直接編輯 `index.html`（見下一節）。

## 3. 白名單

白名單是 `index.html` 裡的一個 meta，app 每次載入時讀取，改了之後重新整理頁面就生效，
不需要重新編譯：

```html
<meta name="ocs-embed-origins" content="https://portal.example.com http://10.10.14.30:8080" />
```

- 多個 origin 用空白或逗號分隔。
- 只接受完整的 `http(s)://主機[:port]`。萬用字元（`*`）、帶路徑的網址、`null` 都會被忽略。
- app 自己的 origin 永遠在名單內，不用寫。
- 沒有這個 meta 時只接受同源母頁。

可以用上面的 nginx `sub_filter` 注入，或直接編輯部署出去的 `index.html`。直接編輯的話，
每次換新版 bundle 都要重新加一次。

白名單故意不做成網址參數：那樣任何網站都能把自己填進去。

## 4. 母頁

```html
<iframe id="cad" src="https://cad.example.com/app/?embed=1&automation=1"></iframe>
<script>
const APP = 'https://cad.example.com';
const frame = document.getElementById('cad');
const post = (msg, transfer = []) =>
  frame.contentWindow.postMessage({ source: 'opencadstudio-host', ...msg }, APP, transfer);

const pending = new Map();
let serial = 0;
// 送一個控制指令，回傳該次的回覆。
function control(request) {
  const id = `c${++serial}`;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    post({ type: 'ocs:control', id, request: { request_id: id, ...request } });
  });
}

window.addEventListener('message', async (e) => {
  if (e.origin !== APP || e.source !== frame.contentWindow) return;
  const m = e.data;
  if (m?.source !== 'opencadstudio-embed') return;

  switch (m.type) {
    case 'ocs:ready': {
      const buffer = await (await fetch('/api/files/123')).arrayBuffer();
      post({ type: 'ocs:open', name: 'plan.dwg', buffer, readOnly: false }, [buffer]);
      break;
    }
    case 'ocs:save': {
      const r = await fetch('/api/files/123', { method: 'PUT', body: m.buffer });
      post({ type: 'ocs:saved', ok: r.ok, saveId: m.saveId, name: m.name });
      break;
    }
    case 'ocs:control-reply':
      pending.get(m.id)?.(m.reply);
      pending.delete(m.id);
      break;
    case 'ocs:error':
      console.error(m.code, m.message);
      break;
  }
});
</script>
```

注意：

- `ocs:ready` 之後才能送訊息；iframe 的 `load` 事件觸發時 app 還沒起來。
- `readOnly` 沒傳就是唯讀。
- `ocs:save` 要回 `ocs:saved`（同一個 `saveId`、`ok: true`），圖面才會標成已儲存。
- 會改動圖面的控制指令要帶不重複的 `request_id`（最長 128 bytes），沒帶會回
  `request_id_required`；純查詢（例如 `state`）不用。上面的 `control()` 一律自動補上。
- 沒加 `&automation=1` 時 `ocs:control` 會回 `ocs:error` `control_disabled`；
  `ocs:ready` 的 `capabilities` 含 `control` 代表通道已開。
- 一個 `ocs:control` 只回一次。回覆是 `accepted` / `running` 的長時間操作，母頁要自己再送
  `op: "operation"` 追結果。

## 5. 讓 AI 透過母頁操作圖面

MCP server 只存在於桌面版（`OpenCADStudio --mcp`），web 版沒有。web 版用同一套控制指令，
所以由母頁當中繼：

```
AI（後端呼叫 LLM，或外部 MCP client 接到你後端的 MCP server）
   │  工具呼叫 { op: "...", ... }
   ▼
後端 ──WebSocket / SSE──▶ 母頁
                           │  control({...})  →  ocs:control
                           ▼
                        iframe 裡的 CAD
                           │  ocs:control-reply
                           ▼
後端 ◀──────────────── 母頁（把回覆送回去當工具結果）
```

- 後端自己呼叫 LLM API 時，不需要 MCP 協定，把控制指令定義成 LLM 的工具即可。
- 要讓外部 MCP client 接入時，MCP server 要寫在後端，瀏覽器分頁當不了 MCP server。
- 可用的 `op` 列在 [README.md](README.md)；web 版開檔要用 `data_base64` 而不是路徑。
- CAD 跑在使用者的瀏覽器裡，分頁關掉就沒人接指令，後端要處理逾時。
- 同時排隊的請求上限是 32 個，超過會回 `ocs:error` `queue_full`。

## 6. 部署後檢查

在母頁的 DevTools console：

1. 收得到 `ocs:ready`，且 `capabilities` 含 `control`。
2. `await control({ op: 'state' })` 有回覆。
3. 切到 iframe 的 context，`window.isSecureContext` 是 `true`。

| 現象 | 原因 |
|---|---|
| 完全收不到 `ocs:ready` | 母頁 origin 不在白名單（協定、主機、port 要完全一致），或 meta 沒注入成功（檢視 `/app/` 的原始碼確認） |
| iframe 是空白或被拒絕 | `X-Frame-Options` 或 `frame-ancestors` 擋住 |
| `getDirectory` 錯誤、`RefCell already borrowed` | 不是安全來源，改用 HTTPS |
| `control_disabled` | 網址少了 `&automation=1` |
| `request_id_required` | 會改動圖面的控制指令沒帶 `request_id` |

## 已驗證與未驗證

用無頭 Chromium 在本機驗證過：白名單內的跨源母頁可以開檔、存檔、送控制指令；不在白名單的
母頁收不到任何訊息；同源母頁照舊可用。

尚未驗證：Firefox 和 Safari；封鎖第三方 cookie 的瀏覽器（母頁和 CAD 不同站時，iframe 內讀
`localStorage` 可能受限）。
