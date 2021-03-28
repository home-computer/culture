use std::collections::HashSet;

use super::component::{ComponentId, IdentifiedComponent};

/* pub trait Query<T>: IdentifiedComponentSet {
    fn get_archetype_storage() -> Box<dyn ArchetypeStore<Components = T>> {
        Box::new(EntitiesW1C::new())
    }
}
 */
pub trait IdentifiedComponentSet {
    fn get_component_id_set_from_value<T: IdentifiedComponentSet>(
        _value: &T,
    ) -> HashSet<ComponentId> {
        T::get_component_id_set()
    }
    fn get_component_id_set() -> HashSet<ComponentId>;
}

mod identified_component_set_implementations {
    use super::*;

    impl<C1: IdentifiedComponent> IdentifiedComponentSet for C1 {
        default fn get_component_id_set() -> HashSet<ComponentId> {
            if let Some(id) = Self::get_component_id() {
                let mut set = HashSet::with_capacity(1);
                set.insert(id);
                set
            } else {
                HashSet::with_capacity(0)
            }
        }
    }

    impl<C1, C2> IdentifiedComponentSet for (C1, C2)
    where
        C1: IdentifiedComponentSet + Send + Sync + 'static,
        C2: IdentifiedComponentSet + Send + Sync + 'static,
    {
        fn get_component_id_set() -> HashSet<ComponentId> {
            C1::get_component_id_set()
                .union(&C2::get_component_id_set())
                .cloned()
                .collect::<HashSet<ComponentId>>()
        }
    }

    impl<C1, C2, C3> IdentifiedComponentSet for (C1, C2, C3)
    where
        C1: IdentifiedComponentSet + Send + Sync + 'static,
        C2: IdentifiedComponentSet + Send + Sync + 'static,
        C3: IdentifiedComponentSet + Send + Sync + 'static,
    {
        fn get_component_id_set() -> HashSet<ComponentId> {
            C1::get_component_id_set()
                .union(&C2::get_component_id_set())
                .cloned()
                .collect::<HashSet<ComponentId>>()
                .union(&C3::get_component_id_set())
                .cloned()
                .collect::<HashSet<ComponentId>>()
        }
    }
}
