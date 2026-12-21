# SessionDesk

SessionDesk is a local interactive workbench for coding-agent JSONL sessions, written in HolyC and compiled to a Linux executable by `hcc`. It keeps a persistent catalog, browses sessions by path/project or date-shaped directory, searches session contents without echoing matched text, shows safe event summaries and timelines, and exports payload-free reports.

## Build and run

From the `hcc` repository root:

```sh
cargo build --release
cd examples/sessiondesk
../../target/release/hcc build SessionDesk.HC -o sessiondesk
./sessiondesk
```

At the `sessiondesk>` prompt:

```text
scan /home/you/.claude/projects
scan /home/you/.codex/sessions
list
list my-project
search "compiler error"
summary 0
timeline 0
export 0 /tmp/session-report.txt
quit
```

The catalog is stored as `.sessiondesk.index` in the current directory. `scan` rebuilds it from `.jsonl` files under the given directory, including nested project/date directories. `list` numbers records in the order they appear in the catalog; use that number with `summary`, `timeline`, or `export`. `search` prints matching file paths and line numbers only. Timeline and exported report output leave out prompt text, command contents, and tool output.

## What it reads

SessionDesk recognizes common fields used by Claude Code transcripts and Codex JSON event streams: `tool_name`, `tool`, `name`, `file_path`, `path`, `status`, `error`, `is_error`, and command execution event markers. It treats unfamiliar lines as unclassified and does not attempt to normalize every provider's schema.

## Current limits

- `scan` caps recursion at 14 directory levels and stores paths up to 511 bytes.
- `search` checks lines up to 8190 bytes and prints only their path and line number.
- `summary`, `timeline`, and `export` read one session into memory at a time; very large transcripts may need more memory.
- The catalog stores paths and file sizes. Rescan after moving or removing a session.
- This is a command-driven terminal workbench, not a full-screen TUI. Search is literal and case-sensitive.
