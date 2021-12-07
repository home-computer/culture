//! A copy of bevy_transform except in double presicion

use deps::*;

use bevy::ecs::{
    self as bevy_ecs,
    prelude::*,
    system::{Command, EntityCommands},
};
use serde::{self, Deserialize, Serialize};
use smallvec::{smallvec, SmallVec};

use std::{
    collections::HashMap,
    ops::{Deref, DerefMut, Index, IndexMut},
};

use crate::{
    math::{DMat4, DQuat, DVec3},
    AppBevy, CoreStage, Plugin,
};
macro_rules! impl_transform {
    ($type_name:ident) => {
        impl $type_name {
            #[inline]
            pub fn from_4x4_matrix(matrix: impl Into<DMat4>) -> Self {
                let matrix: DMat4 = matrix.into();
                let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
                Self {
                    scale,
                    rotation,
                    translation,
                }
            }

            #[inline]
            pub fn to_dmat(&self) -> DMat4 {
                DMat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
            }

            // TODO: research this
            /// Returns a [`Vec3`] of this [`Transform`] applied to `value`.
            #[inline]
            pub fn mul_vec3(&self, mut value: DVec3) -> DVec3 {
                value = self.rotation * value;
                value = self.scale * value;
                value += self.translation;
                value
            }

            /// Multiplies `self` with `transform` component by component, returning the
            /// resulting [`Transform`]
            #[inline]
            pub fn mul_transform(&self, transform: Transform) -> Self {
                let translation = self.mul_vec3(transform.translation);
                let rotation = self.rotation * transform.rotation;
                let scale = self.scale * transform.scale;
                Self {
                    translation,
                    rotation,
                    scale,
                }
            }
        }

        impl Default for $type_name {
            #[inline]
            fn default() -> Self {
                Self {
                    translation: DVec3::ZERO,
                    rotation: DQuat::IDENTITY,
                    scale: DVec3::ONE,
                }
            }
        }

        #[allow(clippy::from_over_into)]
        impl Into<DMat4> for $type_name {
            #[inline]
            fn into(self) -> DMat4 {
                self.to_dmat()
            }
        }

        impl From<DMat4> for $type_name {
            #[inline]
            fn from(matrix: DMat4) -> Self {
                Self::from_4x4_matrix(matrix)
            }
        }
    };
}

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize, Component)]
#[serde(crate = "self::serde")]
pub struct Transform {
    pub translation: DVec3,
    pub rotation: DQuat,
    pub scale: DVec3,
}
impl_transform!(Transform);

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize, Component)]
#[serde(crate = "self::serde")]
/// Don't ever manually modify components of this type.
pub struct GlobalTransform {
    pub translation: DVec3,
    pub rotation: DQuat,
    pub scale: DVec3,
}
impl_transform!(GlobalTransform);

impl From<Transform> for GlobalTransform {
    #[inline]
    fn from(
        Transform {
            translation,
            scale,
            rotation,
        }: Transform,
    ) -> Self {
        GlobalTransform {
            translation,
            rotation,
            scale,
        }
    }
}
impl From<&Transform> for GlobalTransform {
    #[inline]
    fn from(
        Transform {
            translation,
            scale,
            rotation,
        }: &Transform,
    ) -> Self {
        GlobalTransform {
            translation: *translation,
            rotation: *rotation,
            scale: *scale,
        }
    }
}
impl From<GlobalTransform> for Transform {
    #[inline]
    fn from(
        GlobalTransform {
            translation,
            scale,
            rotation,
        }: GlobalTransform,
    ) -> Self {
        Transform {
            translation,
            rotation,
            scale,
        }
    }
}

impl From<&GlobalTransform> for Transform {
    #[inline]
    fn from(
        GlobalTransform {
            translation,
            scale,
            rotation,
        }: &GlobalTransform,
    ) -> Self {
        Transform {
            translation: *translation,
            rotation: *rotation,
            scale: *scale,
        }
    }
}

#[derive(Debug, Clone, Copy, Component)]
pub struct Parent {
    entity_id: Entity,
}
impl From<Entity> for Parent {
    fn from(entity_id: Entity) -> Self {
        Self { entity_id }
    }
}

