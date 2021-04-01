use deps::parking_lot::RwLock;

use std::{
    collections::{hash_map::DefaultHasher, HashMap, HashSet},
    hash::{Hash, Hasher},
    marker::PhantomData,
    mem::ManuallyDrop,
    ops::DerefMut,
    sync::Arc,
};

use crate::RwArc;

use super::{
    blob_vec::BlobVec,
    component::{Component, ComponentBundle, ComponentDesc, ComponentId},
    Entity,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArchetypeHash(u64);

impl ArchetypeHash {
    pub fn new(components: &[ComponentId]) -> Self {
        use std::iter::*;
        let mut components = components
            .iter()
            .cloned()
            .collect::<HashSet<ComponentId>>() // remove duplicates
            .into_iter()
            .collect::<Vec<ComponentId>>();

        components.sort();
        let mut hasher = DefaultHasher::new();
        Hash::hash_slice(&components, &mut hasher);
        Self(hasher.finish())
    }
    pub fn new_from_hashset(components: &HashSet<ComponentId>) -> Self {
        use std::iter::*;
        let mut components = components // remove duplicates
            .iter()
            .cloned()
            .collect::<Vec<ComponentId>>();

        components.sort();
        let mut hasher = DefaultHasher::new();
        Hash::hash_slice(&components, &mut hasher);
        Self(hasher.finish())
    }
}

#[derive(Clone)]
pub struct ArchetypeDesc {
    id: ArchetypeHash,
    // name: String,
    registered_components: HashSet<ComponentId>,
}

impl ArchetypeDesc {
    pub fn new_from_hashset(components: HashSet<ComponentId>) -> Self {
        Self {
            id: ArchetypeHash::new_from_hashset(&components),
            registered_components: components,
        }
    }

    pub fn id(&self) -> ArchetypeHash {
        self.id
    }
    pub fn registered_components(&self) -> &HashSet<ComponentId> {
        &self.registered_components
    }
}

pub struct ArchetypeStorage {
    // desc: ArchetypeDesc,
    entts: Vec<Entity>,
    columns: HashMap<ComponentId, ArchetypeColumn>,
}

impl ArchetypeStorage {
    pub fn len(&self) -> usize {
        self.entts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn new(
        components: &HashSet<ComponentId>,
        component_descs: &HashMap<ComponentId, ComponentDesc>,
    ) -> Self {
        Self {
            entts: vec![],
            columns: components
                .iter()
                .map(|id| {
                    (
                        *id,
                        ArchetypeColumn::new_from_desc(
                            component_descs
                                .get(&id)
                                .expect("unrecognized component type "),
                        ),
                    )
                })
                .collect(),
        }
    }

    pub fn add_entity(&mut self, entity: Entity, components: impl ComponentBundle) {
        self.entts.push(entity);
        let mut components = components;
        for ii in 0..components.len() {
            let (component_id, component) = components.get_at(ii);
            let storage = self
                .columns
                .get_mut(&component_id)
                .expect("unrecongnized component type sent to archetype");
            unsafe {
                storage.push_untyped(component);
            }
        }
    }

    pub fn get_column(&self, component_id: ComponentId) -> Option<&ArchetypeColumn> {
        self.columns.get(&component_id)
    }
    pub fn get_column_mut(&mut self, component_id: ComponentId) -> Option<&mut ArchetypeColumn> {
        self.columns.get_mut(&component_id)
    }
}

pub struct ArchetypeColumn {
    component_id: ComponentId,
    vector: BlobVec,
}

impl ArchetypeColumn {
    pub fn len(&self) -> usize {
        self.vector.len()
    }
    pub fn is_empty(&self) -> bool {
        self.vector.len() == 0
    }

    pub fn new_from_desc(component_desc: &ComponentDesc) -> Self {
        Self {
            component_id: component_desc.id,
            vector: BlobVec::new_from_layout(component_desc.layout, component_desc.drop_fn),
        }
    }

    /// Inserts the given `component` under the given `entity`. If there already was another
    /// component under the `entity`, it returns that.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn push<T: Component>(&mut self, component: T) {
        debug_assert!(ComponentId::of::<T>() == self.component_id);
        let mut component = ManuallyDrop::new(component);
        self.push_untyped((component.deref_mut() as *mut T).cast())
    }

    /// Adds component to the end of the vector.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure the component is of the type
    /// used to initialize the storage.
    pub unsafe fn push_untyped(&mut self, component: *mut u8) {
        let idx = self.vector.push_uninit();
        self.vector.set_unchecked(idx, component);
    }

    /// # Panics
    /// If the given index is out of bound.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_at_index<T: Component>(&self, idx: usize) -> &T {
        debug_assert!(ComponentId::of::<T>() == self.component_id);
        if idx >= self.len() {
            panic!("index is out of bounds.");
        }
        let raw_ptr: *mut T = self.vector.get_unchecked(idx).cast();
        &(*raw_ptr)
    }

    /// # Panics
    /// If the given index is out of bound.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_at_index_mut<T: Component>(&mut self, idx: usize) -> &mut T {
        debug_assert!(ComponentId::of::<T>() == self.component_id);
        if idx >= self.len() {
            panic!("index is out of bounds.");
        }
        let raw_ptr: *mut T = self.vector.get_unchecked(idx).cast();
        &mut (*raw_ptr)
    }
    pub fn iter<T: Component>(&self) -> ArchetypeColumnIter<'_, T> {
        ArchetypeColumnIter::new(self)
    }
}

