# Taiwan 1D Hydraulics — Open-channel checks without a licence fee

> **Pain point:** Channel design checks need costly software. This computes Manning normal/critical depth, standard-step profiles and levee freeboard for compound sections.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics && cd taiwan-1d-hydraulics && cargo run --release → http://127.0.0.1:8904`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣一維水理檢核工具（taiwan-1d-hydraulics）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-1d-hydraulics)](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics.git && cd taiwan-1d-hydraulics && cargo run --release`，然後開啟 <http://127.0.0.1:8904>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。台灣水資源開放系列（Taiwan Water Open Series）成員。

> **輔助檢核，非取代正式模式與技師簽證。** 本工具僅供規劃階段輔助檢核，**非取代 HEC-RAS 等正式模式與技師簽證**。方法僅借鑑教科書水理概念（曼寧公式、能量方程式、標準步推法），未複製 HEC-RAS（非開源）或 TELEMAC（GPL）等模式程式碼。正式設計應以核定治理規劃、實測斷面與主管機關規範為準，並經專業技師檢核簽證。

Rust axum 單一服務（綁 `127.0.0.1:8904`，前端內嵌 binary、無外部依賴、免金鑰），一維定量漸變流水理檢核：

- **三種斷面**：梯形（底寬、邊坡、岸高）、複式（主槽＋兩側高灘地）、不規則（站距:高程測點）；多斷面河段，斷面依下游→上游排列、里程向上游遞增
- **正常水深與臨界水深**：曼寧公式 `Q = (1/n)·A·R^(2/3)·√S` 反求正常水深；`Fr = 1`（即 `Q²T/(gA³) = 1`）求臨界水深；逐斷面對照
- **標準步推法水面線**：能量方程式 `E = WSE + αV²/(2g)`，摩擦損失 `hf = L·(Sf1+Sf2)/2`、`Sf = (Qn/(A·R^(2/3)))²`，擴張/收縮損失 `he = C·|Δ(αV²/(2g))|`（預設收縮 0.1、擴張 0.3，可調）；**亞臨界由下游邊界往上游、超臨界由上游邊界往下游**，每步取符合流況之根（捨棄共軛水深）
- **邊界條件**：正常水深（坡度可自訂或採邊界局部河床坡度）、臨界水深、指定水深、指定水位 WSE
- **檢核**：流速（可設容許流速）、弗勞數（接近 1 警告）、堤頂高程（計畫洪水位 WSE＋出水高＝需求堤頂，餘裕負值不合格）；比能、總水頭（能量線）、摩擦坡度逐斷面輸出
- **圖表**：縱斷面水面線（河床 / WSE / 能量線 / 堤頂 / 需求堤頂）、任一斷面橫斷面圖
- **CSV 匯入匯出**：斷面 CSV 匯入（檔案或貼上）與匯出、結果 CSV 匯出
- **範例河段**：緩坡梯形（亞臨界）、陡坡梯形（超臨界）、複式含高灘地、不規則天然斷面＋下游壅水（合成教學資料，非真實河川實測）
- **雙語介面**：頁首按鈕即時切換繁體中文 / English，偏好存 localStorage（`taiwan-1d-hydraulics-lang`）
- **計算步驟說明**：依目前輸入即時產生逐步說明與檢核要點

## 方法說明

三種斷面皆轉換為站距/高程折線，水位以下面積、濕周、水面寬以折線裁切積分求得；水位高於岸頂點時端部邊坡向上延伸。複式斷面採單一曼寧 n 的整體斷面計算（非主槽/高灘分區輸水量法），滿槽附近水面寬與濕周跳變，可能有多重正常/臨界水深，本工具取最低者並於介面提醒檢視。出水高（預設 0.6 m）與容許流速僅為輸入範例，應依主管機關規範、河川等級與護岸型式決定。

## 斷面 CSV 格式

```csv
name,chainage_m,bed_elev_m,levee_elev_m,manning_n,kind,params
S1,0,10.0,13.5,0.030,trapezoidal,10|1.5|3.5
S2,200,10.2,13.7,0.030,trapezoidal,10|1.5|3.5
S3,400,,13.9,0.040,irregular,-25:14.4|-6:11.2|0:10.4|11:12.2|24:14.2
```

