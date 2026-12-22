//! The protocol's messages: one line in, at most one line out. Both of its eras are spoken, since an agent does not say
//! beforehand which one it knows: 2026-07-28, where every request carries its version, and the older ones, which begin
//! with an `initialize` handshake.

use serde_json::{json, Map, Value};

/// The version whose requests carry it themselves.
pub const MODERN: &str = "2026-07-28";
/// The versions chosen with `initialize`, the newest first.
pub const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];

const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";
/// The tools change only with the program.
const LIST_KEPT_MS: u64 = 3_600_000;

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_VERSION: i64 = -32022;

/// What a tool answers: its text, or what went wrong, for the agent to read.
pub type ToolAnswer = Result<String, String>;

pub trait Tools {
    /// For the agent, about all of them.
    fn instructions(&self) -> &'static str;
    /// The tools as `tools/list` gives them.
    fn list(&self) -> Value;
    /// None: there is no such tool.
    fn call(&self, name: &str, arguments: &Map<String, Value>) -> impl Future<Output = Option<ToolAnswer>>;
}

pub struct Server<T> {
    tools: T,
    /// `initialize` was answered: requests without a version are of that era.
    legacy: bool,
}

/// A protocol error: its code, message and data.
struct Refused(i64, String, Option<Value>);

fn refused(code: i64, message: impl Into<String>) -> Refused {
    Refused(code, message.into(), None)
}

fn server_info() -> Value {
    json!({ "name": "postaci", "title": postaci_core::app_info::NAME, "version": postaci_core::app_info::VERSION })
}

impl<T: Tools> Server<T> {
    pub fn new(tools: T) -> Server<T> {
        Server { tools, legacy: false }
    }

    /// The answer to a line, itself one line; None for what is not answered (a notification).
    pub async fn handle(&mut self, line: &str) -> Option<String> {
        let (id, answer) = match serde_json::from_str::<Value>(line) {
            Err(_) => (Value::Null, Err(refused(PARSE_ERROR, "Not JSON"))),
            Ok(message) => {
                // A message without an id is a notification; nothing here is asked of the agent, so neither an answer.
                let answers = message.get("result").is_some() || message.get("error").is_some();
                if answers || (message.get("id").is_none() && message.get("method").is_some()) {
                    return None;
                }
                let id = message.get("id").filter(|id| id.is_string() || id.is_number()).cloned();
                match id {
                    Some(id) => (id, self.answer(&message).await),
                    None => (Value::Null, Err(refused(INVALID_REQUEST, "Not a request"))),
                }
            }
        };
        let message = match answer {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(Refused(code, message, data)) => {
                let mut error = json!({ "code": code, "message": message });
                if let Some(data) = data {
                    error["data"] = data;
                }
                json!({ "jsonrpc": "2.0", "id": id, "error": error })
            }
        };
        Some(message.to_string())
    }

    async fn answer(&mut self, message: &Value) -> Result<Value, Refused> {
        let method = message.get("method").and_then(Value::as_str).filter(|_| message["jsonrpc"] == "2.0");
        let Some(method) = method else { return Err(refused(INVALID_REQUEST, "Not a request")) };
        let none = Map::new();
        let params = match message.get("params") {
            None => &none,
            Some(Value::Object(params)) => params,
            Some(_) => return Err(refused(INVALID_PARAMS, "params must be an object")),
        };
        let meta = params.get("_meta").and_then(Value::as_object);
        if method == "initialize" {
            return Ok(self.initialize(params));
        }
        if meta.is_some_and(|m| m.contains_key(VERSION_KEY)) {
            check_version(meta.unwrap_or(&none))?;
            let mut result = self.modern(method, params).await?;
            result["resultType"] = json!("complete");
            result["_meta"] = json!({ SERVER_KEY: server_info() });
            return Ok(result);
        }
        match method {
            "ping" => Ok(json!({})),
            "tools/list" if self.legacy => Ok(json!({ "tools": self.tools.list() })),
            "tools/call" if self.legacy => self.call(params).await,
            "tools/list" | "tools/call" | "server/discover" => Err(refused(INVALID_PARAMS, format!("_meta must have {VERSION_KEY}"))),
            _ => Err(unknown(method)),
        }
    }

