//! The plan converted without gbcli: ldh-art, fed the files' bytes. The
//! host half of the pure converter (a browser host reaches ldh-plan's
//! `request` with uploaded bytes); [`convert`](crate::convert) stays the
//! converter `ldh build` uses and the oracle this one is held to.

use std::fs;

use ldh_interp::Art;
use ldh_plan::{Plan, RequestError, request};

use crate::convert::AssetError;

/// `plan` converted by ldh-art, its images read from the files the plan
/// names. A game with a font is refused naming it: ldh-art converts images
/// and palettes only.
pub fn convert_pure(plan: &Plan) -> Result<Art, AssetError> {
    let request =
        request(plan, |file| fs::read(file).map_err(|e| e.to_string())).map_err(|e| match e {
            RequestError::Unread { file, why } => AssetError::Unreadable {
                path: file.into(),
                why,
            },
            RequestError::Art(e) => AssetError::Art(e),
        })?;
    ldh_art::convert(&request).map_err(AssetError::Art)
}