`params` 以 `|` 分隔：梯形 `底寬|邊坡|岸高`；複式 `主槽底寬|主槽邊坡|滿槽水深|高灘寬(每側)|高灘邊坡|總岸高`；不規則 `站距:高程|站距:高程|…`（高程為絕對高程，河床取最低點，`bed_elev_m` 可留空）。堤頂高程可留空（不檢核）。

## API

```bash
curl http://127.0.0.1:8904/api/health
curl http://127.0.0.1:8904/api/examples
# 單斷面正常/臨界水深
curl -X POST http://127.0.0.1:8904/api/section -H 'content-type: application/json' \
  -d '{"discharge_m3_s":50,"slope":0.001,"section":{"name":"S1","chainage_m":0,"bed_elev_m":10,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5}}'
# 標準步推法水面線（斷面下游→上游）
curl -X POST http://127.0.0.1:8904/api/profile -H 'content-type: application/json' \
  -d '{"discharge_m3_s":50,"regime":"subcritical","boundary":{"kind":"normal_depth"},
       "freeboard_m":0.6,"allowable_velocity_m_s":5,
       "sections":[
         {"name":"S1","chainage_m":0,"bed_elev_m":10,"levee_elev_m":13.5,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5},
         {"name":"S2","chainage_m":200,"bed_elev_m":10.2,"levee_elev_m":13.7,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5}]}'
```

`regime` 為 `subcritical`（下游邊界往上游）或 `supercritical`（上游邊界往下游）；`boundary.kind` 為 `normal_depth`（可附 `slope`）、`critical_depth`、`depth`（附 `value` 水深 m）、`wse`（附 `value` 水位 m）。

## 建置與執行

```bash
cargo build --release
./target/release/taiwan-1d-hydraulics
# 開啟 http://127.0.0.1:8904
cargo test   # 含教科書算例（矩形臨界水深、曼寧正常水深、複式/不規則幾何、標準步推均勻流與 M1 壅水、超臨界均勻流）
```

## systemd socket activation（閒置自動停）

程式支援 systemd socket activation（無額外依賴）：由 `taiwan-1d-hydraulics.socket` 常駐監聽 `127.0.0.1:8904`，第一個連線才喚醒 `taiwan-1d-hydraulics.service`（fd 3 傳入 listening socket，程式偵測 `LISTEN_FDS` 後接手）；閒置超過 `IDLE_TIMEOUT_SECS` 秒（service 預設 600，設 0 停用）自行 exit 0，socket 仍在、下次連線再喚醒。直接執行 binary 則照常自行 bind。unit 範例在 [`systemd/`](systemd/)（路徑為作者機器佈局，複製後請改 ExecStart / WorkingDirectory）：

```bash
cp systemd/taiwan-1d-hydraulics.service systemd/taiwan-1d-hydraulics.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-1d-hydraulics.service   # service 不要 enable
systemctl --user enable --now taiwan-1d-hydraulics.socket     # 只 enable socket
curl http://127.0.0.1:8904/                                  # 首次連線喚醒
```

## 記憶體分配器

