# 這個分支和上游的差異

這份文件記錄 `dev` 分支相對於上游 `HakanSeven12/OpenCADStudio` 的所有差異。
每次改動 `dev`、或把上游合併進來之後，都要更新這裡。

差異分兩類：

- **修改上游行為**：動到上游既有的邏輯，同一張圖在這個分支和上游畫出來或回應的結果不同。合併上游時最容易衝突，也最容易被悄悄蓋掉。
- **新增**：只加東西，上游原本的行為不變。

---

## 一、修改上游行為（合併上游時必看）

### 1. 缺 TrueType 字體時，整行文字改用備援字體畫

| | 上游 | 這個分支 |
|---|---|---|
| 文字型式指定的 TrueType 字體找不到（例如網頁版沒有「微軟雅黑」） | 先用內建筆劃字體 `standard` / `unicode` 畫，筆劃字體沒有的字才用備援 TrueType 字體 | 整行都用備援 TrueType 字體（網頁版是內附的 Noto） |
| 畫面結果 | 一行字裡細線字和粗體實心字混在一起（`unicode` 筆劃字體只收了約 2,700 個字，繁體字缺很多） | 整行粗細一致 |
| 缺的是 SHX 字體 | 筆劃字體為主，缺的字用備援 | **不變**，和上游相同 |
| 字體有找到 | 用原字體 | **不變**，和上游相同 |

- **範圍**：網頁版和桌面版都生效。只影響顯示，不改圖檔內容：存檔後文字型式仍然記著原本的字體名稱。
- **判斷「是 TrueType 型式」的條件**：型式帶有 TrueType 字族名稱，或字體檔的副檔名是 `.ttf`、`.ttc`、`.otf`。
- **例外**：備援 TrueType 字體也沒有的字，才退回用筆劃字體 `unicode` 畫（不然會整個字不見）。
- **副作用**：這類文字不再有筆劃字體的字距，拉丁字母也改用備援字體畫，寬度會和上游略有不同。
- **圖檔裡的字體名稱不會被改**：替代只發生在「選哪個字面來畫」這一步。型式解析出來的字體名稱維持原樣，因為編輯器會把這個名稱寫回圖檔（例如 MTEXT 的粗體代碼）。
- **程式位置**（都標了 `FORK` 註解）：
  - `crates/ocs_model/src/entities/text_support.rs`：`resolve_style` 裡呼叫 `note_missing_truetype`；`names_truetype_font`。
  - `crates/ocs_model/src/text/lff.rs`：`truetype_stand_in()`、`note_missing_truetype`、`is_missing_truetype`。
  - `crates/ocs_model/src/text/font_face.rs`：`Face::resolve` 結尾與 `Face::glyph` 開頭的 `truetype_stand_in` 分支；`is_truetype_stand_in`。
- **測試**：`a_missing_truetype_font_never_draws_with_the_stroke_fonts`（`font_face.rs`）。
- **合併上游後要檢查**：上面三個檔案若有衝突，或這個測試失敗，代表這項修改被動到了。上游註解提到的 `#3643`（筆劃字體缺字時優先用筆劃字體補）是針對 SHX 型式，這個分支沒有改那部分。

### 2. 筆劃字體缺中日韓文字時，先用備援字體，不先用內建的 `unicode` 筆劃字體

最常見的情況：型式用 SHX 主字體（`txt.shx`、`simplex.shx`）加中文大字體（`chineset.shx`、`hztxt.shx`），而大字體不在。

| | 上游 | 這個分支 |
|---|---|---|
| 筆劃字體沒有的中日韓文字 | 先查內建的 `unicode` 筆劃字體，它沒有的才用備援 TrueType 字體 | 先用備援 TrueType 字體，它也沒有的才用 `unicode` 筆劃字體 |
| 畫面結果 | 一行中文裡細線字和粗體字混雜（例如「雙插」粗、「落地」細） | 整行中文粗細一致，是實心字，不是原圖的單線字 |
| 英數字、符號等非全形字 | 筆劃字體 | **不變** |
| 大字體有找到 | 用大字體 | **不變** |
| 型式本身就指定 `unicode` 筆劃字體 | 用它自己的字 | **不變** |

- **範圍**：網頁版和桌面版都生效；只影響顯示。「全形字」的範圍是 `ttf_glyph::is_full_width`（漢字、假名、注音、韓文、全形符號）。
- **副作用**：替代的中文字是實心黑體，字寬和原本的大字體不同；要還原原字形得把真的大字體用 `font_register` 送進去。
- **和上游的關係**：上游 `#3643` 讓筆劃字體缺的字優先用 `unicode` 筆劃字體補，以維持單線外觀。這個分支只對全形字反過來，因為 `unicode` 筆劃字體只收了一部分漢字。
- **程式位置**：`crates/ocs_model/src/text/font_face.rs` 的 `Face::glyph`，標了 `FORK` 的 `Face::Lff` 分支。
- **測試**：`a_stroke_font_takes_missing_ideographs_from_the_fallback_font`（同檔）。

### 3. 網頁版內附的中文、日文、韓文字體：補上讀得到的字元對照表

| | 上游 | 這個分支 |
|---|---|---|
| `web/fonts/chinese.ttf`、`traditional_chinese.ttf`、`japanese.ttf` | 各有約 2,500 個常用漢字畫不出來（例如「面、具、最、港、全、器」） | U+4E00–9FA5 全部畫得出來 |
| `web/fonts/korean.ttf` | 未發現缺字 | 同樣改了對照表格式，結果不變 |

