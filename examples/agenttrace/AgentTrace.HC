// AgentTrace: summarize a JSONL coding-agent session without printing its payloads.
// Usage: hcc run AgentTrace.HC -- session.jsonl

class CCount
{
  CCount *next;
  I64 count;
  U8 name[96];
};

CCount *toolBuckets[256];
CCount *fileBuckets[256];
I64 events = 0, toolCalls = 0, failures = 0, fileEvents = 0, commandEvents = 0;
I64 malformed = 0, lines = 0;
U8 keybuf[128];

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

U0 Main()
{
  I64 size, i, start, n, gotTool, gotName, gotFile, gotPath, gotStatus, gotError;
  U8 *data, *path;
  U8 tool[96], name[96], file[96], file2[96], status[96], error[96];
  CCount *e;
  if (ArgC < 2) {
    "AgentTrace - local JSONL session summary\n\nUsage: hcc build AgentTrace.HC -o agenttrace && ./agenttrace session.jsonl\n";
    SysExit(2);
  }
  path = ArgV(ArgC - 1);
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
      if (gotTool || gotName || gotFile || gotPath || gotStatus || gotError) {
        events++;
        if (gotTool || gotName) {
          toolCalls++;
          if (gotTool) Bump(toolBuckets, tool); else Bump(toolBuckets, name);
        }
        if (gotFile || gotPath) {
          fileEvents++;
          if (gotFile) Bump(fileBuckets, file); else Bump(fileBuckets, file2);
        }
        if (Has(data + start, "\"command\"") || Has(data + start, "\"cmd\"")) commandEvents++;
        if ((gotStatus && (!StrCmp(status, "error") || !StrCmp(status, "failed"))) || gotError)
          failures++;
      } else malformed++;
    }
    start = i + 1;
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
