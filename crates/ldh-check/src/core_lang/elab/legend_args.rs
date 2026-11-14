//! A legend spawn's arguments (05 ▸ Spawn points in maps: "a `pos:`
//! argument in the legend entry overrides" the cell's pixel, and "a
//! `cell:` argument … overrides the legend's value as `pos:` does"): each
//! typed `Exactly` its field's type as a spawn statement's is (spawns.rs ▸
//! spawn_of), and carried by every legend spawn of its entry's character
//! in the map's data, which asset_maps.rs read from the CST.

use ldh_ir::ast::{AssetData, Program, SpawnArg};

use super::super::tree::Spawn;
use super::asset_maps::{char_of, expand, grid_lines};
use super::{Elab, Reported};

impl<'a> Elab<'a, '_> {
    /// Types map `name`'s legend spawns with arguments, `spawns`, each by
    /// its character literal, and fills their arguments into the map's
    /// legend spawns on the cells of that character in `raw`, its text. A
    /// map without data (a gap, or a name another check refuses) is typed
    /// for its diagnostics and filled with nothing.
    pub(super) fn legend_args(
        &mut self,
        name: &str,
        raw: Option<&str>,
        spawns: &[(&'a str, Spawn<'a>)],
        prog: &mut Program,
    ) -> Result<(), Reported> {
        self.label = format!("map {name}");
        let mut typed: Vec<(Option<char>, Vec<SpawnArg>)> = Vec::new();
        let mut failed = None;
        for (ch, s) in spawns {
            match self.spawn_of(s) {
                Ok(sp) => typed.push((char_of(ch), sp.args)),
                Err(why) => failed = Some(why),
            }
        }
        if let Some(why) = failed {
            return Err(why);
        }
        let Some((a, _)) = self.decls.asset(name) else {
            return Ok(());
        };
        let Some(AssetData::Map(m)) = prog.assets.get_mut(a.index()).map(|d| &mut d.data) else {
            return Ok(());
        };
        let grid: Vec<Vec<char>> = raw
            .map(grid_lines)
            .unwrap_or_default()
            .into_iter()
            .map(|l| expand(l).unwrap_or_default())
            .collect();
        for s in &mut m.spawns {
            let ch = grid
                .get(usize::from(s.row))
                .and_then(|r| r.get(usize::from(s.col)))
                .copied();
            if let Some((_, args)) = typed.iter().find(|(c, _)| c.is_some() && *c == ch) {
                s.args.clone_from(args);
            }
        }
        Ok(())
    }
}
