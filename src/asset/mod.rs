use std::{
    borrow::Cow,
    collections::HashMap,
    fs,
    marker::PhantomData,
    path::{self, PathBuf},
};

use deps::*;

use anyhow::Result;
use bevy::ecs as bevy_ecs;
use bevy_ecs::prelude::*;

mod assets;
pub mod gltf;

pub use assets::*;

use crate::{AppBevy, Plugin};

pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut AppBevy) {
        app.add_resource(AssetMaster {
            loader: AssetLoader::LoadFromFS {
                path_prefix: PathBuf::from("./assets"),
            },
        })
        .add_resource(AssetStorage::<PlaintextFile>::new())
        .add_resource(AssetStorage::<U32Array>::new())
        .add_resource(AssetStorage::<U8Array>::new());
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AssetId {
    Num(u64),
    Path(Cow<'static, path::Path>),
}
impl From<PathBuf> for AssetId {
    fn from(path: PathBuf) -> Self {
        Self::Path(Cow::Owned(path))
    }
}
impl From<&'static path::Path> for AssetId {
    fn from(path: &'static path::Path) -> Self {
        Self::Path(Cow::Borrowed(path))
    }
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct AssetHandle<T: Asset> {
    pub id: AssetId,
    phantom: PhantomData<T>,
}

impl<T: Asset> AssetHandle<T> {
    pub fn new(id: AssetId) -> Self {
        Self {
            id,
            phantom: PhantomData,
        }
    }
}
impl<T> Clone for AssetHandle<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            phantom: PhantomData,
        }
    }
}

#[derive(Component)]
pub struct AssetStorage<T: Asset> {
    last_asset_id: u64,
    assets: HashMap<AssetId, T>,
}

impl<T: Asset> Default for AssetStorage<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Asset> AssetStorage<T> {
    pub fn new() -> Self {
        Self {
            last_asset_id: 0,
            assets: HashMap::new(),
        }
    }

    pub fn add(&mut self, asset: T) -> AssetHandle<T> {
        self.last_asset_id += 1;
        let id = AssetId::Num(self.last_asset_id);
        self.set_by_id(id.clone(), asset);
        AssetHandle::new(id)
    }

    pub fn add_and_get_mut(&mut self, asset: T) -> (AssetHandle<T>, &mut T) {
        let handle = self.add(asset);
        let asset = self.get_mut(&handle).unwrap();
        (handle.clone(), asset)
    }

    pub fn set(&mut self, handle: AssetHandle<T>, asset: T) {
        self.assets.insert(handle.id, asset);
    }

    pub fn set_by_id(&mut self, id: AssetId, asset: T) -> AssetHandle<T> {
        self.assets.insert(id.clone(), asset);
        AssetHandle::new(id)
    }

    pub fn get(&self, handle: &AssetHandle<T>) -> Option<&T> {
        self.assets.get(&handle.id)
    }

    pub fn get_from_id(&self, id: &AssetId) -> Option<&T> {
        self.assets.get(id)
    }

    pub fn get_mut(&mut self, handle: &AssetHandle<T>) -> Option<&mut T> {
        self.assets.get_mut(&handle.id)
    }
    pub fn get_mut_from_id(&mut self, id: &AssetId) -> Option<&mut T> {
        self.assets.get_mut(id)
    }
    pub fn iter_mut(&mut self) -> std::collections::hash_map::IterMut<'_, AssetId, T> {
        self.assets.iter_mut()
    }
    pub fn iter(&self) -> std::collections::hash_map::Iter<'_, AssetId, T> {
        self.assets.iter()
    }
}

impl<T: LoadableAsset> AssetStorage<T> {
    pub fn load(
        &mut self,
        path: impl Into<PathBuf>,
        asset_master: AssetMaster,
    ) -> Result<AssetHandle<T>> {
        let path = path.into();
        let asset = asset_master.loader.load_asset(&path)?;
        let id = AssetId::from(path);
        self.set_by_id(id.clone(), asset);
        Ok(AssetHandle::new(id))
    }
}

#[derive(Component)]
pub struct AssetMaster {
    pub loader: AssetLoader,
}

pub enum AssetLoader {
    LoadFromFS { path_prefix: PathBuf },
}

impl AssetLoader {
    pub fn load_asset<T: LoadableAsset, P: AsRef<path::Path>>(&self, p: P) -> Result<T> {
        match self {
            AssetLoader::LoadFromFS { path_prefix } => {
                let path = path_prefix.join(p);
                deps::tracing::info!(
                    "loading asset at : {:?} as :{:?}",
                    path,
                    std::any::type_name::<T>()
                );
                T::new_from_path(path)
            }
        }
    }
}

pub trait Asset {}
impl<T> Asset for T {}

pub trait LoadableAsset: Asset + Sized {
    fn new_from_file(file: &mut fs::File) -> Result<Self>;
    fn new_from_path<P: AsRef<path::Path>>(p: P) -> Result<Self> {
        let mut file = fs::File::open(p)?;
        Self::new_from_file(&mut file)
    }
}
