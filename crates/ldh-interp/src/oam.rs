//! The object table phase 6 shows (04 §7 ▸ Sprites): each visible actor
//! with a sprite placed whole, its frame's objects at `floor(pos) −
//! floor(camera)`, kinds in declaration order and slots in index order;
//! an actor off the screen costs no entry, and the table stops at the
//! first actor whose objects do not all fit the profile's count. A parted
//! sprite's frame is its slot objects, each showing the unit its slot's
//! entry gives under the look its tiles were loaded at (parts.rs ▸
//! Loaded), a blank entry still an object, so the table counts alike on
//! both executors (question 783 (a)). Not built: `sprites cycle`'s order, which the interpreter does not run yet
//! (assets.rs ▸ start_settings), so a cycled scene draws in table order.

use ldh_ir::ast::AssetData;
use ldh_ir::lir::PartsArt;
use ldh_tables::Value;

use crate::art::{Art, ConvertedImage, tile_pixel};
use crate::memory::World;
use crate::model::Model;
use crate::value::Val;

/// One hardware object: its screen position, its tile data, and how it
/// is drawn.
pub struct Object<'g> {
    pub x: i32,
    pub y: i32,
    /// Its height in pixels: 16 for an 8x16 object, 8 for an 8x8 one.
    pub height: i32,
    /// Its tiles' 2bpp, top then bottom (an 8x8 object's second unused);
    /// a blank tile's empty.
    pub tiles: [&'g [u8]; 2],
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Object<'_> {
    /// The color index of the object's pixel at screen (`x`, `line`), 0
    /// (transparent) outside it.
    pub fn pixel(&self, width: i32, x: i32, line: i32) -> u8 {
        let (dx, dy) = (x - self.x, line - self.y);
        if !(0..width).contains(&dx) || !(0..self.height).contains(&dy) {
            return 0;
        }
        let dx = if self.flip_x { width - 1 - dx } else { dx };
        let dy = if self.flip_y {
            self.height - 1 - dy
        } else {
            dy
        };
        tile_pixel(self.tiles[(dy / 8) as usize % 2], dx as u8, (dy % 8) as u8)
    }
}

/// The table, in order.
pub fn table<'g>(model: &Model<'_>, world: &'g World<'_>, art: &'g Art) -> Vec<Object<'g>> {
    let p = model.profile();
    let (w, h) = (
        i32::from(p.screen.width_px()),
        i32::from(p.screen.height_px()),
    );
    let (cx, cy) = camera_px(&world.camera);
    let mut objects = Vec::new();
    let ow = i32::from(p.oam.object_width);
    for group in &world.groups {
        let def = &model.kinds[group.kind];
        let Some(sprite) = def.sprite else {
            continue;
        };
        let asset = &model.typed.assets[sprite.index()];
        let declared = match &asset.data {
            AssetData::Sprite { size, .. } => (size.width, size.height),
            _ => (0, 0),
        };
        let source = match world.placement.parts.get(&asset.name) {
            Some(parts) => Source::Parts(sprite.index(), parts),
            None => match art.images.get(&asset.name) {
                Some(image) => Source::Sheet(image, image.frame_px(declared, ow)),
                None => continue,
            },
        };
        for actor in group.slots.iter().flatten().filter(|a| a.live && !a.killed) {
            let field = |name: &str| def.field(name).map(|i| &actor.state.fields[i]);
            if let Some(Val::Num(v)) = field("visible")
                && v.raw() == 0
            {
                continue;
            }
            let Some(Val::Vec2(px, py)) = field("pos") else {
                continue;
            };
            let frame = match field("frame") {
                Some(Val::Num(f)) => u32::try_from(f.raw()).unwrap_or(0),
                _ => 0,
            };
            let flip = matches!(field("flip"), Some(Val::Num(f)) if f.raw() != 0);
            let at = (floor(px) - cx, floor(py) - cy);
            let (fw, fh) = source.frame_px();
            let placed = source.objects(world, frame, at, flip, ow);
            if at.0 + fw <= 0 || at.0 >= w || at.1 + fh <= 0 || at.1 >= h {
                continue;
            }
            if objects.len() + placed.len() > usize::from(p.oam.sprites) {
                return objects;
            }
            objects.extend(placed);
        }
    }
    objects
}

/// Where a kind's frames come from: a converted sheet and its frame
/// size, or a parted sprite's composed art and its asset index.
enum Source<'g> {
    Sheet(&'g ConvertedImage, (i32, i32)),
    Parts(usize, &'g PartsArt),
}

impl<'g> Source<'g> {
    fn frame_px(&self) -> (i32, i32) {
        match self {
            Source::Sheet(_, size) => *size,
            Source::Parts(_, a) => (i32::from(a.width), i32::from(a.height)),
        }
    }

    /// Frame `frame`'s objects at `at`; a flipped actor mirrors the
    /// columns and each object.
    fn objects(
        &self,
        world: &World<'_>,
        frame: u32,
        at: (i32, i32),
        flip: bool,
        object_width: i32,
    ) -> Vec<Object<'g>> {
        let (fw, _) = self.frame_px();
        let x = |dx: i32| at.0 + if flip { fw - object_width - dx } else { dx };
        match *self {
            Source::Sheet(image, size) => {
                let tall = image.object_tiles();
                image
                    .frame_objects(frame, size, object_width)
                    .into_iter()
                    .map(|o| Object {
                        x: x(o.dx),
                        y: at.1 + o.dy,
                        height: tall as i32 * 8,
                        tiles: [image.tile(o.tile), image.tile(o.tile + 1)],
                        flip_x: o.flip_x != flip,
                        flip_y: o.flip_y,
                    })
                    .collect()
            }
            Source::Parts(sprite, art) => {
                let Some(objects) = art.frames.get(frame as usize) else {
                    return Vec::new();
                };
                objects
                    .iter()
                    .map(|o| {
                        let half = |t: u8| -> &'g [u8] {
                            let look = world.parts_loaded.look(sprite, o.slot, t);
                            match art.entry(usize::from(o.slot), look) {
                                Some(u) => {
                                    let b = usize::from(t) * 16;
                                    &art.unit(u)[b..b + 16]
                                }
                                None => &[],
                            }
                        };
                        Object {
                            x: x(i32::from(o.dx)),
                            y: at.1 + i32::from(o.dy),
                            height: 16,
                            tiles: [half(0), half(1)],
                            flip_x: flip,
                            flip_y: false,
                        }
                    })
                    .collect()
            }
        }
    }
}

/// A `px` value's whole pixels, rounded down (its raw form has 8
/// fraction bits).
fn floor(v: &Value) -> i32 {
    (v.raw() >> 8) as i32
}

/// The camera's top left in whole pixels.
pub fn camera_px(camera: &Val) -> (i32, i32) {
    match camera {
        Val::Vec2(x, y) => (floor(x), floor(y)),
        _ => (0, 0),
    }
}
