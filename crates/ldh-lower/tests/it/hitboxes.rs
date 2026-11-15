//! Each kind's collision box, which phase 4's overlap test reads (leaf
//! emtvDw): the sprite's own box with no `hitbox`; a declared box at its
//! `at`; with no `at`, bottom-centered in the sprite, floor-divided, as
//! the interpreter places it (ldh-interp model.rs ▸ hitbox).

use ldh_ir::lir::Hitbox;

use crate::support::{kind, lower, lower_text};

#[test]
fn an_actor_with_no_hitbox_collides_by_its_sprite_box() {
    let p = lower("r19-hit");
    let want = Hitbox {
        x: 0,
        y: 0,
        w: 8,
        h: 8,
    };
    assert_eq!(kind(&p, "H").hitbox, want);
    assert_eq!(kind(&p, "J").hitbox, want);
}

#[test]
fn a_declared_hitbox_sits_at_its_at_or_bottom_centered() {
    let text = "game G { target: dmg, edition: 1 }\n\
        actor P 16x16 hitbox 12x15 { loop { yield } }\n\
        actor Q 16x16 hitbox 7x4 at (1, 2) { loop { yield } }\n\
        actor R 8x8 hitbox 3x8 { loop { yield } }\n\
        scene S {\n spawn P\n spawn Q\n spawn R\n loop { yield }\n}\n\
        start S\n";
    let p = lower_text("boxes.ldh", text).unwrap();
    assert_eq!(
        kind(&p, "P").hitbox,
        Hitbox {
            x: 2,
            y: 1,
            w: 12,
            h: 15
        }
    );
    assert_eq!(
        kind(&p, "Q").hitbox,
        Hitbox {
            x: 1,
            y: 2,
            w: 7,
            h: 4
        }
    );
    assert_eq!(
        kind(&p, "R").hitbox,
        Hitbox {
            x: 2,
            y: 0,
            w: 3,
            h: 8
        }
    );
}
