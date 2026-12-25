---
name: taiwan-1d-hydraulics
description: 使用本機台灣一維水理檢核工具（taiwan-1d-hydraulics，127.0.0.1:8904）做明渠水理計算。當使用者要算單斷面正常/臨界水深、標準步推法水面線、堤頂出水高檢核（梯形/複式/不規則斷面，曼寧法），或要啟動/檢查此服務、詢問其 API/MCP 整合方式時使用。輔助檢核工具，不取代 HEC-RAS 或技師簽證。
---

# 台灣一維水理檢核工具 / Taiwan 1D Open-Channel Hydraulics Checker

創作者 Creator：HHHuang，MIT 授權。教科書明渠水理方法（曼寧公式、能量方程式、標準步推法），未複製 HEC-RAS／TELEMAC 等模式程式碼。
Textbook open-channel methods (Manning, energy equation, standard step); no code copied from HEC-RAS/TELEMAC.

## 用途 / Purpose

- 單斷面正常水深／臨界水深／臨界坡度，及流況判讀（緩流/臨界/急流）。
- 標準步推法水面線：亞臨界由下游邊界往上游、超臨界由上游邊界往下游；含摩擦損失、擴張/收縮損失、堤頂餘裕（freeboard）檢核與警告。
- 斷面型式：梯形 `trapezoidal`、複式（主槽+高灘）`compound`、不規則（站距/高程點）`irregular`。後端為無狀態計算 API，Agent 可直接呼叫。
- Stateless computation API: single-section normal/critical depth and standard-step profiles.

## 安裝與啟動 / Install & run

```bash
# 方式一：Release binary（Linux x86_64，見 GitHub Releases v1.0.0）下載後直接執行
./taiwan-1d-hydraulics            # http://127.0.0.1:8904

# 方式二：原始碼
git clone https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics.git
cd taiwan-1d-hydraulics
cargo run --release               # http://127.0.0.1:8904
```

綁定位址固定 `127.0.0.1:8904`（無 `BIND_ADDR` 環境變數）。`IDLE_TIMEOUT_SECS` 預設 600，閒置自動結束（0 為常駐）；支援 systemd socket activation，unit 範例見 `systemd/`。

啟動後先驗證：`curl http://127.0.0.1:8904/api/health` 應回 `{"status":"ok","service":"taiwan-1d-hydraulics","version":"..."}`。不確定輸入格式時，先 `GET /api/examples` 取合成範例 request 改參數，不要憑空捏造欄位。

## API 端點 / Endpoints

完整說明見 [docs/API.md](docs/API.md)。POST 為純計算、不持久化任何資料，無寫入端點。

| 方法 | 路徑 | 用途 |
|---|---|---|
| GET | `/` | 前端頁面（HTML） |
| GET | `/api/health` | 健康檢查（含版本） |
| GET | `/api/examples` | 4 組合成範例河段的完整 request |
| POST | `/api/section` | 單斷面正常/臨界水深 |
| POST | `/api/profile` | 標準步推法水面線（斷面下游→上游排列） |

```bash
curl http://127.0.0.1:8904/api/health
curl http://127.0.0.1:8904/api/examples
curl -X POST http://127.0.0.1:8904/api/section -H 'content-type: application/json' \
  -d '{"discharge_m3_s":50,"slope":0.001,"section":{"name":"S1","chainage_m":0,"bed_elev_m":10,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5}}'
curl -X POST http://127.0.0.1:8904/api/profile -H 'content-type: application/json' \
  -d '{"discharge_m3_s":50,"regime":"subcritical","boundary":{"kind":"normal_depth"},"freeboard_m":0.6,"allowable_velocity_m_s":5,"sections":[{"name":"S1","chainage_m":0,"bed_elev_m":10,"levee_elev_m":13.5,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5},{"name":"S2","chainage_m":200,"bed_elev_m":10.2,"levee_elev_m":13.7,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5}]}'
```

## 輸入輸出 / I/O

- 單位一律 SI（m、m³/s、m/s）。`regime`：`subcritical`／`supercritical`；`boundary.kind`：`normal_depth`（可附 `slope`）、`critical_depth`、`depth`（附 `value` 水深）、`wse`（附 `value` 水位）。
- `/api/profile` 斷面須 2–200 個、依 `chainage_m` 由下游往上游遞增；流量 (0, 100000] m³/s；`manning_n` [0.001, 0.5]；`alpha` [1, 2]。回傳每斷面水深/水位/流速/弗勞數/堤頂餘裕/警告與 `summary`（最大流速、最大弗勞數、最小堤頂餘裕、通過數等）。
- 驗證失敗回 `400 {"error":"..."}`，錯誤訊息指出欄位與範圍，依訊息修正後重送，不要猜測。

## 限制與安全 / Limitations & safety

- 僅綁 `127.0.0.1`、**無登入驗證**；無狀態、不存資料。對外提供服務前須自行加反向代理與存取控制，勿擅自對外暴露。
- 定量、漸變流、一維假設；不含水躍與流況轉換、橋墩/堰壩/涵洞局部損失、非定量演算、輸砂與二維漫淹模擬。複式斷面為單一 n 整體斷面法（非分區輸水量法），高灘地糙度差異大時僅供初估。
- 範例河段為合成教學資料；出水高（預設 0.6 m）、容許流速、擴張/收縮係數預設值非規範值，須依主管機關規定與河川等級選取。邊界條件影響全河段，應做敏感度檢核。
- 輔助檢核工具，不取代 HEC-RAS 等正式模式或專業技師設計簽證；結果引用時須註明此限制。

## MCP

本專案**未內建 MCP server**。建議 tool 映射與 HTTP-to-MCP wrapper 範例見 [mcp/README.md](mcp/README.md)。
No built-in MCP server; see [mcp/README.md](mcp/README.md) for a suggested tool mapping and wrapper example.
