# jlg.io

Personal web profile: Next 16 App Router on Bun, deployed to Vercel, with a Rust/Bevy wasm animated background and a strict per-request CSP. No backend and no `docs/`; the site IS the product.

Gate: `mise run check`. The e2e suite against a deployment: `bun run e2e:remote <deployment-url>`.

## Invariants

- **Format policy.** `printWidth` is deliberately absent (oxfmt default 100; the repo predates the base's former 80); `singleQuote` comes from the `@jlg/oxfmt` base via `defineConfig`.

## Hazards

- **One runtime.** bun is the only JS runtime mise pins (node dropped 2026-10-31): the `next` and `vercel` invocations still carry `--bun`/`bunx --bun` so next never picks up a stray node, and `bun lint` runs `@jlg/oxlint`'s JS plugins in bun itself. Node-shebang bins (agent-browser, cspell) run under bun when no node is on PATH, vercel is a native binary, and nothing here may depend on the node a CI runner image carries.
- **Unmatched pattern.** `bun lint` (exit 1) and `bun fmt` (exit 2, "Expected at least one target file") both fail the commit when every staged file is ignored; `--no-error-on-unmatched-pattern` is load-bearing on both pre-commit steps in `hk.pkl`.
- **Wasm output.** `public/background` is wasm-bindgen output, gitignored: `deploy.yaml` regenerates it with `bun run background:build` before `vercel build`, or restores it from a cache keyed on the crate sources and build script, and local dev runs the same command once for the background to render. Never hand-edited or committed; ignored by both lint and fmt.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->

## Working here

- The `blog` worktree (branch `task/blog`) holds the only copy of the `/writing` work, uncommitted: `src/app/writing/`, `src/content/`, the MDX wiring, `sitemap.ts`, `server/origin.ts`. Never clean, reset or remove it.
- Monetization waits on owner actions: GitHub Sponsors or a tip link, an Amazon Associates tag; AdSense is rejected.
- A sandbox without network or loopback binds cannot run `next build`, and so not `check:coverage`: Turbopack's postcss loader binds a loopback port (EPERM). `NEXT_FONT_GOOGLE_MOCKED_RESPONSES` gets past the offline Google Fonts fetch but not the bind; there, run the other `check:*` tasks and leave coverage to CI. bun cannot write its default tempdir there either: prefix `BUN_TMPDIR=$TMPDIR BUN_INSTALL_CACHE_DIR=$TMPDIR/bun-cache`. ⁅unverified 2026-12-08 · observed 2026-10-13 under shift-test, not re-probed⁆
