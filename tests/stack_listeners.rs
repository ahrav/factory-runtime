//! The listeners of the stack that `./check.sh` starts, as the kernel lists them.

use std::fs;

use factory_runtime::connection::Target;

/// The README's count of the command's ports; the frontend's is the second of them.
const PORTS: u16 = 10;

#[test]
#[ignore = "needs the stack that ./check.sh starts"]
fn every_listener_of_the_stack_binds_the_loopback_address() {
    let target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    let frontend = target
        .address
        .rsplit_once(':')
        .map(|(_, port)| port.parse::<u16>());
    let first = frontend.expect("an address with a port").expect("a port") - 1;
    let mut loopback = 0;
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        // A host without IPv6 has no second table, and so no listener in it.
        let rows = fs::read_to_string(table).unwrap_or_default();
        for row in rows.lines().skip(1) {
            let fields: Vec<&str> = row.split_whitespace().collect();
            let (address, port) = fields[1].rsplit_once(':').expect("a local address");
            let port = u16::from_str_radix(port, 16).expect("a local port");
            // 0A is the state of a listening socket.
            if fields[3] == "0A" && (first..first + PORTS).contains(&port) {
                // The kernel prints 127.0.0.1 in the host's byte order.
                assert_eq!(
                    address, "0100007F",
                    "the listener on port {port} in {table}"
                );
                loopback += 1;
            }
        }
    }
    assert_eq!(
        loopback, PORTS,
        "the listeners on 127.0.0.1 from port {first}"
    );
}
