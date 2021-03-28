use deps::smartstring::alias::String;

use std::{alloc::Layout, any::type_name, collections::HashMap, mem::ManuallyDrop, ops::DerefMut};

use super::{
    blob_vec::{get_drop_fn, BlobVec},
    Entity,
};

pub trait Component: Send + Sync + 'static {}
impl<T> Component for T where T: Send + Sync + 'static {}

pub trait IdentifiedComponent: Component {
    fn get_component_id() -> Option<ComponentId>;
}
impl<T: Component> IdentifiedComponent for T {
    default fn get_component_id() -> Option<ComponentId> {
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
    pub fn len(&self) -> usize {
        self.vector.len()
    }
    pub fn is_empty(&self) -> bool {
        self.vector.len() == 0
    }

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
        self.insert_untyped(entity, (component.deref_mut() as *mut T).cast())
            .map(|ptr| ptr.cast::<T>().read())
    }

    /// Inserts the given `component` under the given `entity`. If there already was another
    /// component under the `entity`, it returns that.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure the component is of the type
    /// used to initialize the storage.
    pub unsafe fn insert_untyped(&mut self, entity: Entity, component: *mut u8) -> Option<*mut u8> {
        if let Some(idx) = self.entity2comp_map.get(&entity) {
            let idx = *idx;
            if idx >= self.vector.len() {
                panic!(
                    "component index for entity {:?} is out of bounds: this shouldn't happen",
                    entity
                );
            }
            let old = self.vector.swap_value(idx, component);
            Some(old)
        } else {
            let idx = self.vector.push_uninit();
            self.vector.set_unchecked(idx, component);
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
    pub unsafe fn get_for_entity<T: Component>(&self, entity: Entity) -> Option<&T> {
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        self.entity2comp_map.get(&entity).map(|idx| {
            if *idx >= self.vector.len() {
                panic!(
                    "component index for entity {:?} is out of bounds: this shouldn't happen",
                    entity
                );
            }
            let raw_ptr: *mut T = self.vector.get_unchecked(*idx).cast();
            &(*raw_ptr)
        })
    }

    /// Get the component for the given entity.
    /// Returns None if entity not found.
    ///
    /// # Safety
    ///
    /// It is the responsibility of the caller to ensure T is of type used to initialize the
    /// storage.
    pub unsafe fn get_for_entity_mut<T: Component>(&mut self, entity: Entity) -> Option<&mut T> {
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        self.entity2comp_map.get(&entity).map(|idx| {
            if *idx >= self.vector.len() {
                panic!(
                    "component index for entity {:?} is out of bounds: this shouldn't happen",
                    entity
                );
            }
            let raw_ptr: *mut T = self.vector.get_unchecked(*idx).cast();
            &mut (*raw_ptr)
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
        debug_assert!(ComponentId::of::<T>() == self.component_desc.id);
        if idx >= self.vector.len() {
            panic!("index is out of bounds.");
        }
        let raw_ptr: *mut T = self.vector.get_unchecked(idx).cast();
        &mut (*raw_ptr)
    }
}

#[allow(clippy::len_without_is_empty)]
pub trait ComponentBundle {
    fn len(&self) -> usize;
    /// fixme: callers might memcpy non-clone stuff
    fn get_at(&mut self, index: usize) -> (ComponentId, *mut u8);
}

mod comp_bundle_implementations {
    use super::*;

    #[inline]
    fn comp_id_and_mut_u8<T: Component>(comp: &mut T) -> (ComponentId, *mut u8) {
        (ComponentId::of::<T>(), (comp as *mut T).cast())
    }

    impl<C1> ComponentBundle for C1
    where
        C1: Component,
    {
        default fn len(&self) -> usize {
            1
        }
        default fn get_at(&mut self, index: usize) -> (ComponentId, *mut u8) {
            match index {
                0 => (comp_id_and_mut_u8(self)),
                _ => panic!("index out of bounds"),
            }
        }
        /* default fn iterate(&mut self) -> Box<dyn Iterator<Item = (ComponentId, *mut u8)>> {
            Box::new(vec![(ComponentId::of::<C1>(), (self as *mut C1).cast())].into_iter())
        } */
    }

    impl<C1, C2> ComponentBundle for (C1, C2)
    where
        C1: Component,
        C2: Component,
    {
        fn len(&self) -> usize {
            2
        }

        fn get_at(&mut self, index: usize) -> (ComponentId, *mut u8) {
            match index {
                0 => comp_id_and_mut_u8(&mut self.0),
                1 => comp_id_and_mut_u8(&mut self.1),
                _ => {
                    panic!("index out of bounds")
                }
            }
        }
    }

    impl<C1, C2, C3> ComponentBundle for (C1, C2, C3)
    where
        C1: Component,
        C2: Component,
        C3: Component,
    {
        fn len(&self) -> usize {
            3
        }

        fn get_at(&mut self, index: usize) -> (ComponentId, *mut u8) {
            match index {
                0 => comp_id_and_mut_u8(&mut self.0),
                1 => comp_id_and_mut_u8(&mut self.1),
                2 => comp_id_and_mut_u8(&mut self.2),
                _ => {
                    panic!("index out of bounds")
                }
            }
        }
    }
}

#[derive(Default)]
pub struct ComponentMaster {
    pub registered_components: HashMap<ComponentId, ComponentDesc>,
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

    pub fn add_components_for_entity<C: ComponentBundle>(&mut self, entity: Entity, components: C) {
        let mut components = components;
        for ii in 0..components.len() {
            let (component_id, component) = components.get_at(ii);
            let storage = self
                .storages
                .get_mut(&component_id)
                .expect("unrecongnized component type");
            unsafe {
                storage.insert_untyped(entity, component);
            }
        }
    }

    pub fn get_storage<T: Component>(&self) -> Option<&ComponentStorage> {
        self.storages.get(&ComponentId::of::<T>())
    }

    pub fn get_storage_mut<T: Component>(&mut self) -> Option<&mut ComponentStorage> {
        self.storages.get_mut(&ComponentId::of::<T>())
    }
}

#[cfg(test)]
mod test {
    use std::{mem::ManuallyDrop, ops::DerefMut};

    use super::*;
    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Vel(u32, u32);

    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Pos(u64, u64);

    #[test] // works
    fn test_to_mut_u8() {
        let foo = Pos(0, 1);
        // let foo_ptr = to_mut_u8(foo);
        let foo_ptr = (ManuallyDrop::new(foo.clone()).deref_mut() as *mut Pos).cast::<u8>();
        unsafe {
            assert_eq!(foo, foo_ptr.cast::<Pos>().read());
        }
    }

    #[test] // doesn't work
    fn test_to_mut_u8_func() {
        /// this posits that you'll be `drop`ing the value
        /// at some point manually.
        fn to_mut_u8<T>(value: T) -> *mut u8 {
            use std::{mem::ManuallyDrop, ops::DerefMut};
            (ManuallyDrop::new(value).deref_mut() as *mut T).cast::<u8>()
        }

        let foo = Pos(0, 1);
        let foo_ptr = to_mut_u8(foo.clone());
        unsafe {
            assert_eq!(foo, foo_ptr.cast::<Pos>().read());
        }
    }

    #[test]
    fn insert() {
        let mut pos_storage = ComponentStorage::new_from_desc(ComponentDesc::of::<Pos>());
        let entity_1 = Entity(1);
        let comp_1 = Pos(4, 5);
        unsafe {
            pos_storage.insert(entity_1, comp_1.clone());

            println!(
                "{:?}",
                pos_storage.vector.get_unchecked(0).cast::<Pos>().read()
            );

            assert_eq!(
                pos_storage.get_for_entity::<Pos>(entity_1).unwrap(),
                &comp_1
            );
        }
        // component_master.storages.

        // let entity1 = Entity(2);
    }

    #[test]
    #[allow(unused_parens)]
    fn single_tuple_type_id_equivalence_test() {
        let id_1 = ComponentId::of::<Pos>();
        let id_2 = ComponentId::of::<(Pos)>();
        assert_eq!(id_1, id_2);
    }

    #[test]
    fn bundles() {
        let mut bundle = (Pos(4, 5), Pos(6, 7));
        let (_, comp_1_ptr) = ComponentBundle::get_at(&mut bundle, 0);
        unsafe {
            let comp_1_clone = comp_1_ptr.cast::<Pos>().read();
            assert_eq!(bundle.0, comp_1_clone);
        }
    }

    #[test]
    fn add_components_for_entity() {
        let mut component_master = ComponentMaster::default();
        component_master.register_component::<Pos>();
        component_master.register_component::<Vel>();

        let entity_1 = Entity(1);
        let entity_2 = Entity(2);
        let comp_1 = Pos(4, 5);
        let comp_2 = Vel(6, 7);

        component_master.add_components_for_entity(entity_1, comp_1.clone());
        // replace component
        component_master.add_components_for_entity(entity_1, comp_1.clone());

        unsafe {
            let pos_storage = component_master.get_storage::<Pos>().unwrap();
            assert_eq!(pos_storage.len(), 1);
            assert_eq!(
                pos_storage.get_for_entity::<Pos>(entity_1).unwrap(),
                &comp_1
            );
        }

        component_master.add_components_for_entity(entity_2, (comp_1.clone(), comp_2.clone()));

        unsafe {
            let pos_storage = component_master.get_storage::<Pos>().unwrap();
            let vel_storage = component_master.get_storage::<Vel>().unwrap();

            assert_eq!(pos_storage.len(), 2);
            assert_eq!(
                pos_storage.get_for_entity::<Pos>(entity_1).unwrap(),
                &comp_1
            );
            assert_eq!(
                pos_storage.get_for_entity::<Pos>(entity_2).unwrap(),
                &comp_1
            );
            assert_eq!(
                vel_storage.get_for_entity::<Vel>(entity_2).unwrap(),
                &comp_2
            );
        }

        // component_master.storages.

        // let entity1 = Entity(2);
    }
}
//println!("- - - - - marker -- - - - - {:?}", "");
