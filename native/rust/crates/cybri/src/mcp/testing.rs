//! What the tests of cybri's MCP server and the tests of cybrid's share: the
//! request of a tool call, as a client sends it. cybrid's tests take it
//! through cybri's feature `testing`, which only a dev-dependency turns on.

use cybrisvcs::wire::envelope::JSONRPC;
use serde_json::{Value, json};

use super::TOOLS_CALL;

/// The request `id` of a tool call of `name` with `arguments`, as a client
/// sends it.
pub fn tools_call(id: u64, name: &str, arguments: Value) -> Value {
  json!({
    "jsonrpc": JSONRPC,
    "id": id,
    "method": TOOLS_CALL,
    "params": { "name": name, "arguments": arguments }
  })
}
