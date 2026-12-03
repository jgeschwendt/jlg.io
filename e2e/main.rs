//! The e2e suite and the coverage run, one binary, with two targets.
//!
//! Local (the default) boots an instrumented Next server, drives a real browser
//! through the app with `agent-browser`, asserts what the app must do, and drops
//! raw Istanbul maps into `.nyc_output` for `scripts/coverage-report.ts` to
//! merge and gate. The route functions below are the readable statement of the
//! app's behavior — coverage is their byproduct, because a run that merely
//! *loads* each route would produce an identical-looking report while proving
//! nothing.
//!
//! Remote (`--base <url>`) points the same route functions at a deployment and
//! starts no server. A deployment is a plain production build: it carries no
//! `window.__coverage__` and its `/api/coverage` is closed, so the run writes
//! no coverage and reports only that every assertion held. That makes it the
//! post-deploy check the local run cannot be — the assertions run against the
//! artifact that is actually serving traffic, CDN, proxy and all.
//!
//! CI runs both. `ci.yaml`'s `harness` job takes the local path, gate and all,
//! on every run, and `coverage.yaml` repeats that chain on a push to main to
//! publish the report to Pages. The remote path is `ci.yaml`'s `preview` job,
//! which runs on a pull request only, against the preview deployment that same
//! run produced.

use harness::kit::{
    attribute, back_until, base_url, click_until, dump, fetch_probe, goto, harvest, mode, nonce_of,
    press_keys_until, server_coverage, strings, text, wait_hydrated,
};
use harness::server::{HOST, Server, get_head, header, repo_root};
use harness::{Session, cdp::Bypass};
use std::error::Error;
use std::fs;
use std::time::Instant;

const NAME: &str = "Joshua L Geschwendt";
// Not resume-pdf's 4311, and not a port anything else on the machine runs on:
// a stray server from another runner answering this one's requests would
// produce a report of the wrong build.
const PORT: u16 = 3200;
// Its own daemon: a remote run must never adopt — or tear down — the browser a
// local coverage run is holding its `window.__coverage__` in.
const REMOTE_SESSION: &str = "jlg-remote";
const SESSION: &str = "jlg-coverage";

