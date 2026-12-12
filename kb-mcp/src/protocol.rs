//! JSON-RPC framing and the parts of the MCP protocol that need no knowledge base.
//!
//! Shared by the server ([`crate::serve_connection`]) and the program `ragoxide-mcp`,
//! so that both answer `initialize`, `server/discover`, `tools/list` and
//! `resources/templates/list` byte for byte alike (F-J15, J22).

use serde_json::{Map, Value, json};

use crate::catalog;

/// Name of the server in `initialize` and `server/discover` (F-J2).
pub const SERVER_NAME: &str = "ragoxide";

/// Version of the server, the version of this crate (F-J2).
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The stateless protocol version with per-request metadata (ADR 0214).
pub const MODERN_VERSION: &str = "2026-07-28";

/// The protocol version with the `initialize` handshake (ADR 0214).
pub const LEGACY_VERSION: &str = "2025-11-25";

/// All protocol versions the server speaks, newest first.
pub const SUPPORTED_VERSIONS: [&str; 2] = [MODERN_VERSION, LEGACY_VERSION];

/// Longest accepted line in bytes, without its line end (F-J12). A longer line is
/// answered with a parse error and discarded without being held in memory.
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

const META_PROTOCOL_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

/// JSON-RPC and MCP error codes used by the package (F-J10).
pub(crate) mod code {
    /// The line is not JSON.
    pub const PARSE_ERROR: i64 = -32700;
    /// The message is no valid request (a batch, a duplicate id, a wrong shape).
    pub const INVALID_REQUEST: i64 = -32600;
    /// Unknown method.
    pub const METHOD_NOT_FOUND: i64 = -32601;
    /// Invalid parameters on protocol level, unknown tool, resource not found (modern).
    pub const INVALID_PARAMS: i64 = -32602;
    /// A component failed while answering a request outside the tools.
    pub const INTERNAL_ERROR: i64 = -32603;
    /// `busy` and `unavailable` outside the tools (implementation-defined range).
    pub const SERVER_ERROR: i64 = -32000;
    /// Resource not found in protocol version 2025-11-25.
    pub const RESOURCE_NOT_FOUND_LEGACY: i64 = -32002;
    /// The request names a protocol version the server does not speak.
    pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
}

/// Which protocol version a request follows; decides the shape of its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Era {
    /// 2025-11-25: results without `resultType` and caching hints.
    Legacy,
    /// 2026-07-28: every result with `resultType`, cacheable ones with `ttlMs` and
    /// `cacheScope`, and the server named in `_meta`.
    Modern,
}

/// A JSON-RPC error that becomes an error response.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

/// One line received from the peer, classified.
#[derive(Debug)]
pub(crate) enum Incoming {
    /// A request with a valid id.
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    /// A notification.
    Notification { method: String, params: Value },
    /// A response of the peer; the server sends no requests, so it is ignored.
    Response,
    /// No valid request; answered with this error and the id, if one was readable.
    Invalid { id: Value, error: RpcError },
}

/// Classifies one line (without `\n`, possibly ending in `\r`). `None` for a line that
/// holds only white space, which is skipped.
pub(crate) fn classify(line: &[u8]) -> Option<Incoming> {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.iter().all(u8::is_ascii_whitespace) {
        return None;
    }
    let invalid = |id: Value, message: &str| Incoming::Invalid {
        id,
        error: RpcError::new(code::INVALID_REQUEST, message),
    };
    let value: Value = match serde_json::from_slice(line) {
        Ok(value) => value,
        Err(_) => {
            return Some(Incoming::Invalid {
                id: Value::Null,
                error: RpcError::new(code::PARSE_ERROR, "Parse error"),
            });
        }
    };
    let Value::Object(object) = value else {
        let message = if value.is_array() {
            "Invalid Request: batches are not supported"
        } else {
            "Invalid Request: the message is not an object"
        };
        return Some(invalid(Value::Null, message));
    };
    let id = object.get("id").cloned();
    let valid_id = id.as_ref().filter(|id| is_valid_id(id)).cloned();
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(invalid(
            valid_id.unwrap_or(Value::Null),
            "Invalid Request: jsonrpc must be \"2.0\"",
        ));
    }
    let params = object.get("params").cloned().unwrap_or(Value::Null);
    match (object.get("method"), id) {
        (Some(Value::String(method)), None) => Some(Incoming::Notification {
            method: method.clone(),
            params,
        }),
        (Some(Value::String(method)), Some(_)) => match valid_id {
            Some(id) => Some(Incoming::Request {
                id,
                method: method.clone(),
                params,
            }),
            None => Some(invalid(
                Value::Null,
                "Invalid Request: the id must be a string or an integer",
            )),
        },
        (Some(_), id) => Some(invalid(
            id.filter(is_valid_id).unwrap_or(Value::Null),
            "Invalid Request: the method must be a string",
        )),
        (None, _) if object.contains_key("result") || object.contains_key("error") => {
            Some(Incoming::Response)
        }
        (None, id) => Some(invalid(
            id.filter(is_valid_id).unwrap_or(Value::Null),
            "Invalid Request: the method is missing",
        )),
    }
}

