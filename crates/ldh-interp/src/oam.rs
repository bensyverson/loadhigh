//! The object table phase 6 shows (04 §7 ▸ Sprites): each visible actor
//! with a sprite placed whole, its frame's objects at `floor(pos) −
//! floor(camera)`, kinds in declaration order and slots in index order;
//! an actor off the screen costs no entry, and the table stops at the
//! first actor whose objects do not all fit the profile's count. Not
//! built: `sprites cycle`'s order, which the interpreter does not run yet
//! (assets.rs ▸ start_settings), so a cycled scene draws in table order.

use gbcli_protocol::Flip;
use ldh_tables::Value;

use crate::art::{Art, ConvertedImage};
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
    pub image: &'g ConvertedImage,
    /// Its first tile in the image's data; an 8x16 object's bottom tile
    /// follows it.
    pub tile: u32,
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
        let tile = self.tile + (dy / 8) as u32;
        self.image.pixel(tile, dx as u8, (dy % 8) as u8)
    }
}

/// The table, in order.
pub fn table<'g>(model: &Model<'_>, world: &World<'_>, art: &'g Art) -> Vec<Object<'g>> {
    let p = model.profile();
    let (w, h) = (
        i32::from(p.screen.width_px()),
        i32::from(p.screen.height_px()),
    );
    let (cx, cy) = camera_px(&world.camera);
    let mut objects = Vec::new();
    for group in &world.groups {
        let def = &model.kinds[group.kind];
        let Some(sprite) = def.sprite else {
            continue;
        };
        let Some(image) = art.images.get(&model.typed.assets[sprite.index()].name) else {
            continue;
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
            let placed = frame_objects(image, frame, at, flip, i32::from(p.oam.object_width));
            let (fw, fh) = frame_px(image, i32::from(p.oam.object_width));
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

/// A sheet's frame size in pixels: frames side by side across it.
fn frame_px(image: &ConvertedImage, object_width: i32) -> (i32, i32) {
    let frames = image.asset.frames.unwrap_or(1).max(1);
    let cols = (image.asset.width / frames) as i32;
    (cols * object_width, image.asset.height as i32 * 8)
}

/// Frame `frame`'s objects at `at`, row by row, left to right in each; a
/// flipped actor mirrors the columns and each object.
fn frame_objects(
    image: &ConvertedImage,
    frame: u32,
    at: (i32, i32),
    flip: bool,
    object_width: i32,
) -> Vec<Object<'_>> {
    let frames = image.asset.frames.unwrap_or(1).max(1);
    let cols = image.asset.width / frames;
    let tall = image.object_tiles();
    let rows = image.asset.height / tall;
    let mut out = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let Some(e) = image.tile_at(frame * cols + c, r) else {
                continue;
            };
            let col = if flip { cols - 1 - c } else { c };
            let (fx, fy) = match e.flip {
                Flip::None => (false, false),
                Flip::X => (true, false),
                Flip::Y => (false, true),
                Flip::Xy => (true, true),
            };
            out.push(Object {
                x: at.0 + col as i32 * object_width,
                y: at.1 + (r * tall * 8) as i32,
                height: (tall * 8) as i32,
                image,
                tile: e.index,
                flip_x: fx != flip,
                flip_y: fy,
            });
        }
    }
    out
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