impl Parent {
    pub fn id(&self) -> Entity {
        self.entity_id
    }
}
/*
#[derive(Debug, Clone, Copy)]
pub struct PreviousParent {
    entity_id: Entity,
}
impl From<Entity> for PreviousParent {
    fn from(entity_id: Entity) -> Self {
        Self { entity_id }
    }
}

impl PreviousParent {
    pub fn id(&self) -> Entity {
        self.entity_id
    }
}
 */
#[derive(Debug, Clone, Component)]
/// Not meant for manual construction.
/// The heirarchy maintainance system will add it where appropriate. Watch out for the frame delays!
pub struct Children {
    entity_ids: SmallVec<[Entity; 8]>,
}

impl Children {
    pub fn iter(&self) -> std::slice::Iter<'_, Entity> {
        self.entity_ids.iter()
    }
}

impl Deref for Children {
    type Target = SmallVec<[Entity; 8]>;

    fn deref(&self) -> &Self::Target {
        &self.entity_ids
    }
}

impl DerefMut for Children {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.entity_ids
    }
}

impl Index<usize> for Children {
    type Output = Entity;

    fn index(&self, index: usize) -> &Self::Output {
        &self.entity_ids[index]
    }
}

impl IndexMut<usize> for Children {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.entity_ids[index]
    }
}
/*
#[derive(Bundle)]
pub struct TransformBundle {
    pub transform: Transform,
    pub global_transform: GlobalTransform,
}

impl TransformBundle {
    pub fn new(transform: Transform) -> TransformBundle {
        TransformBundle {
            global_transform: transform.clone().into(),
            transform,
        }
    }
} */

pub struct TransformPlugin;

impl Plugin for TransformPlugin {
    fn build(&self, app: &mut AppBevy) {
        app /* .add_startup_system(
                crate::StartupStage::PostStartup,
                systems::sync_children_parent_components.system(),
            ) */
            .add_late_update_system(Self::transform_propagate_system.system());
        app.schedule.add_system_to_stage(
            CoreStage::Last,
            Self::sync_children_parent_components.system(),
        );
    }
}

impl TransformPlugin {
    // since we don't allow adding Children components manually
    // we don't need to handle the case of where they're removed
    #[allow(clippy::type_complexity)]
    fn sync_children_parent_components(
        mut commands: Commands,
        de_parented: RemovedComponents<Parent>,
        mut queries: QuerySet<(
            QueryState<&mut Children>,                       // all parents
            QueryState<(Entity, &Parent), (Added<Parent>,)>, // new children
            QueryState<(Entity, &Children), (Changed<Children>,)>, // modified parents
                                                             // Query<(Entity,), Without<Parent>>,                         // orphaned children
        )>,
    ) {
        // remove deparented children from the `Children` set of their parenets
        {
            let mut all_parents = queries.q0();
            for entt in de_parented.iter() {
                if let Ok(mut children_set) = all_parents.get_mut(entt) {
                    children_set.retain(|e| *e != entt);
                }
            }
        }
        // add newly parented children to the `Children` set of their parents
        {
            let mut newly_parented: HashMap<Entity, SmallVec<[Entity; 8]>> = HashMap::new();
            for (new_child, parent) in queries.q1().iter() {
                newly_parented
                    .entry(parent.id())
                    .or_insert_with(|| smallvec![])
                    .push(new_child);
            }
            for (parent, new_children) in newly_parented.into_iter() {
                if let Ok(mut children_set) = queries.q0().get_mut(parent) {
                    debug_assert!(new_children.iter().all(|e| !children_set.contains(e)));
                    children_set.extend(new_children.iter().cloned());
                } else {
                    commands.entity(parent).insert(Children {
                        entity_ids: new_children,
                    });
                }
            }
        }
        // add `Parent` component to the children of all new parents
        for (parent, children) in queries.q2().iter() {
            for child in children.iter() {
                commands.entity(*child).insert(Parent::from(parent));
            }
        }
    }

