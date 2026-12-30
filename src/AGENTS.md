# src

Next App Router UI (`app/` pages, `components/`) plus the proxy handlers under `server/proxy`. Rendering is fully dynamic.

## Invariants

- **CSP dynamic.** Every page response carries a fresh per-request CSP nonce minted in the proxy (`proxy.ts`'s matcher skips static assets and prefetches). A build-time static shell cannot hold it, so `cacheComponents` stays OFF in `next.config.js` and these routes stay fully dynamic (no cache flag at all: nothing uses the `use cache` directive).

## Hazards

- **Proxy short-circuit.** A proxy handler short-circuits by THROWING a `NextResponse`, caught in `createProxy` and returned as-is. A returned response is ignored, never short-circuited: only the headers a handler sets on the shared response it was given are merged into the reply. Every handler starts, whatever another throws.
