//! The listeners of the stack that `./check.sh` starts, as the kernel lists them.

use std::fs;
use std::ops::Range;

use factory_runtime::connection::Target;

/// The command, whose `ports` array names each port of the stack once.
const CHECK_SH: &str = include_str!("../check.sh");

/// The stack's ports where the frontend listens on `frontend`: as many as the `ports` array of
/// `script` names, and the frontend's is the second of them. The numbers are wider than a
/// port's, so the count from the highest port does not overflow.
fn stack_ports(script: &str, frontend: u16) -> Range<u32> {
    let (_, array) = script
        .split_once("\nports=(")
        .expect("check.sh has a ports array");
    let (names, _) = array.split_once(')').expect("the end of the ports array");
    let first = u32::from(frontend) - 1;
    first..first + names.split_whitespace().count() as u32
}

/// `script` with one more name at the end of its `ports` array.
fn with_a_port_added(script: &str) -> String {
    let (head, array) = script
        .split_once("\nports=(")
        .expect("check.sh has a ports array");
    format!(
        "{head}\nports=({}",
        array.replacen(')', " STACK_ADDED_PORT)", 1)
    )
}

#[test]
fn a_port_added_to_check_sh_is_among_the_ports_read() {
    let ports = stack_ports(CHECK_SH, 17231);
    let grown = stack_ports(&with_a_port_added(CHECK_SH), 17231);
    assert_eq!(grown, ports.start..ports.end + 1);
}

#[test]
fn the_ports_read_reach_the_last_port_number() {
    // The frontend's port of the stack whose last port is 65535: the count of the ports must not
    // overflow a port's 16 bits.
    let count = stack_ports(CHECK_SH, 1).len();
    let frontend = u16::try_from(65536 - count + 1).expect("a port");
    let ports = stack_ports(CHECK_SH, frontend);
    assert_eq!((ports.end, ports.len()), (65536, count));
}

#[test]
#[ignore = "needs the stack that ./check.sh starts"]
fn every_listener_of_the_stack_binds_the_loopback_address() {
    let target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    let frontend = target
        .address
        .rsplit_once(':')
        .map(|(_, port)| port.parse::<u16>());
    let frontend = frontend.expect("an address with a port").expect("a port");
    let ports = stack_ports(CHECK_SH, frontend);
    let mut loopback = 0;
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        // A host without IPv6 has no second table, and so no listener in it.
        let rows = fs::read_to_string(table).unwrap_or_default();
        for row in rows.lines().skip(1) {
            let fields: Vec<&str> = row.split_whitespace().collect();
            let (address, port) = fields[1].rsplit_once(':').expect("a local address");
            let port = u32::from_str_radix(port, 16).expect("a local port");
            // 0A is the state of a listening socket.
            if fields[3] == "0A" && ports.contains(&port) {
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
        loopback,
        ports.len(),
        "the listeners on 127.0.0.1 from port {}",
        ports.start
    );
}
