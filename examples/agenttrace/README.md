# AgentTrace

AgentTrace is a local Linux session explorer written in HolyC. It scans a directory tree for coding-agent JSONL sessions, summarizes a session, or prints a safe event timeline. It reports event totals, common tools, file references, command-bearing events, and failures. It never prints prompt text, command text, tool output, or error payloads.

```sh
cargo build --release
cd examples/agenttrace
../../target/release/hcc build AgentTrace.HC -o agenttrace
./agenttrace scan "$HOME/.claude/projects"
./agenttrace search "$HOME/.claude/projects" "compiler error"
./agenttrace summary sample.jsonl
./agenttrace timeline sample.jsonl
./agenttrace timeline sample.jsonl > session-report.txt
```

`scan` recursively lists `.jsonl` files under a directory, including Claude Code's project tree. `search` prints only matching file paths and line numbers, never the matching text. `summary` accepts one session file and ranks tools and file references. `timeline` shows at most the first 512 recognized records. Codex session paths commonly include year/month/day directories, while Claude's directory names identify projects; AgentTrace preserves these paths in scan and search output.

The parser recognizes JSONL objects with these string fields, including inside nested objects:

| Field | Report use |
| --- | --- |
| `tool_name` or `tool` | Counts a tool call and ranks its name |
| `name` | Tool name when `tool` is absent, as in Claude tool-use blocks |
| `file_path` or `file`, then `path` | Counts a file reference and ranks its path |
| `command` or `cmd` | Counts events containing a command field without printing the command |
| `status` | Counts `error` and `failed` as failures |
| `error` | Counts a failure without displaying its contents |

The report is intentionally payload-free, which avoids leaking secrets from prompts, commands, tool output, and errors without having to recognize every possible secret format. The included sample uses Claude-style tool-use records and Codex JSON event records. This first version reads each file into memory, handles string fields and common escapes, and keeps up to 96 characters per ranked tool or path. It does not yet decode every vendor event or summarize token/cost metadata.