- **原因**：字體檔裡其實有這些字。上游產生字體時只留下「格式 4」的字元對照表，兩萬個漢字的表超過這個格式能標示的長度（64 KiB），程式用的字體解析器照標示的長度讀，後段的字就查不到。
- **做法**：把對照表換成沒有長度限制的「格式 12」。字形完全沒動，檔案各大了約 0.1 MB。
- **改到的上游檔案**：上面四個 `.ttf`（二進位檔）和 `web/fonts/generate.sh`（`collection` 函式，重新產生時會寫出同樣的格式）。
- **測試**：`the_web_cjk_fonts_have_every_character_they_were_built_for`（`crates/ocs_model/src/text/ttf_glyph.rs`）。
- **合併上游後要檢查**：上游如果重新產生這些字體檔，合併時會是二進位衝突。處理方式是先採用上游的檔案，再跑這個測試；測試失敗就代表上游的檔案仍有缺字，要用 `generate.sh` 裡 `collection` 的那段程式再補一次對照表。

---

## 二、新增（上游行為不變）

### 4. 網頁版：回報缺少的字體，並由父頁面補上

上游的桌面版會跳出「缺少字體」視窗並下載；網頁版沒有檢查、沒有提示、也不能下載。這個分支讓嵌入它的頁面自己處理：

- 新的讀取操作 `fonts_missing`：回報目前圖面缺的字體。`fonts` 是缺的 `.shx` 檔名，`truetype` 是缺的 TrueType 字體（`name`、`file`）。
- `font_register` 除了 TrueType 也收 `.shx`；回覆多了 `missing`、`missing_truetype`。
- `.shx` 放在記憶體裡，以檔名比對（不分大小寫、不看路徑），只在這次工作階段有效，不會寫進存檔。
- 用法：`docs/automation/web.md` 的「Stroke fonts (`.shx`)」和「Missing TrueType fonts」。
- 程式位置：`crates/ocs_model/src/text/shx.rs`（`register_file`、`registered_path`）、`shape_files.rs`（`find_shape_file` 開頭）、`font_repo.rs`（`missing_truetype_fonts`、`forget_font_lookups`）、`src/app/control/mod.rs`（`fonts_missing`、`font_register`）。
- 對上游唯一的接觸點：`find_shape_file` 會先查記憶體裡登錄的字體。沒有登錄任何字體時結果和上游相同。
- 這兩個操作沒有加進 MCP 轉接層（`crates/ocs_mcp`），只走網頁控制通道和 REST。

### 5. 網頁版：開圖時在指令列列出缺的字體

上游只有桌面版會提示缺字體。這個分支的網頁版在開圖後於指令列顯示一行警告，例如「遺失字型: chineset.shx, 微软雅黑」，內容和 `fonts_missing` 相同。程式位置：`src/app/update/file/open.rs`（標了 `FORK` 的 `wasm32` 區塊）。

### 6. 網頁嵌入：跨來源的父頁面

- 部署端在 `index.html` 用 `<meta name="ocs-embed-origins">` 列出允許嵌入的來源。
- 新訊息 `ocs:control` / `ocs:control-reply`：父頁面透過 `postMessage` 送控制操作。
- 用法：`docs/automation/web.md`、`docs/automation/embed-deploy.md`。
- 程式位置：`crates/ocs_io/src/io/host_bridge.rs`、`src/app/control/mod.rs`（`HOST_TICKET`、`web_request`）。

### 7. 網頁版：時鐘改用 `web-time`

`std::time::Instant::now` 和 `SystemTime::now` 在 wasm 上會 panic，改用 `web_time`（原生版等同 `std::time`）。上游之後新增的時鐘呼叫若出現在網頁版會執行到的路徑，要再檢查一次。

### 8. CI：建置網頁包

`.github/workflows/fork-web-zip.yml`：推 `dev` 時建置（暖快取），推 `v<上游版號>-dev.<n>` 標籤時把 `OpenCADStudio-<tag>-web.zip` 掛到 prerelease。

---

## 合併上游後的檢查清單

1. 第一節列的檔案有沒有衝突；`a_missing_truetype_font_never_draws_with_the_stroke_fonts`、`a_stroke_font_takes_missing_ideographs_from_the_fallback_font` 和 `the_web_cjk_fonts_have_every_character_they_were_built_for` 是否通過。
2. 盤點上游對 MCP／控制操作和 `postMessage` 橋接的改動（破壞性、新增、無變化）。
3. `cargo check --target wasm32-unknown-unknown -p OpenCADStudio -p ocs_web_worker`。
4. 這個分支自己的測試：`cargo test -p ocs_model --lib`、`cargo test -p OpenCADStudio --lib font`。
5. 更新這份文件，再打下一個 `v<上游版號>-dev.<n>` 標籤。

## 版本紀錄

| 標籤 | 內容 |
|---|---|
| `v2026.49-dev.1` | 合併上游 main 到 `0a671ac65`（上游 v2026.49） |
| `v2026.48-dev.8` | 筆劃字體缺中日韓文字時先用備援字體（第 2 項）；網頁版開圖時在指令列列出缺的字體（第 5 項） |
| `v2026.48-dev.7` | 網頁版內附的中日韓字體補上字元對照表，不再缺字（第 3 項） |
| `v2026.48-dev.6` | 缺 TrueType 字體時整行用備援字體畫（第 1 項）；`fonts_missing` 回報缺的 TrueType 字體 |
| `v2026.48-dev.5` | `fonts_missing`、`font_register` 收 `.shx`（第 4 項） |
| `v2026.48-dev.4` | 合併上游 main 到 `30b5f731e` |
| `v2026.48-dev.3` | 合併上游 main 到 `3651c309c` |
| `v2026.48-dev.2` | 跨來源嵌入與 `ocs:control`（第 6 項） |
| `v2026.48-dev.1` | 網頁包 CI、`web-time`（第 7、8 項） |
