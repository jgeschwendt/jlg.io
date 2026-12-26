# Hazards

| claim | node | anchor |
| --- | --- | --- |
| ONE RUNTIME — mise pins bun alone (node dropped 2026-10-31): repo-owned invocations still carry --bun/bunx --bun so next never picks up a stray node, and bun lint runs @jlg/oxlint's JS plugins in bun itself; node-shebang bins (agent-browser, cspell) run under bun when no node is on PATH, vercel is a native binary, and the node a CI runner image carries is nothing here may depend on | / | ※ config-runtime |
| UNMATCHED-PATTERN FOOTGUN — bun lint (exit 1) and bun fmt (exit 2, 'Expected at least one target file') both fail the commit when every staged file is ignored; --no-error-on-unmatched-pattern is load-bearing on both pre-commit steps in hk.pkl | / | ※ hk-unmatched |
| WASM OUTPUT — public/background is wasm-bindgen output, gitignored: deploy.yaml regenerates it with `bun run background:build` before `vercel build`, or restores it from a cache keyed on the crate sources and build script, and local dev runs the same command once for the background to render — never hand-edited or committed, ignored by both lint and fmt | / | ※ wasm-output |
| PROXY SHORT-CIRCUIT — a proxy handler aborts the chain by THROWING a NextResponse (caught in createProxy and returned as-is); a normally-returned response is merged into the shared response, not short-circuited | src | ※ proxy-short-circuit |
