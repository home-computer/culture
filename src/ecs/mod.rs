use deps::smartstring::alias::String;

pub mod archetype;
pub mod component;
pub mod query;
pub mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Entity(u64);

pub struct PerfumeMaster {
    pub component_master: component::ComponentMaster,
    pub archetype_master: archetype::ArchetypeMaster,
}