    /* pub fn update_global_transform(
        mut root_entts: Query<
            (
                &Transform,
                &mut GlobalTransform,
                Option<&Children>,
                ChangeTrackers<Transform>,
            ),
            Without<Parent>,
        >,
        mut xform_query: Query<(&Transform, &mut GlobalTransform, ChangeTrackers<Transform>)>,
        children_query: Query<&Children>,
    ) {
        for (root_xform, mut root_global_xform, children_opt, change_tracker) in
            root_entts.iter_mut()
        {
            if change_tracker.is_changed() {
                root_global_xform.translation = root_xform.translation;
                root_global_xform.rotation = root_xform.rotation;
                root_global_xform.scale = root_xform.scale;
            }
            if let Some(children) = children_opt {
                for child in children.iter() {
                    update_global_transform_recursive(
                        *child,
                        &root_global_xform,
                        &mut xform_query,
                        &children_query,
                    );
                }
            }
        }
        fn update_global_transform_recursive(
            self_entt: Entity,
            parent_xform: &GlobalTransform,
            xform_query: &mut Query<(&Transform, &mut GlobalTransform, ChangeTrackers<Transform>)>,
            children_query: &Query<&Children>,
        ) {
            let (current_xform, mut current_global, is_changed) =
                xform_query.get_mut(self_entt).unwrap();
            if is_changed.is_changed(){

            }
        }
    } */

    /// Update [`GlobalTransform`] component of entities based on entity hierarchy and
    /// [`Transform`] component.
    fn transform_propagate_system(
        mut root_query: Query<
            (Entity, Option<&Children>, &Transform, &mut GlobalTransform),
            Without<Parent>,
        >,
        mut transform_query: Query<(&Transform, &mut GlobalTransform), With<Parent>>,
        changed_transform_query: Query<Entity, Changed<Transform>>,
        children_query: Query<Option<&Children>, (With<Parent>, With<GlobalTransform>)>,
    ) {
        for (entity, children, transform, mut global_transform) in root_query.iter_mut() {
            let mut changed = false;
            if changed_transform_query.get(entity).is_ok() {
                *global_transform = GlobalTransform::from(transform.clone());
                changed = true;
            }

            if let Some(children) = children {
                for child in children.iter() {
                    propagate_recursive(
                        &global_transform,
                        &changed_transform_query,
                        &mut transform_query,
                        &children_query,
                        *child,
                        changed,
                    );
                }
            }
        }

        fn propagate_recursive(
            parent: &GlobalTransform,
            changed_transform_query: &Query<Entity, Changed<Transform>>,
            transform_query: &mut Query<(&Transform, &mut GlobalTransform), With<Parent>>,
            children_query: &Query<Option<&Children>, (With<Parent>, With<GlobalTransform>)>,
            entity: Entity,
            mut changed: bool,
        ) {
            changed |= changed_transform_query.get(entity).is_ok();

            let global_matrix = {
                if let Ok((transform, mut global_transform)) = transform_query.get_mut(entity) {
                    if changed {
                        *global_transform = parent.mul_transform(transform.clone());
                    }
                    global_transform.clone()
                } else {
                    return;
                }
            };

            if let Ok(Some(children)) = children_query.get(entity) {
                for child in children.iter() {
                    propagate_recursive(
                        &global_matrix,
                        changed_transform_query,
                        transform_query,
                        children_query,
                        *child,
                        changed,
                    );
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct DespawnRecursive {
    entity: Entity,
}

fn despawn_with_children_recursive(world: &mut World, entity: Entity) {
    fn despawn_with_children_recursive_inner(world: &mut World, entity: Entity) {
        if let Some(mut children) = world.get_mut::<Children>(entity) {
            for e in std::mem::take(&mut children.entity_ids) {
                despawn_with_children_recursive(world, e);
            }
        }

        if !world.despawn(entity) {
            deps::tracing::debug!("Failed to despawn entity {:?}", entity);
        }
    }

    // first, make the entity's own parent forget about it
    if let Some(parent) = world.get::<Parent>(entity).cloned() {
        if let Some(mut children) = world.get_mut::<Children>(parent.id()) {
            children.retain(|c| *c != entity);
        }
    }

    // then despawn the entity and all of its children
    despawn_with_children_recursive_inner(world, entity);
}

impl Command for DespawnRecursive {
    fn write(self, world: &mut World) {
        despawn_with_children_recursive(world, self.entity);
    }
}

pub trait DespawnRecursiveExt {
    /// Despawns the provided entity and its children.
    fn despawn_recursive(&mut self);
}

impl<'w, 's, 'a> DespawnRecursiveExt for EntityCommands<'w, 's, 'a> {
    /// Despawns the provided entity and its children.
    fn despawn_recursive(&mut self) {
        let entity = self.id();
        self.commands().add(DespawnRecursive { entity });
    }
}
