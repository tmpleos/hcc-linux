// SessionDesk: local catalog and interactive browser for coding-agent JSONL sessions.
// Built with hcc; it uses only HolyC and hcc's Linux syscall prelude.

class CSession
{
  CSession *next;
  I64 bytes;
  U8 path[512];
};

CSession *catalog;
I64 sessionCount = 0;
I64 searchMatches = 0;
U8 keybuf[128];
U8 *indexPath = ".sessiondesk.index";

I64 Field(U8 *json, U8 *key, U8 *out, I64 cap)
{
  I64 i, j, k, n = 0;
  U8 c;
  for (i = 0; json[i]; i++) {
    if (json[i] != '"') continue;
    j = i + 1; k = 0;
    while (json[j] && json[j] != '"' && k < 127) {
      if (json[j] == '\\' && json[j + 1]) j++;
      keybuf[k++] = json[j++];
    }
    keybuf[k] = 0;
    if (json[j] != '"' || StrCmp(keybuf, key)) { i = j; continue; }
    j++;
    while (json[j] == ' ' || json[j] == '\t') j++;
    if (json[j++] != ':') { i = j; continue; }
    while (json[j] == ' ' || json[j] == '\t') j++;
    if (json[j] != '"') return 0;
    j++;
    while (json[j] && json[j] != '"') {
      c = json[j++];
      if (c == '\\' && json[j]) {
        c = json[j++];
        if (c == 'n' || c == 'r' || c == 't') c = ' ';
      }
      if (n + 1 < cap) out[n++] = c;
    }
    out[n] = 0;
    return n;
  }
  out[0] = 0;
  return 0;
}

Bool Has(U8 *s, U8 *needle)
{
  I64 i, j;
  if (!needle[0]) return TRUE;
  for (i = 0; s[i]; i++) {
    for (j = 0; needle[j] && s[i + j] == needle[j]; j++);
    if (!needle[j]) return TRUE;
  }
  return FALSE;
}

I64 ToI64(U8 *s)
{
  I64 n = 0, sign = 1;
  if (*s == '-') { sign = -1; s++; }
  while (*s >= '0' && *s <= '9') n = n * 10 + *s++ - '0';
  return n * sign;
}

Bool IsJsonl(U8 *name)
{
  I64 n = StrLen(name);
  return n >= 6 && !StrCmp(name + n - 6, ".jsonl");
}

U0 AddSession(U8 *path)
{
  CSession *s = MAlloc(sizeof(CSession));
  if (!s) throw('NoMem');
  StrCpy(s->path, path);
  s->bytes = FileSize(path);
  s->next = catalog;
  catalog = s;
  sessionCount++;
}

U0 ScanDir(U8 *dir, I64 depth)
{
  U8 names[32768], path[1024];
  I64 count = DirRead(dir, names, 32768), at = 0, n, item;
  if (depth > 14 || count < 0) return;
  for (item = 0; item < count; item++) {
    U8 *name = names + at;
    n = StrLen(name);
    if (StrLen(dir) + n + 2 < 1024) {
      StrCpy(path, dir);
      StrCpy(path + StrLen(path), "/");
      StrCpy(path + StrLen(path), name);
      if (IsDir(path)) ScanDir(path, depth + 1);
      else if (IsJsonl(name)) AddSession(path);
    }
    at += n + 1;
  }
}

U0 FreeCatalog()
{
  CSession *s = catalog, *next;
  while (s) { next = s->next; Free(s); s = next; }
  catalog = NULL;
  sessionCount = 0;
}

U0 SaveCatalog()
{
  U8 *buf = MAlloc((sessionCount + 1) * 600), row[600];
  CSession *s;
  if (!buf) { "cannot allocate catalog buffer\n"; return; }
  buf[0] = 0;
  for (s = catalog; s; s = s->next) {
    StrPrint(row, "%d\t%s\n", s->bytes, s->path);
    CatPrint(buf, "%s", row);
  }
  if (!FileWrite(indexPath, buf, StrLen(buf))) "cannot write %s\n", indexPath;
  else "catalog saved: %s (%d sessions)\n", indexPath, sessionCount;
  Free(buf);
}

