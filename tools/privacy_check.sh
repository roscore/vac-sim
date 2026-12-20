#!/usr/bin/env bash
# Check working-tree bytes, including untracked sources, before publishing.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
if command -v python3 >/dev/null && python3 -V >/dev/null 2>&1; then
  interpreter=python3
else
  interpreter=python
fi
"$interpreter" - <<'PY'
from pathlib import Path
import os, re, subprocess, sys

rules = {
    "local path": r"""(?<![a-z0-9!])(?:[a-z]:[\\/]|file:/{2}|\\\\[a-z0-9._-]+\\|/(?:home|Users|root|mnt|media|Volumes|private|tmp|var|opt|srv|workspace|data|etc|usr)/)""",
    "private key": r"-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY-----",
    "access token": r"(?:gh[pousr]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{20,}|sk-(?:proj-)?[a-z0-9_-]{16,}|(?:AKIA|ASIA)[A-Z0-9]{16}|AIza[A-Za-z0-9_-]{30,}|xox[baprs]-[A-Za-z0-9-]{10,}|Bearer\s+[A-Za-z0-9._-]{10,})",
    "credential": r"""(?<!id-)(?:password|passwd|api[_-]?key|access[_-]?key|token|secret|client[_-]?secret|private[_-]?key)["']?\s*[:=]\s*["']?[^\s"'{}$]{4,}|://[^/\s:]+:[^/\s@]+@""",
    "home data": r"""(?:real|actual|my|personal)[ _-]?(?:home|house|apartment|floor[ _-]?plan|address)|(?:street|home|full)[ _-]?address|(?:latitude|longitude|gps|address)["']?\s*[:=]|실제\s*(?:집|거주지|주소|평면도)|우리\s*집|집\s*주소|[가-힣]+(?:특별시|광역시|시|군|구)\s+[가-힣]+(?:구|동|로|길|읍|면)\s|[가-힣]+(?:대로|로|길)\s+\d+|\d{2,4}동\s*\d{2,4}호|\b\d+\s+[\w ]+\s+(?:street|st|road|rd|avenue|ave|lane|drive)\b""",
    "contact data": r"\b01[016789][- ]?\d{3,4}[- ]?\d{4}\b|[\w.+-]+@[\w.-]+\.[A-Za-z]{2,}",
}
patterns = [(label, re.compile(expr, re.I)) for label, expr in rules.items()]
paths = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"])
failures = 0
count = 0
for raw in set(paths.split(b"\0")) - {b""}:
    p = Path(os.fsdecode(raw))
    if re.fullmatch(r"CLAUDE\.md|TASK.*\.md|\.env(?:\..*)?|id_rsa|id_ed25519|.*\.(?:pem|p12|pfx|key)", p.name, re.I):
        print(f"Forbidden filename: {p!s}", file=sys.stderr)
        failures += 1
        continue
    if p.is_symlink():
        print(f"Review symlink: {p!s}", file=sys.stderr)
        failures += 1
        continue
    if not p.exists():
        continue
    data = p.read_bytes()
    if data.startswith((b"GIF87a", b"GIF89a")) and p.suffix.lower() == ".gif":
        continue
    text = data.decode("utf-8", errors="replace")
    count += 1
    for label, pattern in patterns:
        match = pattern.search(text)
        if match or pattern.search(p.as_posix()):
            line = text.count("\n", 0, match.start()) + 1 if match else 0
            print(f"{p!s}:{line}: possible {label}", file=sys.stderr)
            failures += 1
if failures:
    sys.exit(1)
print(f"Privacy check passed ({count} tracked or untracked source files).")
PY