全域分配器採 [mimalloc](https://github.com/microsoft/mimalloc)（feature `mimalloc`，預設啟用）；`cargo build --release --no-default-features` 可改回系統分配器。小型服務建議 `MIMALLOC_ARENA_EAGER_COMMIT=0 MIMALLOC_PURGE_DELAY=0` 降低閒置 RSS（unit 範例已設定）。

## 台灣水資源開放系列

| 工具 | 說明 | 埠 |
|---|---|---|
| [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | 台灣即時水情 API 整合 SDK | 8901 |
| [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | 台灣降雨頻率 / IDF 工具（Horner 公式、設計雨型、合理化公式） | 8902 |
| [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | 台灣水質指標 RPI / CTSI 計算 | 8903 |
| [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) | 台灣一維水理檢核（本工具） | 8904 |

## 限制

- 定量、漸變流、一維假設；不含水躍與流況轉換、橋墩/堰壩/涵洞等構造物局部損失、非定量演算、輸砂與二維漫淹模擬
- 複式斷面為單一 n 整體斷面法（非分區輸水量法）；高灘地糙度差異大時結果僅供初估
- 範例河段為合成教學資料；出水高、容許流速、擴張/收縮係數預設值非規範值，須依主管機關規定選取
- 邊界條件選取影響全河段水面線，應做敏感度檢核並避免邊界效應
- 僅綁 127.0.0.1、無登入；對外提供服務前請自行加反向代理與存取控制
- 輔助檢核工具：非取代 HEC-RAS 等正式模式與技師簽證

## Telegram 查詢與推播範例

[`telegram/`](telegram/) 提供標準函式庫 Python Bot 範例：`/examples`、`/section`、`/profile` 指令查詢、`/status` 狀態查詢與訂閱變更推播（snapshot 去重）。token 只走環境變數、chat id 白名單，詳見 [telegram/README.md](telegram/README.md)。

---

## English

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-1d-hydraulics)](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics.git && cd taiwan-1d-hydraulics && cargo run --release`, then open <http://127.0.0.1:8904>. Prebuilt binaries (Linux x86_64) are on [Releases](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics/releases).

Creator: HHHuang. License: MIT (see LICENSE). A member of the Taiwan Water Open Series.

> **Auxiliary check only; not a substitute for formal models or professional certification.** This tool supports planning-stage checks and **does not replace formal models such as HEC-RAS or a licensed professional engineer's design and certification**. Methods follow textbook open-channel concepts only (Manning equation, energy equation, standard-step method); no code was copied from HEC-RAS (not open source), TELEMAC (GPL) or any other model. Formal design must follow the approved basin plan, surveyed sections and the competent authority's standards, checked and certified by a licensed engineer.

A single Rust axum service (bound to `127.0.0.1:8904`, front end embedded in the binary, no external dependencies, no API key) for one-dimensional steady gradually-varied-flow checks:

- **Three section kinds**: trapezoidal (bottom width, side slope, bank height), compound (main channel plus floodplains on both sides), irregular (station:elevation survey points); multi-section reaches ordered downstream to upstream with chainage increasing upstream
- **Normal and critical depth**: normal depth by inverting the Manning equation `Q = (1/n)*A*R^(2/3)*sqrt(S)`; critical depth from `Fr = 1` (i.e. `Q^2*T/(g*A^3) = 1`); reported for every section
- **Standard-step water-surface profile**: energy equation `E = WSE + alpha*V^2/(2g)`, friction loss `hf = L*(Sf1+Sf2)/2` with `Sf = (Qn/(A*R^(2/3)))^2`, expansion/contraction loss `he = C*|delta(alpha*V^2/(2g))|` (defaults: contraction 0.1, expansion 0.3, adjustable); **subcritical profiles march upstream from the downstream boundary, supercritical profiles march downstream from the upstream boundary**, keeping the root that matches the regime (the alternate depth is rejected)
- **Boundary conditions**: normal depth (custom slope or local bed slope at the boundary), critical depth, specified depth, specified WSE
- **Checks**: velocity (optional allowable velocity), Froude number (near-critical warning), levee crest (design flood level WSE + freeboard = required crest; a negative margin fails); specific energy, total head (energy grade) and friction slope per section
- **Charts**: longitudinal profile (bed / WSE / energy grade / levee crest / required crest) and a cross-section view for any section
- **CSV import/export**: sections CSV import (file or paste) and export, results CSV export
- **Example reaches**: mild trapezoidal (subcritical), steep trapezoidal (supercritical), compound with floodplains, irregular natural sections with downstream backwater (synthetic teaching data, not surveyed from any real river)
- **Bilingual UI**: header toggle switches Traditional Chinese / English instantly; preference stored in localStorage (`taiwan-1d-hydraulics-lang`)
- **Calculation steps**: live step-by-step explanation and checks for the current inputs

## Method notes

All three section kinds become a station/elevation polyline; area, wetted perimeter and top width below the water surface come from clipping that polyline, and end slopes are extrapolated upward above the bank points. Compound sections use a single Manning n for the whole section (not the divided-channel conveyance method); top width and wetted perimeter jump at bankfull, so multiple normal/critical depths can exist — the lowest is reported and the UI flags the need for a closer look. The freeboard default (0.6 m) and allowable velocity are example inputs only; choose them from the competent authority's standards, river class and revetment type.

## Sections CSV format

```csv
name,chainage_m,bed_elev_m,levee_elev_m,manning_n,kind,params
S1,0,10.0,13.5,0.030,trapezoidal,10|1.5|3.5
S2,200,10.2,13.7,0.030,trapezoidal,10|1.5|3.5
S3,400,,13.9,0.040,irregular,-25:14.4|-6:11.2|0:10.4|11:12.2|24:14.2
```

`params` are separated by `|`: trapezoidal `bottom_width|side_slope|bank_height`; compound `main_bottom_width|main_side_slope|bankfull_depth|floodplain_width_each|floodplain_side_slope|total_height`; irregular `station:elevation|station:elevation|...` (absolute elevations; the bed is the lowest point and `bed_elev_m` may be empty). Levee crest may be empty (not checked).

## API

See the Chinese section above for curl examples: `GET /api/health`, `GET /api/examples`, `POST /api/section` (single-section normal/critical depth), `POST /api/profile` (standard-step profile; sections downstream to upstream). `regime` is `subcritical` (downstream boundary, march upstream) or `supercritical` (upstream boundary, march downstream); `boundary.kind` is `normal_depth` (optional `slope`), `critical_depth`, `depth` (`value` = depth in m) or `wse` (`value` = water-surface elevation in m).

## Build and run

```bash
cargo build --release
./target/release/taiwan-1d-hydraulics
# Open http://127.0.0.1:8904
cargo test   # textbook checks: rectangular critical depth, Manning normal depth, compound/irregular geometry, standard-step uniform flow and M1 backwater, supercritical uniform flow
```

## systemd socket activation (idle auto-exit)

The program supports systemd socket activation with no extra dependencies: `taiwan-1d-hydraulics.socket` listens on `127.0.0.1:8904` and wakes `taiwan-1d-hydraulics.service` on the first connection (listening socket passed as fd 3; the program checks `LISTEN_FDS`). After idling longer than `IDLE_TIMEOUT_SECS` (600 in the example unit; 0 disables) it exits with code 0 and is woken again by the next connection. Running the binary directly binds as usual. Example units are in [`systemd/`](systemd/) (paths reflect the author's machine; adjust ExecStart / WorkingDirectory after copying). Enable only the socket, not the service.

## Memory allocator

The global allocator is [mimalloc](https://github.com/microsoft/mimalloc) (feature `mimalloc`, enabled by default); `cargo build --release --no-default-features` falls back to the system allocator. For small services, `MIMALLOC_ARENA_EAGER_COMMIT=0 MIMALLOC_PURGE_DELAY=0` reduces idle RSS (already set in the example unit).

## Taiwan Water Open Series

| Tool | Description | Port |
|---|---|---|
| [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | Taiwan realtime water data API SDK | 8901 |
| [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | Taiwan rainfall frequency / IDF tool (Horner formula, design hyetograph, rational method) | 8902 |
| [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | Taiwan water quality RPI / CTSI calculator | 8903 |
| [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) | Taiwan 1D open-channel hydraulics checker (this tool) | 8904 |

## Limitations

- Steady, gradually varied, one-dimensional flow only; no hydraulic jumps or regime transitions, bridge/weir/culvert local losses, unsteady routing, sediment transport or 2D inundation modelling
- Compound sections use a single-n whole-section method (not divided-channel conveyance); where floodplain roughness differs strongly, results are preliminary only
- Example reaches are synthetic teaching data; freeboard, allowable-velocity and expansion/contraction defaults are not code values and must be chosen per the competent authority's rules
- The boundary condition influences the whole profile; run sensitivity checks and keep boundary effects out of the checked reach
- Binds 127.0.0.1 only with no login; add a reverse proxy and access control before exposing it
- Auxiliary checking tool: it does not replace formal models such as HEC-RAS or a licensed engineer's certification

## AI Agent / Skill / MCP

- **Skill**：[SKILL.md](SKILL.md) — AI agent 操作指南（觸發情境、啟動方式、API、限制與安全）。服務綁 `127.0.0.1:8904`、無登入驗證。無狀態計算 API（`GET /api/examples`、`POST /api/section`、`POST /api/profile`），POST 不持久化資料。
- **API**：[docs/API.md](docs/API.md) — 依實際路由盤點的端點表、curl 範例與錯誤格式。
- **MCP**：本專案**未內建 MCP server**；建議 tool 映射與 HTTP-to-MCP wrapper 範例見 [mcp/README.md](mcp/README.md)。

- **Skill**: [SKILL.md](SKILL.md) — AI agent operating guide (triggers, startup, API, limitations & safety). Binds `127.0.0.1:8904`, no login. Stateless computation API (`GET /api/examples`, `POST /api/section`, `POST /api/profile`); POSTs persist nothing.
- **API**: [docs/API.md](docs/API.md) — endpoint table inventoried from the actual routes, curl examples, error formats.
- **MCP**: no built-in MCP server; see [mcp/README.md](mcp/README.md) for a suggested tool mapping and an HTTP-to-MCP wrapper example.

## Telegram query & push example

[`telegram/`](telegram/) contains a standard-library Python bot example: `/examples`, `/section`, `/profile` queries, `/status`, plus subscription change pushes (snapshot de-duplication). Token via environment only, chat-ID allow-list; see [telegram/README.md](telegram/README.md).

<!-- related-projects -->
## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

---

## Offline behaviour / 離線行為

- 繁體中文：核心計算與內嵌資料皆在本機執行，不抓取上游即時資料，斷網可正常使用；結果僅依使用者輸入與內嵌參數，仍須專業覆核。
- English: Core computation and embedded data run locally with no upstream realtime fetch, so it works offline; results depend only on user input and embedded parameters and still need professional review.

## Batch A flagship parity / 旗艦比照改版 (2026-12-31, unreleased / 未發布)

- 日夜主題：Primer 色票 + Linear 字體/圓角/陰影，右下角切換鈕（附加 CSS/JS，
  不改原版面結構與操作），localStorage `hhhuang-theme`，預設跟隨系統。
  Day/night Primer+Linear theme via additive CSS/JS; original layout/operations unchanged.
- 六語 UI（部分翻譯）：繁體中文/English/日本語/한국어/Français/Deutsch，
  僅 AI 狀態卡與主要文案；未譯內容維持繁中/英文並如實標示。README 另有
  ja/ko/fr/de 摘要存根（非全文）。Six-language UI is partial, labelled honestly.
- 本機 AI 狀態卡：`GET /api/ai/status`、`POST /api/ai/start|stop`（僅切換本服務
  AI 閘門，不啟停共用 Ollama）；負載/溫度自動降載（≥85°C 小模型、≥90°C 延後
  推論且不升級雲端）；讀不到負載/溫度 = `cannot_judge`，不代表閒置/安全。
  AI 輸出需專家最終判斷，不取代專業判斷。
- 證據/PMTiles 標示：`GET /api/evidence` 公布證據類別（observed/satellite/
  model/registry/statistics/cannot_judge）；本套非 GIS 圖台，PMTiles 不適用，明示 cannot_judge。
- 離線行為：本機服務（127.0.0.1:8904）可離線啟動；CDN/圖磚/上游即時資料
  需連網，斷網時可能空白、缺漏或過期，不得視為即時或安全結論
  （cannot_judge ≠ 安全）。未提供 service worker（除非本套另有說明）。
  Offline: local service starts offline; CDN/tiles/upstream data need connectivity.
- 截圖：docs/screenshot.png 存在，但為改版前擷取、本批未重拍，日夜主題外觀以實機為準（缺口如實）。
- 授權/作者：MIT · HHHuang。無密鑰、無個資；金鑰一律由使用者本機填入。
