//! A translatable message: a catalog key plus named arguments, with no text.
//!
//! Code outside the shell (the core, its errors) returns `Message` values and
//! never formats text itself; the shell turns them into text with
//! [`super::Translator::format`] in the active language.

use std::fmt;

use warehouse_delivery_proof::notice::{Notice, NoticeArg};

/// One named argument of a [`Message`], passed to the Fluent pattern as `{ $name }`.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Text(String),
    /// Numbers select Fluent plural variants (`{ $count -> [one] … *[other] … }`).
    Number(f64),
}

impl From<String> for Arg {
    fn from(value: String) -> Self {
        Arg::Text(value)
    }
}

impl From<&str> for Arg {
    fn from(value: &str) -> Self {
        Arg::Text(value.to_owned())
    }
}

macro_rules! number_arg {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg {
            fn from(value: $t) -> Self {
                Arg::Number(value as f64)
            }
        }
    )*};
}
number_arg!(u8, u16, u32, u64, usize, i32, i64, f64);

/// A catalog key with its arguments, e.g.
/// `Message::new("error-preferences-save").arg("detail", err.to_string())`.
///
/// Every key used this way must exist in every catalog under `locales/`; a test
/// scans the sources for `Message::new("…")` and `.t("…")` and checks them.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    key: &'static str,
    args: Vec<(&'static str, Arg)>,
}

impl Message {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, name: &'static str, value: impl Into<Arg>) -> Self {
        self.args.push((name, value.into()));
        self
    }

    pub fn key(&self) -> &'static str {
        self.key
    }

    pub fn args(&self) -> &[(&'static str, Arg)] {
        &self.args
    }
}

/// Untranslated form for logs (which stay English per the spec) and debugging:
/// `error-preferences-save(detail="disk full")`.
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key)?;
        if self.args.is_empty() {
            return Ok(());
        }
        f.write_str("(")?;
        for (i, (name, value)) in self.args.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            match value {
                Arg::Text(text) => write!(f, "{name}={text:?}")?,
                Arg::Number(number) => write!(f, "{name}={number}")?,
            }
        }
        f.write_str(")")
    }
}

/// The core's [`Notice`] (key plus text or count arguments) as a [`Message`],
/// so counts reach Fluent as numbers and select plural forms.
impl From<&Notice> for Message {
    fn from(notice: &Notice) -> Self {
        notice.args.iter().fold(
            Message::new(notice.key),
            |message, (name, value)| match value {
                NoticeArg::Text(text) => message.arg(name, text.as_str()),
                NoticeArg::Count(count) => message.arg(name, *count),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_a_notice_keeping_counts_as_numbers() {
        let notice = Notice::new("k").arg("path", "/x").count("photos", 2);
        let message = Message::from(&notice);
        assert_eq!(message.key(), "k");
        assert_eq!(
            message.args(),
            &[
                ("path", Arg::Text("/x".into())),
                ("photos", Arg::Number(2.0))
            ]
        );
    }

    #[test]
    fn builds_key_and_args_in_order() {
        let msg = Message::new("some-key")
            .arg("name", "Puskesmas")
            .arg("count", 3usize);
        assert_eq!(msg.key(), "some-key");
        assert_eq!(
            msg.args(),
            &[
                ("name", Arg::Text("Puskesmas".into())),
                ("count", Arg::Number(3.0))
            ]
        );
    }

    #[test]
    fn displays_untranslated_for_logs() {
        assert_eq!(Message::new("plain").to_string(), "plain");
        assert_eq!(
            Message::new("k").arg("a", "x").arg("n", 2u32).to_string(),
            r#"k(a="x", n=2)"#
        );
    }
}