/// MCP request ids are strings or integers.
fn is_valid_id(id: &Value) -> bool {
    match id {
        Value::String(_) => true,
        Value::Number(n) => n.is_i64() || n.is_u64(),
        _ => false,
    }
}

/// The key under which a request id is tracked: its JSON text, so that `1` and `"1"`
/// differ.
pub(crate) fn id_key(id: &Value) -> String {
    id.to_string()
}

/// A response line with `result`.
pub(crate) fn response_line(id: &Value, result: Value) -> String {
    // Built by hand: `json!` would copy the whole result once more.
    let mut body = Map::new();
    body.insert("jsonrpc".into(), json!("2.0"));
    body.insert("id".into(), id.clone());
    body.insert("result".into(), result);
    Value::Object(body).to_string()
}

/// An error response line.
pub(crate) fn error_line(id: &Value, error: &RpcError) -> String {
    let mut body = Map::new();
    body.insert("code".into(), json!(error.code));
    body.insert("message".into(), json!(error.message));
    if let Some(data) = &error.data {
        body.insert("data".into(), data.clone());
    }
    json!({"jsonrpc": "2.0", "id": id, "error": body}).to_string()
}

/// A progress notification line (F-J9).
pub(crate) fn progress_line(token: &Value, progress: u64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/progress",
        "params": {"progressToken": token, "progress": progress, "message": message}
    })
    .to_string()
}

/// The params of a request as an object; absent params count as empty.
pub(crate) fn params_object(params: &Value) -> Result<Map<String, Value>, RpcError> {
    match params {
        Value::Null => Ok(Map::new()),
        Value::Object(map) => Ok(map.clone()),
        _ => Err(RpcError::new(
            code::INVALID_PARAMS,
            "Invalid params: params must be an object",
        )),
    }
}

/// The era of a request from `_meta.io.modelcontextprotocol/protocolVersion`.
///
/// A request without it follows 2025-11-25, also before `initialize` (lenient towards
/// clients that skip the handshake). A version the server does not speak is the
/// error of 2026-07-28 (`-32022`) with the supported versions.
pub(crate) fn request_era(params: &Value) -> Result<Era, RpcError> {
    let version = params
        .get("_meta")
        .and_then(|meta| meta.get(META_PROTOCOL_VERSION));
    match version {
        None => Ok(Era::Legacy),
        Some(Value::String(v)) if v == MODERN_VERSION => Ok(Era::Modern),
        Some(Value::String(v)) if v == LEGACY_VERSION => Ok(Era::Legacy),
        Some(requested) => Err(RpcError::new(
            code::UNSUPPORTED_PROTOCOL_VERSION,
            "Unsupported protocol version",
        )
        .with_data(json!({"supported": SUPPORTED_VERSIONS, "requested": requested}))),
    }
}

/// Adds what 2026-07-28 requires to a result: `resultType`, for cacheable results
/// `ttlMs` 0 and `cacheScope` `private` (the library changes at any time and belongs to
/// one user), and the server in `_meta`.
pub(crate) fn finish(era: Era, cacheable: bool, mut result: Map<String, Value>) -> Value {
    if era == Era::Modern {
        result.insert("resultType".into(), json!("complete"));
        if cacheable {
            result.insert("ttlMs".into(), json!(0));
            result.insert("cacheScope".into(), json!("private"));
        }
        let meta = result
            .entry("_meta")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(meta) = meta {
            meta.insert(META_SERVER_INFO.into(), server_info());
        }
    }
    Value::Object(result)
}

/// Name and version of the server.
pub(crate) fn server_info() -> Value {
    json!({"name": SERVER_NAME, "version": SERVER_VERSION})
}

/// Capabilities: tools and resources, nothing else (F-J2, ADR 0210).
pub(crate) fn capabilities() -> Value {
    json!({"tools": {}, "resources": {}})
}

/// Short guidance for the model of the client.
const INSTRUCTIONS: &str = "Read-only access to the user's local document library. \
    Everything the tools and resources return are excerpts from the user's own documents.";

