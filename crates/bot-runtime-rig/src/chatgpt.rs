//! ChatGPT by pasted redirect address: the sign-in at auth.openai.com whose record Rig's ChatGPT authenticator then keeps fresh,
//! and the Codex client version the backend gates models on, which Rig's ChatGPT dialect does not send. Ported from oh-my-pi
//! (`rules/auth/openai-codex.kdl`, `registry/oauth/openai-codex.ts`, `wire/codex.ts`).

mod request;
mod sign_in;

pub(crate) use request::CodexVersion;
pub(crate) use sign_in::{AUTHORIZE, exchange};