/* pub struct ArchetypeIter<'a, T> {
    storage: &'a ArchetypeStorage,
    index: usize,
    phantom: PhantomData<T>,
}
impl<'a, T> ArchetypeIter<'a, T> {
    fn new(storage: &'a ArchetypeStorage) -> Self {
        Self {
            storage,
            index: 0,
            phantom: PhantomData,
        }
    }
}

impl<'a, C1, C2> Iterator for ArchetypeIter<'a, (C1, C2)>
where
    C1: IdentifiedComponent,
    C2: IdentifiedComponent,
{
    type Item = (C1, C2);

    fn next(&mut self) -> Option<Self::Item> {
        if self.index < self.storage.len() {
            unsafe {
                let item = self.storage.get_at_index::<T>(self.index);
                Some(*item)
            }
        } else {
            None
        }
    }
} */

#[allow(dead_code)]
pub struct ArchetypeColumnIter<'a, T> {
    column: &'a ArchetypeColumn,
    index: usize,
    phantom: PhantomData<T>,
}
impl<'a, T> ArchetypeColumnIter<'a, T> {
    fn new(column: &'a ArchetypeColumn) -> Self {
        Self {
            column,
            index: 0,
            phantom: PhantomData,
        }
    }
}

impl<T: Component> Iterator for ArchetypeColumnIter<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        /* if self.index < self.column.len() {
            unsafe {
                let item = self.column.get_at_index::<T>(self.index);
                Some(item)
            }
        } else {
            None
        } */
        todo!()
    }
}

#[derive(Default)]
pub struct ArchetypeMaster {
    archetype_descs: HashMap<ArchetypeHash, ArchetypeDesc>,
    archetype_storages: HashMap<ArchetypeHash, RwArc<ArchetypeStorage>>,
}

impl ArchetypeMaster {
    pub fn new() -> Self {
        Self {
            ..Default::default()
        }
    }
    pub fn set_archetype(&mut self, desc: ArchetypeDesc, storage: ArchetypeStorage) {
        self.archetype_storages
            .insert(desc.id, Arc::new(RwLock::new(storage)));
        self.archetype_descs.insert(desc.id, desc);
    }

    pub fn get_archetype(
        &self,
        hash: ArchetypeHash,
    ) -> Option<(&ArchetypeDesc, RwArc<ArchetypeStorage>)> {
        (self.archetype_descs.get(&hash)).zip(self.archetype_storages.get(&hash).cloned())
    }
    pub fn get_archetype_mut(
        &mut self,
        hash: ArchetypeHash,
    ) -> Option<(&mut ArchetypeDesc, RwArc<ArchetypeStorage>)> {
        (self.archetype_descs.get_mut(&hash)).zip(
            self.archetype_storages
                .get_mut(&hash)
                .map(|arc| arc.clone()),
        )
    }

    pub fn get_archetypes_that_inlcude(
        &self,
        comp_set: &HashSet<ComponentId>,
    ) -> Vec<RwArc<ArchetypeStorage>> {
        let mut out = vec![];
        for (hash, desc) in self.archetype_descs.iter() {
            if desc.registered_components.is_superset(&comp_set) {
                out.push(hash);
            }
        }
        out.into_iter()
            .map(|hash| {
                self.archetype_storages
                    .get(&hash)
                    .cloned()
                    .expect("this shouldn't happen")
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::ecs::query::IdentifiedComponentSet;

    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Vel(u32, u32);

    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Pos(u64, u64);

    use super::*;
    #[test]
    fn archetype_hash_new_ignores_ordering() {
        struct A;
        struct B;
        assert_eq!(
            ArchetypeHash::new(&[ComponentId::of::<A>(), ComponentId::of::<B>()]),
            ArchetypeHash::new(&[ComponentId::of::<B>(), ComponentId::of::<A>()])
        );
    }

    #[test]
    fn add_entity() {
        let entity_1 = Entity(1);
        let entity_1_components = (Pos(1, 2), Vel(3, 4));

        let component_id_set = <(Pos, Vel)>::get_component_id_set();

        // let archetype_desc = ArchetypeDesc::new_from_hashset(component_id_set);
        let component_descs = (&[
            (ComponentId::of::<Pos>(), ComponentDesc::of::<Pos>()),
            (ComponentId::of::<Vel>(), ComponentDesc::of::<Vel>()),
        ][..])
            .into_iter()
            .cloned()
            .collect();

        let mut storage = ArchetypeStorage::new(&component_id_set, &component_descs);
        storage.add_entity(entity_1, entity_1_components.clone());

        assert_eq!(storage.len(), 1);
        let pos_storage = storage.columns.get(&ComponentId::of::<Pos>()).unwrap();
        let vel_storage = storage.columns.get(&ComponentId::of::<Vel>()).unwrap();
        assert_eq!(pos_storage.len(), 1);
        assert_eq!(vel_storage.len(), 1);

        unsafe {
            assert_eq!(pos_storage.get_at_index::<Pos>(0), &entity_1_components.0);
            assert_eq!(vel_storage.get_at_index::<Vel>(0), &entity_1_components.1);
        }
    }
}
