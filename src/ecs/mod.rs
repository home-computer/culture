use deps::smartstring::alias::String;

mod blob_vec;
pub mod component;
pub mod query;
pub mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Entity(u64);

pub struct PerfumeMaster {
    pub component_master: component::ComponentMaster,
}