    fn initialize(&mut self, params: &Map<String, Value>) -> Value {
        self.legacy = true;
        let asked = params.get("protocolVersion").and_then(Value::as_str);
        let version = LEGACY.into_iter().find(|v| Some(*v) == asked).unwrap_or(LEGACY[0]);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": {} },
            "serverInfo": server_info(),
            "instructions": self.tools.instructions(),
        })
    }

    async fn modern(&self, method: &str, params: &Map<String, Value>) -> Result<Value, Refused> {
        match method {
            "server/discover" => Ok(json!({
                "supportedVersions": [MODERN],
                "capabilities": { "tools": {} },
                "instructions": self.tools.instructions(),
                "ttlMs": LIST_KEPT_MS,
                "cacheScope": "private",
            })),
            "tools/list" => Ok(json!({ "tools": self.tools.list(), "ttlMs": LIST_KEPT_MS, "cacheScope": "private" })),
            "tools/call" => self.call(params).await,
            _ => Err(unknown(method)),
        }
    }

    async fn call(&self, params: &Map<String, Value>) -> Result<Value, Refused> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err(refused(INVALID_PARAMS, "name must be a tool's name"));
        };
        let none = Map::new();
        let arguments = match params.get("arguments") {
            None => &none,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => return Err(refused(INVALID_PARAMS, "arguments must be an object")),
        };
        let Some(answer) = self.tools.call(name, arguments).await else {
            return Err(refused(INVALID_PARAMS, format!("Unknown tool: {name}")));
        };
        let is_error = answer.is_err();
        let text = answer.unwrap_or_else(|e| e);
        Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
    }
}

fn unknown(method: &str) -> Refused {
    refused(METHOD_NOT_FOUND, format!("Method not found: {method}"))
}

