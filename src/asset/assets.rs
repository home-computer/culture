use deps::bytemuck;
use std::{fs, io::Read};

use super::LoadableAsset;

pub struct PlaintextFile {
    pub content: String,
}

impl LoadableAsset for PlaintextFile {
    fn new_from_file(file: &mut fs::File) -> Self {
        let mut content = String::new();
        file.read_to_string(&mut content).unwrap();
        Self { content }
    }
}

pub struct U8Array {
    pub content: Vec<u8>,
}

impl LoadableAsset for U8Array {
    fn new_from_file(file: &mut fs::File) -> Self {
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        Self { content }
    }
}

pub struct U32Array {
    pub content: Vec<u32>,
}

impl LoadableAsset for U32Array {
    fn new_from_file(file: &mut fs::File) -> Self {
        let byte_array = U8Array::new_from_file(file);
        Self {
            content: bytemuck::cast_slice(&byte_array.content[..]).into(),
        }
    }
}