U0 LoadCatalog()
{
  I64 size, i, start = 0, tab, n;
  U8 *data = FileRead(indexPath, &size), path[512];
  if (!data) return;
  for (i = 0; i <= size; i++) {
    if (data[i] != '\n' && data[i] != 0) continue;
    if (i == size && start == size) break;
    data[i] = 0;
    tab = start;
    while (data[tab] && data[tab] != '\t') tab++;
    if (data[tab] == '\t') {
      data[tab] = 0;
      n = StrLen(data + tab + 1);
      if (n > 0 && n < 512) {
        MemCpy(path, data + tab + 1, n + 1);
        AddSession(path);
      }
    }
    start = i + 1;
  }
  Free(data);
}

U0 ListSessions(U8 *filter)
{
  CSession *s;
  I64 i = 0, shown = 0;
  "\n#    bytes       session path\n";
  for (s = catalog; s; s = s->next) {
    if (filter && !Has(s->path, filter)) continue;
    "%3d  %10d  %s\n", i, s->bytes, s->path;
    i++; shown++;
  }
  "-- %d listed / %d in catalog --\n", shown, sessionCount;
}

CSession *SessionAt(I64 wanted)
{
  CSession *s;
  I64 i = 0;
  for (s = catalog; s; s = s->next, i++) if (i == wanted) return s;
  return NULL;
}

U0 SearchSession(CSession *s, U8 *needle)
{
  U8 line[8192], chunk[4096];
  I64 fd = SysOpen(s->path, 0), got, i, n = 0, lineNo = 0, overflow = FALSE;
  if (fd < 0) { "cannot open %s\n", s->path; return; }
  while ((got = SysRead(fd, chunk, 4096)) > 0)
    for (i = 0; i < got; i++) {
      if (chunk[i] == '\n') {
        line[n] = 0; lineNo++;
        if (Has(line, needle)) { "%s:%d\n", s->path, lineNo; searchMatches++; }
        n = 0; overflow = FALSE;
      } else if (n < 8190) line[n++] = chunk[i];
      else overflow = TRUE;
    }
  if (n && !overflow) {
    line[n] = 0; lineNo++;
    if (Has(line, needle)) { "%s:%d\n", s->path, lineNo; searchMatches++; }
  }
  SysClose(fd);
}

U0 SearchCatalog(U8 *needle)
{
  CSession *s;
  searchMatches = 0;
  for (s = catalog; s; s = s->next) {
    SearchSession(s, needle);
    // Matches are shown only as path and line number; payload is never echoed.
  }
  "Search complete: %d matching lines. Matching text was not displayed.\n", searchMatches;
}

U0 Analyze(CSession *s, Bool timeline)
{
  I64 size, i, start = 0, lineNo = 0, eventCount = 0, tools = 0, files = 0, failures = 0;
  U8 *data = FileRead(s->path, &size);
  U8 tool[96], file[128], status[96];
  if (!data) { "cannot read %s\n", s->path; return; }
  if (timeline) "\nTimeline: %s\n", s->path;
  for (i = 0; i <= size; i++) {
    if (data[i] != '\n' && data[i] != 0) continue;
    if (i == size && start == size) break;
    data[i] = 0; lineNo++;
    if (Field(data + start, "tool_name", tool, 96) || Field(data + start, "tool", tool, 96) ||
        Field(data + start, "name", tool, 96) || Has(data + start, "\"command_execution\"")) {
      if (Has(data + start, "\"command_execution\"")) StrCpy(tool, "command_execution");
      tools++; eventCount++;
      if (timeline) "line %-5d tool %-20s\n", lineNo, tool;
    }
    if (Field(data + start, "file_path", file, 128) || Field(data + start, "path", file, 128)) {
      files++; eventCount++;
      if (timeline) "line %-5d file %s\n", lineNo, file;
    }
    if (Field(data + start, "status", status, 96) || Has(data + start, "\"is_error\":true")) {
      if (Has(data + start, "\"is_error\":true") && !status[0]) StrCpy(status, "error");
      eventCount++;
      if (!StrCmp(status, "error") || !StrCmp(status, "failed") || Has(data + start, "\"is_error\":true")) failures++;
      if (timeline) "line %-5d status %s\n", lineNo, status;
    }
    start = i + 1;
  }
  if (!timeline) {
    "\nSession: %s\n", s->path;
    "Bytes: %d  JSONL lines: %d\n", s->bytes, lineNo;
    "Recognized tool/file/status fields: %d\nTools: %d  File references: %d  Failures: %d\n", eventCount, tools, files, failures;
  }
  Free(data);
}

