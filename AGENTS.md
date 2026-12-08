# jlg.io

```stele
kind: system
purpose: Personal web profile — Next 16 App Router on Bun, deployed to Vercel, with a Rust/Bevy wasm animated background and a strict per-request CSP. No backend; the site IS the product.
commands:
  background:build: bun run background:build
  build: bun run build
  check: mise run check
  dev: bun run dev
  e2e:remote: bun run e2e:remote <deployment-url>
  fmt:check: bun fmt --check
  lint: bun lint
  typecheck: bun check
invariants:
  - claim: FORMAT POLICY — printWidth is deliberately absent (oxfmt default 100; the repo predates the base's former 80); singleQuote comes from the @jlg/oxfmt base via defineConfig
    anchor: ※ format-policy
hazards:
  - claim: 'ONE RUNTIME — mise pins bun alone (node dropped 2026-10-31): repo-owned invocations still carry --bun/bunx --bun so next, oxlint and @jlg/oxlint''s JS plugins never pick up a stray node; node-shebang bins (agent-browser, cspell) run under bun itself when no node is on PATH, vercel 65.9 is a native binary, and the node a CI runner image carries is nothing here may depend on'
    anchor: ※ config-runtime
  - claim: UNMATCHED-PATTERN FOOTGUN — oxlint (exit 1, 'No files found to lint') and bun fmt (exit 2, 'Expected at least one target file') both fail the commit when every staged file is ignored; --no-error-on-unmatched-pattern is load-bearing on both pre-commit steps in hk.pkl
    anchor: ※ hk-unmatched
  - claim: 'WASM OUTPUT — public/background is wasm-bindgen output, gitignored: deploy.yaml regenerates it with `bun run background:build` before `vercel build`, or restores it from a cache keyed on the crate sources and build script, and local dev runs the same command once for the background to render — never hand-edited or committed, ignored by both lint and fmt'
    anchor: ※ wasm-output
```

<!-- @stele -->

## Hazards (4 active)

- ⚠ `/`: ONE RUNTIME — mise pins bun alone (node dropped 2026-10-31): repo-owned invocations still carry --bun/bunx --bun so next, oxlint and @jlg/oxlint's JS plugins never pick up a stray node; node-shebang bins (agent-browser, cspell) run under bun itself when no node is on PATH, vercel 65.9 is a native binary, and the node a CI runner image carries is nothing here may depend on (→ ※ config-runtime)
- ⚠ `/`: UNMATCHED-PATTERN FOOTGUN — oxlint (exit 1, 'No files found to lint') and bun fmt (exit 2, 'Expected at least one target file') both fail the commit when every staged file is ignored; --no-error-on-unmatched-pattern is load-bearing on both pre-commit steps in hk.pkl (→ ※ hk-unmatched)
- ⚠ `src`: PROXY SHORT-CIRCUIT — a proxy handler aborts the chain by THROWING a NextResponse (caught in createProxy and returned as-is); a normally-returned response is merged into the shared response, not short-circuited (→ ※ proxy-short-circuit)
- ⚠ `/`: WASM OUTPUT — public/background is wasm-bindgen output, gitignored: deploy.yaml regenerates it with `bun run background:build` before `vercel build`, or restores it from a cache keyed on the crate sources and build script, and local dev runs the same command once for the background to render — never hand-edited or committed, ignored by both lint and fmt (→ ※ wasm-output)

## Map

| node | kind      | purpose                                                                                                                                           | unfold                                         |
| ---- | --------- | ------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------- |
| docs | container | index.html — the design page: the plan (ol#next), in order; Pages serves it at the root, the coverage report under /coverage/.                    | `stele unfold docs` · or read `docs/AGENTS.md` |
| src  | container | Next App Router UI (app/ pages, components/) plus the proxy handler chain under server/proxy. Rendering is fully dynamic — see the CSP invariant. | `stele unfold src` · or read `src/AGENTS.md`   |

## Indexes

All invariants: `.stele/index/invariants.md` · all hazards: `.stele/index/hazards.md`

## Engine

`stele` CLI available → `stele root | unfold <id> | invariants --touching <path> | hazards | nodes --kind <k>`. MCP: `stele serve`.
No engine → everything above is complete; nested AGENTS.md files carry the detail (nearest file wins).
<!-- @end -->

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->

## Working here

- The `blog` worktree (branch `task/blog`) holds the only copy of the `/writing` work, uncommitted: `src/app/writing/`, `src/content/`, the MDX wiring, `sitemap.ts`, `server/origin.ts`. Never clean, reset or remove it.
- A sandbox without network or loopback binds cannot run `next build`, and so not `check:coverage`: Turbopack's postcss loader binds a loopback port (EPERM). `NEXT_FONT_GOOGLE_MOCKED_RESPONSES` gets past the offline Google Fonts fetch but not the bind; there, run the other `check:*` tasks and leave coverage to CI. bun cannot write its default tempdir there either: prefix `BUN_TMPDIR=$TMPDIR BUN_INSTALL_CACHE_DIR=$TMPDIR/bun-cache`. ⁅unverified 2026-12-08 · observed 2026-10-13 under shift-test, not re-probed⁆
