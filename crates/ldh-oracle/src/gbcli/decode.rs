//! A boundary's read values decoded into the record the ROM's state
//! gives.

use std::collections::{BTreeMap, BTreeSet};

use ldh_ir::{ActorRecord, Camera, FieldType, RawValue, Stream, TraceRecord};

use super::HarnessError;
use super::drain;
use super::plan::{FieldRead, Plan, actor_parts, layout, look_parts, owner_parts, width};
use crate::owner_of;

impl Plan {
    /// A boundary's read values as the record the ROM's state gives.
    pub fn decode(&self, values: &[i64]) -> Result<TraceRecord, HarnessError> {
        if values.len() != self.read_count() {
            return Err(HarnessError::Pipe(format!(
                "{} read values where the layout reads {}",
                values.len(),
                self.read_count()
            )));
        }
        let bytes: Vec<u8> = values
            .iter()
            .map(|&v| {
                u8::try_from(v).map_err(|_| HarnessError::Pipe(format!("read {v}, not a byte")))
            })
            .collect::<Result<_, _>>()?;
        // The bank shadow is read last (Plan::reads).
        let bank = self.bank.and_then(|_| bytes.last()).map(|&b| u16::from(b));
        let mut rest = bytes.as_slice();
        let mut take = |n: usize| {
            let (head, tail) = rest.split_at(n);
            rest = tail;
            head
        };
        let mut decoded: Vec<(&FieldRead, Decoded)> = Vec::new();
        for f in &self.fields {
            let b = take(width(&f.ty));
            let v = match &f.ty {
                FieldType::Enum(members) => Decoded::Name(
                    members
                        .get(usize::from(b[0]))
                        .cloned()
                        .unwrap_or_else(|| format!("<enum index {}>", b[0])),
                ),
                FieldType::Scalar(s) => {
                    Decoded::Int(s.from_le_bytes(b).unwrap_or_else(|| RawValue::from(b[0])))
                }
            };
            decoded.push((f, v));
        }
        // A union payload field is in the record only while every tag it
        // waits on, its own and those above it, holds its variant; its
        // tag comes before it (Plan::new).
        let mut present: BTreeMap<&str, Option<RawValue>> = BTreeMap::new();
        decoded.retain(|(f, v)| {
            let value = match v {
                Decoded::Int(i) => Some(*i),
                Decoded::Name(_) => None,
            };
            let keep = f.when.as_ref().is_none_or(|w| {
                w.chain().all(|(field, is)| {
                    present
                        .get(field)
                        .is_some_and(|t| *t == Some(i64::from(is)))
                })
            });
            // Only a tag some field waits on is looked up (a record of an
            // array's thousands of leaves holds few).
            if keep && f.tag {
                present.insert(f.path.as_str(), value);
            }
            keep
        });
        let live: BTreeMap<&str, bool> = self
            .live
            .iter()
            .map(|(owner, _)| {
                let k = take(1)[0];
                (owner.as_str(), k != 0 && k & 0x80 == 0)
            })
            .collect();
        let mut rec = TraceRecord {
            actors: Vec::new(),
            at: BTreeMap::new(),
            bands: None,
            budget: None,
            camera: Camera::default(),
            canvases: None,
            display: None,
            maps: None,
            measured: None,
            music: None,
            pools: BTreeMap::new(),
            rng: BTreeMap::new(),
            scene: String::new(),
            scene_fields: BTreeMap::new(),
            sound: None,
            stream: None,
            tick: 0,
            vars: BTreeMap::new(),
            wrote: None,
        };
        let mut actors: BTreeMap<&str, usize> = BTreeMap::new();
        for (f, v) in decoded {
            let path = f.path.as_str();
            let int = || match &v {
                Decoded::Int(i) => Ok(*i),
                Decoded::Name(_) => Err(layout(format!(
                    "`{path}` is an enum; its place holds a number"
                ))),
            };
            let narrow = |i: RawValue| {
                HarnessError::Pipe(format!("`{path}` read {i}, too wide for the record"))
            };
            if let Some(owner) = owner_of(path) {
                if live.get(owner) == Some(&false) {
                    continue;
                }
                let (kind, slot) = owner_parts(path).expect("checked by Plan::new");
                let i = *actors.entry(owner).or_insert_with(|| {
                    rec.actors.push(ActorRecord {
                        fields: BTreeMap::new(),
                        generation: 0,
                        kind: kind.to_owned(),
                        slot,
                    });
                    rec.actors.len() - 1
                });
                let field = &path[owner.len() + 1..];
                let i64v = int()?;
                if field == "gen" {
                    rec.actors[i].generation = u8::try_from(i64v).map_err(|_| narrow(i64v))?;
                } else {
                    rec.actors[i].fields.insert(field.to_owned(), i64v);
                }
                continue;
            }
            if let Some((sprite, part)) = look_parts(path) {
                let Decoded::Name(variant) = v else {
                    unreachable!("checked by Plan::new")
                };
                rec.stream
                    .get_or_insert_with(Stream::default)
                    .sprites
                    .entry(sprite.to_owned())
                    .or_default()
                    .variants
                    .insert(part.to_owned(), variant);
                continue;
            }
            match path {
                "scene" => {
                    rec.scene = match &v {
                        Decoded::Name(n) => n.clone(),
                        Decoded::Int(i) => i.to_string(),
                    }
                }
                "music.song" | "music.state" => {
                    let Decoded::Name(name) = &v else {
                        unreachable!("checked by Plan::new")
                    };
                    let m = rec.music.get_or_insert(ldh_ir::MusicRecord {
                        song: None,
                        state: ldh_ir::MusicState::Stopped,
                    });
                    if path == "music.song" {
                        m.song = (name != "none").then(|| name.clone());
                    } else {
                        m.state = ldh_ir::MusicState::ALL
                            .into_iter()
                            .find(|s| s.name() == name)
                            .ok_or_else(|| layout(format!("`{path}` names no state {name}")))?;
                    }
                }
                "ticks" => {
                    let i = int()?;
                    rec.tick = u32::try_from(i).map_err(|_| narrow(i))?;
                }
                "camera.x" | "camera.y" => {
                    let FieldType::Scalar(s) = &f.ty else {
                        unreachable!("checked by Plan::new")
                    };
                    let v = drain::camera_raw(*s, int()?);
                    if path == "camera.x" {
                        rec.camera.x = v;
                    } else {
                        rec.camera.y = v;
                    }
                }
                _ => {
                    let (group, name) = path.split_once('.').expect("checked by Plan::new");
                    let i = int()?;
                    match group {
                        "vars" => {
                            rec.vars.insert(name.to_owned(), i);
                        }
                        "scene_fields" => {
                            rec.scene_fields.insert(name.to_owned(), i);
                        }
                        "pools" => {
                            rec.pools
                                .insert(name.to_owned(), u32::try_from(i).map_err(|_| narrow(i))?);
                        }
                        "rng" => {
                            rec.rng
                                .insert(name.to_owned(), u16::try_from(i).map_err(|_| narrow(i))?);
                        }
                        _ => {
                            let (map, cell) = name
                                .split_once('.')
                                .ok_or_else(|| layout(format!("`{path}` names no map cell")))?;
                            rec.maps
                                .get_or_insert_with(BTreeMap::new)
                                .entry(map.to_owned())
                                .or_default()
                                .insert(cell.to_owned(), i);
                        }
                    }
                }
            }
        }
        // An actor live by its kind byte is in the record even when the
        // layout maps none of its fields, so comparison sees it live.
        for (owner, is_live) in &live {
            if *is_live && !actors.contains_key(owner) {
                let (kind, slot) = actor_parts(owner).expect("checked by Plan::new");
                rec.actors.push(ActorRecord {
                    fields: BTreeMap::new(),
                    generation: 0,
                    kind: kind.to_owned(),
                    slot,
                });
            }
        }
        // A pool mapped to memory keeps the byte read there; its count is
        // compared beside it (`Scope::counted`).
        for (name, owners) in &self.pools {
            if self.maps(&format!("pools.{name}")) {
                continue;
            }
            let n = owners
                .iter()
                .filter(|o| live.get(o.as_str()) == Some(&true))
                .count();
            rec.pools.insert(name.clone(), n as u32);
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for t in &self.trails {
            let b = take(2);
            let wanted = !t.by_scene
                || t.key == rec.scene
                || (t.key == "*" && !seen.contains(t.owner.as_str()));
            if !wanted {
                continue;
            }
            seen.insert(&t.owner);
            if let Some(label) = self.symbols.label_in(bank, b[0], b[1]) {
                rec.at
                    .entry(t.owner.clone())
                    .or_default()
                    .insert(t.key.clone(), label);
            }
        }
        if !self.display.is_empty() {
            rec.display = Some(drain::decode_display(&self.display, |n| take(n).to_vec()));
        }
        if !self.measured.is_empty() {
            rec.measured = Some(drain::decode_measured(&self.measured, rec.tick, |n| {
                take(n).to_vec()
            }));
        }
        Ok(rec)
    }
}

enum Decoded {
    Int(RawValue),
    Name(String),
}
