"""Prepare a local WASM module that can start under connect-src 'none'."""
from base64 import b64encode
from os import environ
from pathlib import Path
import re

stage = Path(environ["TRUNK_STAGING_DIR"])
wasm = stage / "vac-sim_bg.wasm"
data = wasm.read_bytes()

# Rust includes source locations even in optimized panic messages. Replace
# build-specific directory prefixes with equal-length ASCII so WASM section
# lengths, data offsets and UTF-8 byte counts all stay intact.
roots = {Path.home(), Path.cwd(), Path.cwd().resolve()}
for key in ("CARGO_HOME", "RUSTUP_HOME", "HOME", "USERPROFILE"):
    if key in environ:
        roots.add(Path(environ[key]).resolve())
for root in sorted(roots, key=lambda path: len(str(path)), reverse=True):
    if root == Path(root.anchor):
        continue
    for prefix in (str(root).encode(), root.as_posix().encode()):
        data = data.replace(prefix, b"_" * len(prefix))
if re.search(rb"[a-zA-Z]:[\\/]|/(?:Users|home|root|mnt|tmp|Volumes)/", data):
    raise ValueError("Unexpected local source path in the WASM bundle")
wasm.write_bytes(data)

loader = stage / "bootstrap.js"
template = loader.read_text(encoding="utf-8")
if template.count("__WASM_BASE64__") != 1:
    raise ValueError("Expected a single WASM placeholder in bootstrap.js")
module = b64encode(data).decode("ascii")
loader.write_text(template.replace("__WASM_BASE64__", module), encoding="utf-8")
