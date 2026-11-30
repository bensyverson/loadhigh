//! Review rv146 of commit 6e199e68 (leaf U88aro): the LIR's cartridge
//! reads back from its JSON, and a program with no `game` writes none.

use ldh_ir::lir::{self, Cartridge, RomLayout};

use crate::support::lower_text;

const BODY: &str = "var x: u8 = 0\nscene S {\n  wait 1\n  x += 1\n}\nstart S\n";

fn lowered(manifest: &str) -> lir::Program {
    lower_text("g", &format!("{manifest}\n{BODY}")).unwrap()
}

#[test]
fn every_cartridge_round_trips_through_json() {
    for (manifest, want) in [
        (
            "game G { target: dmg, edition: 1 }",
            Cartridge {
                layout: RomLayout::Mbc5,
                save_ram: None,
                title: "G".to_owned().into(),
            },
        ),
        (
            "game G { target: dmg, edition: 1, rom: 32k }",
            Cartridge {
                layout: RomLayout::Plain32k,
                save_ram: None,
                title: "G".to_owned().into(),
            },
        ),
        (
            r#"game G { target: dmg, edition: 1, sram: 32768, title: "Ab \"c\"" }"#,
            Cartridge {
                layout: RomLayout::Mbc5,
                save_ram: Some(32768),
                title: r#"Ab "c""#.to_owned().into(),
            },
        ),
    ] {
        let p = lowered(manifest);
        assert_eq!(p.cartridge, want, "{manifest}");
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(
            json.contains("\"cartridge\""),
            !want.is_default(),
            "{manifest}"
        );
        let back: lir::Program = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p, "{manifest}");
    }
}
