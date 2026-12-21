// AgentTrace: summarize a JSONL coding-agent session without printing its payloads.
// Usage: hcc run AgentTrace.HC -- session.jsonl

class CCount
{
  CCount *next;
  I64 count;
  U8 name[96];
};

class CEvent
{
  I64 lineNo;
  U8 tool[96];
  U8 file[96];
  U8 status[32];
};

CCount *toolBuckets[256];
CCount *fileBuckets[256];
I64 events = 0, toolCalls = 0, failures = 0, fileEvents = 0, commandEvents = 0;
I64 malformed = 0, lines = 0;
U8 keybuf[128];
CEvent eventLog[512];
I64 savedEvents = 0;
I64 searchHits = 0;

I64 Hash(U8 *s)
{
  I64 h = 0, i;
  for (i = 0; s[i]; i++) h = (h * 31 + s[i]) & 255;
  return h;
}

U0 Bump(CCount **buckets, U8 *name)
{
  I64 h = Hash(name);
  CCount *e;
  if (!name[0]) return;
  for (e = buckets[h]; e; e = e->next)
    if (!StrCmp(e->name, name)) { e->count++; return; }
  e = MAlloc(sizeof(CCount));
  if (!e) throw('NoMem');
  StrCpy(e->name, name);
  e->count = 1;
  e->next = buckets[h];
  buckets[h] = e;
}

