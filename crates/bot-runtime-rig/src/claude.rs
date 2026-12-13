//! Claude Pro and Max through Rig's Anthropic client: the sign-in a person completes on claude.ai and pastes back, its refresh, and
//! the HTTP client that rewrites Rig's Messages requests into what a subscription token is accepted with. Ported from oh-my-pi
//! (`packages/ai/src/providers/anthropic*.ts`, `claude-code-fingerprint.ts`, `rules/auth/anthropic.kdl`).

mod reply;
mod request;
mod sign_in;
mod version;

pub(crate) use request::Claude;
pub(crate) use sign_in::{AUTHORIZE, exchange, refresh};