/// A request that carries its version: one we speak, with the agent's capabilities beside it.
fn check_version(meta: &Map<String, Value>) -> Result<(), Refused> {
    let Some(version) = meta.get(VERSION_KEY).and_then(Value::as_str) else {
        return Err(refused(INVALID_PARAMS, format!("{VERSION_KEY} must be a string")));
    };
    if version != MODERN {
        let data = json!({ "supported": [MODERN], "requested": version });
        return Err(Refused(UNSUPPORTED_VERSION, "Unsupported protocol version".into(), Some(data)));
    }
    if !meta.get(CAPABILITIES_KEY).is_some_and(Value::is_object) {
        return Err(refused(INVALID_PARAMS, format!("_meta must have {CAPABILITIES_KEY}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;

    impl Tools for Echo {
        fn instructions(&self) -> &'static str {
            "Echoes."
        }
        fn list(&self) -> Value {
            json!([{ "name": "echo", "inputSchema": { "type": "object" } }])
        }
        async fn call(&self, name: &str, arguments: &Map<String, Value>) -> Option<ToolAnswer> {
            match name {
                "echo" => Some(Ok(arguments.get("text").and_then(Value::as_str).unwrap_or_default().to_owned())),
                "fail" => Some(Err("It failed.".into())),
                _ => None,
            }
        }
    }

    async fn ask(server: &mut Server<Echo>, message: Value) -> Value {
        let line = server.handle(&message.to_string()).await.expect("a request is answered");
        assert!(!line.contains('\n'));
        serde_json::from_str(&line).unwrap()
    }

    fn modern(id: u64, method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({ VERSION_KEY: MODERN, CAPABILITIES_KEY: {} });
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    }

    #[tokio::test]
    async fn an_agent_of_the_current_version_needs_no_handshake() {
        let mut server = Server::new(Echo);
        let found = ask(&mut server, modern(1, "server/discover", json!({}))).await;
        let result = &found["result"];
        assert_eq!((&found["jsonrpc"], &found["id"]), (&json!("2.0"), &json!(1)));
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["supportedVersions"], json!([MODERN]));
        assert_eq!(result["capabilities"], json!({ "tools": {} }));
        assert_eq!(result["instructions"], "Echoes.");
        assert!(result["ttlMs"].is_u64() && result["cacheScope"] == "private");
        assert_eq!(result["_meta"][SERVER_KEY]["name"], "postaci");
        assert_eq!(result["_meta"][SERVER_KEY]["version"], env!("CARGO_PKG_VERSION"));

        let listed = ask(&mut server, modern(2, "tools/list", json!({}))).await;
        let result = &listed["result"];
        assert_eq!((&result["resultType"], &result["cacheScope"]), (&json!("complete"), &json!("private")));
        assert!(result["ttlMs"].is_u64());
        assert_eq!(result["tools"][0]["name"], "echo");

        let called = ask(&mut server, modern(3, "tools/call", json!({ "name": "echo", "arguments": { "text": "a\nb" } }))).await;
        let result = &called["result"];
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["content"], json!([{ "type": "text", "text": "a\nb" }]));
        assert_eq!(result["isError"], false);
        assert_eq!(ask(&mut server, modern(4, "ping", json!({}))).await["error"]["code"], METHOD_NOT_FOUND);
    }

    #[tokio::test]
    async fn an_older_agent_shakes_hands_first() {
        let mut server = Server::new(Echo);
        let hello = |version: &str| json!({ "jsonrpc": "2.0", "id": "a", "method": "initialize",
            "params": { "protocolVersion": version, "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } });
        let answer = ask(&mut server, hello("2025-06-18")).await;
        assert_eq!(answer["id"], "a");
        assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(answer["result"]["serverInfo"]["name"], "postaci");
        assert_eq!(answer["result"]["capabilities"], json!({ "tools": {} }));
        assert!(answer["result"].get("resultType").is_none(), "a field of the newer version");
        assert_eq!(ask(&mut server, hello("2024-11-05")).await["result"]["protocolVersion"], LEGACY[0]);

        assert_eq!(server.handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).await, None);
        let request = |method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params });
        assert_eq!(ask(&mut server, request("ping", json!({}))).await["result"], json!({}));
        let listed = ask(&mut server, json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/list" })).await;
        assert_eq!(listed["result"], json!({ "tools": Echo.list() }));
        let called = ask(&mut server, request("tools/call", json!({ "name": "fail" }))).await;
        assert_eq!(called["result"], json!({ "content": [{ "type": "text", "text": "It failed." }], "isError": true }));
    }

    #[tokio::test]
    async fn a_request_without_a_known_version_is_told_so() {
        let mut server = Server::new(Echo);
        let mut other = modern(1, "tools/list", json!({}));
        other["params"]["_meta"][VERSION_KEY] = json!("2030-01-01");
        let error = &ask(&mut server, other).await["error"];
        assert_eq!(error["code"], UNSUPPORTED_VERSION);
        assert_eq!(error["message"], "Unsupported protocol version");
        assert_eq!(error["data"], json!({ "supported": [MODERN], "requested": "2030-01-01" }));

        let mut bare = modern(2, "tools/list", json!({}));
        bare["params"]["_meta"].as_object_mut().unwrap().remove(CAPABILITIES_KEY);
        assert_eq!(ask(&mut server, bare).await["error"]["code"], INVALID_PARAMS);
        let none = json!({ "jsonrpc": "2.0", "id": 3, "method": "server/discover" });
        assert_eq!(ask(&mut server, none).await["error"]["code"], INVALID_PARAMS);
        let early = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list", "params": {} });
        assert_eq!(ask(&mut server, early).await["error"]["code"], INVALID_PARAMS, "neither a version nor a handshake");
    }

    #[tokio::test]
    async fn what_is_not_a_request_is_refused_and_a_notification_is_not_answered() {
        let mut server = Server::new(Echo);
        for (line, code) in [
            ("{not json", PARSE_ERROR),
            ("[]", INVALID_REQUEST),
            ("7", INVALID_REQUEST),
            (r#"{"id":1,"method":"ping"}"#, INVALID_REQUEST),
            (r#"{"jsonrpc":"2.0","id":1}"#, INVALID_REQUEST),
            (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, INVALID_REQUEST),
            (r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#, INVALID_REQUEST),
            (r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[1]}"#, INVALID_PARAMS),
        ] {
            let answer: Value = serde_json::from_str(&server.handle(line).await.expect(line)).unwrap();
            assert_eq!(answer["error"]["code"], code, "{line}");
        }
        assert_eq!(server.handle(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#).await, None);
        assert_eq!(server.handle(r#"{"jsonrpc":"2.0","id":9,"result":{}}"#).await, None, "an answer to nothing we asked");
        assert_eq!(ask(&mut server, modern(1, "resources/list", json!({}))).await["error"]["code"], METHOD_NOT_FOUND);
        for params in [json!({ "name": "none" }), json!({}), json!({ "name": "echo", "arguments": [] })] {
            assert_eq!(ask(&mut server, modern(2, "tools/call", params)).await["error"]["code"], INVALID_PARAMS);
        }
    }
}
