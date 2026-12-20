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

const ADDRESS_VAR: &str = "TEMPORAL_ADDRESS";
const NAMESPACE_VAR: &str = "TEMPORAL_NAMESPACE";

/// A server's address and a namespace on it.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    /// The address, as `host:port` or as a URL.
    pub address: String,
    /// The namespace.
    pub namespace: String,
}

/// Why a connection was not made. Each message holds its cause.
#[derive(Debug)]
pub enum Error {
    /// The named variable is unset, empty or not Unicode.
    Unset(&'static str),
    /// The address is neither `host:port` nor a URL.
    Address(String),
    /// The server at the address did not accept the connection.
    Connect(String, ClientConnectError),
    /// The client could not be made on the connection.
    Client(ClientNewError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unset(var) => write!(f, "{var} is unset or empty"),
            Error::Address(address) => write!(f, "{address} is not an address"),
            Error::Connect(address, e) => {
                write!(f, "no connection to the Temporal server at {address}: {e}")
            }
            Error::Client(e) => write!(f, "no Temporal client: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl Target {
    /// Reads the target from `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE`.
    pub fn from_env() -> Result<Self, Error> {
        Self::from_lookup(|var| std::env::var(var).ok())
    }

    /// Reads the target through `lookup`, which returns a variable's value. An empty value counts
    /// as unset.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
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

    /// The address as a URL: `host:port` takes the scheme `http`, and a URL stands as given.
    fn url(&self) -> Result<Url, Error> {
        let url = if self.address.contains("://") {
            self.address.clone()
        } else {
            format!("http://{}", self.address)
        };
        match url.parse::<Url>() {
            Ok(url) if url.has_host() => Ok(url),
            _ => Err(Error::Address(self.address.clone())),
        }
    }

    /// Connects a client to the address, bound to the namespace.
    pub async fn connect(&self) -> Result<Client, Error> {
        let connection = Connection::connect(ConnectionOptions::new(self.url()?).build())
            .await
            .map_err(|e| Error::Connect(self.address.clone(), e))?;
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

    type Vars<'a> = &'a [(&'a str, &'a str)];

    fn read(vars: Vars) -> Result<Target, Error> {
        Target::from_lookup(|name| {
            vars.iter()
                .find(|(var, _)| *var == name)
                .map(|(_, value)| value.to_string())
        })
    }

    fn target(address: &str) -> Target {
        Target {
            address: address.into(),
            namespace: "ns".into(),
        }
    }

    #[test]
    fn refuses_by_name_a_variable_that_is_unset_or_empty() {
        let cases: [(Vars, &[&str]); 4] = [
            (&[], &["TEMPORAL_ADDRESS", "TEMPORAL_NAMESPACE"]),
            (&[("TEMPORAL_NAMESPACE", "ns")], &["TEMPORAL_ADDRESS"]),
            (
                &[("TEMPORAL_ADDRESS", "127.0.0.1:7233")],
                &["TEMPORAL_NAMESPACE"],
            ),
            (
                &[
                    ("TEMPORAL_ADDRESS", "127.0.0.1:7233"),
                    ("TEMPORAL_NAMESPACE", ""),
                ],
                &["TEMPORAL_NAMESPACE"],
            ),
        ];
        for (vars, named) in cases {
            match read(vars) {
                Err(e @ Error::Unset(var)) => {
                    assert!(named.contains(&var), "{vars:?} named {var}");
                    assert!(e.to_string().starts_with(var));
                }
                other => panic!("{vars:?} gave {other:?}"),
            }
        }
    }

    #[test]
    fn reads_both_values_as_given() {
        let vars = [
            ("TEMPORAL_ADDRESS", "127.0.0.1:7233"),
            ("TEMPORAL_NAMESPACE", "ns"),
        ];
        assert_eq!(read(&vars).expect("both are set"), target("127.0.0.1:7233"));
    }

    #[test]
    fn an_address_is_host_and_port_or_a_url() {
        let url = |address| target(address).url().map(|url| url.to_string());
        assert_eq!(
            url("127.0.0.1:7233").ok().as_deref(),
            Some("http://127.0.0.1:7233/")
        );
        assert_eq!(
            url("https://h.example:7233").ok().as_deref(),
            Some("https://h.example:7233/")
        );
        assert!(matches!(url("not an address"), Err(Error::Address(a)) if a == "not an address"));
    }
}