U0 ExportReport(CSession *s, U8 *outPath)
{
  I64 size, i, start = 0, lineNo = 0, lines = 0, tools = 0, files = 0, failures = 0;
  U8 *data = FileRead(s->path, &size), *out = MAlloc(65536), row[512], val[256];
  if (!data || !out) { "cannot read session or allocate report\n"; return; }
  out[0] = 0;
  for (i = 0; i <= size; i++) {
    if (data[i] != '\n' && data[i] != 0) continue;
    if (i == size && start == size) break;
    data[i] = 0; lineNo++;
    if (Field(data + start, "tool_name", val, 256) || Field(data + start, "tool", val, 256) ||
        Field(data + start, "name", val, 256) || Has(data + start, "\"command_execution\"")) tools++;
    if (Field(data + start, "file_path", val, 256) || Field(data + start, "path", val, 256)) files++;
    if ((Field(data + start, "status", val, 256) && (!StrCmp(val, "error") || !StrCmp(val, "failed"))) ||
        Has(data + start, "\"is_error\":true")) failures++;
    start = i + 1;
  }
  StrPrint(row, "SessionDesk report\nSession: %s\nBytes: %d\nJSONL lines: %d\nTool records: %d\nFile references: %d\nFailures: %d\nPayload text: omitted\n", s->path, s->bytes, lineNo, tools, files, failures);
  CatPrint(out, "%s", row);
  if (FileWrite(outPath, out, StrLen(out))) "redacted report saved: %s\n", outPath;
  else "cannot write report: %s\n", outPath;
  Free(data); Free(out);
}

U0 Help()
{
  "\nSessionDesk commands\n";
  "  scan <directory>     rebuild catalog from JSONL session files\n";
  "  list [project-text]  list catalog entries, optionally filtered by path\n";
  "  search <text>        search session content, output paths and line numbers only\n";
  "  summary <number>     summarize a catalog entry\n";
  "  timeline <number>    show safe event metadata (no payload content)\n";
  "  export <number> <file> write a redacted report\n";
  "  help                 show this help\n";
  "  quit                 exit\n";
}

U0 Main()
{
  U8 input[1024], command[64], arg[512], *p, *q;
  I64 n, i, id, listed;
  CSession *s;
  LoadCatalog();
  "SessionDesk | local agent-session catalog (%d cached)\n", sessionCount;
  Help();
  while (TRUE) {
    "\nsessiondesk> ";
    n = ReadLine(input, 1024);
    if (n < 0) break;
    p = input; while (*p == ' ' || *p == '\t') p++;
    q = command;
    while (*p && *p != ' ' && *p != '\t' && q < command + 63) *q++ = *p++;
    *q = 0;
    while (*p == ' ' || *p == '\t') p++;
    StrCpy(arg, p);
    n = StrLen(arg);
    if (n >= 2 && arg[0] == '"' && arg[n - 1] == '"') {
      MemCpy(arg, arg + 1, n - 2);
      arg[n - 2] = 0;
    }
    if (!StrCmp(command, "quit") || !StrCmp(command, "exit")) break;
    else if (!StrCmp(command, "help")) Help();
    else if (!StrCmp(command, "scan")) {
      if (!arg[0]) { "usage: scan <directory>\n"; continue; }
      FreeCatalog(); ScanDir(arg, 0); SaveCatalog();
      "Indexed %d session files.\n", sessionCount;
    } else if (!StrCmp(command, "list")) {
      if (arg[0]) ListSessions(arg); else ListSessions(NULL);
    }
    else if (!StrCmp(command, "search")) {
      if (!arg[0]) "usage: search <text>\n"; else SearchCatalog(arg);
    } else if (!StrCmp(command, "summary") || !StrCmp(command, "timeline")) {
      id = ToI64(arg); s = SessionAt(id);
      if (!s) "no session at index %d\n", id;
      else Analyze(s, !StrCmp(command, "timeline"));
    } else if (!StrCmp(command, "export")) {
      p = arg; while (*p && *p != ' ') p++;
      if (!*p) { "usage: export <number> <file>\n"; continue; }
      *p++ = 0; while (*p == ' ') p++;
      id = ToI64(arg); s = SessionAt(id);
      if (!s) "no session at index %d\n", id; else ExportReport(s, p);
    } else if (command[0]) "unknown command: %s (type help)\n", command;
  }
  "SessionDesk closed. Catalog stays in %s.\n", indexPath;
}

Main;
