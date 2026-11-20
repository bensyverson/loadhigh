//! L-SFX-VOICE-OWNED for an inline tone (08; 04 §7a ▸ 1; leaf `mFQhJO`):
//! an `sfx` declared inline strikes pulse two (04 §7a ▸ An inline tone),
//! so a scene's own `play` of one by name, in its script or a handler,
//! where the scene declares pulse2 in `voices` (or `voices all`), has
//! every strike dropped. Judged here, where the played name is resolved,
//! so a local or field of the same name holding another sound is not
//! taken for the tone. An actor's or a callable's `play` is not judged: an
//! actor may be live in several scenes, a callable called from several.
//! An `sfx` of the file form names voices no checker reads yet.

use ldh_diag::Code;
use ldh_ir::ast::{Origin, SceneSetting, Voice};

use super::Elab;

/// Whether a scene of typed `settings` owns pulse two: `voices all`, or a
/// list naming `pulse2`.
pub(super) fn owns_pulse2(settings: &[SceneSetting]) -> bool {
    settings.iter().any(|s| match s {
        SceneSetting::Voices(None) => true,
        SceneSetting::Voices(Some(v)) => v.contains(&Voice::Pulse2),
        _ => false,
    })
}

impl Elab<'_, '_> {
    /// L-SFX-VOICE-OWNED at `at`, a `play` of top-level `sfx`, where `sfx`
    /// is an inline tone and the scene whose body is being elaborated owns
    /// pulse two. Out of line, off the statement recursion's frame
    /// (project/gotchas.md: the checker's stack budget).
    #[inline(never)]
    pub(super) fn tone_on_owned_voice(&mut self, sfx: &str, at: Origin) {
        let Some(scene) = &self.scene_layer else {
            return;
        };
        if !scene.owns_pulse2 || !self.decls.tones.contains(sfx) {
            return;
        }
        let scene = scene.name.clone();
        let d = self.catalog(
            Code::SfxVoiceOwned,
            at,
            &[("sfx", sfx), ("scene", &scene), ("voice", "pulse2")],
        );
        self.report(d);
    }
}