#[expect(
    clippy::cognitive_complexity,
    reason = "the suite is one straight-line main by design: every assert and loop is a branch"
)]
#[expect(
    clippy::panic_in_result_fn,
    reason = "an assertion is an app failure and stops the run with its message; `?` carries environment failures (the browser, the server)"
)]
fn main() -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let remote = base_url();
    let local = remote.is_none();
    let kind = local.then(mode);
    let base = remote.unwrap_or_else(|| format!("http://{HOST}:{PORT}"));

    // Both paths: `goto` files a failed navigation's autopsy here, and there is
    // nowhere else for it to land. Only the local path fills it with coverage.
    let output = repo_root().join(".nyc_output");
    fs::create_dir_all(&output)?;

    let server = kind.map(|mode| {
        println!("[harness] {mode} server on {base}");
        let command = if mode == "prod" { "start" } else { "dev" };
        // COVERAGE arms the SWC instrumentation (dev) and opens `/api/coverage`;
        // HARNESS_SERVER_DEBUG arms the bunfig-preloaded debug hook that
        // surfaces async errors a streamed render swallows.
        Server::start(
            command,
            &[("COVERAGE", "1"), ("HARNESS_SERVER_DEBUG", "1")],
            PORT,
        )
    });

    let session = Session::ensure(if local { SESSION } else { REMOTE_SESSION })?;
    let bypass = Bypass::arm(&session.cdp_url()?)?;

    let mut written = Vec::new();

    // `/` — the statement, the three icon links, the metadata. The hydration-proof
    // interactions live in the home trips below, which run after the response-layer
    // probes have warmed `/resume`.
    {
        goto(&session, &format!("{base}/"));

        let title = session.title()?;
        if title != "Joshua L Geschwendt—Software Engineer" {
            dump(&session, "title mismatch on /");
            return Err(format!("unexpected title on /: {title:?}").into());
        }

        assert_eq!(text(&session, "h1"), NAME, "unexpected h1 on /");

        for (label, href) in [
            ("Email", "mailto:joshua@geschwendt.com"),
            ("GitHub", "https://github.com/jgeschwendt"),
            ("Resume", "/resume"),
        ] {
            let actual = attribute(&session, &format!("a[aria-label=\"{label}\"]"), "href");
            assert_eq!(actual, href, "wrong href on the {label} link");
        }

        let statement = text(&session, "main p");
        for phrase in [
            "AI harnesses",
            "West Michigan",
            "seasoned software engineer",
            "years of professional experience",
        ] {
            assert!(
                statement.contains(phrase),
                "statement is missing {phrase:?}: {statement:?}"
            );
        }

        // `statement` (statement.ts) marks two words, and main.tsx links them —
        // the years figure and "AI harnesses".
        let inline = strings(&session, "main p a");
        assert_eq!(inline.len(), 2, "expected two inline statement links");
        assert_eq!(
            inline.get(1).map(String::as_str),
            Some("AI harnesses"),
            "second inline link is not AI harnesses: {inline:?}"
        );

        // The monogram is the <svg> directly under `main`'s wrapper div; the icon
        // links' svgs sit deeper, inside the <ul>.
        assert!(
            !strings(&session, "main > div > svg > path").is_empty(),
            "no monogram <svg> path in main"
        );

        // `generateMetadata` joins the same `statement()` the body renders, per
        // request — a build-time snapshot would drift.
        let description = attribute(&session, "meta[name=\"description\"]", "content");
        assert_eq!(
            description, statement,
            "description metadata is not the statement"
        );
    }

    // Response-layer checks, fetched from the home page. They never touch
    // `window.__coverage__`, and they run BEFORE the click trips on purpose:
    // fetching `/resume` forces its first dev compile, closing the window where
    // Turbopack finishing that compile mid-navigation reloads the page out from
    // under the router (the settle() retry covers whatever this cannot).

    // `/robots.txt` is generated by `src/app/robots.ts`, a route with no client
    // bundle at all — read over fetch from an app page, which also exposes the
    // status and content type a navigation would swallow.
    {
        let probe = fetch_probe(&session, "/robots.txt", &[]);
        assert_eq!(probe.status, 200, "robots.txt status");
        assert!(
            probe.content_type.contains("text/plain"),
            "robots.txt content-type: {:?}",
            probe.content_type
        );
        for line in ["Allow: /$", "Disallow: /", "User-Agent: *"] {
            assert!(
                probe.body.contains(line),
                "robots.txt is missing {line:?}: {:?}",
                probe.body
            );
        }
    }

    // The per-request CSP minted in `src/server/proxy/content-security-policy.ts`.
    // Only the invariants are asserted — dev's script-src legitimately adds
    // `'unsafe-eval'` — and the nonce on the wire has to be the one Next stamped
    // onto the markup it rendered in the same response. That mismatch is exactly
    // what browser enforcement would have caught, and this run disables
    // enforcement (see `harness::cdp`), so the assertion is the replacement.
    for path in ["/", "/resume"] {
        let probe = fetch_probe(&session, path, &[]);
        assert_eq!(probe.status, 200, "{path} status");

        for directive in [
            "base-uri 'self'",
            "default-src 'none'",
            "form-action 'self'",
            "upgrade-insecure-requests",
        ] {
            assert!(
                probe.csp.contains(directive),
                "{path} CSP is missing {directive:?}: {:?}",
                probe.csp
            );
        }

        // frame-src is the one directive whose value depends on where the app is
        // running: the CSP module widens it to vercel.live on a preview so the
        // Vercel toolbar can frame itself, and locks it to 'none' everywhere else.
        // That allowance is deliberate, so the assertion is not that frame-src is
        // 'none' but that those two are the only values it ever takes — a third
        // frame origin, or a second frame-src, is a regression on both.
        let frames: Vec<&str> = probe
            .csp
            .split(';')
            .map(str::trim)
            .filter_map(|directive| directive.strip_prefix("frame-src "))
            .collect();
        let &[frame] = frames.as_slice() else {
            return Err(format!("{path}: expected exactly one frame-src: {:?}", probe.csp).into());
        };
        assert!(
            matches!(frame, "'none'" | "https://vercel.live"),
            "{path}: unexpected frame-src {frame:?}"
        );

        let nonce = nonce_of(&probe.csp, path);
        assert!(
            probe.body.contains(&format!("nonce=\"{nonce}\"")),
            "{path}: the CSP nonce is not on the rendered <script> tags"
        );

        // the server HTML shows its words: nothing inline-hidden, the fade left to
        // `.js [data-reveal]`, whose class the nonced head script sets
        assert!(
            !probe.body.contains("opacity:0") && !probe.body.contains("opacity: 0"),
            "{path}: the server HTML hides content inline"
        );
        if path == "/" {
            assert!(
                probe.body.contains("data-reveal")
                    && probe.body.contains(&format!(
                        "<script nonce=\"{nonce}\">document.documentElement.classList.add(`js`)"
                    )),
                "/: the reveal hook or the js-class head script is missing"
            );
        }

        // Minted per request, so two loads of the same route must not share one.
        let again = fetch_probe(&session, path, &[]);
        assert_ne!(
            nonce_of(&again.csp, path),
            nonce,
            "{path}: nonce repeated across requests"
        );
    }

    // The client-side trips `/` ⇄ `/resume` — the only part of the run that cannot
    // happen without hydration, which is what proves the client bundle actually
    // executed rather than merely downloaded. Two return legs here: history back
    // first — `Main` keeps `hasPlayed` at module scope, so the entrance must not
    // replay, and the next click proves the home tree is there — then the close
    // control; the third, Escape, is the `/resume` block's.
    {
        wait_hydrated(&session, "a[aria-label=\"Resume\"]");
        click_until(&session, &base, "a[aria-label=\"Resume\"]", "/", "/resume");
        back_until(&session, "/");
        click_until(&session, &base, "a[aria-label=\"Resume\"]", "/", "/resume");
        click_until(
            &session,
            &base,
            "a[aria-label=\"Close résumé\"]",
            "/resume",
            "/",
        );
    }
    written.push(harvest(&session, &output, "home"));

    // `/resume` reached by a hard navigation, which is a different render path
    // from the client-side one the trips above already exercised.
    {
        goto(&session, &format!("{base}/resume"));

        assert_eq!(
            session.title()?,
            "Joshua L Geschwendt—Résumé",
            "unexpected title on /resume"
        );
        assert_eq!(text(&session, "h1"), NAME, "unexpected h1 on /resume");

        let headings = strings(&session, "h2");
        for section in ["Contact", "Education", "Experience"] {
            assert!(
                headings.iter().any(|heading| heading == section),
                "no <h2> {section:?} on /resume: {headings:?}"
            );
        }

        // experience[0], the oldest entry, is first in the DOM — `flex-col-reverse`
        // only shows it last.
        let entries = strings(&session, "h3");
        assert!(
            entries
                .first()
                .is_some_and(|heading| heading.starts_with("Springthrough")),
            "Springthrough is not the first <h3> on /resume: {entries:?}"
        );

        // One <h3> per role in the experience <ol>, each with its own "Stack:"
        // line — counting all three shapes asserts every rendered role is whole,
        // not how many roles `resume.ts` holds.
        let roles = strings(&session, "ol > li").len();
        assert!(roles > 1, "expected more than one role, found {roles}");
        assert_eq!(entries.len(), roles, "one <h3> per role");
        let stacks = session.eval(
            "Array.from(document.querySelectorAll('main *')).filter((el) => \
         el.children.length === 0 && el.textContent.trim() === 'Stack:').length",
        )?;
        assert_eq!(stacks, roles, "one Stack: line per role");
        assert_eq!(
            strings(&session, "footer a[href^=\"mailto:\"]").len(),
            1,
            "no mailto link in the résumé footer"
        );

        // Reachable by JS only: `Close` registers a document-level keydown listener
        // in an effect and calls `router.push`, so a bundle that never hydrated
        // swallows this key press. Enter goes first through the same listener —
        // a key it must ignore.
        press_keys_until(&session, &base, &["Enter", "Escape"], "/resume", "/");
    }
    written.push(harvest(&session, &output, "resume"));

    // The 404 path, which renders Next's own not-found page rather than anything
    // in `src/app`. The status comes from a fetch, the rendered body from a real
    // navigation — the fetch alone would not exercise the client render.
    {
        let probe = fetch_probe(&session, "/no-such-page", &[]);
        assert_eq!(probe.status, 404, "unknown path status");

        goto(&session, &format!("{base}/no-such-page"));

        let body = text(&session, "body");
        assert!(
            body.contains("could not be found"),
            "unexpected 404 body: {body:?}"
        );
    }

    // `createProxy`'s failure paths, through `src/server/proxy/coverage-fault.ts`.
    // The local server is a `COVERAGE=1` build, which carries the fault handler: a
    // thrown `NextResponse` comes back untouched, anything else thrown becomes a
    // 500. A deployment is built without the flag, so there the header must be
    // inert — the proof the handler never ships.
    for (fault, status, body) in [
        ("response", 418, "short-circuit"),
        ("error", 500, "Internal Server Error"),
    ] {
        let probe = fetch_probe(&session, "/", &[("x-coverage-fault", fault)]);
        if local {
            assert_eq!(probe.status, status, "{fault} fault status");
            assert_eq!(probe.body, body, "{fault} fault body");
        } else {
            assert_eq!(
                probe.status, 200,
                "fault header must be inert when deployed"
            );
        }
    }

    // `src/proxy.ts`'s matcher skips prefetches — `next/link`'s RSC prefetch and a
    // browser's `Purpose: prefetch` document fetch — so neither carries a CSP,
    // and the page renders without a nonce. A regression either way (CSP on
    // prefetches, or skipped proxy on plain requests) fails here or in the CSP
    // block above.
    for pair in [("next-router-prefetch", "1"), ("purpose", "prefetch")] {
        let probe = fetch_probe(&session, "/", &[pair]);
        assert_eq!(probe.status, 200, "{pair:?} prefetch status");
        assert!(
            probe.csp.is_empty(),
            "{pair:?} prefetch carried a CSP: {:?}",
            probe.csp
        );
    }
    written.push(harvest(&session, &output, "not-found"));
    if local {
        written.push(server_coverage(&session, &output));
    }

    // Explicit, before the guards run: closing the session tears the daemon
    // down, and the bypass socket has nothing left to hold open once it does.
    drop(bypass);
    session.close()?;
    drop(server);

    // After the main server is gone, so the two never contend: `dev` mode has
    // no build to start a second server over.
    //
    // A second `next start` over the same build, configured like a Vercel preview:
    // `VERCEL_ENV=preview`, and COVERAGE off — so `src/proxy.ts` leaves the fault
    // handler out and `/api/coverage` is closed, exactly as deployed. Its counters
    // land through `COVERAGE_FLUSH`, which arms the two bunfig coverage preloads —
    // the shared counter record and the exit flush — and nothing else COVERAGE
    // would. No browser: three response heads say everything asserted here.
    if kind == Some("prod") {
        let port = PORT + 1;
        let _server = Server::start(
            "start",
            &[
                ("COVERAGE", "0"),
                ("COVERAGE_FLUSH", "1"),
                ("VERCEL_ENV", "preview"),
            ],
            port,
        );

        let (status, head) =
            get_head(port, "/", &[]).ok_or("no response to GET / on the preview server")?;
        assert_eq!(status, 200, "preview-shaped / status");
        let csp = header(&head, "content-security-policy").ok_or("preview-shaped / has no CSP")?;
        // The preview allowances the Vercel toolbar needs, one per directive the
        // CSP module widens.
        for directive in [
            "connect-src 'self' https://vercel.live wss://ws-us3.pusher.com",
            "font-src 'self' https://assets.vercel.com https://vercel.live",
            "frame-src https://vercel.live",
            "img-src 'self' https://vercel.com https://vercel.live blob: data:",
            "style-src 'self' https://vercel.live 'unsafe-inline'",
        ] {
            assert!(
                csp.contains(directive),
                "preview CSP is missing {directive:?}: {csp:?}"
            );
        }
        let script = csp
            .split(';')
            .map(str::trim)
            .find_map(|directive| directive.strip_prefix("script-src "))
            .ok_or_else(|| format!("preview CSP has no script-src: {csp:?}"))?;
        assert!(
            script.ends_with(" https://vercel.live") && !csp.contains("'strict-dynamic'"),
            "preview script-src must allow vercel.live instead of 'strict-dynamic': {csp:?}"
        );

        let (faulted, _) = get_head(port, "/", &[("x-coverage-fault", "error")])
            .ok_or("no response to GET / faulted")?;
        assert_eq!(faulted, 200, "fault header must be inert without COVERAGE");

        let (closed, _) =
            get_head(port, "/api/coverage", &[]).ok_or("no response to GET /api/coverage")?;
        assert_eq!(closed, 404, "/api/coverage must be closed without COVERAGE");
    }

    if local {
        println!(
            "\n[harness] {} map(s) harvested to {}",
            written.len(),
            output.display()
        );
        for entry in &written {
            println!("  {}: {} source file(s)", entry.0, entry.1);
        }
    } else {
        println!("\n[harness] remote target {base}: assertions only, no coverage");
    }
    println!("[harness] {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}
