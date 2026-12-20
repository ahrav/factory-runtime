//! The connection to a Temporal server that the caller names.
//!
//! A [`Target`] holds an address and a namespace. [`Target::from_env`] reads them from
//! `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` and fails by name where one is unset: it reads no
//! configuration file and has no default address, so a caller reaches no server it did not name.

use std::fmt;

use temporalio_client::{
    errors::{ClientConnectError, ClientNewError},
    Client, ClientOptions, Connection, ConnectionOptions, Url,
};

/// The variable that names the server's address, as `host:port` or as a URL.
pub const ADDRESS_VAR: &str = "TEMPORAL_ADDRESS";
/// The variable that names the namespace.
pub const NAMESPACE_VAR: &str = "TEMPORAL_NAMESPACE";

/// A server's address and a namespace on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The address, as `host:port` or as a URL.
    pub address: String,
    /// The namespace.
    pub namespace: String,
}

/// Why a connection was not made.
#[derive(Debug)]
pub enum Error {
    /// The named variable is unset, empty or not Unicode.
    Unset(&'static str),
    /// The address is not a URL.
    Address(String),
    /// The server did not accept the connection.
    Connect(ClientConnectError),
    /// The client could not be made on the connection.
    Client(ClientNewError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unset(var) => write!(f, "{var} is unset; it names the Temporal server to use"),
            Error::Address(address) => write!(f, "{ADDRESS_VAR} is not an address: {address}"),
            Error::Connect(e) => write!(f, "no connection to the Temporal server: {e}"),
            Error::Client(e) => write!(f, "no Temporal client: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Connect(e) => Some(e),
            Error::Client(e) => Some(e),
            Error::Unset(_) | Error::Address(_) => None,
        }
    }
}

impl Target {
    /// Reads the target from `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE`.
    pub fn from_env() -> Result<Self, Error> {
        Self::from_lookup(|var| std::env::var(var).ok())
    }

    /// Reads the target through `lookup`, which returns a variable's value. An empty value counts
    /// as unset.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
        let read = |var: &'static str| {
            lookup(var)
                .filter(|value| !value.is_empty())
                .ok_or(Error::Unset(var))
        };
        Ok(Target {
            address: read(ADDRESS_VAR)?,
            namespace: read(NAMESPACE_VAR)?,
        })
    }

    /// Connects a client to the address, bound to the namespace.
    pub async fn connect(&self) -> Result<Client, Error> {
        let url = if self.address.contains("://") {
            self.address.clone()
        } else {
            format!("http://{}", self.address)
        };
        let url = url
            .parse::<Url>()
            .map_err(|_| Error::Address(self.address.clone()))?;
        let connection = Connection::connect(ConnectionOptions::new(url).build())
            .await
            .map_err(Error::Connect)?;
        Client::new(
            connection,
            ClientOptions::new(self.namespace.clone()).build(),
        )
        .map_err(Error::Client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(var, _)| *var == name)
                .map(|(_, value)| value.to_string())
        }
    }

    fn unset_var(vars: &[(&str, &str)]) -> Option<&'static str> {
        match Target::from_lookup(lookup(vars)) {
            Err(Error::Unset(var)) => Some(var),
            _ => None,
        }
    }

    #[test]
    fn names_the_variable_that_is_unset() {
        assert_eq!(unset_var(&[]), Some("TEMPORAL_ADDRESS"));
        assert_eq!(
            unset_var(&[("TEMPORAL_NAMESPACE", "ns")]),
            Some("TEMPORAL_ADDRESS")
        );
        assert_eq!(
            unset_var(&[("TEMPORAL_ADDRESS", "127.0.0.1:7233")]),
            Some("TEMPORAL_NAMESPACE")
        );
    }

    #[test]
    fn an_empty_value_counts_as_unset() {
        let vars = [
            ("TEMPORAL_ADDRESS", "127.0.0.1:7233"),
            ("TEMPORAL_NAMESPACE", ""),
        ];
        assert_eq!(unset_var(&vars), Some("TEMPORAL_NAMESPACE"));
        assert!(Error::Unset("TEMPORAL_NAMESPACE")
            .to_string()
            .starts_with("TEMPORAL_NAMESPACE is unset"));
    }

    #[test]
    fn reads_both_values_as_given() {
        let vars = [
            ("TEMPORAL_ADDRESS", "127.0.0.1:7233"),
            ("TEMPORAL_NAMESPACE", "ns"),
        ];
        let target = Target::from_lookup(lookup(&vars)).expect("both variables are set");
        assert_eq!(
            target,
            Target {
                address: "127.0.0.1:7233".into(),
                namespace: "ns".into()
            }
        );
    }
}
