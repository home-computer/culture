use deps::smartstring::alias::String;

use std::{any::type_name, collections::HashMap};

pub trait Component: Send + Sync + 'static {}
impl<T> Component for T where T: Send + Sync + 'static {}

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

pub struct ComponentDesc {
    pub id: ComponentId,
    pub name: String,
}
impl ComponentDesc {
    pub fn new<T: std::any::Any>() -> Self {
        Self {
            id: ComponentId::of::<T>(),
            name: type_name::<T>().into(),
        }
    }
}
pub struct ComponentMaster {
    pub registered_components: HashMap<ComponentId, ComponentDesc>,
}

impl ComponentMaster {
    pub fn new() -> Self {
        Self {
            registered_components: HashMap::new(),
        }
    }
}
