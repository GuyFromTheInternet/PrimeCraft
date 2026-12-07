//! Indices that draw quads as pairs of triangles (Java: `gpu.QuadIndexBuffer`): 0 1 2, 2 3 0, then the same four on.
//! The game builds everything from quads, which wgpu does not draw either, so each quad's four vertices are drawn
//! through these indices, with a base vertex, rather than repeated.

/// The shared buffer of quad indices, 32-bit. It only grows, and every size starts with the same indices, so a draw
/// recorded against a smaller one draws the same through the latest.
pub struct QuadIndexBuffer {
    buffer: wgpu::Buffer,
    quads: u32,
}

impl QuadIndexBuffer {
    /// Indices for 16384 quads to begin with, as the Java made.
    pub fn new(device: &wgpu::Device) -> Self {
        Self { buffer: Self::make(device, 16384), quads: 16384 }
    }

    /// The indices of quads `0..count`.
    pub fn indices(count: u32) -> impl Iterator<Item = u32> {
        (0..count).flat_map(|q| {
            let v = q * 4;
            [v, v + 1, v + 2, v + 2, v + 3, v]
        })
    }

    fn make(device: &wgpu::Device, quads: u32) -> wgpu::Buffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quad indices"),
            size: quads as u64 * 6 * 4,
            usage: wgpu::BufferUsages::INDEX,
            mapped_at_creation: true,
        });
        let indices: Vec<u32> = Self::indices(quads).collect();
        buffer
            .slice(..)
            .get_mapped_range_mut()
            .expect("a buffer mapped at creation can be written")
            .copy_from_slice(bytemuck::cast_slice(&indices));
        buffer.unmap();
        buffer
    }

    /// Makes sure there are indices for at least this many quads.
    pub fn ensure(&mut self, device: &wgpu::Device, needed: u32) {
        if needed > self.quads {
            let quads = needed.max(self.quads.saturating_mul(2));
            self.buffer = Self::make(device, quads);
            self.quads = quads;
        }
    }

    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    pub fn quads(&self) -> u32 {
        self.quads
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn two_triangles_a_quad() {
        let indices: Vec<u32> = super::QuadIndexBuffer::indices(2).collect();
        assert_eq!(indices, [0, 1, 2, 2, 3, 0, 4, 5, 6, 6, 7, 4]);
    }
}
