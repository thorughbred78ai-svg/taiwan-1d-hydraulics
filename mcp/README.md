# MCP 整合說明 / MCP Integration — taiwan-1d-hydraulics

**本專案未內建 MCP server**，binary 不提供 MCP（Model Context Protocol）端點。以下為建議的 tool 映射與自行包裝 HTTP API 的範例；範例未隨專案發布、未經專案測試，採用前請自行驗證。
**This project does not ship a built-in MCP server.** Below is a suggested tool mapping and an example HTTP-to-MCP wrapper you can build yourself; the example is not shipped or tested with this project.

## 建議 tool 映射 / Suggested tool mapping

全部為唯讀/純計算，無寫入 tool（POST 不持久化資料）。

| 建議 tool | 對應 HTTP | 說明 |
|---|---|---|
| `hydraulics_health` | `GET /api/health` | 確認服務存活與版本 |
| `hydraulics_examples` | `GET /api/examples` | 取得 4 組合成範例 request，作為輸入範本 |
| `hydraulics_section` | `POST /api/section` | 單斷面正常/臨界水深與水理量 |
| `hydraulics_profile` | `POST /api/profile` | 標準步推法水面線、堤頂餘裕檢核與摘要 |

輸入欄位與驗證範圍見 [../docs/API.md](../docs/API.md)；不確定格式時先呼叫 `hydraulics_examples` 改參數。

## HTTP-to-MCP wrapper 範例 / Example wrapper

以 Python 官方 MCP SDK（`mcp` 套件，FastMCP）包裝本機 HTTP API 的最小範例（需自行安裝 `mcp`、`httpx`，並先啟動本服務於 `127.0.0.1:8904`）：

```python
# hydraulics_mcp_wrapper.py — example only, not shipped with this project
import httpx
from mcp.server.fastmcp import FastMCP

BASE = "http://127.0.0.1:8904"
mcp = FastMCP("taiwan-1d-hydraulics")

@mcp.tool()
def hydraulics_health() -> dict:
    """Check whether the local taiwan-1d-hydraulics service is up."""
    return httpx.get(f"{BASE}/api/health", timeout=5).json()

@mcp.tool()
def hydraulics_examples() -> dict:
    """Get synthetic example profile requests to use as input templates."""
    return httpx.get(f"{BASE}/api/examples", timeout=5).json()

@mcp.tool()
def hydraulics_section(request: dict) -> dict:
    """Single-section normal/critical depth. `request` follows POST
    /api/section in docs/API.md (SI units). Auxiliary check only."""
    return httpx.post(f"{BASE}/api/section", json=request, timeout=10).json()

@mcp.tool()
def hydraulics_profile(request: dict) -> dict:
    """Standard-step water-surface profile. `request` follows POST
    /api/profile in docs/API.md; sections ordered downstream to upstream.
    Auxiliary check only; not a substitute for HEC-RAS or certification."""
    return httpx.post(f"{BASE}/api/profile", json=request, timeout=10).json()

if __name__ == "__main__":
    mcp.run()
```

MCP client 設定範例（依各 client 格式調整）：

```json
{
  "mcpServers": {
    "taiwan-1d-hydraulics": {
      "command": "python3",
      "args": ["/path/to/hydraulics_mcp_wrapper.py"]
    }
  }
}
```

## 安全 / Safety

- Wrapper 與服務都只應在本機執行；服務無登入驗證（無狀態計算），勿將 wrapper 或 `8904` port 對外暴露。
- 計算結果為輔助檢核，引用時須註明不取代正式模式與技師簽證。
- Keep both wrapper and service local-only. Results are auxiliary checks only.
