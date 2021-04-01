use std::collections::BTreeMap;

use self::{
    archetype::{ArchetypeDesc, ArchetypeHash, ArchetypeMaster, ArchetypeStorage},
    component::{ComponentBundle, ComponentMaster},
    query::IdentifiedComponentSet,
};

pub mod archetype;
mod blob_vec;
pub mod component;
pub mod query;
pub mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Entity(u64);

#[derive(Default)]
pub struct PerfumeMaster {
    pub entity_master: EntityMaster,
    pub component_master: ComponentMaster,
    pub archetype_master: ArchetypeMaster,
}

#[allow(dead_code)]
impl PerfumeMaster {
    fn spawn_entt<B: ComponentBundle + IdentifiedComponentSet>(&mut self, components: B) {
        let component_set = B::get_component_id_set();
        let archetype_hash = ArchetypeHash::new_from_hashset(&component_set);
        let (_, storage) = {
            if let Some(arch) = self.archetype_master.get_archetype_mut(archetype_hash) {
                arch
            } else {
                let desc = ArchetypeDesc::new_from_hashset(component_set.clone());
                let component_descs = &self.component_master.registered_components;
                let storage = ArchetypeStorage::new(&component_set, &component_descs);
                self.archetype_master.set_archetype(desc, storage);
                self.archetype_master
                    .get_archetype_mut(archetype_hash)
                    .unwrap()
            }
        };
        let entt = self.entity_master.new_entity(archetype_hash);
        storage.write().add_entity(entt, components);
    }
}

#[derive(Default)]
pub struct EntityMaster {
    last_entity_id: u64,
    alive_entities: BTreeMap<Entity, ArchetypeHash>,
}

impl EntityMaster {
    pub fn new_entity(&mut self, archetype: ArchetypeHash) -> Entity {
        self.last_entity_id += 1;
        let new_entity = self.last_entity_id;
        debug_assert!(self.last_entity_id < u64::MAX);
        let entt = Entity(new_entity);
        self.alive_entities.insert(entt, archetype);
        entt
    }
    pub fn get_entity_archetype(&mut self, entt: Entity) -> Option<&ArchetypeHash> {
        self.alive_entities.get(&entt)
    }
    pub fn change_entity_archetype(&mut self, entt: Entity, archetype: ArchetypeHash) {
        self.alive_entities.insert(entt, archetype);
    }
}

#[cfg(test)]
mod test {
    use super::component::ComponentId;
    use super::*;
    #[test]
    fn btree_map_is_sorted() {
        let mut map = BTreeMap::new();
        map.insert(5, "five");
        map.insert(3, "three");
        map.insert(1, "one");
        map.insert(2, "two");

        assert_eq!(
            map.iter().map(|(k, _)| k).cloned().collect::<Vec<usize>>(),
            vec![1, 2, 3, 5]
        );
    }

    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Vel(u32, u32);

    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Pos(u64, u64);

    #[test]
    fn add_entt() {
        let entity_1_components = (Pos(1, 2), Vel(3, 4));

        let mut ecs = PerfumeMaster::default();

        ecs.component_master.register_component::<Pos>();
        ecs.component_master.register_component::<Vel>();

        ecs.spawn_entt(entity_1_components.clone());

        let storage = ecs
            .archetype_master
            .get_archetype(ecs.entity_master.alive_entities[&Entity(1)])
            .unwrap()
            .1;

        assert_eq!(storage.len(), 1);
        let pos_storage = storage.get_column(ComponentId::of::<Pos>()).unwrap();
        let vel_storage = storage.get_column(ComponentId::of::<Vel>()).unwrap();
        assert_eq!(pos_storage.len(), 1);
        assert_eq!(vel_storage.len(), 1);

        unsafe {
            assert_eq!(pos_storage.get_at_index::<Pos>(0), &entity_1_components.0);
            assert_eq!(vel_storage.get_at_index::<Vel>(0), &entity_1_components.1);
        }
    }
}
