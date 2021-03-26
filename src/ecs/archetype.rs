/* #![allow(unused_parens)]

use deps::{
    downcast_rs::{impl_downcast, Downcast},
    smartstring::alias::String,
};

use std::{
    collections::{hash_map::DefaultHasher, HashMap, HashSet},
    hash::{Hash, Hasher},
    ops::DerefMut,
};

use super::{
    component::{Component, ComponentId},
    Entity,
};

pub trait Archetype {
    type Layout: Component;
    fn get_hash() -> ArchetypeHash {
        ArchetypeHash::new_from_hashset(&Self::get_component_set())
    }
    fn get_component_set() -> HashSet<ComponentId>;
    fn make_store() -> Box<dyn ArchetypeStore<Layout = Self::Layout>>;
}

impl<C1: Component> Archetype for (C1) {
    default type Layout = (C1);

    default fn get_component_set() -> HashSet<ComponentId> {
        HashSet::with_capacity(0)
    }

    default fn make_store() -> Box<dyn ArchetypeStore<Layout = Self::Layout>> {
        Box::new(EntitiesW1C::new())
    }
}

impl<C1, C2> Archetype for (C1, C2)
where
    C1: Component,
    C2: Component,
{
    type Layout = (C1, C2);

    fn get_component_set() -> HashSet<ComponentId> {
        HashSet::with_capacity(0)
    }

    fn make_store() -> Box<dyn ArchetypeStore<Layout = Self::Layout>> {
        Box::new(EntitiesW2C::new())
    }
}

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

pub struct ArchetypeDesc {
    id: ArchetypeHash,
    name: String,
    registered_components: HashSet<ComponentId>,
}

impl ArchetypeDesc {
    pub fn id(&self) -> ArchetypeHash {
        self.id
    }
    pub fn name(&self) -> &String {
        &self.name
    }
    pub fn registered_components(&self) -> &HashSet<ComponentId> {
        &self.registered_components
    }
}

#[derive(Default)]
pub struct ArchetypeMaster {
    archetype_descs: HashMap<ArchetypeHash, ArchetypeDesc>,
    archetype_stores: HashMap<ArchetypeHash, Box<dyn ArchetypeStore<Layout = dyn Component>>>,
}

impl ArchetypeMaster {
    pub fn new() -> Self {
        Self {
            ..Default::default()
        }
    }
    pub fn add_entity<T: Component>(&mut self, entity: Entity, components: T) {
        todo!();
    }
}

pub trait ArchetypeStore: Downcast {
    type Layout: Component;
    fn add_entity(&mut self, entity: Entity, components: Self::Layout);
}
impl_downcast!(ArchetypeStore assoc Layout where Layout: Component);

pub use archetype_stores::*;
#[allow(clippy::clippy::new_without_default)]
mod archetype_stores {
    use super::*;

    macro_rules! impl_common_archetype_store_methods {
        ($t:ty) => {
            pub fn new() -> Self {
                Self { entities: vec![] }
            }
        };
    }
    macro_rules! impl_common_archetype_store_trait_methods {
        ($t:ty) => {
            fn add_entity(&mut self, entity: Entity, components: Self::Layout) {
                self.entities.push((entity, components));
            }
        };
    }
    macro_rules! impl_common_archetype_store_traits {
        ($t:ty) => {
            impl Default for $t {
                fn default() -> Self {
                    Self::new()
                }
            }
        };
    }

    pub use entity_w0c::*;
    mod entity_w0c {
        use super::*;
        pub struct EntitiesW0C {
            entities: Vec<(Entity, ())>,
        }
        impl EntitiesW0C {
            impl_common_archetype_store_methods!(EntitiesW0C);
        }
        impl_common_archetype_store_traits!(EntitiesW0C);
        impl ArchetypeStore for EntitiesW0C {
            type Layout = ();
            impl_common_archetype_store_trait_methods!(EntitiesW0C);
        }
    }

    pub use entity_w1c::*;
    mod entity_w1c {
        use super::*;
        pub struct EntitiesW1C<C1: Component> {
            entities: Vec<(Entity, (C1))>,
        }
        impl<C1: Component> EntitiesW1C<C1> {
            impl_common_archetype_store_methods!(EntitiesW0C);
        }
        impl<C1> ArchetypeStore for EntitiesW1C<C1>
        where
            C1: Component,
        {
            type Layout = (C1);
            impl_common_archetype_store_trait_methods!(EntitiesW1C);
        }
    }

    pub use entity_w2c::*;
    mod entity_w2c {
        use super::*;

        pub struct EntitiesW2C<C1, C2>
        where
            C1: Component,
            C2: Component,
        {
            entities: Vec<(Entity, (C1, C2))>,
        }
        impl<C1, C2> EntitiesW2C<C1, C2>
        where
            C1: Component,
            C2: Component,
        {
            impl_common_archetype_store_methods!(EntitiesW0C);
        }

        impl<C1, C2> ArchetypeStore for EntitiesW2C<C1, C2>
        where
            C1: Component,
            C2: Component,
        {
            type Layout = (C1, C2);
            impl_common_archetype_store_trait_methods!(EntitiesW2C);
        }
    }
}

#[cfg(test)]
mod test {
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
}
 */
