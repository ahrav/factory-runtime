//! The connection to a Temporal server that the caller names.
//!
//! A [`Target`] holds an address and a namespace. [`Target::from_env`] reads them from
//! `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` and fails by name where one is unset, empty or not
//! Unicode: it reads no configuration file and has no default address, so a caller reaches no
//! server it did not name.

use std::{fmt, time::Duration};

use temporalio_client::{
    errors::ClientConnectError, tonic::Code, Client, ClientOptions, ConnectionOptions, Url,
};

use crate::update::{ADDRESS_VAR, NAMESPACE_VAR};

/// A working value: how long each try of a TCP connection to the server may take, behind the
/// resolution of its host's name; a host with addresses of two families can take a try of each.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// A server's address and a namespace on it.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    /// The address, in the form `host:port`.
    pub address: String,
    /// The namespace.
    pub namespace: String,
}

/// Why a connection was not made. Each message holds its cause.
#[derive(Debug)]
pub enum Error {
    /// The named variable is unset, empty or not Unicode.
    Unset(&'static str),
    /// `TEMPORAL_ADDRESS` is not `host:port`. The refused value can hold a user name and a
    /// password, so the error neither carries nor prints it.
    Address,
    /// No connection was made to the server at the address within the 10 seconds of
    /// `CONNECT_TIMEOUT` a try, its host's name did not resolve, or the server refused the client's
    /// first call or did not begin its answer within the SDK's default deadline of 30 seconds.
    Connect(String, ClientConnectError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unset(var) => {
                let holds = match *var {
                    ADDRESS_VAR => "the address of the Temporal server, as host:port",
                    _ => "the name of a namespace that the server holds",
                };
                write!(f, "{var} is unset, empty or not Unicode; set it to {holds}")
            }
            Error::Address => write!(f, "{ADDRESS_VAR} is not an address of the form host:port"),
            Error::Connect(address, e) => {
                // A server that answers its first call with this code listens at the address.
                if matches!(e, ClientConnectError::SystemInfoCallError(status)
                    if status.code() == Code::ResourceExhausted)
                {
                    return write!(
                        f,
                        "the Temporal server at {address} answered and refused this call for \
                         its rate limit ({}); nothing was started or taken by this call, and \
                         the same command again sends it",
                        plain(e)
                    );
                }
                write!(
                    f,
                    "no connection to the Temporal server at {address}: {}; the commands need a \
                     server that listens at the address {ADDRESS_VAR} names",
                    plain(e)
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// Why no connection stands, in plain words: the library prints its cause as one error inside
/// another, so this reads the innermost cause, and the message of a server's answer that holds
/// none, with each control character of the message escaped.
fn plain(e: &ClientConnectError) -> String {
    let mut cause: &dyn std::error::Error = e;
    if let ClientConnectError::SystemInfoCallError(status) = e {
        if std::error::Error::source(status).is_none() {
            return match status.message() {
                "" => status.code().description().to_owned(),
                message => message.escape_debug().to_string(),
            };
        }
        cause = status;
    }
    while let Some(inner) = cause.source() {
        cause = inner;
    }
    cause.to_string()
}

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

    fn url(&self) -> Result<Url, Error> {
        let invalid = || Error::Address;
        let (host, port) = self.address.rsplit_once(':').ok_or_else(invalid)?;
        let url: Url = format!("http://{}", self.address)
            .parse()
            .map_err(|_| invalid())?;
        let plain = !host.is_empty()
            // The URL parser drops, decodes or rewrites parts of a host, so the host it parsed must
            // be the text given; then the dialed host is the one the caller named.
            && url
                .host_str()
                .is_some_and(|parsed| parsed.eq_ignore_ascii_case(host))
            && !self.address.contains('/')
            && port.parse::<u16>().is_ok()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none();
        if plain {
            Ok(url)
        } else {
            Err(invalid())
        }
    }

    fn connection_options(&self) -> Result<ConnectionOptions, Error> {
        Ok(ConnectionOptions::new(self.url()?)
            .connect_timeout(CONNECT_TIMEOUT)
            .dns_load_balancing(None)
            .build())
    }

    /// Connects a client to the address, bound to the namespace. The connection is plain, with no
    /// TLS, and to the one address given, with no balancing over the addresses its host resolves
    /// to. The 10 seconds of `CONNECT_TIMEOUT` bound each try of the TCP connection alone, behind
    /// the name's resolution; the SDK's default deadline of 30 seconds bounds the client's first
    /// call until the server's answer begins, so a server that takes the connection and does not
    /// answer ends the future with [`Error::Connect`], and one that begins its answer and stalls
    /// its body holds the future. The caller polls the future under a Tokio runtime with its I/O
    /// and time drivers enabled (`Builder::enable_all`, as `#[tokio::main]` does), as the SDK's
    /// client requires: without them the transport panics.
    pub async fn connect(&self) -> Result<Client, Error> {
        let options = ClientOptions::new(self.namespace.clone()).build();
        Client::connect(self.connection_options()?, options)
            .await
            .map_err(|e| Error::Connect(self.address.clone(), e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server's answer that it refused the first call for its rate limit is told as that, with
    /// the server's words, and another status of that call as no connection, each line written
    /// here by hand. Rejects a line that sends the caller to look for a server that listens
    /// where one answered, and one that tells every answer of the server as a rate limit.
    #[test]
    fn a_call_refused_for_the_rate_limit_is_told_from_no_connection() {
        use temporalio_client::tonic::Status;
        let told = |status: Status| {
            let refused = ClientConnectError::SystemInfoCallError(status);
            Error::Connect("127.0.0.1:7233".into(), refused).to_string()
        };
        assert_eq!(
            told(Status::resource_exhausted("service rate limit exceeded")),
            "the Temporal server at 127.0.0.1:7233 answered and refused this call for its rate \
             limit (service rate limit exceeded); nothing was started or taken by this call, \
             and the same command again sends it"
        );
        assert_eq!(
            told(Status::unavailable("the server shuts down")),
            "no connection to the Temporal server at 127.0.0.1:7233: the server shuts down; \
             the commands need a server that listens at the address TEMPORAL_ADDRESS names"
        );
    }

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
        let cases: [(Vars, &[&str]); 5] = [
            (&[], &["TEMPORAL_ADDRESS", "TEMPORAL_NAMESPACE"]),
            (&[("TEMPORAL_NAMESPACE", "ns")], &["TEMPORAL_ADDRESS"]),
            (
                &[("TEMPORAL_ADDRESS", "127.0.0.1:7233")],
                &["TEMPORAL_NAMESPACE"],
            ),
            (
                &[("TEMPORAL_ADDRESS", ""), ("TEMPORAL_NAMESPACE", "ns")],
                &["TEMPORAL_ADDRESS"],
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
    fn an_address_is_a_host_and_a_port() {
        let url = |address| target(address).url().map(|url| url.to_string());
        for (address, expected) in [
            ("127.0.0.1:7233", "http://127.0.0.1:7233/"),
            ("[::1]:7233", "http://[::1]:7233/"),
            ("h.example:80", "http://h.example/"),
            ("H.Example:7233", "http://h.example:7233/"),
        ] {
            assert_eq!(url(address).ok().as_deref(), Some(expected), "{address}");
        }
        for address in [
            "not an address",
            "127.0.0.1",
            "localhost:",
            "h.example:65536",
            ":7233",
            "http://h.example:7233",
            "https://h.example:7233",
            "grpcs://h.example:7233",
            "user:secret@h.example:7233",
            "h.example/path:7233",
            "///h.example:7233",
            "\\\\h.example:7233",
            "@h.example:7233",
            "h.ex\tample:7233",
            "h%2eexample:7233",
            "h.ex\r\nample:7233",
            "127.1:7233",
            "\u{ff48}.example:7233",
            "h.example:7233/",
            "h.example?q:7233",
        ] {
            assert!(
                matches!(url(address), Err(Error::Address)),
                "{address} gave {:?}",
                url(address)
            );
        }
    }

    #[test]
    fn a_refused_address_prints_no_part_of_its_value() {
        let e = target("user:secret@h.example:7233")
            .url()
            .expect_err("an address with a user name is refused");
        let message = e.to_string();
        assert!(
            !message.contains("user") && !message.contains("secret"),
            "{message}"
        );
        assert_eq!(
            message,
            "TEMPORAL_ADDRESS is not an address of the form host:port"
        );
    }

    #[test]
    fn the_connection_is_plain_bounded_and_to_the_one_address() {
        let options = target("h.example:7233")
            .connection_options()
            .expect("an address");
        assert_eq!(options.target.as_str(), "http://h.example:7233/");
        assert!(options.tls_options.is_none());
        assert!(options.dns_load_balancing.is_none());
        // The 10 seconds are those of connect's documentation.
        assert_eq!(options.connect_timeout, Some(Duration::from_secs(10)));
    }

    /// A server's answer to the connection's first call that holds no cause of its own is named
    /// by its message, and by the code's description, the client library's, where the message
    /// is empty. Rejects the answer printed in its debug form, which names the library's types,
    /// a line with nothing as its cause, and a server's line break or escape that reaches the
    /// terminal.
    #[test]
    fn a_servers_answer_with_no_cause_of_its_own_is_named_in_plain_words() {
        use temporalio_client::tonic::{Code, Status};
        let refused = |message| {
            let answer =
                ClientConnectError::SystemInfoCallError(Status::new(Code::Unavailable, message));
            Error::Connect("h.example:7233".to_owned(), answer).to_string()
        };
        assert_eq!(
            refused("the frontend starts"),
            "no connection to the Temporal server at h.example:7233: the frontend starts; the \
             commands need a server that listens at the address TEMPORAL_ADDRESS names"
        );
        assert_eq!(
            refused(""),
            "no connection to the Temporal server at h.example:7233: The service is currently \
             unavailable; the commands need a server that listens at the address \
             TEMPORAL_ADDRESS names"
        );
        assert_eq!(
            refused("busy\nfactory-runtime: \x1b[2J"),
            "no connection to the Temporal server at h.example:7233: busy\\nfactory-runtime: \
             \\u{1b}[2J; the commands need a server that listens at the address TEMPORAL_ADDRESS \
             names"
        );
    }

    #[tokio::test]
    async fn connect_names_the_address_it_cannot_reach() {
        let address = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .to_string();
        match target(&address).connect().await {
            Err(e @ Error::Connect(..)) => {
                // The cause's own text can hold the address, so the test reads the message's start.
                let named = format!("no connection to the Temporal server at {address}: ");
                assert!(e.to_string().starts_with(&named), "{e}");
            }
            other => panic!("{address} gave {:?}", other.map(|_| ())),
        }
        assert!(matches!(
            target("127.0.0.1").connect().await,
            Err(Error::Address)
        ));
    }
}
