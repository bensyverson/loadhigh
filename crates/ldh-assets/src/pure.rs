//! The plan converted without gbcli: ldh-art, fed the files' bytes. The
//! host half of the pure converter (a browser host reaches ldh-plan's
//! `request` with uploaded bytes); [`convert`](crate::convert) stays the
//! converter `ldh build` uses and the oracle this one is held to.

use std::fs;

use ldh_interp::Art;
use ldh_ir::lir::SongArt;
use ldh_plan::{Plan, RequestError, request};

use crate::convert::AssetError;

/// The request for `plan`, its files read from disk.
fn read_request(plan: &Plan) -> Result<ldh_art::Request, AssetError> {
    request(plan, |file| fs::read(file).map_err(|e| e.to_string())).map_err(|e| match e {
        RequestError::Unread { file, why } => AssetError::Unreadable {
            path: file.into(),
            why,
        },
        RequestError::SongMissing { song, file } => AssetError::SongMissing { song, path: file },
        RequestError::SongAmbiguous { song, files } => {
            AssetError::SongAmbiguous { song, paths: files }
        }
        RequestError::Art(e) => AssetError::Art(e),
    })
}

/// `plan` converted by ldh-art, its images and fonts read from the files
/// the plan names. Its songs are left to [`convert_songs_pure`].
pub fn convert_pure(plan: &Plan) -> Result<Art, AssetError> {
    let art_only = Plan {
        songs: Vec::new(),
        ..plan.clone()
    };
    ldh_art::convert(&read_request(&art_only)?).map_err(AssetError::Art)
}

/// `plan`'s songs converted by gbcli's own reader and blob writer, linked
/// as a library: no gbcli process, the files read from disk. The result
/// equals what [`songs`](crate::songs) gets from gbcli's `song` op, which
/// the differential tests hold it to.
pub fn convert_songs_pure(plan: &Plan) -> Result<Vec<SongArt>, AssetError> {
    let songs_only = Plan {
        songs: plan.songs.clone(),
        ..Plan::default()
    };
    ldh_art::convert_songs(&read_request(&songs_only)?.songs).map_err(|e| match e {
        ldh_art::ArtError::Song {
            song,
            file,
            why,
            remedy,
        } => AssetError::SongUnreadable {
            song,
            path: file,
            why,
            remedy,
        },
        ldh_art::ArtError::SongTimer { song, file } => AssetError::SongTimer { song, path: file },
        e => AssetError::Art(e),
    })
}
