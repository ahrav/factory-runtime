//! An installation of a case's own: a Temporal server on two new databases of the cluster that
//! `./check.sh` runs, with their schemas, which knows no update of any other. It is a process of
//! the caller on the loopback address, configured by `stack/temporal.yaml` as the command's own
//! server is. Dropping it kills the server and drops both databases.
//!
//! `./check.sh` hands the tests one block of nine ports, so one installation stands at a time: a
//! case that starts one holds [`turn`] from ahead of its first to the end of its last.

use std::fs::File;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use factory_runtime::connection::Target;

use crate::common::{tree, TempDir};

/// The listeners of a server in the order of its ports, as `stack/temporal.yaml` names them.
const LISTENERS: [&str; 9] = [
    "STACK_FRONTEND_PORT",
    "STACK_FRONTEND_MEMBERSHIP_PORT",
    "STACK_FRONTEND_HTTP_PORT",
    "STACK_HISTORY_PORT",
    "STACK_HISTORY_MEMBERSHIP_PORT",
    "STACK_MATCHING_PORT",
    "STACK_MATCHING_MEMBERSHIP_PORT",
    "STACK_WORKER_PORT",
    "STACK_WORKER_MEMBERSHIP_PORT",
];

/// A working value: how long a server may take to serve, and a stopped one's sessions to leave
/// its databases.
const WAIT: Duration = Duration::from_secs(30);

/// The turn at the one block of ports that `./check.sh` hands the tests. The cases of a test
/// binary run at once, and one installation stands at a time, so each case that starts one holds
/// the turn from ahead of its first installation to the end of its last.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Waits for the turn at the installations' ports; dropping what it returns gives the turn on.
pub async fn turn() -> tokio::sync::MutexGuard<'static, ()> {
    TURN.lock().await
}

pub struct Installation {
    server: Child,
    log: TempDir,
    databases: [String; 2],
    /// The server's address, as `TEMPORAL_ADDRESS` names one.
    pub address: String,
}

/// A variable that `./check.sh` hands the tests.
fn handed(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name}, which ./check.sh hands the tests"))
}

/// Runs the archive's schema tool on `database` with `args`, and returns what it said where it
/// failed.
fn schema(database: &str, args: &[&str]) -> Result<(), String> {
    let tool = PathBuf::from(handed("FACTORY_RUNTIME_SERVER_PROGRAMS")).join("temporal-sql-tool");
    let output = Command::new(tool)
        .args(["--endpoint", "127.0.0.1", "--plugin", "postgres12"])
        .args(["--port", &handed("STACK_POSTGRES_PORT")])
        .args(["--user", &handed("STACK_POSTGRES_USER")])
        .args(["--database", database])
        .args(args)
        .env("SQL_PASSWORD", handed("STACK_POSTGRES_PASSWORD"))
        .output()
        .expect("run the schema tool");
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("{args:?} on {database}: {output:?}")),
    }
}

impl Installation {
    /// Creates the two databases and starts the server on them, and returns once its frontend
    /// takes a connection.
    pub async fn start() -> Installation {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("installation_{}_{number}", std::process::id());
        let databases = [name.clone(), format!("{name}_visibility")];
        std::thread::scope(|scope| {
            for (database, store) in databases.iter().zip(["temporal", "visibility"]) {
                scope.spawn(move || {
                    let store = format!("postgresql/v12/{store}");
                    for args in [
                        &["create-database"][..],
                        &["setup-schema", "-v", "0.0"],
                        &["update-schema", "-s", &store],
                    ] {
                        schema(database, args).unwrap_or_else(|said| panic!("{said}"));
                    }
                });
            }
        });
        let base: u16 = handed("FACTORY_RUNTIME_SERVER_PORTS")
            .parse()
            .expect("a port");
        let log = TempDir::new();
        let written = File::create(log.path().join("server.log")).expect("create the log");
        let program = PathBuf::from(handed("FACTORY_RUNTIME_SERVER_PROGRAMS"));
        let ports = LISTENERS
            .iter()
            .zip(base..)
            .map(|(name, port)| (name, port.to_string()));
        let server = Command::new(program.join("temporal-server"))
            .arg("--config-file")
            .arg(tree().join("stack/temporal.yaml"))
            .args(["--allow-no-auth", "start"])
            .current_dir(log.path())
            .envs(ports)
            .env("STACK_DYNAMIC_CONFIG", tree().join("stack/dynamic.yaml"))
            .env("STACK_DATABASE", &databases[0])
            .env("STACK_VISIBILITY_DATABASE", &databases[1])
            .env("LOCALHOST_IP", "127.0.0.1")
            .stdin(Stdio::null())
            .stdout(written.try_clone().expect("the log"))
            .stderr(written)
            .spawn()
            .expect("start the server");
        let mut installation = Installation {
            server,
            log,
            databases,
            address: format!("127.0.0.1:{base}"),
        };
        installation.serves().await;
        installation
    }

    async fn serves(&mut self) {
        let target = Target {
            address: self.address.clone(),
            namespace: "default".to_owned(),
        };
        let until = Instant::now() + WAIT;
        while target.connect().await.is_err() {
            let ended = self.server.try_wait().expect("look at the server");
            if ended.is_some() || Instant::now() > until {
                let log = std::fs::read_to_string(self.log.path().join("server.log"));
                panic!(
                    "the server does not serve: {ended:?}\n{}",
                    log.unwrap_or_default()
                );
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

impl Drop for Installation {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        for database in &self.databases {
            // PostgreSQL drops no database that a session of the killed server still holds.
            let until = Instant::now() + WAIT;
            while let Err(said) = schema(database, &["drop-database", "--force"]) {
                if Instant::now() > until {
                    eprintln!("a database of the case stays: {said}");
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}
