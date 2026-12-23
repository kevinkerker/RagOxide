//! `ragoxide-mcp`: connects an MCP client on stdio with the running RagOxide app over
//! its channel (F-J15, ADR 0206). A console program; it never starts the app and holds
//! no logic of the tools besides the built-in tool list, template and `unavailable`.

use std::process::ExitCode;

use kb_mcp::{BridgeOptions, run_bridge};

fn main() -> ExitCode {
    // stdout belongs to the protocol: a panic reports only its place, on stderr.
    std::panic::set_hook(Box::new(|info| {
        let place = info
            .location()
            .map(|location| {
                // Only the file name: the full path of a dependency names the user folder.
                let file = std::path::Path::new(location.file())
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!("{file}:{}", location.line())
            })
            .unwrap_or_default();
        eprintln!("ragoxide-mcp: internal error at {place}");
    }));
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ragoxide-mcp: cannot start: {:?}", error.kind());
            return ExitCode::FAILURE;
        }
    };
    // On unix the own user id is read over a socket of the runtime.
    let options = match runtime.block_on(async { BridgeOptions::for_current_user() }) {
        Ok(options) => options,
        Err(error) => {
            eprintln!(
                "ragoxide-mcp: cannot read the current user: {:?}",
                error.kind()
            );
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(run_bridge(
        tokio::io::stdin(),
        tokio::io::stdout(),
        &options,
    ));
    let code = match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!(
                "ragoxide-mcp: connection to the client failed: {:?}",
                error.kind()
            );
            1
        }
    };
    // The blocking reader of stdin must not delay the end of the process (F-J8).
    std::process::exit(code)
}
