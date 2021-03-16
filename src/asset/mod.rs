use deps::{anyhow::Result, bytemuck};
use std::{fs, io::prelude::*, path};

pub trait AssetManager {
    fn get_asset<T: Asset, P: AsRef<path::Path>>(&mut self, p: P) -> Result<T>;
}

pub struct LoadFromFS<'a> {
    pub path_prefix: &'a path::Path,
}

impl<'a> AssetManager for LoadFromFS<'a> {
    fn get_asset<T: Asset, P: AsRef<path::Path>>(&mut self, p: P) -> Result<T> {
        let mut file = fs::File::open(self.path_prefix.join(p))?;
        Ok(T::new_from_file(&mut file))
    }
}

pub trait Asset {
    fn new_from_file(file: &mut fs::File) -> Self;
}

pub struct PlaintextFile {
    pub content: String,
}

impl Asset for PlaintextFile {
    fn new_from_file(file: &mut fs::File) -> Self {
        let mut content = String::new();
        file.read_to_string(&mut content).unwrap();
        Self { content }
    }
}

pub struct U8Array {
    pub content: Vec<u8>,
}

impl Asset for U8Array {
    fn new_from_file(file: &mut fs::File) -> Self {
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        Self { content: content }
    }
}

pub struct U32Array {
    pub content: Vec<u32>,
}

impl Asset for U32Array {
    fn new_from_file(file: &mut fs::File) -> Self {
        let byte_array = U8Array::new_from_file(file);
        Self {
            content: bytemuck::cast_slice(&byte_array.content[..]).into(),
        }
    }
}
