//! Prints `/resume` to `public/resume.pdf` off a production `next start`, with
//! `Session::pdf`'s defaults.

use harness::Session;
use harness::kit::goto;
use harness::server::{HOST, Server, repo_root};
use std::error::Error;

// Not coverage's 3200: these binaries may run back to back, and a stray server
// answering the wrong runner would print (or measure) the wrong build.
const PORT: u16 = 4311;
const SESSION: &str = "jlg-resume-pdf";

fn main() -> Result<(), Box<dyn Error>> {
    let server = Server::start("start", &[], PORT);

    let session = Session::ensure(SESSION)?;
    goto(&session, &format!("http://{HOST}:{PORT}/resume"));

    // The PDF embeds whatever glyphs are loaded at print time; an unresolved
    // webfont silently falls back in the output.
    if session.eval("document.fonts.ready.then(() => true)")? != true {
        return Err("fonts never settled".into());
    }

    let out = repo_root().join("public/resume.pdf");
    session.pdf(out.to_str().ok_or("non-utf-8 path")?)?;

    session.close()?;
    drop(server);

    println!("Wrote {}", out.display());
    Ok(())
}
