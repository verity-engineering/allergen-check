use allergen_check::analysis::AllergenDb;
use std::io::Read;
use std::path::PathBuf;
use tiny_http::{Header, Method, Request, Response, Server};

const INDEX_HTML: &str = include_str!("index.html");
const MAX_BODY: u64 = 1024 * 1024;
const DEFAULT_PORT: u16 = 8765;

const USAGE: &str = "\
allergen-check: paste an ingredient list into a web page and get an allergen report

USAGE:
    allergen-check [OPTIONS]

OPTIONS:
    -p, --port <PORT>   Port to listen on (default 8765; 0 picks a free port)
    -d, --data <DIR>    Load terms.csv and primary.csv from DIR (default: a data
                        folder next to the program, else the built-in list)
        --no-browser    Don't open a browser window
    -h, --help          Show this help";

struct Options {
    port: u16,
    data: Option<PathBuf>,
    open_browser: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options { port: DEFAULT_PORT, data: None, open_browser: true };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-p" | "--port" => {
                let v = args.next().ok_or("--port needs a value")?;
                opts.port = v.parse().map_err(|_| format!("invalid port: {v}"))?;
            }
            "-d" | "--data" => {
                opts.data = Some(args.next().ok_or("--data needs a directory")?.into());
            }
            "--no-browser" => opts.open_browser = false,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}\n\n{USAGE}")),
        }
    }
    Ok(opts)
}

fn main() {
    let opts = parse_args().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });

    // Use --data if given; otherwise a `data` folder next to the program (as shipped in the
    // release packages, so the list can be edited without rebuilding); otherwise the built-in list.
    let data_dir = opts.data.clone().or_else(bundled_data_dir);
    let db = match &data_dir {
        Some(dir) => AllergenDb::from_dir(dir).unwrap_or_else(|e| {
            eprintln!("Could not load allergen data from {}: {e}", dir.display());
            std::process::exit(1);
        }),
        None => AllergenDb::builtin(),
    };

    // Listen on localhost only: the app is for the person running it.
    let server = Server::http(("127.0.0.1", opts.port)).unwrap_or_else(|e| {
        eprintln!("Could not listen on port {}: {e}. Try --port 0 to pick a free one.", opts.port);
        std::process::exit(1);
    });
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(opts.port);
    let url = format!("http://127.0.0.1:{port}/");

    let source = match &data_dir {
        Some(dir) => dir.display().to_string(),
        None => "built-in list".to_string(),
    };
    println!(
        "Allergen Check: {} terms across {} allergen groups ({source})",
        db.terms.len(),
        db.primaries.len()
    );
    println!("Open {url} in your browser. Press Ctrl+C to stop.");
    if opts.open_browser && open::that_detached(&url).is_err() {
        println!("(Couldn't open a browser automatically.)");
    }

    for request in server.incoming_requests() {
        handle(request, &db);
    }
}

/// The `data` folder beside the executable, if it holds both CSV files.
fn bundled_data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let dir = exe.parent()?.join("data");
    (dir.join("terms.csv").is_file() && dir.join("primary.csv").is_file()).then_some(dir)
}

fn handle(mut req: Request, db: &AllergenDb) {
    let path = req.url().split('?').next().unwrap_or("").to_string();
    let response = match (req.method(), path.as_str()) {
        (Method::Get, "/") => Response::from_string(INDEX_HTML)
            .with_header(header("Content-Type", "text/html; charset=utf-8")),
        (Method::Post, "/api/analyze") => {
            let mut body = String::new();
            match req.as_reader().take(MAX_BODY).read_to_string(&mut body) {
                Ok(_) => json(&db.analyze(&body)),
                Err(_) => Response::from_string("request body must be UTF-8 text").with_status_code(400),
            }
        }
        (Method::Get, "/api/allergens") => json(db),
        _ => Response::from_string("not found").with_status_code(404),
    };
    if let Err(e) = req.respond(response) {
        eprintln!("failed to send response: {e}");
    }
}

fn json<T: serde::Serialize>(value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).expect("report serializes");
    Response::from_data(body).with_header(header("Content-Type", "application/json"))
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("valid header")
}
