# API 說明 / API Reference — taiwan-1d-hydraulics

依 `src/main.rs` 實際路由盤點（axum）。固定綁 `127.0.0.1:8904`（無 `BIND_ADDR` 環境變數），無登入驗證、無 API key。**無狀態計算服務，POST 不持久化任何資料，無寫入端點。** 單位一律 SI（m、m³/s、m/s）。
Inventoried from the actual routes in `src/main.rs`. Fixed bind `127.0.0.1:8904`, no authentication, stateless; POSTs compute only and persist nothing. SI units throughout.

| 方法 Method | 路徑 Path | 說明 Description |
|---|---|---|
| GET | `/` | 前端頁面 HTML（內嵌於 binary） |
| GET | `/api/health` | 健康檢查（含版本） |
| GET | `/api/examples` | 合成範例河段（完整 request 範本） |
| POST | `/api/section` | 單斷面正常/臨界水深 |
| POST | `/api/profile` | 標準步推法水面線 |

## GET /api/health

```bash
curl http://127.0.0.1:8904/api/health
# {"status":"ok","service":"taiwan-1d-hydraulics","version":"1.0.0"}
```

## GET /api/examples

回傳 `{note, examples:[{id, name_zh, name_en, request}]}`，4 組合成範例：`mild-trapezoidal`（緩坡亞臨界）、`steep-chute`（陡坡超臨界）、`compound-floodplain`（複式含高灘）、`irregular-backwater`（不規則＋下游壅水）。每個 `request` 可直接 POST 到 `/api/profile`。範例為教學合成資料，非真實河川測量。

## 斷面物件 Section object（section / profile 共用）

| 欄位 | 型別 | 說明 |
|---|---|---|
| `name` | string（可省略） | 斷面名稱 |
| `chainage_m` | number（必填） | 累距；profile 中須由下游往上游嚴格遞增 |
| `bed_elev_m` | number | 河床高程；`irregular` 時忽略（以最低點為床） |
| `levee_elev_m` | number（選填） | 堤頂高程，給定時做餘裕檢核 |
| `manning_n` | number（必填） | 曼寧糙度，範圍 [0.001, 0.5] |
| `kind` | string（必填） | `trapezoidal`／`compound`／`irregular` |
| `bottom_width_m`, `side_slope`, `height_m` | number | 梯形：底寬、邊坡（水平:垂直）、定義岸高 |
| `main_bottom_width_m`, `main_side_slope`, `bankfull_depth_m`, `floodplain_width_each_m`, `floodplain_side_slope`, `height_m` | number | 複式：主槽底寬/邊坡、滿槽水深、單側高灘寬/邊坡、岸高 |
| `points` | `[[station_m, elevation_m], ...]` | 不規則：站距遞增的點列 |

## POST /api/section

Request：`{discharge_m3_s, slope, alpha?（預設 1，範圍 [1,2]）, section}`。流量與坡度須為正。

```bash
curl -X POST http://127.0.0.1:8904/api/section -H 'content-type: application/json' \
  -d '{"discharge_m3_s":50,"slope":0.001,"section":{"name":"S1","chainage_m":0,"bed_elev_m":10,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5}}'
```

Response：`{discharge_m3_s, slope, bed_elev_m, points, normal_depth_m, critical_depth_m, critical_slope, regime_at_normal_depth, at_normal_depth:{...}, at_critical_depth:{...}}`，其中水理量物件含 `depth_m, wse_m, area_m2, wetted_perimeter_m, top_width_m, hydraulic_radius_m, hydraulic_depth_m, velocity_m_s, velocity_head_m, froude, specific_energy_m, energy_grade_m, friction_slope`。

## POST /api/profile

Request：

| 欄位 | 說明 |
|---|---|
| `discharge_m3_s` | 流量，(0, 100000] |
| `regime` | `subcritical`（下游邊界往上游推）／`supercritical`（上游邊界往下游推） |
| `boundary` | `{kind, value?, slope?}`；kind 為 `normal_depth`（可附 `slope`，省略用邊界斷面局部床坡）、`critical_depth`、`depth`（`value`=水深 m）、`wse`（`value`=水位 m） |
| `sections` | 2–200 個斷面，下游→上游（`chainage_m` 遞增） |
| `freeboard_m` | 出水高，預設 0.6，範圍 [0, 10]（非規範值，依主管機關規定選取） |
| `alpha` | 流速分佈係數，預設 1，範圍 [1, 2] |
| `contraction_coeff` / `expansion_coeff` | 收縮/擴張損失係數，預設 0.1 / 0.3，範圍 [0, 1] |
| `allowable_velocity_m_s` | 容許流速（選填，正值），超過時產生警告 |

```bash
curl -X POST http://127.0.0.1:8904/api/profile -H 'content-type: application/json' \
  -d '{"discharge_m3_s":50,"regime":"subcritical","boundary":{"kind":"normal_depth"},
       "freeboard_m":0.6,"allowable_velocity_m_s":5,
       "sections":[
         {"name":"S1","chainage_m":0,"bed_elev_m":10,"levee_elev_m":13.5,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5},
         {"name":"S2","chainage_m":200,"bed_elev_m":10.2,"levee_elev_m":13.7,"manning_n":0.03,"kind":"trapezoidal","bottom_width_m":10,"side_slope":1.5,"height_m":3.5}]}'
```

Response：`{discharge_m3_s, regime, march_direction, boundary_section_index, boundary_depth_m, freeboard_m, alpha, summary, sections, note}`。`summary` 含 `section_count, max_velocity_m_s, max_froude, min_levee_margin_m, levee_checked_count, levee_pass_count, warning_count`。每斷面結果含上述水理量（flatten）加 `normal_depth_m, critical_depth_m, local_bed_slope, flow_regime, required_levee_elev_m, levee_margin_m, levee_ok, warnings[]`。

## 錯誤 Errors

驗證或求解失敗回 `400 {"error":"<訊息>"}`（訊息指出欄位與允許範圍，如 `sections must contain 2..=200 entries (downstream to upstream)`）；body 非合法 JSON 或缺必填欄位時由 axum 回 400/422。

## 環境變數 / Environment

| 變數 | 預設 | 說明 |
|---|---|---|
| `IDLE_TIMEOUT_SECS` | `600` | 閒置自動結束秒數；`0` 為常駐（socket activation 時由 socket 喚醒） |

綁定位址寫死 `127.0.0.1:8904`，不可由環境變數更改。

## 安全與限制 / Security & limitations

僅綁本機、無登入、無狀態。定量漸變流一維假設；複式斷面單一 n 整體法；不含水躍、構造物局部損失、非定量與二維模擬。輔助檢核工具，不取代 HEC-RAS 或專業技師簽證。
Localhost only, no login, stateless. Steady gradually-varied 1D only; auxiliary checker, not a substitute for HEC-RAS or a licensed engineer's certification.
