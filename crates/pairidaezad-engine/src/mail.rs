//! The email the application's operations send, through the transport its entrypoint configured.

use std::fmt::{Debug, Formatter, Result as FmtResult};

use email_kit::{
  message::{Address, Body, Mailbox, Message},
  transport::{SendOptions, SharedTransport},
};
use protocol::{InvitationLink, InvitationPreview};

use crate::{Error, Result};

/// Sends email through one transport, from one sender.
#[derive(Clone)]
pub struct Mail {
  transport: SharedTransport,
  from: Mailbox,
}

impl Debug for Mail {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("Mail").field("from", &self.from).finish_non_exhaustive()
  }
}

impl Mail {
  /// Sends through `transport`, every email from `from`.
  #[must_use]
  pub fn new(transport: SharedTransport, from: Mailbox) -> Self {
    Self { transport, from }
  }

  /// Reads an address an email is sent to.
  pub(crate) fn recipient(email: &str) -> Result<Mailbox> {
    email.parse().map_err(|source| Error::EmailRecipient {
      email: email.to_owned(),
      source,
    })
  }

  /// Emails an organization invitation's link to its invitee.
  pub(crate) async fn invitation(&self, to: Mailbox, preview: &InvitationPreview, link: &InvitationLink) -> Result<()> {
    let email = to.email().as_str().to_owned();
    let body = format!(
      "{inviter} invited you to join {organization} on Pairidaeza.\n\nAccept the invitation:\n{url}\n\nThe link works once and expires \
       in seven days.\n",
      inviter = preview.inviter_name,
      organization = preview.organization_name,
      url = link.url,
    );
    let message = Message::builder(Body::text(body))
      .from_mailbox(self.from.clone())
      .to([Address::Mailbox(to)])
      .subject(format!("{} invited you to {}", preview.inviter_name, preview.organization_name))
      .build_outbound()
      .map_err(Error::EmailMessage)?;
    self
      .transport
      .send(&message, &SendOptions::new())
      .await
      .map_err(|source| Error::EmailSend {
        email,
        source: Box::new(source),
      })?;
    Ok(())
  }
}
