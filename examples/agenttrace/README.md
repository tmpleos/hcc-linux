# AgentTrace

AgentTrace is a small Linux CLI written in HolyC. It summarizes a JSONL coding-agent trace locally, reporting recognized event totals, common tools, file references, command-bearing events, and failures. It never prints prompt text, command text, tool output, or error payloads, so those values cannot leak through the report.

```sh
cargo build --release
../../target/release/hcc build AgentTrace.HC -o agenttrace
./agenttrace sample.jsonl
```

Pass a JSONL file where each line is an object. The parser searches for these string fields, including inside nested objects:

| Field | Report use |
| --- | --- |
| `tool_name` or `tool` | Counts a tool call and ranks its name |
| `name` | Fallback tool name when `tool` is absent |
| `file_path` or `file`, then `path` | Counts a file reference and ranks its path |
| `command` or `cmd` | Counts events containing a command field without printing the command |
| `status` | Counts `error` and `failed` as failures |
| `error` | Counts a failure without displaying its contents |

The report is intentionally payload-free, which avoids leaking secrets from prompts, commands, tool output, and errors without having to recognize every possible secret format. This first version handles JSON string fields and common escapes, not arbitrary JSON values or every vendor's event schema. It scans a file in memory and keeps up to 96 characters per ranked tool or path.
