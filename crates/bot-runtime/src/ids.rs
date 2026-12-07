macro_rules! id {
  ($(#[$meta:meta])* $name:ident) => {
    $(#[$meta])*
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct $name(String);

    impl $name {
      /// The identifier as text.
      #[must_use]
      pub fn as_str(&self) -> &str {
        &self.0
      }

      /// The identifier's text.
      #[must_use]
      pub fn into_string(self) -> String {
        self.0
      }
    }

    impl From<String> for $name {
      fn from(id: String) -> Self {
        Self(id)
      }
    }
  };
}

id!(
  /// A bot's identifier.
  BotId
);
id!(
  /// A conversation's identifier; a bot's own conversation has the bot's id.
  ThreadId
);
