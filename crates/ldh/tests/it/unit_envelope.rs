use ldh::envelope::*;
use ldh::error::CliError;
use ldh_help::ErrorCode;
use serde::Serialize;

#[test]
fn a_result_and_an_error_take_gbclis_keys_in_order() {
    #[derive(Serialize)]
    struct R {
        n: u8,
    }
    assert_eq!(
        ok(&R { n: 1 }),
        "{\"ok\":true,\"result\":{\"n\":1},\"warnings\":[]}\n"
    );
    let e = CliError::new(ErrorCode::BadRequest, "m", "r");
    assert_eq!(
        error(&e),
        "{\"ok\":false,\"error\":{\"code\":\"bad_request\",\"exit\":2,\"message\":\"m\",\"remedy\":\"r\"},\"warnings\":[]}\n"
    );
}
