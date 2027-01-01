# Connecting AI Agents to `dyro mcp`

Dyro includes a built-in, zero-dependency **Model Context Protocol (MCP)** server (`dyro mcp`) over stdio.

## Exposed Tools & Resources
- **Tools:** `dyro_check`, `dyro_project`, `dyro_format`, `dyro_run`, `dyro_ir`
- **Resource:** `dyro://spec` (embedded `DYRO_SPEC.md` grammar + error-code guide)

## Configuration (Antigravity / Cursor / Claude Desktop / Astra)

Build the release binary first:
```bash
cargo build --release
```

Replace the sample path with the absolute path of your release executable. Then add `dyro` to your MCP servers config (`mcp_config.json` / `claude_desktop_config.json` / `.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "dyro": {
      "command": "C:/tools/dyro.exe",
      "args": ["mcp"]
    }
  }
}
```

If `dyro` is installed on your `PATH`, you can simply use `"command": "dyro"`.

## Browser capabilities

Use dyro_capabilities with an empty argument object for compiled targets, media names, browser ABI and installed toolchain checks. Use dyro capabilities --probe in a terminal for a real HTML build. See [browser runtime](docs/browser-runtime.md).
