use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A tool call a model made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
  /// The call's identifier, as the provider gave it.
  pub id: String,
  /// The tool called.
  pub name: String,
  /// Its arguments.
  pub arguments: Value,
}

/// A tool call of a bot's message and, once there is one, what the tool answered. Kept beside the message, never shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolExchange {
  /// The call.
  pub call: ToolCall,
  /// What the tool answered.
  pub result: Option<String>,
}

/// A tool a host offers its bots: the model calls it by name, with arguments its schema describes, and reads what it answers.
pub trait Tool: Send + Sync {
  /// The name the model calls it by.
  fn name(&self) -> &str;

  /// What it is for, as the model reads it.
  fn description(&self) -> &str;

  /// The JSON schema of its arguments.
  fn parameters(&self) -> Value;

  /// Calls it with `arguments`. Answers what it says, as text, or why it refused, which the model reads.
  fn call(&self, arguments: Value) -> impl Future<Output = Result<String, ToolRefusal>> + Send;
}

/// Why a tool refused a call, in words the model reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRefusal {
  /// What the model reads.
  pub reason: String,
}
