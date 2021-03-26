use deps::smartstring::alias::String;

use core::panic;
use std::{
    alloc::Layout,
    any::type_name,
    collections::HashMap,
    mem::ManuallyDrop,
    ops::{AddAssign, DerefMut, Index},
};

use super::{
    blob_vec::{get_drop_fn, BlobVec},
    Entity,
};

pub trait Component: Send + Sync + 'static + Sized {}
impl<T> Component for T where T: Send + Sync + 'static + Sized {}

pub trait IdentifiedComponent {
    fn get_component_id() -> Option<ComponentId>;
}
impl<T> IdentifiedComponent for T
where
    T: Component,
{
    fn get_component_id() -> Option<ComponentId> {
        Some(ComponentId::of::<T>())
    }
}

pub type ComponentId = std::any::TypeId;

#[derive(Debug, Clone)]
pub struct ComponentDesc {
    pub id: ComponentId,
    pub name: String,
    pub layout: Layout,
    pub drop_fn: unsafe fn(*mut u8),
}
impl ComponentDesc {
    pub fn of<T: Component>() -> Self {
        Self {
            id: ComponentId::of::<T>(),
            name: type_name::<T>().into(),
            layout: Layout::new::<T>(),
            drop_fn: get_drop_fn::<T>(),
        }
    }
}

pub struct ComponentStorage {
    component_desc: ComponentDesc,
    entity2comp_map: HashMap<Entity, usize>,
    comp2entity_map: Vec<Entity>, // this is synchroinzed with the content of the BlobVec
    vector: BlobVec,
}

impl ComponentStorage {
    pub fn new_from_desc(component_desc: ComponentDesc) -> Self {
        Self {
            vector: BlobVec::new_from_layout(component_desc.layout, component_desc.drop_fn),
            component_desc,
            entity2comp_map: HashMap::new(),
            comp2entity_map: vec![],
        }
    }

    /// Gets the index for the component associated with the given entity.
    pub fn get_index_for_entity(&self, entity: &Entity) -> Option<usize> {
        self.entity2comp_map.get(entity).copied()
    }

    /// Inserts the given `component` under the given `entity`. If there already was another
    /// component under the `entity`, it returns that.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn insert<T: Component>(&mut self, entity: Entity, component: T) -> Option<T> {
        let mut component = ManuallyDrop::new(component);
        if let Some(idx) = self.entity2comp_map.get(&entity) {
            let idx = *idx;
            if idx >= self.vector.len() {
                panic!(
                    "component index for entity {:?} is out of bounds: this shouldn't happen",
                    entity
                );
            }
            let old = self
                .vector
                .swap_value(idx, (component.deref_mut() as *mut T).cast());
            Some(old.cast::<T>().read())
        } else {
            let idx = self.vector.push_uninit();
            self.vector
                .set_unchecked(idx, (component.deref_mut() as *mut T).cast::<u8>());
            self.entity2comp_map.insert(entity, idx);
            self.comp2entity_map.push(entity);
            None
        }
    }

    /// Get the component for the given entity.
    /// Returns None if entity not found.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_for_entity<T: Component>(&self, entity: &Entity) -> Option<&T> {
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        self.entity2comp_map.get(entity).map(|idx| {
            if *idx >= self.vector.len() {
                panic!(
                    "component index for entity {:?} is out of bounds: this shouldn't happen",
                    entity
                );
            }
            *self.vector.get_unchecked(*idx).cast()
        })
    }

    /// Get the component for the given entity.
    /// Returns None if entity not found.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_for_entity_mut<T: Component>(&self, entity: &Entity) -> Option<&mut T> {
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        self.entity2comp_map.get(entity).map(|idx| {
            if *idx >= self.vector.len() {
                panic!(
                    "component index for entity {:?} is out of bounds: this shouldn't happen",
                    entity
                );
            }
            &mut *self.vector.get_unchecked(*idx).cast()
        })
    }

    /// # Panics
    /// If the given index is out of bound.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_at_index<T: Component>(&self, idx: usize) -> &T {
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        if idx >= self.vector.len() {
            panic!("index is out of bounds.");
        }
        *self.vector.get_unchecked(idx).cast()
    }

    /// # Panics
    /// If the given index is out of bound.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_at_index_mut<T: Component>(&mut self, idx: usize) -> &mut T {
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        if idx >= self.vector.len() {
            panic!("index is out of bounds.");
        }
        &mut *self.vector.get_unchecked(idx).cast()
    }
}

#[derive(Default)]
pub struct ComponentMaster {
    registered_components: HashMap<ComponentId, ComponentDesc>,
    storages: HashMap<ComponentId, ComponentStorage>,
}

impl ComponentMaster {
    pub fn register_component<T: Component>(&mut self) {
        let desc = ComponentDesc::of::<T>();
        if self.registered_components.contains_key(&desc.id) {
            panic!("Component of type {} already registered.", desc.name);
        }
        let storage = ComponentStorage::new_from_desc(desc.clone());
        self.storages.insert(desc.id, storage);
        self.registered_components.insert(desc.id, desc);
    }
}
