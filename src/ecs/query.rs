use std::{collections::HashSet, marker::PhantomData};

use crate::RwArc;

use super::{
    archetype::ArchetypeStorage,
    component::{ComponentId, IdentifiedComponent},
    PerfumeMaster,
};

pub trait Query<T>
where
    T: IdentifiedComponentSet,
{
    fn iter(&self) -> Box<dyn Iterator<Item = T> + '_>;
}

#[allow(dead_code)]
pub struct SimpleQuery<T>
where
    T: IdentifiedComponentSet,
{
    archetypes: Vec<RwArc<ArchetypeStorage>>,
    phantom: PhantomData<T>,
    component_set: HashSet<ComponentId>,
}

impl<C1, C2> SimpleQuery<(C1, C2)>
where
    C1: IdentifiedComponent,
    C2: IdentifiedComponent,
{
    pub fn new(world: &PerfumeMaster) -> Self {
        let comp_set = <(C1, C2)>::get_component_id_set();
        let archetypes = world
            .archetype_master
            .get_archetypes_that_inlcude(&comp_set);
        Self {
            archetypes,
            component_set: <(C1, C2)>::get_component_id_set(),
            phantom: PhantomData,
        }
    }
}

impl<C1, C2> Query<(C1, C2)> for SimpleQuery<(C1, C2)>
where
    C1: IdentifiedComponent,
    C2: IdentifiedComponent,
{
    fn iter(&self) -> Box<dyn Iterator<Item = (C1, C2)> + '_> {
        /* let (id_1, id_2) = (
            C1::get_component_id().unwrap(),
            C2::get_component_id().unwrap(),
        );
        let acquired_archetypes = self
            .archetypes
            .iter()
            .map(|arc_lock| arc_lock.read().unwrap())
            .collect::<Vec<_>>();
          acquired_archetypes
        .into_iter()
        .map(|storage| {
            (
                storage
                    .get_column(id_1)
                    .expect("this shouldn't happen")
                    .iter::<C1>(),
                storage
                    .get_column(id_2)
                    .expect("this shouldn't happen")
                    .iter::<C2>(),
            )
        })
        .fold(
            Box::new((Vec::new() as Vec<(C1, C2)>).into_iter())
                as Box<dyn Iterator<Item = (C1, C2)>>,
            |acc, (col_1, col_2)| Box::new(acc.chain(col_1.zip(col_2)).into_iter()),
        ) */
        todo!()
    }
}

pub struct QueryIter {}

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
