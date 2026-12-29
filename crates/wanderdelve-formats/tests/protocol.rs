//! A client and server agree on packages by hash, and an app on one format can't read a package
//! written in a newer one. So every package format bump bumps the protocol too, and Join's version
//! check stops apps on different formats before anything downloads.

use wanderdelve_protocol::PROTOCOL_VERSION;
use wanderdelve_source::FORMAT;

/// The package format and the protocol version as this test last saw them. Either moving fails it
/// till it's set again, so a format bump can't ride on a protocol bump made for the messages.
const FORMAT_PROTOCOL: (&str, u32) = ("2.12", 32);

#[test]
fn the_protocol_moves_with_the_package_format() {
    let format = FORMAT.to_string();
    let (was, protocol) = FORMAT_PROTOCOL;
    assert!(
        format == was || PROTOCOL_VERSION != protocol,
        "the package format moved from {was} to {format}: bump PROTOCOL_VERSION too"
    );
    assert_eq!(
        (format.as_str(), PROTOCOL_VERSION),
        FORMAT_PROTOCOL,
        "set FORMAT_PROTOCOL to (\"{format}\", {PROTOCOL_VERSION})"
    );
}