/// What a request needs after the parts without knowledge base are handled.
#[derive(Debug)]
pub(crate) enum Local {
    /// Answered here (result or error line), or nothing to answer.
    Answered(String),
    /// `tools/call`, `resources/list` or `resources/read`, which need the knowledge base,
    /// with the era of the request and its params as an object.
    NeedsKnowledgeBase(Era, Map<String, Value>),
}

/// Answers every request that needs no knowledge base: `initialize`, `ping`,
/// `server/discover`, `tools/list`, `resources/templates/list`, and unknown methods
/// (including `prompts/list`, `logging/setLevel`, `resources/subscribe` and
/// `completion/complete`) with `-32601`.
pub(crate) fn answer_locally(id: &Value, method: &str, params: &Value) -> Local {
    let error = |e: RpcError| Local::Answered(error_line(id, &e));
    match method {
        "initialize" => {
            let params = match params_object(params) {
                Ok(p) => p,
                Err(e) => return error(e),
            };
            match params.get("protocolVersion").and_then(Value::as_str) {
                Some(requested) => Local::Answered(response_line(id, initialize_result(requested))),
                None => error(RpcError::new(
                    code::INVALID_PARAMS,
                    "Invalid params: protocolVersion is missing",
                )),
            }
        }
        "server/discover" => match request_era(params) {
            Ok(_) => Local::Answered(response_line(id, discover_result())),
            Err(e) => error(e),
        },
        "ping"
        | "tools/list"
        | "resources/templates/list"
        | "tools/call"
        | "resources/list"
        | "resources/read" => {
            let era = match request_era(params) {
                Ok(era) => era,
                Err(e) => return error(e),
            };
            let object = match params_object(params) {
                Ok(p) => p,
                Err(e) => return error(e),
            };
            match method {
                "ping" => Local::Answered(response_line(id, finish(era, false, Map::new()))),
                "tools/list" => {
                    Local::Answered(response_line(id, finish(era, true, catalog::tools_list())))
                }
                "resources/templates/list" => Local::Answered(response_line(
                    id,
                    finish(era, true, catalog::templates_list()),
                )),
                _ => Local::NeedsKnowledgeBase(era, object),
            }
        }
        _ => error(RpcError::new(code::METHOD_NOT_FOUND, "Method not found")),
    }
}

/// The result of `initialize`: the requested version if it has a handshake and is
/// spoken, otherwise 2025-11-25 (the client decides whether it can use it).
pub(crate) fn initialize_result(requested: &str) -> Value {
    let version = if requested == LEGACY_VERSION {
        requested
    } else {
        LEGACY_VERSION
    };
    json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    })
}

/// The result of `server/discover` (2026-07-28).
pub(crate) fn discover_result() -> Value {
    let mut result = Map::new();
    result.insert("supportedVersions".into(), json!(SUPPORTED_VERSIONS));
    result.insert("capabilities".into(), capabilities());
    result.insert("instructions".into(), json!(INSTRUCTIONS));
    finish(Era::Modern, true, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_lines() {
        assert!(classify(b"  \r").is_none());
        assert!(matches!(
            classify(b"{nope"),
            Some(Incoming::Invalid { error, .. }) if error.code == code::PARSE_ERROR
        ));
        assert!(matches!(
            classify(b"[]"),
            Some(Incoming::Invalid { error, .. }) if error.code == code::INVALID_REQUEST
        ));
        assert!(matches!(
            classify(br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#),
            Some(Incoming::Request { .. })
        ));
        assert!(matches!(
            classify(br#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#),
            Some(Incoming::Invalid { .. })
        ));
        assert!(matches!(
            classify(br#"{"jsonrpc":"2.0","id":1,"result":{}}"#),
            Some(Incoming::Response)
        ));
        assert!(matches!(
            classify(b"{\"jsonrpc\":\"2.0\",\"method\":\"x\"}\r"),
            Some(Incoming::Notification { .. })
        ));
    }

    #[test]
    fn eras() {
        assert_eq!(request_era(&Value::Null), Ok(Era::Legacy));
        let modern = json!({"_meta": {META_PROTOCOL_VERSION: MODERN_VERSION}});
        assert_eq!(request_era(&modern), Ok(Era::Modern));
        let unknown = json!({"_meta": {META_PROTOCOL_VERSION: "1900-01-01"}});
        assert_eq!(
            request_era(&unknown).map_err(|e| e.code),
            Err(code::UNSUPPORTED_PROTOCOL_VERSION)
        );
    }
}
