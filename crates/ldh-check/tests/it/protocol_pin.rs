//! The gbcli protocol `ldh` is built against (design part 07 ▸ How `ldh`
//! talks to gbcli). The workspace pins gbcli's protocol crate by rev; a rev
//! bump that moves the protocol fails here until 07 is checked against the
//! new version and this pin moves with it.

#[test]
fn ldh_is_built_against_gbcli_protocol_10() {
    assert_eq!(gbcli_protocol::PROTOCOL_VERSION, 10);
}
