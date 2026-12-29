# AI Coding Agent Hooks (`--hook-target`)

`testwash` ships native blocking hook contracts for every major AI coding agent via `--format hook --hook-target <target>`.

| Agent | Flag | Clean | Blocked |
| --- | --- | --- | --- |
| **Claude Code** | `--hook-target claude-code` | empty stdout, exit `0` | stderr reason, exit **`2`** |
| **OpenAI Codex CLI** | `--hook-target codex` | empty stdout, exit `0` | stderr reason, exit **`2`** |
| **Gemini CLI** | `--hook-target gemini` | empty stdout, exit `0` | stderr reason, exit **`2`** |
| **Cursor** | `--hook-target cursor` | `{"permission":"allow"}`, exit `0` | `{"permission":"deny","user_message":...,"agent_message":...}`, exit `2` |
| **GitHub Copilot** | `--hook-target copilot` | `{"permissionDecision":"allow"}`, exit `0` | `{"permissionDecision":"deny","permissionDecisionReason":...}`, exit `0` |
| **Aider** | `--hook-target aider` | empty stdout, exit `0` | stdout text, exit `1` |
| **Generic** *(default)* | `--hook-target generic` | JSON decision, exit `0` | JSON decision, exit `1` |

*Tip:* Replace `--staged` with `--base origin/main --head HEAD` to audit committed branch changes.

## Claude Code — `.claude/settings.json`

```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "testwash --staged --format hook --hook-target claude-code"
          }
        ]
      }
    ]
  }
}
```

## OpenAI Codex CLI — `.codex/hooks.json`

```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "testwash --staged --format hook --hook-target codex"
          }
        ]
      }
    ]
  }
}
```

> **Windows & Codex tip:** prefer `Stop` over `SessionEnd` (avoids the 3s `pwsh.exe` startup timeout noted in `openai/codex#70575`), invoke `testwash` directly rather than a quoted path or mutable wrapper script (`openai/codex#63830`, `#68409`), and rely on `--hook-target codex` returning exit `2` **with non-empty stderr** (`openai/codex#68411`).

## Gemini CLI — `.gemini/settings.json`

```json
{
  "hooks": {
    "AfterAgent": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "testwash --staged --format hook --hook-target gemini --fail-on-truncated"
          }
        ]
      }
    ]
  }
}
```

## Cursor — `.cursor/hooks.json`

```json
{
  "version": 1,
  "hooks": {
    "stop": [
      {
        "command": "testwash --staged --format hook --hook-target cursor"
      }
    ]
  }
}
```

## GitHub Copilot Coding Agent — `.github/hooks/testwash.json`

```json
{
  "version": "1",
  "hooks": [
    {
      "event": "sessionEnd",
      "handler": {
        "type": "shell",
        "command": "testwash --staged --format hook --hook-target copilot"
      }
    }
  ]
}
```

## Aider — `.aider.conf.yml`

```yaml
auto-lint: true
lint-cmd: "testwash --staged --format hook --hook-target aider"
```
