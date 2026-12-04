//! A model's bones posed without drawing them, as the battles read weapon, hardpoint and effect positions: the bones
//! of the reference's `ModelInstance`, built as `buildModel` builds them headless (`model.js`).
//!
//! Each bone has a place, a turn and a scale against its parent, and from them a matrix against the model's root,
//! worked as three.js's `updateMatrixWorld` works it. The root is taken at rest, with no place or turn: the rules
//! read bones against the model, and the reference reads them so too, through the inverse of the root's matrix.

use std::cell::OnceCell;

use indexmap::IndexMap;

use crate::alo::Model;
use crate::collision::BrokenSkeleton;
use crate::rig::{rig_index, rig_key};
use crate::three::{IDENTITY, Matrix, Quaternion, compose, decompose, multiply};

/// A model's bones and how they stand.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    bones: Vec<PosedBone>,
    /// Bones in an order that puts each parent before its children: those that hang from the root.
    order: Vec<usize>,
    /// Each name in capitals to the last bone so named.
    by_name: IndexMap<String, usize>,
    /// Each part of a body to its bone, made when first asked.
    rig: OnceCell<IndexMap<String, usize>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PosedBone {
    name: String,
    parent: Option<usize>,
    pub position: [f64; 3],
    pub turn: Quaternion,
    pub scale: [f64; 3],
    pub visible: bool,
    /// Hidden by an animation's frames (`animHid`), to be shown again as it was when no animation hides it.
    pub hidden_by_animation: bool,
    /// Whether it showed before an animation first hid it (`baseVis`).
    pub shown_before_animation: Option<bool>,
    rest: Rest,
    world: Matrix,
}

/// A bone as the model's file stands it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rest {
    position: [f64; 3],
    turn: Quaternion,
    scale: [f64; 3],
    visible: bool,
}

/// Where a bone hangs, as `buildModel` hangs it.
#[derive(Clone, Copy, PartialEq)]
enum Hang {
    Root,
    Bone(usize),
    /// Its own parent: three.js will not add it to itself, so it hangs from nothing.
    Nothing,
}

impl Pose {
    /// The bones of a model at rest. A bone whose parent is not one of the bones, or that has no pose, makes the
    /// reference throw: the model is refused. A bone that is its own parent or ancestor hangs from nothing, and its
    /// matrix stays as made, with no place or turn.
    pub fn new(model: &Model) -> Result<Pose, BrokenSkeleton> {
        let count = model.bones.len();
        let mut bones = Vec::with_capacity(count);
        let mut hangs = Vec::with_capacity(count);
        let mut by_name = IndexMap::new();
        for (at, bone) in model.bones.iter().enumerate() {
            let matrix = bone.matrix.ok_or(BrokenSkeleton)?;
            let mut full = IDENTITY;
            for row in 0..3 {
                for column in 0..4 {
                    full[column * 4 + row] = f64::from(matrix[row * 4 + column]);
                }
            }
            let (position, turn, scale) = decompose(&full);
            let rest = Rest { position, turn, scale, visible: bone.visible };
            hangs.push(match usize::try_from(bone.parent) {
                Err(_) => Hang::Root,
                Ok(parent) if parent == at => Hang::Nothing,
                Ok(parent) if parent < count => Hang::Bone(parent),
                Ok(_) => return Err(BrokenSkeleton),
            });
            by_name.insert(bone.name.to_uppercase(), at);
            bones.push(PosedBone {
                name: bone.name.clone(),
                parent: None,
                position,
                turn,
                scale,
                visible: bone.visible,
                hidden_by_animation: false,
                shown_before_animation: None,
                rest,
                world: IDENTITY,
            });
        }
        for (bone, hang) in bones.iter_mut().zip(&hangs) {
            if let Hang::Bone(parent) = hang {
                bone.parent = Some(*parent);
            }
        }
        let mut pose = Pose { bones, order: hanging_order(&hangs), by_name, rig: OnceCell::new() };
        pose.update();
        Ok(pose)
    }

    /// Each bone's matrix against the model from its place, turn and scale (`syncFromBones`, three.js's
    /// `updateMatrixWorld`). A bone that hangs from nothing keeps its matrix.
    pub fn update(&mut self) {
        for &at in &self.order {
            let bone = &self.bones[at];
            let own = compose(bone.position, bone.turn, bone.scale);
            let world = multiply(bone.parent.map_or(&IDENTITY, |parent| &self.bones[parent].world), &own);
            self.bones[at].world = world;
        }
    }

    /// Every bone back as the model's file stands it and shows it (`restPose` in the reference's `sim.js`).
    pub fn rest(&mut self) {
        for bone in &mut self.bones {
            let rest = bone.rest;
            (bone.position, bone.turn, bone.scale) = (rest.position, rest.turn, rest.scale);
            bone.visible = rest.visible;
            bone.hidden_by_animation = !rest.visible;
        }
        self.update();
    }

    pub fn bones(&self) -> &[PosedBone] {
        &self.bones
    }

    /// The bones to stand as wanted: their matrices follow at the next update.
    pub fn bones_mut(&mut self) -> &mut [PosedBone] {
        &mut self.bones
    }

    /// The bone of a name in any case, else the bone that is the part of a body it names (`bone`).
    pub fn bone(&self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        if let Some(&exact) = self.by_name.get(&name.to_uppercase()) {
            return Some(exact);
        }
        let key = rig_key(name)?;
        let rig = self.rig.get_or_init(|| {
            let names: Vec<&str> = self.bones.iter().map(|bone| bone.name.as_str()).collect();
            let parents: Vec<Option<usize>> = self.bones.iter().map(|bone| bone.parent).collect();
            rig_index(&names, &parents)
        });
        rig.get(&key).copied()
    }

    /// The last bone of a name in capitals, as `boneByName` holds it.
    pub(crate) fn named(&self, upper: &str) -> Option<usize> {
        self.by_name.get(upper).copied()
    }
}

impl PosedBone {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The bone it hangs from; none for one on the model's root, or one that hangs from nothing.
    pub fn parent(&self) -> Option<usize> {
        self.parent
    }

    /// Its matrix against the model's root, as of the last update.
    pub fn world(&self) -> &Matrix {
        &self.world
    }

    /// Where it stands against the model's root, as of the last update.
    pub fn place(&self) -> [f64; 3] {
        [self.world[12], self.world[13], self.world[14]]
    }
}

/// The bones that hang from the root, each after its parent; a ring of parents hangs from nothing.
fn hanging_order(hangs: &[Hang]) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        Not,
        Walking,
        Hangs,
        Loose,
    }
    let mut seen = vec![Seen::Not; hangs.len()];
    let mut order = Vec::new();
    for start in 0..hangs.len() {
        let mut chain = Vec::new();
        let mut at = start;
        let hangs_from_root = loop {
            match seen[at] {
                Seen::Hangs => break true,
                Seen::Loose | Seen::Walking => break false,
                Seen::Not => {}
            }
            seen[at] = Seen::Walking;
            chain.push(at);
            match hangs[at] {
                Hang::Root => break true,
                Hang::Nothing => break false,
                Hang::Bone(parent) => at = parent,
            }
        };
        for &bone in chain.iter().rev() {
            seen[bone] = if hangs_from_root { Seen::Hangs } else { Seen::Loose };
            if hangs_from_root {
                order.push(bone);
            }
        }
    }
    order
}
