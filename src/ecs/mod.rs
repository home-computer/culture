use self::component::ComponentBundle;

mod blob_vec;
pub mod component;
pub mod query;
pub mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Entity(u64);

#[derive(Default)]
pub struct PerfumeMaster {
    last_entity_id: u64,
    pub component_master: component::ComponentMaster,
}

impl PerfumeMaster {
    fn spawn<B: ComponentBundle>(&mut self, components: B) {
        let new_entity = self.last_entity_id;
        self.last_entity_id += 1;
        let new_entity = Entity(new_entity);
        self.component_master
            .add_components_for_entity(new_entity, components);
    }
}
