use crate::assets::MeshData;
use crate::mem::Handle;

use super::{Material, Renderer};

impl Renderer {
    pub fn add_material(&mut self, material: Material) -> Handle<Material> {
        self.lit
            .add_material(&mut self.factory, &self.device, &self.queue, material)
    }

    pub fn drop_mesh(&mut self, handle: Handle<MeshData>) {
        self.lit.drop_mesh(handle);
    }
}
