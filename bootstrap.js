import init from "./vac-sim.js";
const bytes = Uint8Array.from(atob("__WASM_BASE64__"), c => c.charCodeAt(0));
await init({ module_or_path: bytes });