// Find a JSON string field anywhere in an object, decode common escapes, and
// return its length. This deliberately extracts only selected fields; raw
// prompts, arguments, and tool output are never copied into the report.
I64 Field(U8 *json, U8 *key, U8 *out, I64 cap)
{
  I64 i, j, k, n = 0;
  U8 c;
  for (i = 0; json[i]; i++) {
    if (json[i] != '"') continue;
    j = i + 1;
    k = 0;
    while (json[j] && json[j] != '"' && k < 127) {
      if (json[j] == '\\' && json[j + 1]) j++;
      if (k < 127) keybuf[k++] = json[j++];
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

Bool JsonlName(U8 *name)
{
  I64 n = StrLen(name);
  return n >= 6 && !StrCmp(name + n - 6, ".jsonl");
}

U0 ScanDir(U8 *dir, I64 depth)
{
  U8 names[32768], path[1024];
  I64 count, at, n, item;
  if (depth > 12) return;
  count = DirRead(dir, names, 32768);
  if (count < 0) { "cannot read directory: %s\n", dir; return; }
  at = 0;
  for (item = 0; item < count; item++) {
    U8 *name = names + at;
    n = StrLen(name);
    StrCpy(path, dir);
    if (StrLen(path) + n + 2 < 1024) {
      StrCpy(path + StrLen(path), "/");
      StrCpy(path + StrLen(path), name);
      if (IsDir(path)) ScanDir(path, depth + 1);
      else if (JsonlName(name)) "%s  %d bytes\n", path, FileSize(path);
    }
    at += n + 1;
  }
}

U0 SearchFile(U8 *path, U8 *needle)
{
  I64 size, i, start, lineNo = 0;
  U8 *data = FileRead(path, &size);
  if (!data) return;
  start = 0;
  for (i = 0; i <= size; i++) {
    if (data[i] != '\n' && data[i] != 0) continue;
    if (i == size && start == size) break;
    data[i] = 0;
    lineNo++;
    if (Has(data + start, needle)) {
      "%s:%d\n", path, lineNo;
      searchHits++;
    }
    start = i + 1;
  }
  Free(data);
}

U0 SearchDir(U8 *dir, U8 *needle, I64 depth)
{
  U8 names[32768], path[1024];
  I64 count, at = 0, n, item;
  if (depth > 12) return;
  count = DirRead(dir, names, 32768);
  if (count < 0) return;
  for (item = 0; item < count; item++) {
    U8 *name = names + at;
    n = StrLen(name);
    StrCpy(path, dir);
    if (StrLen(path) + n + 2 < 1024) {
      StrCpy(path + StrLen(path), "/");
      StrCpy(path + StrLen(path), name);
      if (IsDir(path)) SearchDir(path, needle, depth + 1);
      else if (JsonlName(name)) SearchFile(path, needle);
    }
    at += n + 1;
  }
}

U0 Main()
{
  I64 size, i, start, n, gotTool, gotName, gotFile, gotPath, gotStatus, gotError, gotType, timeline = FALSE;
  U8 *data, *path, *arg;
  U8 tool[96], name[96], file[96], file2[96], status[96], error[96], eventType[96];
  CCount *e;
  if (ArgC < 2) {
    "AgentTrace - local coding-agent session explorer\n\nUsage:\n  agenttrace scan <directory>       list JSONL sessions recursively\n  agenttrace search <directory> <text> find matching session lines\n  agenttrace summary <session.jsonl> summarize activity\n  agenttrace timeline <session.jsonl> show safe event timeline\n";
    SysExit(2);
  }
  arg = ArgV(1);
  if (!StrCmp(arg, "scan")) {
    if (ArgC < 3) { "usage: agenttrace scan <directory>\n"; SysExit(2); }
    ScanDir(ArgV(2), 0);
    return;
  }
  if (!StrCmp(arg, "search")) {
    if (ArgC < 4) { "usage: agenttrace search <directory> <text>\n"; SysExit(2); }
    SearchDir(ArgV(2), ArgV(3), 0);
    "matches: %d (content not displayed)\n", searchHits;
    return;
  }
  if (!StrCmp(arg, "timeline")) timeline = TRUE;
  if (!StrCmp(arg, "timeline") || !StrCmp(arg, "summary")) {
    if (ArgC < 3) { "usage: agenttrace summary|timeline <session.jsonl>\n"; SysExit(2); }
    path = ArgV(2);
  } else path = arg;
  data = FileRead(path, &size);
  if (!data) { "AgentTrace: cannot read %s\n", path; SysExit(1); }
  start = 0;
  for (i = 0; i <= size; i++) {
    if (data[i] != '\n' && data[i] != 0) continue;
    if (i == size && start == size) break;
    data[i] = 0;
    n = i - start;
    lines++;
    if (n > 0) {
      gotTool = Field(data + start, "tool_name", tool, 96);
      if (!gotTool) gotTool = Field(data + start, "tool", tool, 96);
      gotName = Field(data + start, "name", name, 96);
      gotFile = Field(data + start, "file_path", file, 96);
      if (!gotFile) gotFile = Field(data + start, "file", file, 96);
      gotPath = Field(data + start, "path", file2, 96);
      gotStatus = Field(data + start, "status", status, 96);
      gotError = Field(data + start, "error", error, 96);
      gotType = Field(data + start, "type", eventType, 96);
      if (!gotTool && !gotName && (Has(data + start, "\"command\"") || Has(data + start, "\"cmd\""))) {
        StrCpy(tool, "command_execution");
        gotTool = 1;
      }
      if (gotTool || gotName || gotFile || gotPath || gotStatus || gotError || gotType) {
        events++;
        if (savedEvents < 512) {
          CEvent *ev = &eventLog[savedEvents++];
          ev->lineNo = lines;
          if (gotTool) StrCpy(ev->tool, tool);
          else if (gotName) StrCpy(ev->tool, name);
          else if (gotType) StrCpy(ev->tool, eventType);
          if (gotFile) StrCpy(ev->file, file);
          else if (gotPath) StrCpy(ev->file, file2);
          if (gotStatus) StrCpy(ev->status, status);
          else if (gotError) StrCpy(ev->status, "error");
        }
        if (gotTool || gotName) {
          toolCalls++;
          if (gotTool) Bump(toolBuckets, tool); else Bump(toolBuckets, name);
        }
        if (gotFile || gotPath) {
          fileEvents++;
          if (gotFile) Bump(fileBuckets, file); else Bump(fileBuckets, file2);
        }
        if (Has(data + start, "\"command\"") || Has(data + start, "\"cmd\"")) commandEvents++;
        if ((gotStatus && (!StrCmp(status, "error") || !StrCmp(status, "failed"))) || gotError ||
            (gotType && !StrCmp(eventType, "turn.failed")) || Has(data + start, "\"is_error\":true"))
          failures++;
      } else malformed++;
    }
    start = i + 1;
  }
  if (timeline) {
    "AgentTrace timeline: %s\n", path;
    "line    tool / event                 file                         status\n";
    for (i = 0; i < savedEvents; i++) {
      CEvent *ev = &eventLog[i];
      "%-5d   %-28s %-28s %s\n", ev->lineNo, ev->tool, ev->file, ev->status;
    }
    if (events > savedEvents) "... first %d events shown; %d total\n", savedEvents, events;
    "Sensitive payload text is omitted.\n";
    Free(data);
    return;
  }
  "AgentTrace report: %s\n", path;
  "JSONL lines: %d  recognized events: %d  unrecognized lines: %d\n", lines, events, malformed;
  "Tool calls: %d  file events: %d  command events: %d  failures: %d\n", toolCalls, fileEvents, commandEvents, failures;
  "\nTools (most frequent first):\n";
  for (i = 0; i < 10; i++) {
    CCount *best = 0;
    I64 b;
    for (b = 0; b < 256; b++)
      for (e = toolBuckets[b]; e; e = e->next)
        if (e->count > 0 && (!best || e->count > best->count ||
            e->count == best->count && StrCmp(e->name, best->name) < 0)) best = e;
    if (!best) break;
    "  %5d  %s\n", best->count, best->name;
    best->count = -best->count;
  }
  "\nFiles referenced (most frequent first):\n";
  for (i = 0; i < 10; i++) {
    CCount *best = 0;
    I64 b;
    for (b = 0; b < 256; b++)
      for (e = fileBuckets[b]; e; e = e->next)
        if (e->count > 0 && (!best || e->count > best->count ||
            e->count == best->count && StrCmp(e->name, best->name) < 0)) best = e;
    if (!best) break;
    "  %5d  %s\n", best->count, best->name;
    best->count = -best->count;
  }
  "\nPrivacy: prompts, command text, and tool output are not included in this report.\n";
  Free(data);
}

Main;
