//! Contracts shared by the bearer-token API and browser gateway.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use validator::Validate;

/// The authenticated user's identity and OIDC profile.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, Validate)]
#[serde(rename_all = "camelCase")]
pub struct User {
  /// Provider subject, qualified by issuer.
  #[validate(length(min = 1))]
  pub id: String,
  /// Display name from the provider.
  pub name: String,
  /// Email address from the provider.
  pub email: String,
  /// Whether the provider verified the email address.
  pub email_verified: bool,
  /// Provider profile picture URL.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub picture: Option<String>,
  /// Provider preferred username.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub username: Option<String>,
  /// Provider given name.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub given_name: Option<String>,
  /// Provider family name.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub family_name: Option<String>,
  /// Provider locale.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub locale: Option<String>,
}

/// A versioned fixture-backed application document.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct Document {
  /// Revision used for optimistic concurrency.
  pub revision: u64,
  /// Application namespace fields.
  pub state: Map<String, Value>,
}

/// Authenticated identity alongside mocked application state.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct Bootstrap {
  /// Real authenticated profile, never a fixture identity.
  pub user: User,
  /// Fixture-backed documents keyed by namespace.
  pub documents: BTreeMap<String, Document>,
}

/// A document update conditional on its current revision.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocumentPatch {
  /// Revision the caller read.
  pub revision: u64,
  /// Fields to replace in this namespace.
  pub changes: Map<String, Value>,
}

/// A persisted bot owned by the authenticated issuer and subject.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StoredBot {
  /// Server-generated identifier.
  pub id: String,
  /// Fixture workspace containing the bot.
  pub space_id: String,
  /// Optional parent relationship.
  pub parent_bot_id: Option<String>,
  /// Optimistic concurrency revision.
  pub revision: u64,
  /// Creation timestamp.
  pub created_at: String,
  /// Last update timestamp.
  pub updated_at: String,
  /// User-editable bot configuration.
  #[serde(flatten)]
  pub definition: bot_runtime::BotDefinition,
}

/// Create a bot in an existing fixture space.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateBot {
  /// Fixture space identifier.
  pub space_id: String,
  /// Optional same-space parent.
  #[serde(default)]
  pub parent_bot_id: Option<String>,
  /// User-editable bot configuration.
  pub definition: bot_runtime::BotDefinition,
}

/// Replace a bot configuration at its expected revision.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveBot {
  /// Revision previously read.
  pub revision: u64,
  /// User-editable bot configuration.
  pub definition: bot_runtime::BotDefinition,
}

/// Describes the shared bearer-token API using OpenAPI 3.1 and generated JSON Schema.
pub fn openapi() -> Value {
  let bearer = serde_json::json!([{"bearerAuth": []}]);
  let user = schema::<User>();
  let document = schema::<Document>();
  let bootstrap = schema::<Bootstrap>();
  let patch = schema::<DocumentPatch>();
  serde_json::json!({
    "openapi": "3.1.0",
    "info": {"title": "Pairidaeza API", "version": env!("CARGO_PKG_VERSION")},
    "components": {
      "securitySchemes": {"bearerAuth": {"type": "http", "scheme": "bearer", "bearerFormat": "JWT"}},
      "schemas": {"User": user, "Document": document, "Bootstrap": bootstrap, "DocumentPatch": patch, "StoredBot": schema::<StoredBot>(), "CreateBot": schema::<CreateBot>(), "SaveBot": schema::<SaveBot>()}
    },
    "paths": {
      "/healthz": {"get": {"responses": {"200": {"description": "Ready"}}}},
      "/api/bots": {
        "get": {"security": bearer, "responses": {
          "200": {"description": "Owned bots", "content": {"application/json": {"schema": {"type": "array", "items": {"$ref": "#/components/schemas/StoredBot"}}}}},
          "401": {"description": "Missing or invalid bearer token"}, "500": {"description": "Persistence error"}
        }},
        "post": {"security": bearer, "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/CreateBot"}}}}, "responses": {
          "201": {"description": "Created bot", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/StoredBot"}}}},
          "400": {"description": "Invalid definition, space or parent"}, "401": {"description": "Missing or invalid bearer token"}, "500": {"description": "Persistence error"}
        }}
      },
      "/api/bots/{id}": {
        "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
        "get": {"security": bearer, "responses": {
          "200": {"description": "Owned bot", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/StoredBot"}}}},
          "401": {"description": "Missing or invalid bearer token"}, "404": {"description": "Bot not found"}, "500": {"description": "Persistence error"}
        }},
        "put": {"security": bearer, "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/SaveBot"}}}}, "responses": {
          "200": {"description": "Updated bot", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/StoredBot"}}}},
          "400": {"description": "Invalid definition"}, "401": {"description": "Missing or invalid bearer token"}, "404": {"description": "Bot not found"},
          "409": {"description": "Current bot after revision conflict", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/StoredBot"}}}}, "500": {"description": "Persistence error"}
        }}
      },
      "/api/user": {"get": {"security": bearer, "responses": {
        "200": {"description": "Authenticated provider profile", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/User"}}}},
        "401": {"description": "Missing or invalid bearer token"}, "502": {"description": "Provider request failed"}
      }}},
      "/api/data/bootstrap": {"get": {"security": bearer, "responses": {
        "200": {"description": "Real user with mocked application documents", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Bootstrap"}}}},
        "401": {"description": "Missing or invalid bearer token"}, "502": {"description": "Provider request failed"}
      }}},
      "/api/data/documents/{namespace}": {"patch": {
        "security": bearer,
        "parameters": [{"name": "namespace", "in": "path", "required": true, "schema": {"type": "string"}}],
        "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/DocumentPatch"}}}},
        "responses": {
          "200": {"description": "Updated document", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Document"}}}},
          "400": {"description": "Unknown or read-only document field"},
          "401": {"description": "Missing or invalid bearer token"},
          "404": {"description": "Unknown namespace"},
          "409": {"description": "Revision conflict", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Document"}}}}
        }
      }}
    }
  })
}

fn schema<T: JsonSchema>() -> Value {
  let mut settings = schemars::generate::SchemaSettings::draft2020_12();
  settings.inline_subschemas = true;
  settings.into_generator().into_root_schema_for::<T>().to_value()
}
