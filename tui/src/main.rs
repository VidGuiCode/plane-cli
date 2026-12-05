mod actions;
mod app;
mod backend;
mod preferences;
mod rich_text;
mod theme;
mod ticket_ui;
mod ui;
mod work_items_ui;
mod workflow;
mod workflow_ui;
mod zoom;

use app::App;
use backend::{Backend, Request, Response};
use crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind},
    execute,
};
use std::{
    env,
    error::Error,
    io::{self, IsTerminal},
    sync::mpsc::{self, Sender},
    thread,
    time::Duration,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some("--cli".as_ref()) {
        return Err("Launch with plane dashboard.".into());
    }
    let node = args.next().ok_or("Missing Node.js executable.")?;
    let cli = args.next().ok_or("Missing Plane CLI path.")?;
    let options = args.collect::<Vec<_>>();
    let read_only = options.iter().any(|arg| arg == "--read-only");
    let demo = options.iter().any(|arg| arg == "--demo");
    let theme = options
        .iter()
        .position(|arg| arg == "--theme")
        .map(|index| {
            options
                .get(index + 1)
                .and_then(|arg| arg.to_str())
                .and_then(theme::Theme::parse)
                .ok_or_else(|| {
                    format!(
                        "Choose a theme from {}.",
                        theme::Theme::names().collect::<Vec<_>>().join(", ")
                    )
                })
        })
        .transpose()?;
    let board = options
        .iter()
        .position(|arg| arg == "--layout")
        .map_or(demo, |index| {
            options.get(index + 1).is_some_and(|arg| arg == "board")
        });
    let no_resolver_cache = options.iter().any(|arg| arg == "--no-resolver-cache");

    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("The dashboard requires an interactive terminal.".into());
    }
    let backend = Backend::new(node, cli.into(), no_resolver_cache);
    backend::remove_stale_temporary_files();
    ratatui::try_init()?;
    install_panic_hook();
    let result = (|| {
        let mut terminal = ratatui::Terminal::new(zoom::ZoomBackend::new())?;
        // Best effort: some consoles do not support bracketed paste.
        let _ = execute!(io::stdout(), EnableBracketedPaste);
        run(
            &mut terminal,
            &backend,
            App::new(read_only, demo, board, theme),
        )
    })();
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    backend::remove_temporary_files();
    result?;
    Ok(())
}

/// Wraps the ratatui panic hook. On the main thread it also turns off bracketed paste and
/// removes temporary configuration copies. A worker thread panic must not restore the
/// terminal while the main loop still draws: `start` reports it as a failed request instead.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if thread::current().name() != Some("main") {
            return;
        }
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        backend::remove_temporary_files();
        previous(info);
    }));
}

fn run(
    terminal: &mut ratatui::Terminal<zoom::ZoomBackend>,
    backend: &Backend,
    mut app: App,
) -> io::Result<()> {
    let (send, receive) = mpsc::channel();
    start(&mut app, backend, &send, Request::Context);

    let mut redraw = true;
    let mut last_timer = None;
    while !app.quit {
        if let Ok(response) = receive.try_recv() {
            if let Some(request) = app.complete(response) {
                start(&mut app, backend, &send, request);
            }
            redraw = true;
        }
        let timer = app.timer_status();
        if redraw || timer != last_timer {
            let (scaled, repaint) = terminal.backend_mut().update_zoom(app.zoom)?;
            app.scaled_text = scaled;
            if repaint {
                terminal.clear()?;
            }
            terminal.draw(|frame| ui::draw(frame, &mut app))?;
            redraw = false;
            last_timer = timer;
        }

        if event::poll(Duration::from_millis(80))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    if let Some(request) = app.key(key) {
                        start(&mut app, backend, &send, request);
                    }
                    redraw = true;
                }
                Event::Paste(input) => {
                    app.paste(&input);
                    redraw = true;
                }
                Event::Resize(..) => redraw = true,
                _ => {}
            }
        }
    }
    Ok(())
}

fn start(
    app: &mut App,
    backend: &Backend,
    send: &Sender<Result<Response, String>>,
    request: Request,
) {
    app.notice.clear();
    app.busy = Some(match request {
        Request::Context => "Loading workspace…",
        Request::Projects(_) | Request::ProjectsForView(..) => "Loading projects…",
        Request::Issues { .. } => "Loading issues…",
        Request::Workspaces => "Loading workspaces…",
        Request::Accounts => "Loading accounts…",
        Request::UseAccount(_) => "Switching account…",
        Request::Action(_, _, _) => "Running action…",
        Request::Detail(..) | Request::EditorIssue(..) => "Loading issue…",
        Request::States(_) => "Loading workflow states…",
        Request::Change(..) => "Applying and checking state…",
        Request::OpenLink(_) => "Opening link…",
        Request::Search(..) => "Searching workspace…",
        Request::CurrentCycle(..) => "Loading current cycle…",
        Request::Choices(..) => "Loading choices…",
        Request::PreviewDescription(..) | Request::PreviewAction(..) => "Preparing preview…",
        Request::EditBatch(_, false) | Request::ImportBatch(..) => "Validating batch…",
        Request::EditBatch(_, true) => "Applying batch…",
    });
    let backend = backend.clone();
    let send = send.clone();
    thread::spawn(move || {
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| backend.run(request)))
                .unwrap_or_else(|payload| {
                    let detail = payload
                        .downcast_ref::<&str>()
                        .map(|text| (*text).to_owned())
                        .or_else(|| payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "unknown error".into());
                    Err(format!("Internal error in the dashboard: {detail}"))
                });
        let _ = send.send(result);
    });
}
